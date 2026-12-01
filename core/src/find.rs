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
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(p) = hay[from..].find(&self.folded) {
            let (s, e) = (from + p, from + p + self.folded.len());
            out.push(s..e);
            from = e;
        }
        out
    }
}

/// Folds `text` into `out`; with `origin`, notes for each byte pushed the index of the grapheme
/// of `text` it is for.
fn fold(text: &str, options: FindOptions, out: &mut String, mut origin: Option<&mut Vec<u32>>) {
    if text.is_ascii() {
        for (i, b) in text.bytes().enumerate() {
            out.push(if options.case_sensitive {
                b as char
            } else {
                b.to_ascii_lowercase() as char
            });
            if let Some(o) = origin.as_deref_mut() {
                o.push(i as u32);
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
}
