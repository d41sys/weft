//! Finding text: what a search counts as the same letters, and where it finds them.
//!
//! A search folds what it compares, a grapheme at a time, so a match is whole graphemes of the
//! text and the offsets it gives are the text's own: width (full-width and half-width forms and
//! ligatures are what they stand for, by compatibility normalisation), accents (a letter and
//! the marks on it are the letter, kana voicing marks excepted, which change the sound) and
//! case. Each can be asked to count (see [`FindOptions`]); by default none does, so `cafe`
//! finds `Café` and `ABC` finds `abc`.

use std::ops::Range;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use weft_edit::grapheme_after;

/// What a search takes for different letters. The default folds all three: a person who types
/// `cafe` wants `Café`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FindOptions {
    /// `a` and `A` are different.
    pub case_sensitive: bool,
    /// `e` and `é` are different.
    pub accent_sensitive: bool,
    /// `A` and `Ａ` (full width) are different, and `ﬁ` is not `fi`.
    pub width_sensitive: bool,
}

/// A search: the query, folded.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Query {
    folded: String,
    options: FindOptions,
}

impl Query {
    /// The search for `query`; `None` when it is empty once folded.
    pub(crate) fn new(query: &str, options: FindOptions) -> Option<Query> {
        let mut folded = String::new();
        fold(query, options, &mut folded, None);
        (!folded.is_empty()).then_some(Query { folded, options })
    }

    /// The places `text` has the query, as byte ranges of `text` that start and end between
    /// graphemes, in order and not overlapping.
    pub(crate) fn search(&self, text: &str) -> Vec<Range<usize>> {
        if text.is_empty() {
            return Vec::new();
        }
        if text.is_ascii() && self.folded.is_ascii() {
            return self.search_ascii(text);
        }
        let mut folded = String::with_capacity(text.len());
        // The grapheme each byte of the folded text comes from.
        let mut origin: Vec<u32> = Vec::with_capacity(text.len());
        fold(text, self.options, &mut folded, Some(&mut origin));
        let mut starts = Vec::new();
        let mut at = 0;
        while at < text.len() {
            starts.push(at);
            at = grapheme_after(text, at);
        }
        starts.push(text.len());
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(p) = folded[from..].find(&self.folded) {
            let (s, e) = (from + p, from + p + self.folded.len());
            let whole = (s == 0 || origin[s - 1] != origin[s])
                && (e == folded.len() || origin[e] != origin[e - 1]);
            if whole {
                out.push(starts[origin[s] as usize]..starts[origin[e - 1] as usize + 1]);
                from = e;
            } else {
                from = s + folded[s..].chars().next().map_or(1, char::len_utf8);
            }
        }
        out
    }

    fn search_ascii(&self, text: &str) -> Vec<Range<usize>> {
        let lowered;
        let hay = if self.options.case_sensitive {
            text
        } else {
            lowered = text.to_ascii_lowercase();
            &lowered
        };
        let bytes = hay.as_bytes();
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(p) = hay[from..].find(&self.folded) {
            let (s, e) = (from + p, from + p + self.folded.len());
            // UAX #29 GB3: `\r\n` is one grapheme cluster, so reject any match that splits it.
            let splits_crlf = (s > 0 && bytes[s - 1] == b'\r' && bytes[s] == b'\n')
                || (e < bytes.len() && bytes[e - 1] == b'\r' && bytes[e] == b'\n');
            if splits_crlf {
                from = s + 1;
            } else {
                out.push(s..e);
                from = e;
            }
        }
        out
    }
}

/// Folds `text` into `out`; with `origin`, notes for each byte pushed the index of the grapheme
/// of `text` it is for.
fn fold(text: &str, options: FindOptions, out: &mut String, mut origin: Option<&mut Vec<u32>>) {
    if text.is_ascii() {
        let bytes = text.as_bytes();
        let mut index = 0u32;
        for (i, &b) in bytes.iter().enumerate() {
            out.push(if options.case_sensitive {
                b as char
            } else {
                b.to_ascii_lowercase() as char
            });
            if let Some(o) = origin.as_deref_mut() {
                o.push(index);
            }
            // UAX #29 GB3: keep `\r\n` under one grapheme index, matching `grapheme_after`.
            if !(b == b'\r' && bytes.get(i + 1) == Some(&b'\n')) {
                index += 1;
            }
        }
        return;
    }
    let mut at = 0;
    let mut index = 0u32;
    while at < text.len() {
        let end = grapheme_after(text, at);
        let before = out.len();
        fold_grapheme(&text[at..end], options, out);
        if let Some(o) = origin.as_deref_mut() {
            o.resize(o.len() + out.len() - before, index);
        }
        at = end;
        index += 1;
    }
}

fn fold_grapheme(g: &str, options: FindOptions, out: &mut String) {
    // Width first (compatibility forms), else the canonical form: either way letters that are
    // written with a mark or with a letter and a mark compare the same.
    let composed: String = if options.width_sensitive {
        g.nfc().collect()
    } else {
        g.nfkc().collect()
    };
    let stripped: String = if options.accent_sensitive {
        composed
    } else {
        composed
            .nfd()
            .filter(|&c| !is_combining_mark(c) || matches!(c, '\u{3099}' | '\u{309A}'))
            .nfc()
            .collect()
    };
    if options.case_sensitive {
        out.push_str(&stripped);
    } else {
        out.extend(stripped.chars().flat_map(char::to_lowercase));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(query: &str, text: &'a str, options: FindOptions) -> Vec<&'a str> {
        Query::new(query, options)
            .map(|q| q.search(text).into_iter().map(|r| &text[r]).collect())
            .unwrap_or_default()
    }

    fn all(query: &str, text: &str) -> Vec<String> {
        find(query, text, FindOptions::default())
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn a_query_without_accents_finds_the_accented_word() {
        assert_eq!(all("cafe", "un Café, deux cafés"), ["Café", "café"]);
        assert_eq!(all("resume", "résumé and resume"), ["résumé", "resume"]);
        // The other way round: accents in the query find the plain word.
        assert_eq!(all("café", "cafe"), ["cafe"]);
        // A letter written as a letter and a mark is the letter with the mark.
        assert_eq!(all("é", "e\u{301}"), ["e\u{301}"]);
    }

    #[test]
    fn case_folds_for_every_script_that_has_it() {
        assert_eq!(all("ÉCOLE", "école"), ["école"]);
        assert_eq!(all("straße", "STRASSE straße"), ["straße"]);
        assert_eq!(all("привет", "Привет, ПРИВЕТ"), ["Привет", "ПРИВЕТ"]);
    }

    #[test]
    fn width_folds_full_width_letters_and_half_width_kana() {
        assert_eq!(all("abc", "ＡＢＣ"), ["ＡＢＣ"]);
        assert_eq!(all("ＡＢＣ", "abc"), ["abc"]);
        assert_eq!(all("ガ", "ｶﾞ"), ["ｶﾞ"]);
        assert_eq!(all("fi", "ﬁne"), ["ﬁ"]);
    }

    #[test]
    fn voicing_marks_of_kana_are_not_accents() {
        assert!(all("か", "が").is_empty());
        assert_eq!(all("が", "が"), ["が"]);
    }

    #[test]
    fn each_kind_of_fold_can_be_turned_off() {
        let case = FindOptions {
            case_sensitive: true,
            ..FindOptions::default()
        };
        assert_eq!(find("Cafe", "cafe Cafe", case), ["Cafe"]);
        let accents = FindOptions {
            accent_sensitive: true,
            ..FindOptions::default()
        };
        assert_eq!(find("cafe", "café cafe", accents), ["cafe"]);
        let width = FindOptions {
            width_sensitive: true,
            ..FindOptions::default()
        };
        assert_eq!(find("abc", "ＡＢＣ abc", width), ["abc"]);
    }

    #[test]
    fn a_match_is_whole_graphemes_and_has_the_texts_own_offsets() {
        let text = "naïve 👩‍👩‍👧 naive";
        let q = Query::new("naive", FindOptions::default()).unwrap();
        let hits = q.search(text);
        assert_eq!(hits.len(), 2);
        assert_eq!(&text[hits[0].clone()], "naïve");
        assert_eq!(&text[hits[1].clone()], "naive");
        // A query that is part of a family emoji does not cut it.
        assert!(
            Query::new("👩", FindOptions::default())
                .unwrap()
                .search(text)
                .is_empty()
        );
        // A match that is only the letter of a letter with a mark is not one when marks count.
        let accents = FindOptions {
            accent_sensitive: true,
            ..FindOptions::default()
        };
        assert!(find("e", "e\u{301}", accents).is_empty());
    }

    #[test]
    fn matches_do_not_overlap_and_an_empty_query_finds_nothing() {
        assert_eq!(all("aa", "aaaaa").len(), 2);
        assert!(Query::new("", FindOptions::default()).is_none());
        assert!(Query::new("\u{301}", FindOptions::default()).is_none());
    }

    #[test]
    fn ascii_search_does_not_split_crlf_grapheme_clusters() {
        let opts = FindOptions::default();
        let lf = Query::new("\n", opts).unwrap();
        let cr = Query::new("\r", opts).unwrap();
        let crlf = Query::new("\r\n", opts).unwrap();

        // Parity between ASCII and non-ASCII paths: neither `\n` nor `\r` splits `\r\n`.
        assert_eq!(lf.search("a\r\nb"), Vec::<Range<usize>>::new());
        assert_eq!(lf.search("a\r\nbé"), Vec::<Range<usize>>::new());
        assert_eq!(cr.search("a\r\nb"), Vec::<Range<usize>>::new());
        assert_eq!(cr.search("a\r\nbé"), Vec::<Range<usize>>::new());

        // Multi-byte ASCII queries that start or end inside `\r\n` are also rejected.
        assert_eq!(
            Query::new("\nb", opts).unwrap().search("a\r\nb"),
            Vec::<Range<usize>>::new()
        );
        assert_eq!(
            Query::new("a\r", opts).unwrap().search("a\r\nb"),
            Vec::<Range<usize>>::new()
        );

        // Full `\r\n`, standalone `\n`, standalone `\r`, and a standalone `\n` or `\r` after
        // `\r\n` still match cleanly.
        assert_eq!(crlf.search("a\r\nb"), vec![1..3]);
        assert_eq!(lf.search("a\nb"), vec![1..2]);
        assert_eq!(cr.search("a\rb"), vec![1..2]);
        assert_eq!(lf.search("a\r\n\nb"), vec![3..4]);
        assert_eq!(cr.search("a\r\n\rb"), vec![3..4]);
        assert_eq!(cr.search("a\r\r\nb"), vec![1..2]);
        assert_eq!(cr.search("\r\n\r"), vec![2..3]);
        // Advancing by one byte on a split preserves overlapping later valid matches.
        assert_eq!(
            Query::new("\n\n", opts).unwrap().search("a\r\n\n\nb"),
            vec![3..5]
        );

        // Case-sensitive ASCII path obeys the same boundary rule.
        let case = FindOptions {
            case_sensitive: true,
            ..opts
        };
        assert_eq!(
            Query::new("\n", case).unwrap().search("A\r\nB"),
            Vec::<Range<usize>>::new()
        );
        assert_eq!(
            Query::new("\r", case).unwrap().search("A\r\nB"),
            Vec::<Range<usize>>::new()
        );
        assert_eq!(
            Query::new("\r\n", case).unwrap().search("A\r\nB"),
            vec![1..3]
        );
    }

    #[test]
    fn ascii_fold_assigns_crlf_to_a_single_grapheme_origin() {
        let text = "a\r\nb";
        let mut folded = String::new();
        let mut origin = Vec::new();
        fold(text, FindOptions::default(), &mut folded, Some(&mut origin));

        let mut starts = Vec::new();
        let mut at = 0;
        while at < text.len() {
            starts.push(at);
            at = grapheme_after(text, at);
        }
        starts.push(text.len());

        assert_eq!(folded, "a\r\nb");
        assert_eq!(starts, vec![0, 1, 3, 4]);
        assert_eq!(origin, vec![0, 1, 1, 2]);

        // Consecutive CR/CRLF/LF clusters also match `grapheme_after`.
        let mixed = "\r\r\n\r\n\n";
        let mut mixed_folded = String::new();
        let mut mixed_origin = Vec::new();
        fold(
            mixed,
            FindOptions::default(),
            &mut mixed_folded,
            Some(&mut mixed_origin),
        );
        let mut mixed_starts = Vec::new();
        let mut at = 0;
        while at < mixed.len() {
            mixed_starts.push(at);
            at = grapheme_after(mixed, at);
        }
        mixed_starts.push(mixed.len());
        assert_eq!(mixed_folded, mixed);
        assert_eq!(mixed_starts, vec![0, 1, 3, 5, 6]);
        assert_eq!(mixed_origin, vec![0, 1, 1, 2, 2, 3]);
    }
}
