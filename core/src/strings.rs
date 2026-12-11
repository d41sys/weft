//! The words weft says for itself, from a table the app sets.
//!
//! Every label the toolkit writes on its own (the Cut, Copy, Paste and Select All of a text
//! field's menu, the Copy of a code block, the words of the image
//! description of a Markdown picture, ...) is looked up here by a key, and the table the
//! window has (`Runtime::set_strings`) is what is looked in. A table that was not set says
//! English, from a catalog the toolkit carries (`weft_catalog::ENGINE_ENGLISH`), so the words of
//! the toolkit are data like the app's own and not constants of the code. The app's own words
//! may live in the table too, under keys of its own, to be read with `Cx::text` and
//! `Cx::plural`.
//!
//! An app with more than one language keeps a JSON catalog for each (see [`crate::locale::Catalogs`]); the
//! window picks one from the languages the person prefers, and a build script checks them.
//!
//! ```
//! use weft_core::{Plural, Strings};
//!
//! let fr = Strings::new()
//!     .with_language("fr")
//!     .with(weft_core::strings::key::EDIT_COPY, "Copier")
//!     .with_plural("files", &[(Plural::One, "{count} fichier"), (Plural::Other, "{count} fichiers")]);
//! assert_eq!(fr.get(weft_core::strings::key::EDIT_COPY), "Copier");
//! // What was not set is English.
//! assert_eq!(fr.get(weft_core::strings::key::EDIT_PASTE), "Paste");
//! assert_eq!(fr.plural("files", 0.0, &[]), "0 fichier");
//! assert_eq!(fr.plural("files", 2.0, &[]), "2 fichiers");
//! ```

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{Arc, LazyLock};

use weft_catalog::{Catalog, ENGINE_ENGLISH, Message as CatalogMessage};

pub use weft_catalog::{Plural, plural_of};

/// The keys of what the toolkit says, and what it says when the table has nothing for one.
pub mod key {
    /// Standard menu label for undoing the last edit.
    pub const EDIT_UNDO: &str = "edit.undo";
    /// Standard menu label for redoing the last undone edit.
    pub const EDIT_REDO: &str = "edit.redo";
    /// Context and standard menu label for cutting selected text.
    pub const EDIT_CUT: &str = "edit.cut";
    /// Context and standard menu label for copying selected text.
    pub const EDIT_COPY: &str = "edit.copy";
    /// Context and standard menu label for pasting clipboard text.
    pub const EDIT_PASTE: &str = "edit.paste";
    /// Context and standard menu label for selecting all text in a field.
    pub const EDIT_SELECT_ALL: &str = "edit.select_all";
    /// The name of the menu a text field opens on a secondary click.
    pub const FIELD_MENU: &str = "edit.menu";
    /// Standard application menu label for opening the About panel (`{app}`).
    pub const MENU_ABOUT: &str = "menu.about";
    /// Standard application menu label for the system Services submenu.
    pub const MENU_SERVICES: &str = "menu.services";
    /// Standard application menu label for hiding the application (`{app}`).
    pub const MENU_HIDE: &str = "menu.hide";
    /// Standard application menu label for hiding other applications.
    pub const MENU_HIDE_OTHERS: &str = "menu.hide_others";
    /// Standard application menu label for showing all hidden applications.
    pub const MENU_SHOW_ALL: &str = "menu.show_all";
    /// Standard application menu label for quitting the application (`{app}`).
    pub const MENU_QUIT: &str = "menu.quit";
    /// Standard View menu label for toggling full-screen mode.
    pub const MENU_ENTER_FULL_SCREEN: &str = "menu.enter_full_screen";
    /// Standard Window menu label for minimising the active window.
    pub const MENU_MINIMISE: &str = "menu.minimise";
    /// Standard Window menu label for zooming or maximising the active window.
    pub const MENU_ZOOM: &str = "menu.zoom";
    /// Standard Window menu label for closing the active window.
    pub const MENU_CLOSE_WINDOW: &str = "menu.close_window";
    /// Standard Window menu label for bringing all windows to the front.
    pub const MENU_BRING_ALL_TO_FRONT: &str = "menu.bring_all_to_front";
    /// Accessible name for the context menu opened on a link.
    pub const LINK_MENU: &str = "menu.link";
    /// Accessible name for the context menu opened on selected text.
    pub const TEXT_MENU: &str = "menu.text";
    /// Context menu item label for opening a link.
    pub const OPEN_LINK: &str = "menu.open_link";
    /// Context menu item label for copying a link URL.
    pub const COPY_LINK: &str = "menu.copy_link";
    /// Context menu item label for copying an image.
    pub const COPY_IMAGE: &str = "menu.copy_image";
    /// Context menu item label for saving an image.
    pub const SAVE_IMAGE: &str = "menu.save_image";
    /// Context menu item label for looking up `{text}`.
    pub const LOOK_UP: &str = "menu.look_up";
    /// Context menu item label for sharing selected content.
    pub const SHARE: &str = "menu.share";
    /// What a field's menu says when the checker has nothing to suggest for a misspelled word.
    pub const SPELL_NONE: &str = "menu.no_guesses";
    /// Title of the standard File menu.
    pub const MENU_FILE: &str = "menu.file";
    /// Title of the standard Edit menu.
    pub const MENU_EDIT: &str = "menu.edit";
    /// Title of the standard View menu.
    pub const MENU_VIEW: &str = "menu.view";
    /// Title of the standard Window menu.
    pub const MENU_WINDOW: &str = "menu.window";
    /// Button text for copying a markdown code block.
    pub const CODE_COPY: &str = "markdown.copy";
    /// Accessible name for the button that copies a markdown code block.
    pub const CODE_COPY_NAME: &str = "markdown.copy_code";
    /// What a block of code with no language is named.
    pub const CODE: &str = "markdown.code";
    /// Fallback label for an image with no alt text.
    pub const IMAGE: &str = "markdown.image";
    /// Label template for an image with alt text (`{alt}`).
    pub const IMAGE_ALT: &str = "markdown.image_alt";
    /// Title for a markdown Note callout.
    pub const CALLOUT_NOTE: &str = "markdown.note";
    /// Title for a markdown Tip callout.
    pub const CALLOUT_TIP: &str = "markdown.tip";
    /// Title for a markdown Important callout.
    pub const CALLOUT_IMPORTANT: &str = "markdown.important";
    /// Title for a markdown Warning callout.
    pub const CALLOUT_WARNING: &str = "markdown.warning";
    /// Title for a markdown Caution callout.
    pub const CALLOUT_CAUTION: &str = "markdown.caution";
    /// Accessible label for a completed markdown task list item and checkbox.
    pub const TASK_DONE: &str = "markdown.task_done";
    /// Accessible label for an incomplete markdown task list checkbox.
    pub const TASK_TODO: &str = "markdown.task_todo";
    /// The heading of a Markdown state diagram, which says no title of its own.
    pub const DIAGRAM_STATE: &str = "markdown.diagram_state";
    /// The heading of a Markdown class diagram.
    pub const DIAGRAM_CLASS: &str = "markdown.diagram_class";
    /// The heading of a Markdown entity diagram.
    pub const DIAGRAM_ENTITY: &str = "markdown.diagram_entity";
    /// The heading of a Markdown pie chart that has no title.
    pub const DIAGRAM_PIE: &str = "markdown.diagram_pie";
    /// The heading of a Markdown schedule chart that has no title.
    pub const DIAGRAM_GANTT: &str = "markdown.diagram_gantt";
    /// The heading of a Markdown timeline that has no title.
    pub const DIAGRAM_TIMELINE: &str = "markdown.diagram_timeline";
    /// The name of the filter of the extensions an open or save panel offers.
    pub const FILES_FILTER: &str = "files.filter";
    /// A label and its state read together: `{label}` and `{status}`.
    pub const LABEL_STATUS: &str = "kit.label_status";
}

/// Every key the toolkit says, so that a catalog of the app can be checked against them.
pub const ALL_KEYS: [&str; 51] = [
    key::EDIT_UNDO,
    key::EDIT_REDO,
    key::EDIT_CUT,
    key::EDIT_COPY,
    key::EDIT_PASTE,
    key::EDIT_SELECT_ALL,
    key::FIELD_MENU,
    key::MENU_ABOUT,
    key::MENU_SERVICES,
    key::MENU_HIDE,
    key::MENU_HIDE_OTHERS,
    key::MENU_SHOW_ALL,
    key::MENU_QUIT,
    key::MENU_ENTER_FULL_SCREEN,
    key::MENU_MINIMISE,
    key::MENU_ZOOM,
    key::MENU_CLOSE_WINDOW,
    key::MENU_BRING_ALL_TO_FRONT,
    key::LINK_MENU,
    key::TEXT_MENU,
    key::OPEN_LINK,
    key::COPY_LINK,
    key::COPY_IMAGE,
    key::SAVE_IMAGE,
    key::LOOK_UP,
    key::SHARE,
    key::SPELL_NONE,
    key::MENU_FILE,
    key::MENU_EDIT,
    key::MENU_VIEW,
    key::MENU_WINDOW,
    key::CODE_COPY,
    key::CODE_COPY_NAME,
    key::CODE,
    key::IMAGE,
    key::IMAGE_ALT,
    key::CALLOUT_NOTE,
    key::CALLOUT_TIP,
    key::CALLOUT_IMPORTANT,
    key::CALLOUT_WARNING,
    key::CALLOUT_CAUTION,
    key::TASK_DONE,
    key::TASK_TODO,
    key::DIAGRAM_STATE,
    key::DIAGRAM_CLASS,
    key::DIAGRAM_ENTITY,
    key::DIAGRAM_PIE,
    key::DIAGRAM_GANTT,
    key::DIAGRAM_TIMELINE,
    key::FILES_FILTER,
    key::LABEL_STATUS,
];

/// What the toolkit says when the table is not told otherwise: its English catalog.
static ENGLISH: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    Catalog::parse("en", ENGINE_ENGLISH)
        .expect("the toolkit's catalog is JSON that `weft-catalog` tests")
        .messages
        .into_iter()
        .filter_map(|(k, m)| match m {
            CatalogMessage::Text(t) => Some((k, t)),
            CatalogMessage::Forms(_) => None,
        })
        .collect()
});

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

    /// The words of `catalog`, over English, in the language it is in.
    pub fn from_catalog(catalog: &Catalog) -> Strings {
        Strings::new().with_catalog(catalog)
    }

    /// Says what `catalog` says, over what is said already, and takes its language.
    pub fn with_catalog(mut self, catalog: &Catalog) -> Strings {
        self.language = catalog.language.clone();
        for (key, m) in &catalog.messages {
            self.table.insert(
                key.clone(),
                match m {
                    CatalogMessage::Text(t) => Message::Text(t.clone()),
                    CatalogMessage::Forms(f) => Message::Forms(f.clone()),
                },
            );
        }
        self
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

    /// Sets a plain text string for `key` in place.
    pub fn set(&mut self, key: &str, text: impl Into<String>) -> &mut Strings {
        self.table
            .insert(key.to_string(), Message::Text(text.into()));
        self
    }

    /// Sets pluralized forms for `key` in place.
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
            None => ENGLISH.get(key).map_or(key, String::as_str),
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
    fn the_keys_of_the_toolkit_are_the_keys_of_its_catalog() {
        let json: std::collections::BTreeSet<String> = Catalog::parse("en", ENGINE_ENGLISH)
            .unwrap()
            .messages
            .into_keys()
            .collect();
        let code: std::collections::BTreeSet<String> =
            ALL_KEYS.iter().map(|k| k.to_string()).collect();
        assert_eq!(json, code);
        // Every one has words, so none is shown as its key.
        for k in ALL_KEYS {
            assert_ne!(Strings::new().get(k), k);
        }
    }

    #[test]
    fn a_catalog_says_its_words_over_english_and_a_missing_one_is_english() {
        let fr = Catalog::parse(
            "fr",
            r#"{"edit.copy": "Copier", "n": {"one": "{count} fichier", "many": "{count} de fichiers", "other": "{count} fichiers"}}"#,
        )
        .unwrap();
        let s = Strings::from_catalog(&fr);
        assert_eq!(s.language(), "fr");
        assert_eq!(s.get("edit.copy"), "Copier");
        assert_eq!(s.get("edit.paste"), "Paste");
        assert_eq!(s.plural("n", 1.0, &[]), "1 fichier");
        assert_eq!(s.plural("n", 1_000_000.0, &[]), "1000000 de fichiers");
    }
}
