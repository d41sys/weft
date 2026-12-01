//! The words weft says for itself, from a table the app sets.
//!
//! Every label the toolkit writes on its own (the Cut, Copy, Paste and Select All of a text
//! field's menu, the Copy of a code block, the words of the image
//! description of a Markdown picture, ...) is looked up here by a key, and the table the
//! window has (`Runtime::set_strings`) is what is looked in. A table that was not set says
//! English. The app's own words may live in it too, under keys of its own, to be read with
//! `Cx::text` and `Cx::plural`.
//!
//! ```
//! use weft::{Plural, Strings};
//!
//! let fr = Strings::new()
//!     .with_language("fr")
//!     .with(weft::strings::key::EDIT_COPY, "Copier")
//!     .with_plural("files", &[(Plural::One, "{count} fichier"), (Plural::Other, "{count} fichiers")]);
//! assert_eq!(fr.get(weft::strings::key::EDIT_COPY), "Copier");
//! // What was not set is English.
//! assert_eq!(fr.get(weft::strings::key::EDIT_PASTE), "Paste");
//! assert_eq!(fr.plural("files", 0.0, &[]), "0 fichier");
//! assert_eq!(fr.plural("files", 2.0, &[]), "2 fichiers");
//! ```

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::Arc;

/// The keys of what the toolkit says, and what it says when the table has nothing for one.
pub mod key {
    /// The names of the items of the menu of a text field.
    pub const EDIT_CUT: &str = "edit.cut";
    pub const EDIT_COPY: &str = "edit.copy";
    pub const EDIT_PASTE: &str = "edit.paste";
    pub const EDIT_SELECT_ALL: &str = "edit.select_all";
    /// The name of the menu a text field opens on a secondary click.
    pub const FIELD_MENU: &str = "edit.menu";
    /// The titles of the menus `Menu::file`, `Menu::edit`, `Menu::view` and `Menu::window` make.
    pub const MENU_FILE: &str = "menu.file";
    pub const MENU_EDIT: &str = "menu.edit";
    pub const MENU_VIEW: &str = "menu.view";
    pub const MENU_WINDOW: &str = "menu.window";
    /// The button of a code block that copies it, as it says and as it is named.
    pub const CODE_COPY: &str = "markdown.copy";
    pub const CODE_COPY_NAME: &str = "markdown.copy_code";
    /// What a block of code with no language is named.
    pub const CODE: &str = "markdown.code";
    /// What a picture that has no description is called, and with one (`{alt}`).
    pub const IMAGE: &str = "markdown.image";
    pub const IMAGE_ALT: &str = "markdown.image_alt";
    /// A label and its state read together: `{label}` and `{status}`.
    pub const LABEL_STATUS: &str = "kit.label_status";
}

/// What the toolkit says when the table is not told otherwise.
const ENGLISH: &[(&str, &str)] = &[
    (key::EDIT_CUT, "Cut"),
    (key::EDIT_COPY, "Copy"),
    (key::EDIT_PASTE, "Paste"),
    (key::EDIT_SELECT_ALL, "Select All"),
    (key::FIELD_MENU, "Edit"),
    (key::MENU_FILE, "File"),
    (key::MENU_EDIT, "Edit"),
    (key::MENU_VIEW, "View"),
    (key::MENU_WINDOW, "Window"),
    (key::CODE_COPY, "Copy"),
    (key::CODE_COPY_NAME, "Copy code"),
    (key::CODE, "code"),
    (key::IMAGE, "Image"),
    (key::IMAGE_ALT, "Image: {alt}"),
    (key::LABEL_STATUS, "{label}, {status}"),
];

/// The form of a phrase a count takes, by the rules of a language (CLDR's plural categories).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Plural {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

/// The form `count` takes in `language` (a BCP 47 tag; only its primary subtag counts). A
/// language this does not know is taken to count as English does.
pub fn plural_of(language: &str, count: f64) -> Plural {
    let lang = language
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let whole = count.fract() == 0.0;
    let n = count.abs();
    let i = n as u64;
    let (m10, m100) = (i % 10, i % 100);
    match lang.as_str() {
        "ja" | "zh" | "ko" | "vi" | "th" | "id" | "ms" | "lo" | "my" | "km" => Plural::Other,
        "fr" | "hy" | "kab" => {
            if n < 2.0 {
                Plural::One
            } else {
                Plural::Other
            }
        }
        "ar" => {
            if !whole {
                Plural::Other
            } else if i == 0 {
                Plural::Zero
            } else if i == 1 {
                Plural::One
            } else if i == 2 {
                Plural::Two
            } else if (3..=10).contains(&m100) {
                Plural::Few
            } else if (11..=99).contains(&m100) {
                Plural::Many
            } else {
                Plural::Other
            }
        }
        "he" | "iw" => {
            if n == 1.0 {
                Plural::One
            } else if n == 2.0 {
                Plural::Two
            } else {
                Plural::Other
            }
        }
        "ru" | "uk" | "be" => {
            if !whole {
                Plural::Other
            } else if m10 == 1 && m100 != 11 {
                Plural::One
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                Plural::Few
            } else {
                Plural::Many
            }
        }
        "pl" => {
            if !whole {
                Plural::Other
            } else if i == 1 {
                Plural::One
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                Plural::Few
            } else {
                Plural::Many
            }
        }
        "cs" | "sk" => {
            if !whole {
                Plural::Many
            } else if i == 1 {
                Plural::One
            } else if (2..=4).contains(&i) {
                Plural::Few
            } else {
                Plural::Other
            }
        }
        _ => {
            if n == 1.0 {
                Plural::One
            } else {
                Plural::Other
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Text(String),
    Forms(Vec<(Plural, String)>),
}

type Rule = Arc<dyn Fn(f64) -> Plural + Send + Sync>;

/// A table of words: what the app has set, over English.
#[derive(Clone)]
pub struct Strings {
    language: String,
    rule: Option<Rule>,
    table: HashMap<String, Message>,
}

impl Default for Strings {
    fn default() -> Strings {
        Strings::new()
    }
}

impl std::fmt::Debug for Strings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Strings")
            .field("language", &self.language)
            .field("keys", &self.table.len())
            .finish()
    }
}

impl PartialEq for Strings {
    fn eq(&self, other: &Strings) -> bool {
        self.language == other.language
            && self.table == other.table
            && self.rule.is_some() == other.rule.is_some()
    }
}

impl Strings {
    /// The table that says English for everything the toolkit says.
    pub fn new() -> Strings {
        Strings {
            language: "en".to_string(),
            rule: None,
            table: HashMap::new(),
        }
    }

    /// The language of the words (a BCP 47 tag), which picks the plural rule.
    pub fn with_language(mut self, language: &str) -> Strings {
        self.language = language.to_string();
        self
    }

    /// The tag of the language the words are in.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// How a count picks the form of a phrase, instead of the rule of the language.
    pub fn with_plural_rule(
        mut self,
        rule: impl Fn(f64) -> Plural + Send + Sync + 'static,
    ) -> Strings {
        self.rule = Some(Arc::new(rule));
        self
    }

    /// Says `text` for `key`.
    pub fn with(mut self, key: &str, text: impl Into<String>) -> Strings {
        self.set(key, text);
        self
    }

    /// Says one form of the phrase for each of the counts it has a word for.
    pub fn with_plural(mut self, key: &str, forms: &[(Plural, &str)]) -> Strings {
        self.set_plural(key, forms);
        self
    }

    pub fn set(&mut self, key: &str, text: impl Into<String>) -> &mut Strings {
        self.table
            .insert(key.to_string(), Message::Text(text.into()));
        self
    }

    pub fn set_plural(&mut self, key: &str, forms: &[(Plural, &str)]) -> &mut Strings {
        let forms = forms.iter().map(|&(p, t)| (p, t.to_string())).collect();
        self.table.insert(key.to_string(), Message::Forms(forms));
        self
    }

    /// What `key` says: the table's words, else English if the toolkit says it, else the key
    /// itself, so that a word that is missing is seen. A phrase with forms says its `Other`.
    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        match self.table.get(key) {
            Some(Message::Text(t)) => t,
            Some(Message::Forms(forms)) => pick(forms, Plural::Other),
            None => ENGLISH
                .iter()
                .find(|(k, _)| *k == key)
                .map_or(key, |&(_, t)| t),
        }
    }

    /// What `key` says with each `{name}` in it put as the value `args` gives that name.
    pub fn format(&self, key: &str, args: &[(&str, &dyn Display)]) -> String {
        fill(self.get(key), args)
    }

    /// The form of `key` for `count`, with `{count}` for the count, written as it is when no
    /// `count` is in `args`, and the other `{name}`s as `args` gives them.
    pub fn plural(&self, key: &str, count: f64, args: &[(&str, &dyn Display)]) -> String {
        let form = self.form(count);
        let text = match self.table.get(key) {
            Some(Message::Forms(forms)) => pick(forms, form),
            _ => self.get(key),
        };
        let shown = count_text(count);
        if args.iter().any(|(k, _)| *k == "count") {
            fill(text, args)
        } else {
            let mut all: Vec<(&str, &dyn Display)> = args.to_vec();
            all.push(("count", &shown));
            fill(text, &all)
        }
    }

    /// Which form `count` takes in the language of the table.
    pub fn form(&self, count: f64) -> Plural {
        match &self.rule {
            Some(rule) => rule(count),
            None => plural_of(&self.language, count),
        }
    }
}

fn count_text(count: f64) -> String {
    if count.fract() == 0.0 && count.abs() < 1e15 {
        format!("{}", count as i64)
    } else {
        format!("{count}")
    }
}

/// The text of the form `want`, or of `Other`, or of the first there is.
fn pick(forms: &[(Plural, String)], want: Plural) -> &str {
    forms
        .iter()
        .find(|(p, _)| *p == want)
        .or_else(|| forms.iter().find(|(p, _)| *p == Plural::Other))
        .or_else(|| forms.first())
        .map_or("", |(_, t)| t)
}

/// `text` with `{name}` replaced by the value of that name in `args`; `{{` and `}}` are the
/// braces themselves, and a name with no value is left as it was written.
fn fill(text: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
        } else if let Some(close) = tail.find('}').filter(|_| tail.starts_with('{')) {
            let name = &tail[1..close];
            match args.iter().find(|(k, _)| *k == name) {
                Some((_, v)) => out.push_str(&v.to_string()),
                None => out.push_str(&tail[..=close]),
            }
            rest = &tail[close + 1..];
        } else {
            out.push_str(&tail[..1]);
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_puts_values_in_and_keeps_what_has_none() {
        let n = 3;
        assert_eq!(
            fill("{n} of {total} {{x}} {gone}", &[("n", &n), ("total", &"9")]),
            "3 of 9 {x} {gone}"
        );
    }

    #[test]
    fn languages_pick_their_forms() {
        use Plural::*;
        assert_eq!(plural_of("en", 1.0), One);
        assert_eq!(plural_of("en", 0.0), Other);
        assert_eq!(plural_of("fr", 0.0), One);
        assert_eq!(plural_of("vi", 1.0), Other);
        assert_eq!(plural_of("ru", 21.0), One);
        assert_eq!(plural_of("ru", 22.0), Few);
        assert_eq!(plural_of("ru", 11.0), Many);
        assert_eq!(plural_of("ar", 0.0), Zero);
        assert_eq!(plural_of("ar", 2.0), Two);
        assert_eq!(plural_of("ar-EG", 5.0), Few);
        assert_eq!(plural_of("ar", 11.0), Many);
        assert_eq!(plural_of("ar", 100.0), Other);
        assert_eq!(plural_of("he", 2.0), Two);
    }
}
