//! Languages and regions: which of the languages an app has words in suits the languages a person
//! prefers, and the catalogs that say the words.
//!
//! A person's system keeps a list of languages in order of preference (`en-GB`, `vi`, ...),
//! which the host gives the runtime (`Runtime::set_locales`) when the window opens and again when
//! it changes. An app that has a [`Catalogs`] gets the words of the first of them it has a
//! catalog for, and the toolkit writes numbers, dates and lists as the first of them does
//! (see `Formats::for_locale`).
//!
//! ```
//! use weft_core::locale::Catalogs;
//!
//! let catalogs = Catalogs::parse(
//!     &[
//!         ("en", r#"{"hello": "Hello"}"#),
//!         ("vi", r#"{"hello": "Xin chào"}"#),
//!         ("pt", r#"{"hello": "Olá"}"#),
//!     ],
//!     "en",
//! )
//! .unwrap();
//! let say = |preferred: &[&str]| {
//!     let preferred: Vec<String> = preferred.iter().map(|s| s.to_string()).collect();
//!     catalogs.strings_for(&preferred).get("hello").to_string()
//! };
//! assert_eq!(say(&["vi-VN", "en"]), "Xin chào");
//! assert_eq!(say(&["pt-BR"]), "Olá");
//! // None of the preferred languages has a catalog: the first language's words.
//! assert_eq!(say(&["ja-JP"]), "Hello");
//! ```

use std::sync::Arc;

use weft_catalog::{Catalog, ParseError};

use crate::strings::Strings;

pub(crate) mod data;

/// Includes the catalogs `weft_catalog::build::check` read and checked when the app was built, as
/// `CATALOGS: &[(&str, &str)]`, a language and its JSON, ready for [`Catalogs::parse`].
///
/// ```ignore
/// weft_core::include_catalogs!();
/// let catalogs = weft_core::locale::Catalogs::parse(CATALOGS, "en")?;
/// ```
#[macro_export]
macro_rules! include_catalogs {
    () => {
        include!(concat!(env!("OUT_DIR"), "/weft_catalogs.rs"));
    };
}

/// A language tag taken apart: `zh-Hant-TW` is the language `zh`, the script `Hant` and the
/// region `TW`. Not every tag a system gives is well formed; what cannot be told is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tag {
    /// Lower case; `iw` is `he` and `in` is `id`, as the system's older code says them.
    pub language: String,
    /// Title case, four letters.
    pub script: Option<String>,
    /// Upper case, two letters or three digits.
    pub region: Option<String>,
}

impl Tag {
    /// The tag `text` says (`_` and `-` both part the subtags; case is not significant;
    /// extensions such as `-u-nu-latn` and a `@calendar=..` suffix are ignored).
    pub fn parse(text: &str) -> Tag {
        let text = text.split(['@', '.']).next().unwrap_or("");
        let mut parts = text.split(['-', '_']);
        let mut tag = Tag::default();
        let Some(language) = parts.next().filter(|l| !l.is_empty()) else {
            return tag;
        };
        tag.language = match language.to_ascii_lowercase().as_str() {
            "iw" => "he".to_string(),
            "in" => "id".to_string(),
            other => other.to_string(),
        };
        for part in parts {
            let n = part.chars().count();
            if part.len() == 1 {
                // An extension begins: nothing after it is a script or a region.
                break;
            }
            if n == 4 && part.chars().all(|c| c.is_ascii_alphabetic()) && tag.script.is_none() {
                let mut chars = part.chars();
                let first = chars
                    .next()
                    .map(|c| c.to_ascii_uppercase())
                    .unwrap_or_default();
                tag.script = Some(
                    std::iter::once(first)
                        .chain(chars.map(|c| c.to_ascii_lowercase()))
                        .collect(),
                );
            } else if tag.region.is_none()
                && ((n == 2 && part.chars().all(|c| c.is_ascii_alphabetic()))
                    || (n == 3 && part.chars().all(|c| c.is_ascii_digit())))
            {
                tag.region = Some(part.to_ascii_uppercase());
            }
        }
        tag
    }

    /// The script, said or (for Chinese, which has two) the one the region implies.
    pub fn script_or_likely(&self) -> Option<&str> {
        if let Some(s) = &self.script {
            return Some(s);
        }
        (self.language == "zh").then_some(match self.region.as_deref() {
            Some("TW" | "HK" | "MO") => "Hant",
            _ => "Hans",
        })
    }

    /// The tag written out, as BCP 47 has it.
    pub fn to_tag(&self) -> String {
        let mut out = self.language.clone();
        for part in [&self.script, &self.region].into_iter().flatten() {
            out.push('-');
            out.push_str(part);
        }
        out
    }

    /// The tags this one can be answered with, from the most to the least exact:
    /// `zh-TW` is looked for as `zh-TW`, `zh-Hant-TW`, `zh-Hant` and `zh`.
    fn candidates(&self) -> Vec<String> {
        let mut out = Vec::new();
        let script = self.script_or_likely();
        let mut push = |t: String| {
            if !out.contains(&t) {
                out.push(t);
            }
        };
        if let Some(r) = &self.region {
            push(format!("{}-{}", self.language, r));
        }
        if let (Some(s), Some(r)) = (script, &self.region) {
            push(format!("{}-{}-{}", self.language, s, r));
        }
        if let Some(s) = script {
            push(format!("{}-{}", self.language, s));
        }
        push(self.language.clone());
        out
    }
}

/// The one of `available` (languages an app has words in) that best answers `preferred` (the
/// person's languages, the first the most wanted), as an index; `None` when no language of
/// either is the same.
///
/// For each preferred language in turn, an exact tag wins, then the same language with the
/// script and then without the region; at last any available tag of that language
/// (`pt-BR` finds `pt-PT` when that is all there is). A preferred language is never answered with
/// another one: a person who asks for `vi` and `en` and gets `en` is better served than one who
/// is given what a later guess found.
pub fn negotiate<S: AsRef<str>, T: AsRef<str>>(preferred: &[S], available: &[T]) -> Option<usize> {
    let tags: Vec<(String, Tag)> = available
        .iter()
        .map(|a| {
            let t = Tag::parse(a.as_ref());
            (t.to_tag().to_ascii_lowercase(), t)
        })
        .collect();
    for want in preferred {
        let want = Tag::parse(want.as_ref());
        if want.language.is_empty() {
            continue;
        }
        for candidate in want.candidates() {
            let candidate = candidate.to_ascii_lowercase();
            if let Some(i) = tags.iter().position(|(t, _)| *t == candidate) {
                return Some(i);
            }
        }
        if let Some(i) = tags.iter().position(|(_, t)| t.language == want.language) {
            return Some(i);
        }
    }
    None
}

/// A set of catalogs, one for each language an app has words in, and the language the words were
/// first written in.
#[derive(Clone, Debug, PartialEq)]
pub struct Catalogs {
    base: usize,
    catalogs: Vec<Arc<Catalog>>,
}

impl Catalogs {
    /// The catalogs of `sources` (a language and its JSON each: `CATALOGS` of
    /// `include_catalogs!`), with `base` the language the words were first written in, the one
    /// that is said when no language a person prefers has a catalog and for a key another lacks.
    pub fn parse(sources: &[(&str, &str)], base: &str) -> Result<Catalogs, ParseError> {
        let mut catalogs = Vec::new();
        for (language, json) in sources {
            catalogs.push(Arc::new(
                Catalog::parse(language, json)
                    .map_err(|e| ParseError(format!("{language}: {e}")))?,
            ));
        }
        let base = catalogs
            .iter()
            .position(|c| c.language == base)
            .ok_or_else(|| {
                ParseError(format!(
                    "there is no catalog for the first language, {base}"
                ))
            })?;
        Ok(Catalogs { base, catalogs })
    }

    /// The languages there are catalogs for.
    pub fn languages(&self) -> Vec<&str> {
        self.catalogs.iter().map(|c| c.language.as_str()).collect()
    }

    /// The language of the catalog `strings_for(preferred)` says the words of.
    pub fn language_for<S: AsRef<str>>(&self, preferred: &[S]) -> &str {
        let available: Vec<&str> = self.languages();
        let at = negotiate(preferred, &available).unwrap_or(self.base);
        &self.catalogs[at].language
    }

    /// The words of the language that best answers `preferred`, over the first language's, over
    /// the toolkit's English.
    pub fn strings_for<S: AsRef<str>>(&self, preferred: &[S]) -> Strings {
        let available: Vec<&str> = self.languages();
        let at = negotiate(preferred, &available).unwrap_or(self.base);
        let strings = Strings::from_catalog(&self.catalogs[self.base]);
        if at == self.base {
            strings
        } else {
            strings.with_catalog(&self.catalogs[at])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(preferred: &[&str], available: &[&str]) -> Option<String> {
        negotiate(preferred, available).map(|i| available[i].to_string())
    }

    #[test]
    fn a_tag_is_taken_apart_and_put_together_as_bcp_47_has_it() {
        let t = Tag::parse("zh_hant_tw");
        assert_eq!(
            (
                t.language.as_str(),
                t.script.as_deref(),
                t.region.as_deref()
            ),
            ("zh", Some("Hant"), Some("TW"))
        );
        assert_eq!(t.to_tag(), "zh-Hant-TW");
        assert_eq!(Tag::parse("pt_BR.UTF-8").to_tag(), "pt-BR");
        assert_eq!(Tag::parse("en-US-u-nu-latn").to_tag(), "en-US");
        assert_eq!(Tag::parse("de@euro").to_tag(), "de");
        assert_eq!(Tag::parse("iw-IL").language, "he");
        assert_eq!(Tag::parse("es-419").region.as_deref(), Some("419"));
        assert_eq!(Tag::parse("").to_tag(), "");
        assert_eq!(Tag::parse("C").language, "c");
    }

    #[test]
    fn the_first_language_a_person_prefers_that_there_are_words_for_wins() {
        let have = ["en", "fr", "vi"];
        assert_eq!(pick(&["vi-VN", "en"], &have).as_deref(), Some("vi"));
        assert_eq!(pick(&["de", "fr-CA", "en"], &have).as_deref(), Some("fr"));
        assert_eq!(pick(&["de", "ja"], &have), None);
        assert_eq!(pick(&[] as &[&str], &have), None);
    }

    #[test]
    fn an_exact_tag_beats_a_shorter_one_and_a_script_is_read_from_the_region() {
        assert_eq!(pick(&["en-GB"], &["en", "en-GB"]).as_deref(), Some("en-GB"));
        assert_eq!(pick(&["en-AU"], &["en", "en-GB"]).as_deref(), Some("en"));
        assert_eq!(
            pick(&["zh-TW"], &["zh-Hans", "zh-Hant"]).as_deref(),
            Some("zh-Hant")
        );
        assert_eq!(
            pick(&["zh-CN"], &["zh-Hant", "zh-Hans"]).as_deref(),
            Some("zh-Hans")
        );
        assert_eq!(
            pick(&["zh-Hant-HK"], &["zh", "zh-Hant"]).as_deref(),
            Some("zh-Hant")
        );
        // A region that has no catalog is answered with another of its language.
        assert_eq!(pick(&["pt-BR"], &["en", "pt-PT"]).as_deref(), Some("pt-PT"));
        // The older codes are the same languages.
        assert_eq!(pick(&["iw"], &["en", "he"]).as_deref(), Some("he"));
    }

    fn catalogs() -> Catalogs {
        Catalogs::parse(
            &[
                ("en", r#"{"a": "A", "b": "B", "n": {"one": "{count} file", "other": "{count} files"}}"#),
                ("vi", r#"{"a": "Ă", "n": {"other": "{count} tệp"}}"#),
            ],
            "en",
        )
        .unwrap()
    }

    #[test]
    fn a_language_without_a_key_says_the_first_languages_and_the_plural_rule_is_its_own() {
        let c = catalogs();
        let vi = c.strings_for(&["vi"]);
        assert_eq!((vi.get("a"), vi.get("b")), ("Ă", "B"));
        assert_eq!(vi.language(), "vi");
        assert_eq!(vi.plural("n", 1.0, &[]), "1 tệp");
        let en = c.strings_for(&["xx"]);
        assert_eq!((en.get("a"), en.language()), ("A", "en"));
        assert_eq!(en.plural("n", 1.0, &[]), "1 file");
        assert_eq!(c.language_for(&["vi-VN"]), "vi");
        assert_eq!(c.language_for(&["ja"]), "en");
    }

    #[test]
    fn catalogs_need_the_first_language_and_valid_json() {
        assert!(Catalogs::parse(&[("vi", "{}")], "en").is_err());
        let err = Catalogs::parse(&[("en", "{")], "en")
            .unwrap_err()
            .to_string();
        assert!(err.starts_with("en: not JSON"), "{err}");
    }
}
