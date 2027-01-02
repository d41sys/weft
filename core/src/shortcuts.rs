//! A small table of the app's shortcuts: a chord of keys, and what it does.
//!
//! A chord is written as words joined by `+`: any of `mod` (Command on macOS), `cmd`, `ctrl`,
//! `alt` (or `opt`) and `shift`, then one key: a letter, digit or symbol as itself (`k`, `,`,
//! `/`), `plus` for `+`, or a name: `enter`, `escape`, `tab`, `space`, `backspace`, `delete`,
//! `up`, `down`, `left`, `right`, `home`, `end`, `pageup`, `pagedown`, `f1` to `f12`. Case
//! does not matter: `Mod+K` is `mod+k`.
//!
//! ```
//! use weft_core::{Chord, Shortcuts};
//!
//! struct App { searches: u32 }
//!
//! let table = Shortcuts::new()
//!     .bind("mod+k", "search", |s: &mut App, _| s.searches += 1)
//!     .bind("mod+shift+p", "palette", |_: &mut App, _| {});
//! assert_eq!(table.label("search").as_deref(), Some("⌘K"));
//! assert_eq!(Chord::parse("ctrl+alt+up").unwrap().to_string(), "⌃⌥↑");
//! ```

use std::fmt;
use std::rc::Rc;

use crate::act::Act;
use crate::el::{El, KeyEvent, Mods};

/// One key with the modifier keys that are held with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    /// The key as a `KeyEvent` names it, but a letter in lower case.
    key: String,
    mods: Mods,
}

impl Chord {
    /// Reads `mod+k`, `cmd+shift+p`, `ctrl+/`, `enter`: see the module's description.
    pub fn parse(text: &str) -> Result<Chord, String> {
        let mut mods = Mods::default();
        let mut key: Option<String> = None;
        let words: Vec<&str> = if text.trim() == "+" {
            vec!["plus"]
        } else {
            text.split('+').map(str::trim).collect()
        };
        for word in words {
            let lower = word.to_lowercase();
            match lower.as_str() {
                "mod" | "cmd" | "command" | "super" | "meta" => mods.cmd = true,
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "opt" | "option" => mods.alt = true,
                "shift" => mods.shift = true,
                "" => return Err(format!("`{text}` has an empty part")),
                _ => {
                    if key.is_some() {
                        return Err(format!("`{text}` has more than one key"));
                    }
                    key = Some(key_name(&lower).ok_or_else(|| {
                        format!("`{word}` is not a key; use a letter, digit, symbol or a name")
                    })?);
                }
            }
        }
        let key = key.ok_or_else(|| format!("`{text}` names no key"))?;
        Ok(Chord { key, mods })
    }

    /// The chord a key event is: for showing it as a menu does.
    pub(crate) fn of(ev: &KeyEvent) -> Chord {
        let (key, _) = normalize_event_key(&ev.key);
        Chord { key, mods: ev.mods }
    }

    /// The key event this chord is: what the system's hot keys are registered by.
    pub(crate) fn to_event(&self) -> KeyEvent {
        KeyEvent {
            key: self.key.clone(),
            mods: self.mods,
            repeat: false,
        }
    }

    /// Whether this key event is the chord. Modifiers must be the same; a symbol typed with
    /// Shift (`?`) already says it, so Shift is not asked for those.
    pub fn matches(&self, ev: &KeyEvent) -> bool {
        let (key, named) = normalize_event_key(&ev.key);
        if key != self.key {
            return false;
        }
        let m = ev.mods;
        let letter = self.key.chars().next().is_some_and(char::is_alphabetic) && !named;
        let shift_ok = if letter || named || self.mods.shift {
            m.shift == self.mods.shift
        } else {
            true
        };
        shift_ok && m.cmd == self.mods.cmd && m.ctrl == self.mods.ctrl && m.alt == self.mods.alt
    }
}

/// Normalizes a `KeyEvent` key string to the form stored in `Chord`:
/// W3C UI Events Space (`" "`) becomes `"Space"`, and single characters are lower-cased.
/// Returns `(key, named)` where `named` is `true` for named keys (including Space).
fn normalize_event_key(raw: &str) -> (String, bool) {
    let raw = if raw == " " { "Space" } else { raw };
    let named = raw.chars().count() != 1;
    let key = if named {
        raw.to_string()
    } else {
        raw.to_lowercase()
    };
    (key, named)
}

/// The key as a `KeyEvent` names it, from a lower case word.
fn key_name(word: &str) -> Option<String> {
    let named = match word {
        "enter" | "return" => "Enter",
        "escape" | "esc" => "Escape",
        "tab" => "Tab",
        "space" => "Space",
        "backspace" => "Backspace",
        "delete" | "del" => "Delete",
        "up" | "arrowup" => "ArrowUp",
        "down" | "arrowdown" => "ArrowDown",
        "left" | "arrowleft" => "ArrowLeft",
        "right" | "arrowright" => "ArrowRight",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "plus" => "+",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_string());
    }
    if let Some(n) = word.strip_prefix('f').and_then(|n| n.parse::<u8>().ok())
        && (1..=12).contains(&n)
    {
        return Some(format!("F{n}"));
    }
    let mut chars = word.chars();
    match (chars.next(), chars.next()) {
        (Some(_), None) => Some(word.to_string()),
        _ => None,
    }
}

impl fmt::Display for Chord {
    /// As a Mac menu shows it: `⌃⌥⇧⌘` and then the key, a letter in upper case.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.mods.ctrl {
            f.write_str("⌃")?;
        }
        if self.mods.alt {
            f.write_str("⌥")?;
        }
        if self.mods.shift {
            f.write_str("⇧")?;
        }
        if self.mods.cmd {
            f.write_str("⌘")?;
        }
        match self.key.as_str() {
            "Enter" => f.write_str("↩"),
            "Escape" => f.write_str("⎋"),
            "Tab" => f.write_str("⇥"),
            "Space" => f.write_str("␣"),
            "Backspace" => f.write_str("⌫"),
            "Delete" => f.write_str("⌦"),
            "ArrowUp" => f.write_str("↑"),
            "ArrowDown" => f.write_str("↓"),
            "ArrowLeft" => f.write_str("←"),
            "ArrowRight" => f.write_str("→"),
            "Home" => f.write_str("↖"),
            "End" => f.write_str("↘"),
            "PageUp" => f.write_str("⇞"),
            "PageDown" => f.write_str("⇟"),
            k => f.write_str(&k.to_uppercase()),
        }
    }
}

#[derive(Clone)]
struct Entry {
    chord: Chord,
    id: String,
    action: crate::el::Handler,
}

#[derive(Clone, Default)]
pub(crate) struct RawShortcuts {
    entries: Vec<Entry>,
}

impl RawShortcuts {
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub(crate) fn label(&self, id: &str) -> Option<String> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.chord.to_string())
    }

    /// The chord of the action `id`, as a key event: what a menu item gets as its key.
    pub(crate) fn chord_of(&self, id: &str) -> Option<KeyEvent> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.chord.to_event())
    }

    /// The action named `id`.
    pub(crate) fn action_of(&self, id: &str) -> Option<crate::el::Handler> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| Rc::clone(&e.action))
    }

    /// The action `ev` is the chord of.
    pub(crate) fn action_for(&self, ev: &KeyEvent) -> Option<crate::el::Handler> {
        self.entries
            .iter()
            .find(|e| e.chord.matches(ev))
            .map(|e| Rc::clone(&e.action))
    }

    /// What a view is told: each id with its chord as a menu shows it.
    pub(crate) fn labels(&self) -> Vec<(String, String)> {
        self.entries
            .iter()
            .map(|e| (e.id.clone(), e.chord.to_string()))
            .collect()
    }
}

/// A table of shortcuts: each a chord, a name for what it does, and the action. Give it to the
/// runtime with `Runtime::set_shortcuts` for window-wide chords, or attach it to a subtree with
/// [`El::shortcuts`] for chords that apply only while focus is inside that subtree. A key that no
/// focused element took checks scoped tables from the focused element outward (stopping at an
/// open overlay or modal barrier) and then the window's table, before the keys the window itself
/// has (Tab, Escape closing an overlay, the scroll keys). A menu item shows the chord of the name
/// it is given (`Cx::shortcut`).
pub struct Shortcuts<S> {
    pub(crate) raw: RawShortcuts,
    _state: std::marker::PhantomData<fn(&mut S)>,
}

impl<S> Clone for Shortcuts<S> {
    fn clone(&self) -> Self {
        Shortcuts {
            raw: self.raw.clone(),
            _state: std::marker::PhantomData,
        }
    }
}

impl<S> Default for Shortcuts<S> {
    fn default() -> Self {
        Shortcuts {
            raw: RawShortcuts::default(),
            _state: std::marker::PhantomData,
        }
    }
}

impl<S> Shortcuts<S> {
    /// Creates an empty shortcut table.
    pub fn new() -> Shortcuts<S> {
        Shortcuts::default()
    }

    /// The chord of the action `id`, as a menu shows it.
    pub fn label(&self, id: &str) -> Option<String> {
        self.raw.label(id)
    }

    #[cfg(test)]
    pub(crate) fn action_for(&self, ev: &KeyEvent) -> Option<crate::el::Handler> {
        self.raw.action_for(ev)
    }
}

impl<S: 'static> Shortcuts<S> {
    /// Adds `chord` (see the module's description) for the action named `id`. Panics when the
    /// chord does not read: it is written in the program, so a typo should stop it at once;
    /// `try_bind` is for a chord the person typed. A chord that is already in the table, or an
    /// `id` that is, replaces the earlier one.
    #[track_caller]
    pub fn bind(
        self,
        chord: &str,
        id: &str,
        action: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Shortcuts<S> {
        match self.try_bind(chord, id, action) {
            Ok(table) => table,
            Err(e) => panic!("{e}"),
        }
    }

    /// `bind`, with an error for a chord that does not read.
    pub fn try_bind(
        mut self,
        chord: &str,
        id: &str,
        action: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Result<Shortcuts<S>, String> {
        let chord = Chord::parse(chord)?;
        self.raw.entries.retain(|e| e.chord != chord && e.id != id);
        self.raw.entries.push(Entry {
            chord,
            id: id.to_string(),
            action: Rc::new(move |s, a| action(crate::el::downcast_mut::<S>(s), a)),
        });
        Ok(self)
    }
}

impl<S> El<S> {
    /// Attaches a table of shortcuts scoped to this element and its descendants.
    ///
    /// While focus is on this element or inside it (and no input-taking overlay or modal element
    /// sits between the focus and this element), a key event that no `on_key`, field edit or
    /// `arrow_nav` handled checks scoped tables from the focused element outward before falling
    /// back to the window's `Runtime::set_shortcuts` table. While a focused text field is
    /// composing with an input method, scoped shortcuts do not fire. Calling `shortcuts` again on
    /// the same element replaces its earlier table.
    #[track_caller]
    pub fn shortcuts(mut self, table: Shortcuts<S>) -> Self {
        self.p().shortcuts = if table.raw.is_empty() {
            None
        } else {
            Some(Box::new(table.raw))
        };
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(s: &str) -> Chord {
        Chord::parse(s).unwrap()
    }

    #[test]
    fn reads_modifiers_in_any_order_and_case() {
        let a = chord("Mod+Shift+P");
        assert_eq!(a, chord("shift+cmd+p"));
        assert!(a.mods.cmd && a.mods.shift && !a.mods.ctrl && !a.mods.alt);
        assert_eq!(a.key, "p");
        assert_eq!(chord("ctrl+opt+Up").to_string(), "⌃⌥↑");
        assert_eq!(chord("+").key, "+");
        assert_eq!(chord("mod+plus").key, "+");
        assert_eq!(chord("f5").key, "F5");
    }

    #[test]
    fn says_what_is_wrong() {
        assert!(Chord::parse("").is_err());
        assert!(Chord::parse("mod+").is_err());
        assert!(Chord::parse("mod+k+j").is_err());
        assert!(Chord::parse("mod+banana").is_err());
        assert!(Chord::parse("shift").is_err());
        assert!(Chord::parse("f13").is_err());
    }

    #[test]
    fn matches_the_key_with_exactly_its_modifiers() {
        let k = chord("mod+k");
        assert!(k.matches(&KeyEvent::new("k").cmd()));
        assert!(!k.matches(&KeyEvent::new("k").cmd().shift()));
        assert!(!k.matches(&KeyEvent::new("k")));
        assert!(!k.matches(&KeyEvent::new("k").cmd().ctrl()));
        assert!(chord("mod+shift+k").matches(&KeyEvent::new("K").cmd().shift()));
        assert!(chord("enter").matches(&KeyEvent::new("Enter")));
        assert!(!chord("enter").matches(&KeyEvent::new("Enter").shift()));
    }

    #[test]
    fn a_shifted_symbol_does_not_ask_for_shift() {
        assert!(chord("mod+/").matches(&KeyEvent::new("/").cmd()));
        assert!(chord("mod+/").matches(&KeyEvent::new("/").cmd().shift()));
    }

    #[test]
    fn the_table_replaces_what_it_had() {
        let t: Shortcuts<()> =
            Shortcuts::new()
                .bind("mod+k", "a", |_, _| {})
                .bind("mod+k", "b", |_, _| {});
        assert_eq!(t.label("a"), None);
        assert_eq!(t.label("b").as_deref(), Some("⌘K"));
        assert!(t.action_for(&KeyEvent::new("k").cmd()).is_some());
        assert!(t.try_bind("nope+", "c", |_, _| {}).is_err());
    }

    #[test]
    fn w3c_space_character_matches_and_formats_as_space() {
        let mod_space = chord("mod+space");
        let w3c_ev = KeyEvent::new(" ").cmd();
        assert!(mod_space.matches(&w3c_ev));
        assert!(mod_space.matches(&KeyEvent::new("Space").cmd()));
        assert!(
            !mod_space.matches(&KeyEvent::new(" ").cmd().shift()),
            "Space is a named key so Shift must match"
        );
        assert!(chord("mod+shift+space").matches(&KeyEvent::new(" ").cmd().shift()));

        let from_w3c = Chord::of(&w3c_ev);
        assert_eq!(from_w3c, mod_space);
        assert_eq!(from_w3c.to_string(), "⌘␣");
        assert_eq!(Chord::of(&KeyEvent::new(" ").ctrl()).to_string(), "⌃␣");

        let t: Shortcuts<()> = Shortcuts::new().bind("mod+space", "play", |_, _| {});
        assert!(t.action_for(&w3c_ev).is_some());
        assert_eq!(t.label("play").as_deref(), Some("⌘␣"));
    }
}
