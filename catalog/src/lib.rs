//! Message catalogs: the words an app says, in a JSON file for each language, and the check that
//! runs when the app is built.
//!
//! A catalog is a folder of files named for a language (`locales/en.json`, `locales/vi.json`,
//! `locales/pt-BR.json`). Each is one object: a key to a text, or a key to the texts of the
//! forms a count takes (`zero`, `one`, `two`, `few`, `many`, `other`). A `{name}` in a text is
//! filled when it is said; `{{` and `}}` are the braces themselves.
//!
//! ```json
//! {
//!   "greeting": "Hello, {name}",
//!   "files": { "one": "{count} file", "other": "{count} files" }
//! }
//! ```
//!
//! The language that the words are first written in (English unless said) is the one every other
//! must match: the same keys, the same names in each `{..}` and, for a count, a text for each form
//! the language has. [`Check`] reads the files and the app's source and says what does not
//! match, and [`build::check`] is that check for a `build.rs`, so the build fails with the file
//! and key instead of a screen showing a key at run time:
//!
//! ```no_run
//! // in build.rs, in `main`:
//! weft_catalog::build::check("locales", &["src"]);
//! ```
//!
//! The words the toolkit says itself are `ENGINE_ENGLISH`; unless told not to, a check wants every
//! language to have them too.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub mod build;
mod check;
mod plural;
mod scan;

pub use check::{Check, Checked, Kind, Problem, Report};
pub use plural::{Plural, plural_forms, plural_of, primary};

/// The words the toolkit says (the names in a field's menu, the copy button of a code block, ...)
/// as a catalog, in English. Every other language is checked against it.
pub const ENGINE_ENGLISH: &str = include_str!("../engine/en.json");

/// What a key says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// A single plain text string.
    Text(String),
    /// The text of each form a count takes.
    Forms(Vec<(Plural, String)>),
}

impl Message {
    /// The names in the `{..}`s of the text, or of every form of it.
    pub fn placeholders(&self) -> Result<BTreeSet<String>, String> {
        match self {
            Message::Text(t) => placeholders(t),
            Message::Forms(forms) => {
                let mut all = BTreeSet::new();
                for (_, t) in forms {
                    all.extend(placeholders(t)?);
                }
                Ok(all)
            }
        }
    }
}

/// A language's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    /// A BCP 47 tag.
    pub language: String,
    /// Messages indexed by key.
    pub messages: BTreeMap<String, Message>,
}

/// Why a catalog could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ParseError {}

impl Catalog {
    /// The catalog of `language` that `json` says.
    pub fn parse(language: &str, json: &str) -> Result<Catalog, ParseError> {
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|e| ParseError(format!("not JSON: {e}")))?;
        let serde_json::Value::Object(object) = value else {
            return Err(ParseError("it is not an object of keys".to_string()));
        };
        let mut messages = BTreeMap::new();
        for (key, v) in object {
            let message = match v {
                serde_json::Value::String(t) => Message::Text(t),
                serde_json::Value::Object(forms) => {
                    let mut out = Vec::new();
                    for (name, t) in forms {
                        let form = Plural::from_name(&name).ok_or_else(|| {
                            ParseError(format!(
                                "\"{key}\": \"{name}\" is not a form (zero, one, two, few, many, other)"
                            ))
                        })?;
                        let serde_json::Value::String(t) = t else {
                            return Err(ParseError(format!(
                                "\"{key}\": the \"{name}\" form is not a text"
                            )));
                        };
                        out.push((form, t));
                    }
                    out.sort_by_key(|(p, _)| *p);
                    if !out.iter().any(|(p, _)| *p == Plural::Other) {
                        return Err(ParseError(format!("\"{key}\": there is no \"other\" form")));
                    }
                    Message::Forms(out)
                }
                _ => {
                    return Err(ParseError(format!(
                        "\"{key}\" is neither a text nor an object of forms"
                    )));
                }
            };
            messages.insert(key, message);
        }
        Ok(Catalog {
            language: language.to_string(),
            messages,
        })
    }
}

/// The names in the `{name}`s of `text`; `{{` and `}}` are braces. `Err` says what is wrong with
/// a brace that is not one of those.
pub fn placeholders(text: &str) -> Result<BTreeSet<String>, String> {
    let mut names = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find(['{', '}']) {
        let tail = &rest[at..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            rest = &tail[2..];
        } else if tail.starts_with('{') {
            let Some(close) = tail.find('}') else {
                return Err(format!("a `{{` is never closed in \"{text}\""));
            };
            let name = &tail[1..close];
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
            {
                return Err(format!("`{{{name}}}` is not a name in \"{text}\""));
            }
            names.insert(name.to_string());
            rest = &tail[close + 1..];
        } else {
            return Err(format!("a `}}` has no `{{` in \"{text}\""));
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_catalog_has_texts_and_forms() {
        let c = Catalog::parse(
            "en",
            r#"{"a": "A {x}", "n": {"one": "{count} file", "other": "{count} files"}}"#,
        )
        .unwrap();
        assert_eq!(c.messages["a"], Message::Text("A {x}".to_string()));
        let Message::Forms(forms) = &c.messages["n"] else {
            panic!("forms")
        };
        assert_eq!(forms.len(), 2);
        assert_eq!(forms[0].0, Plural::One);
    }

    #[test]
    fn a_catalog_that_is_not_one_says_why() {
        let bad = |json: &str| Catalog::parse("en", json).unwrap_err().0;
        assert!(bad("[1]").contains("not an object"));
        assert!(bad("{").contains("not JSON"));
        assert!(bad(r#"{"a": 1}"#).contains("\"a\""));
        assert!(bad(r#"{"a": {"some": "x", "other": "y"}}"#).contains("\"some\" is not a form"));
        assert!(bad(r#"{"a": {"one": "x"}}"#).contains("no \"other\""));
        assert!(bad(r#"{"a": {"one": 1, "other": "y"}}"#).contains("not a text"));
    }

    #[test]
    fn names_in_braces_are_found_and_doubled_braces_are_not() {
        let names = placeholders("{a} of {b}, {a} again, {{not}} {c.d}").unwrap();
        assert_eq!(names.into_iter().collect::<Vec<_>>(), vec!["a", "b", "c.d"]);
        assert!(placeholders("{open").is_err());
        assert!(placeholders("close}").is_err());
        assert!(placeholders("{}").is_err());
        assert!(placeholders("{a b}").is_err());
    }

    #[test]
    fn the_toolkit_words_are_a_catalog() {
        let c = Catalog::parse("en", ENGINE_ENGLISH).unwrap();
        assert!(c.messages.contains_key("edit.copy"));
    }
}
