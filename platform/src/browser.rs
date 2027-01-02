//! What a browser's events say, in weft's terms: the key a `KeyboardEvent` names, what a hidden
//! text input's composition events mean for the text that has the keys, what the page's media
//! queries ask of the appearance, how a file the person gave the page is named, and which forms
//! of a copy a page can write.
//!
//! None of it touches the page, so it is built on every system and tested here; `web` (on the
//! web target alone) reads the events and calls it.

use std::path::{Path, PathBuf};

use crate::clipboard::{CLIPBOARD_LIMIT, ClipboardImage, ClipboardItem, ImageFormat};
use crate::scene::{KeyEvent, Mods};

// ---- Keys ----

/// Whether the page's `MouseEvent.button` is a side button of the mouse, which a browser turns
/// into a move through its history: 3 is back and 4 is forward. The window library gives the
/// press to the scene as `MouseButton::Back` or `Forward`; the page's own history must not move
/// as well.
pub(crate) fn is_history_button(button: i16) -> bool {
    matches!(button, 3 | 4)
}

/// Whether the shortcut key of the person's system is Command (Apple's systems), going by the
/// browser's `navigator.platform`. Elsewhere it is Control, as for the other windows of weft.
pub(crate) fn is_apple(platform: &str) -> bool {
    ["Mac", "iPhone", "iPad", "iPod"]
        .iter()
        .any(|p| platform.contains(p))
}

/// A `KeyboardEvent` as the page reports it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DomKey<'a> {
    /// `KeyboardEvent.key`.
    pub key: &'a str,
    /// `KeyboardEvent.code`: the key's place on the board (`"KeyZ"`), whatever the layout.
    pub code: &'a str,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
    /// `getModifierState("AltGraph")`: a letter typed with AltGr.
    pub alt_graph: bool,
    /// An input method has the key: `isComposing`, or the legacy key code 229.
    pub composing: bool,
    /// The key is held, and this is not its first press.
    pub repeat: bool,
}

/// The name a key goes by in a `KeyEvent`: the character it types, `"Space"` for the space bar,
/// and the page's own name (`"ArrowLeft"`, `"Enter"`, `"F2"`) for the others, which are the
/// names the desktop windows give. `None` for a key with no name (a dead key, an unknown one) or
/// one that belongs to an input method.
fn key_name(key: &str) -> Option<String> {
    match key {
        "" | "Dead" | "Unidentified" | "Process" => None,
        " " => Some("Space".to_string()),
        other => Some(other.to_string()),
    }
}

/// The modifiers held. Like the desktop windows, `cmd` is the key of shortcuts (Command on Apple's
/// systems, Control elsewhere, where `ctrl` is then never set).
fn mods(k: &DomKey, apple: bool) -> Mods {
    Mods {
        shift: k.shift,
        ctrl: apple && k.ctrl,
        alt: k.alt,
        cmd: if apple { k.meta } else { k.ctrl },
    }
}

/// The key a press is for the scene; `None` when it has no name or an input method has it. On
/// the systems where Control is the key of shortcuts, a character typed with AltGr (which they
/// report as Control and Alt together) is text and not a shortcut.
pub(crate) fn key_event(k: &DomKey, apple: bool) -> Option<KeyEvent> {
    if k.composing {
        return None;
    }
    let key = key_name(k.key)?;
    let mut mods = mods(k, apple);
    let typed = k.key.chars().count() == 1 && !k.key.chars().any(char::is_control);
    if (!apple && mods.cmd && mods.alt && typed) || (k.alt_graph && typed) {
        mods.cmd = false;
        mods.alt = false;
    }
    let key = chord_key(key, k.code, mods);
    Some(KeyEvent {
        key,
        mods,
        repeat: k.repeat,
    })
}

/// The Latin letter or digit of the key at `code` (`"KeyZ"` is `z`, `"Digit4"` is `4`), which
/// is the same place on every layout: what a chord is named by when the layout has no such
/// letter. The names are those of the web's `KeyboardEvent.code`, which winit's `KeyCode`
/// prints as well.
pub(crate) fn latin_at(code: &str) -> Option<char> {
    let name = code
        .strip_prefix("Key")
        .or_else(|| code.strip_prefix("Digit"))?;
    let mut chars = name.chars();
    let c = chars.next()?;
    (chars.next().is_none() && c.is_ascii_alphanumeric()).then(|| c.to_ascii_lowercase())
}

/// What a key is called when it is held with the shortcut key or Control: a letter of another
/// script (Ctrl+Я on a Russian layout, Ctrl+ש on a Hebrew one) is the Latin letter in the same
/// place of the board, so that Ctrl+Z is undo and Ctrl+C is copy on every layout. A key that
/// is typed as text (no shortcut key or Control held), a punctuation mark and a Latin letter
/// (with or without marks) keep their names.
pub(crate) fn chord_key(key: String, code: &str, mods: Mods) -> String {
    if !(mods.cmd || mods.ctrl) {
        return key;
    }
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return key;
    };
    // Latin letters with marks (é, ñ) are letters of their own on the layouts that have them.
    if (c as u32) <= 0x024F || !c.is_alphabetic() {
        return key;
    }
    match latin_at(code) {
        Some(latin) => {
            if mods.shift {
                latin.to_ascii_uppercase().to_string()
            } else {
                latin.to_string()
            }
        }
        None => key,
    }
}

/// The name of the space bar when it types something else (`text`): the Shift+Space of a layout
/// that types a zero-width joiner or a no-break space is that character, which a field puts in
/// its text, and not a space.
pub(crate) fn space_name(text: Option<&str>) -> String {
    match text {
        Some(t) if t != " " && !t.is_empty() && !t.chars().any(char::is_control) => t.to_string(),
        _ => "Space".to_string(),
    }
}

// ---- Gestures ----

/// The factor a pinch on a trackpad makes through the page: browsers other than Safari send it
/// as a wheel with Control held, and `delta_y` that is negative when the fingers spread. A line
/// or page delta (`delta_mode` 1 or 2) is made pixels first.
pub(crate) fn pinch_of_wheel(delta_y: f64, delta_mode: u32) -> f32 {
    if !delta_y.is_finite() {
        return 1.0;
    }
    let px = match delta_mode {
        1 => delta_y * 16.0,
        2 => delta_y * 400.0,
        _ => delta_y,
    };
    // What the browsers themselves do with it for the zoom of a page.
    let scale = ((-px * 0.01).exp() as f32).clamp(0.2, 5.0);
    if scale.is_finite() { scale } else { 1.0 }
}

/// The steps of Safari's gesture events, which say where the gesture is since it began (`scale`
/// from 1, `rotation` in degrees clockwise): what changed since the one before.
pub(crate) fn gesture_step(last: (f32, f32), now: (f32, f32)) -> (f32, f32) {
    if !last.0.is_finite()
        || !last.1.is_finite()
        || !now.0.is_finite()
        || !now.1.is_finite()
        || last.0 <= 0.0
        || now.0 <= 0.0
    {
        return (1.0, 0.0);
    }
    let ratio = now.0 / last.0;
    let turn = now.1 - last.1;
    if !ratio.is_finite() || !turn.is_finite() {
        return (1.0, 0.0);
    }
    (ratio.clamp(0.2, 5.0), turn)
}

/// Whether the chord is a paste. The page's clipboard is read for it before the scene hears it
/// (see `web::clipboard`).
pub(crate) fn is_paste(key: &KeyEvent) -> bool {
    key.mods.cmd && !key.mods.alt && key.key.eq_ignore_ascii_case("v")
}

// ---- The hidden text input ----

/// What the hidden text input tells the scene.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Typed {
    /// A key the scene is to hear as it hears the window's.
    Key(KeyEvent),
    /// The input method is composing `text`: it is shown, marked, with its caret at its end.
    Marked(String),
    /// The input method finished: `text` goes in the place of the marked text, or the selection.
    Commit(String),
    /// The input method ended with nothing: the marked text goes.
    Cancel,
}

/// A `compositionupdate`.
pub(crate) fn composition_update(data: &str) -> Typed {
    if data.is_empty() {
        Typed::Cancel
    } else {
        Typed::Marked(data.to_string())
    }
}

/// A `compositionend`: what the person chose, or nothing when they gave it up.
pub(crate) fn composition_end(data: &str) -> Typed {
    if data.is_empty() {
        Typed::Cancel
    } else {
        Typed::Commit(data.to_string())
    }
}

/// An `input` event that no key handler took: the text a virtual keyboard types, which sends no
/// key with a name, and the keys such a keyboard sends as edits. What an input method composes
/// comes as composition events and is not read here.
pub(crate) fn input(input_type: &str, data: Option<&str>, composing: bool) -> Option<Typed> {
    if composing {
        return None;
    }
    let key = |name: &str| Some(Typed::Key(KeyEvent::new(name)));
    match input_type {
        "insertText" => data
            .filter(|d| !d.is_empty())
            .map(|d| Typed::Commit(d.to_string())),
        "insertLineBreak" | "insertParagraph" => key("Enter"),
        "deleteContentBackward" => key("Backspace"),
        "deleteContentForward" => key("Delete"),
        _ => None,
    }
}

// ---- Media queries ----

/// The query for a dark colour scheme.
pub(crate) const DARK_QUERY: &str = "(prefers-color-scheme: dark)";

/// The query for the wish for less motion.
pub(crate) const REDUCED_MOTION_QUERY: &str = "(prefers-reduced-motion: reduce)";

/// The query for the wish for more contrast.
pub(crate) const CONTRAST_QUERY: &str = "(prefers-contrast: more)";

/// The query for the wish for less transparency.
pub(crate) const TRANSPARENCY_QUERY: &str = "(prefers-reduced-transparency: reduce)";

/// The query for a display that shows more than sRGB.
pub(crate) const WIDE_GAMUT_QUERY: &str = "(color-gamut: p3)";

/// What the page's media queries say of the person's settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Media {
    /// The colour scheme is dark. A browser that says nothing of it gets the light one.
    pub dark: bool,
    pub reduced_motion: bool,
    pub more_contrast: bool,
    pub reduce_transparency: bool,
    pub wide_gamut: bool,
}

impl Media {
    /// Reads the settings with `matches`, which says whether a media query holds.
    pub(crate) fn read(matches: impl Fn(&str) -> bool) -> Media {
        Media {
            dark: matches(DARK_QUERY),
            reduced_motion: matches(REDUCED_MOTION_QUERY),
            more_contrast: matches(CONTRAST_QUERY),
            reduce_transparency: matches(TRANSPARENCY_QUERY),
            wide_gamut: matches(WIDE_GAMUT_QUERY),
        }
    }

    /// What the system settings are, from the queries, the root element's font size in px (a
    /// person who sets a larger text size in the browser has a larger one; 16 is the usual) and
    /// the accent colour as CSS says it.
    pub(crate) fn settings(
        self,
        root_font_px: Option<f32>,
        accent: Option<&str>,
    ) -> crate::settings::SystemSettings {
        crate::settings::SystemSettings {
            text_scale: root_font_px.map_or(1.0, |px| px / 16.0),
            more_contrast: self.more_contrast,
            reduce_transparency: self.reduce_transparency,
            accent: accent.and_then(crate::settings::parse_css_rgb),
            wide_color: self.wide_gamut,
            ..Default::default()
        }
    }
}

// ---- Files ----

/// The folder of the paths a page's files are given: a page has no file system, so a file the
/// person picks or drops is held in memory and named by a path that only `read_file` knows.
pub(crate) const FILES_ROOT: &str = "/browser-files";

/// What a file is called in its path: its name with the characters that make a path (separators)
/// or a mess of one (control characters) replaced, and `file` when nothing is left.
fn clean_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = name.trim();
    if name.is_empty() || name == "." || name == ".." {
        "file".to_string()
    } else {
        name.to_string()
    }
}

/// The path the file called `name` that the page was given as its `serial`th is held under. The
/// serial keeps two files of one name apart.
pub(crate) fn file_path(serial: u64, name: &str) -> PathBuf {
    Path::new(FILES_ROOT)
        .join(serial.to_string())
        .join(clean_name(name))
}

/// One picture is given by its bytes. Multiple files and formats `Picture` cannot read keep
/// their paths.
pub(crate) fn is_picture_offer(count: usize, mime: &str) -> bool {
    count == 1
        && matches!(
            mime,
            "image/png" | "image/jpeg" | "image/gif" | "image/webp"
        )
}

/// The `accept` of the file input for an open panel: the extensions, with their dots.
pub(crate) fn accept(extensions: &[String]) -> String {
    extensions
        .iter()
        .map(|e| e.trim().trim_start_matches('.'))
        .filter(|e| !e.is_empty())
        .map(|e| format!(".{e}"))
        .collect::<Vec<_>>()
        .join(",")
}

// ---- The clipboard ----

/// What a page can write in one copy: plain text, HTML and a PNG. A picture of another kind and
/// files (a page has no paths to name) are not written; RTF never is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Written<'a> {
    pub text: Option<&'a str>,
    pub html: Option<&'a str>,
    pub png: Option<&'a [u8]>,
}

pub(crate) fn written(item: &ClipboardItem) -> Written<'_> {
    Written {
        text: item.text.as_deref(),
        html: item.html.as_deref(),
        png: item
            .image
            .as_ref()
            .filter(|i| i.format == ImageFormat::Png)
            .map(|i| i.data.as_slice()),
    }
}

/// An item from what a paste held: a form over `CLIPBOARD_LIMIT` is left out and marks the item
/// `oversized`, as on the other systems.
pub(crate) fn read_item(
    text: Option<String>,
    html: Option<String>,
    png: Option<Vec<u8>>,
    picture: bool,
) -> ClipboardItem {
    let mut item = ClipboardItem::default();
    let mut over = false;
    let mut keep = |len: usize| {
        let ok = len <= CLIPBOARD_LIMIT;
        over |= !ok;
        ok
    };
    item.text = text.filter(|t| keep(t.len()));
    item.html = html.filter(|h| keep(h.len()));
    if picture {
        item.image = png.filter(|p| keep(p.len())).map(|data| ClipboardImage {
            format: ImageFormat::Png,
            data,
        });
    }
    item.oversized = over;
    item
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_side_buttons_are_the_history_buttons() {
        // 0 is the main button, 1 the wheel, 2 the secondary.
        for (button, history) in [
            (0, false),
            (1, false),
            (2, false),
            (3, true),
            (4, true),
            (5, false),
        ] {
            assert_eq!(is_history_button(button), history, "button {button}");
        }
    }

    fn press(key: &str) -> DomKey<'_> {
        DomKey {
            key,
            ..DomKey::default()
        }
    }

    #[test]
    fn apple_systems_are_told_by_their_platform_name() {
        for p in ["MacIntel", "iPhone", "iPad", "MacARM"] {
            assert!(is_apple(p), "{p}");
        }
        for p in ["Win32", "Linux x86_64", "Android", ""] {
            assert!(!is_apple(p), "{p}");
        }
    }

    #[test]
    fn keys_have_the_names_the_desktop_windows_give() {
        let name = |k: &str| key_event(&press(k), false).map(|e| e.key);
        assert_eq!(name("a").as_deref(), Some("a"));
        assert_eq!(name("A").as_deref(), Some("A"));
        assert_eq!(name(" ").as_deref(), Some("Space"));
        assert_eq!(name("Enter").as_deref(), Some("Enter"));
        assert_eq!(name("ArrowLeft").as_deref(), Some("ArrowLeft"));
        assert_eq!(name("F2").as_deref(), Some("F2"));
        assert_eq!(name("é").as_deref(), Some("é"));
        for none in ["Dead", "Unidentified", "Process", ""] {
            assert_eq!(name(none), None, "{none:?}");
        }
    }

    #[test]
    fn a_chord_with_a_letter_of_another_script_is_named_by_its_place_on_the_board() {
        let ctrl = Mods {
            cmd: true,
            ..Mods::default()
        };
        let shifted = Mods {
            cmd: true,
            shift: true,
            ..Mods::default()
        };
        // Ctrl+Я on a Russian layout is on the Z key; Ctrl+Ж is on the semicolon, which has no
        // letter and keeps its own.
        assert_eq!(chord_key("я".into(), "KeyZ", ctrl), "z");
        assert_eq!(chord_key("Я".into(), "KeyZ", shifted), "Z");
        assert_eq!(chord_key("ש".into(), "KeyA", ctrl), "a");
        assert_eq!(chord_key("ж".into(), "Semicolon", ctrl), "ж");
        // Latin, digits, punctuation and text keep their names; so does a key with no chord.
        assert_eq!(
            chord_key("z".into(), "KeyY", ctrl),
            "z",
            "a Z key that is Y"
        );
        assert_eq!(
            chord_key("é".into(), "Digit2", ctrl),
            "é",
            "a Latin letter with a mark"
        );
        assert_eq!(chord_key("，".into(), "Comma", ctrl), "，");
        assert_eq!(chord_key("я".into(), "KeyZ", Mods::default()), "я");
        assert_eq!(
            chord_key("ArrowLeft".into(), "ArrowLeft", ctrl),
            "ArrowLeft"
        );
        let k = DomKey {
            key: "я",
            code: "KeyZ",
            ctrl: true,
            ..DomKey::default()
        };
        assert_eq!(key_event(&k, false).unwrap().key, "z");
    }

    #[test]
    fn a_pinch_through_a_wheel_event_grows_when_the_fingers_spread() {
        assert!(pinch_of_wheel(-10.0, 0) > 1.0);
        assert!(pinch_of_wheel(10.0, 0) < 1.0);
        assert_eq!(pinch_of_wheel(0.0, 0), 1.0);
        // The step of a spread and the step of the same pinch closed multiply to nothing.
        let up = pinch_of_wheel(-30.0, 0) * pinch_of_wheel(30.0, 0);
        assert!((up - 1.0).abs() < 1e-5);
        // A line is 16 px, and no one event is more than a few times the size.
        assert!((pinch_of_wheel(-1.0, 1) - pinch_of_wheel(-16.0, 0)).abs() < 1e-6);
        assert_eq!(pinch_of_wheel(-100000.0, 0), 5.0);
    }

    #[test]
    fn safaris_gesture_events_are_turned_into_steps() {
        assert_eq!(gesture_step((1.0, 0.0), (1.5, 10.0)), (1.5, 10.0));
        let (ratio, turn) = gesture_step((1.5, 10.0), (3.0, 4.0));
        assert!((ratio - 2.0).abs() < 1e-6 && (turn + 6.0).abs() < 1e-6);
        assert_eq!(gesture_step((0.0, 0.0), (2.0, 0.0)).0, 1.0);
    }

    #[test]
    fn pinch_of_wheel_and_gesture_step_sanitize_non_finite_inputs() {
        for mode in [0, 1, 2] {
            assert_eq!(pinch_of_wheel(f64::NAN, mode), 1.0);
            assert_eq!(pinch_of_wheel(f64::INFINITY, mode), 1.0);
            assert_eq!(pinch_of_wheel(f64::NEG_INFINITY, mode), 1.0);
            for extreme in [f64::MAX, f64::MIN] {
                let s = pinch_of_wheel(extreme, mode);
                assert!(s.is_finite() && (0.2..=5.0).contains(&s), "{s}");
            }
        }
        for (last, now) in [
            ((f32::NAN, 0.0), (1.0, 0.0)),
            ((1.0, f32::NAN), (1.0, 0.0)),
            ((1.0, 0.0), (f32::NAN, 0.0)),
            ((1.0, 0.0), (1.0, f32::NAN)),
            ((f32::INFINITY, 0.0), (1.0, 0.0)),
            ((1.0, 0.0), (f32::INFINITY, f32::NEG_INFINITY)),
            ((0.0, 5.0), (2.0, 10.0)),
            ((-1.0, 5.0), (2.0, 10.0)),
            ((1.0, 5.0), (0.0, 10.0)),
            ((1e-40, 0.0), (100.0, 0.0)),
            ((1.0, -f32::MAX), (1.0, f32::MAX)),
        ] {
            let (scale, rotation) = gesture_step(last, now);
            assert_eq!((scale, rotation), (1.0, 0.0), "last={last:?} now={now:?}");
        }
    }

    #[test]
    fn a_space_that_types_a_joiner_is_the_joiner() {
        assert_eq!(space_name(Some(" ")), "Space");
        assert_eq!(space_name(None), "Space");
        assert_eq!(space_name(Some("")), "Space");
        assert_eq!(space_name(Some("\u{200D}")), "\u{200D}");
        assert_eq!(space_name(Some("\u{A0}")), "\u{A0}");
        assert_eq!(space_name(Some("\t")), "Space");
    }

    #[test]
    fn the_shortcut_key_is_command_on_apple_systems_and_control_elsewhere() {
        let k = DomKey {
            key: "c",
            ctrl: true,
            ..DomKey::default()
        };
        let win = key_event(&k, false).unwrap();
        assert!(win.mods.cmd && !win.mods.ctrl);
        let mac = key_event(&k, true).unwrap();
        assert!(!mac.mods.cmd && mac.mods.ctrl);
        let k = DomKey {
            key: "c",
            meta: true,
            ..DomKey::default()
        };
        assert!(key_event(&k, true).unwrap().mods.cmd);
        // The Windows key is not the shortcut key where Control is.
        assert!(!key_event(&k, false).unwrap().mods.cmd);
    }

    #[test]
    fn a_character_typed_with_altgr_is_text() {
        let altgr = DomKey {
            key: "@",
            ctrl: true,
            alt: true,
            ..DomKey::default()
        };
        let e = key_event(&altgr, false).unwrap();
        assert_eq!(e, KeyEvent::new("@"));
        // The same keys on a key with no character stay a chord.
        let chord = DomKey {
            key: "ArrowLeft",
            ctrl: true,
            alt: true,
            ..DomKey::default()
        };
        let e = key_event(&chord, false).unwrap();
        assert!(e.mods.cmd && e.mods.alt);
        let state = DomKey {
            key: "q",
            alt_graph: true,
            ..DomKey::default()
        };
        assert_eq!(key_event(&state, true).unwrap(), KeyEvent::new("q"));
    }

    #[test]
    fn a_key_that_is_held_says_so() {
        let held = DomKey {
            repeat: true,
            ..press("Enter")
        };
        assert_eq!(
            key_event(&held, false),
            Some(KeyEvent::new("Enter").repeated())
        );
        assert_eq!(
            key_event(&press("Enter"), false),
            Some(KeyEvent::new("Enter"))
        );
    }

    #[test]
    fn a_key_an_input_method_has_is_not_a_key() {
        let k = DomKey {
            key: "a",
            composing: true,
            ..DomKey::default()
        };
        assert_eq!(key_event(&k, false), None);
    }

    #[test]
    fn only_the_shortcut_v_is_a_paste() {
        let paste = KeyEvent::new("v").cmd();
        assert!(is_paste(&paste));
        assert!(is_paste(&KeyEvent::new("V").cmd().shift()));
        assert!(!is_paste(&KeyEvent::new("v")));
        assert!(!is_paste(&KeyEvent::new("v").cmd().alt()));
        assert!(!is_paste(&KeyEvent::new("c").cmd()));
    }

    #[test]
    fn a_composition_is_marked_until_it_ends() {
        assert_eq!(composition_update("にほ"), Typed::Marked("にほ".into()));
        assert_eq!(composition_update(""), Typed::Cancel);
        assert_eq!(composition_end("日本"), Typed::Commit("日本".into()));
        assert_eq!(composition_end(""), Typed::Cancel);
    }

    #[test]
    fn a_virtual_keyboard_types_through_input_events() {
        assert_eq!(
            input("insertText", Some("x"), false),
            Some(Typed::Commit("x".into()))
        );
        assert_eq!(input("insertText", None, false), None);
        assert_eq!(input("insertText", Some(""), false), None);
        assert_eq!(
            input("deleteContentBackward", None, false),
            Some(Typed::Key(KeyEvent::new("Backspace")))
        );
        assert_eq!(
            input("insertLineBreak", None, false),
            Some(Typed::Key(KeyEvent::new("Enter")))
        );
        // What a composition types is told by its own events.
        assert_eq!(input("insertCompositionText", Some("x"), true), None);
        assert_eq!(input("insertText", Some("x"), true), None);
        assert_eq!(input("insertFromPaste", Some("x"), false), None);
    }

    #[test]
    fn media_queries_make_the_appearance() {
        let holds = |on: &'static [&'static str]| move |q: &str| on.contains(&q);
        assert_eq!(
            Media::read(holds(&[DARK_QUERY])),
            Media {
                dark: true,
                ..Media::default()
            }
        );
        assert_eq!(
            Media::read(holds(&[REDUCED_MOTION_QUERY])),
            Media {
                reduced_motion: true,
                ..Media::default()
            }
        );
        assert_eq!(
            Media::read(holds(&[DARK_QUERY, REDUCED_MOTION_QUERY])),
            Media {
                dark: true,
                reduced_motion: true,
                ..Media::default()
            }
        );
        // A browser that answers nothing is light and moves.
        assert_eq!(Media::read(|_| false), Media::default());
    }

    #[test]
    fn media_queries_make_the_system_settings() {
        let holds = |on: &'static [&'static str]| move |q: &str| on.contains(&q);
        let all = Media::read(holds(&[
            CONTRAST_QUERY,
            TRANSPARENCY_QUERY,
            WIDE_GAMUT_QUERY,
        ]));
        let s = all.settings(Some(24.0), Some("rgb(10, 132, 255)"));
        assert!(s.more_contrast && s.reduce_transparency && s.wide_color);
        assert_eq!(s.text_scale, 1.5);
        assert_eq!(s.accent, Some([10, 132, 255]));
        // Nothing asked for, and nothing said of the font or accent: the defaults.
        let none = Media::default().settings(None, Some("AccentColor"));
        assert_eq!(none, crate::settings::SystemSettings::default());
    }

    #[test]
    fn a_file_the_page_was_given_has_a_path_that_names_no_other_place() {
        let p = file_path(3, "photo.png");
        assert_eq!(p, Path::new("/browser-files/3/photo.png"));
        assert_eq!(file_path(4, "photo.png").file_name(), p.file_name());
        assert_ne!(file_path(4, "photo.png"), p);
        // A name cannot climb out of its folder.
        assert_eq!(
            file_path(1, "../../etc/passwd"),
            Path::new("/browser-files/1/.._.._etc_passwd")
        );
        assert_eq!(file_path(1, ".."), Path::new("/browser-files/1/file"));
        assert_eq!(file_path(1, ""), Path::new("/browser-files/1/file"));
        assert_eq!(file_path(1, "a\\b\nc"), Path::new("/browser-files/1/a_b_c"));
    }

    #[test]
    fn a_single_browser_picture_is_typed_but_a_batch_keeps_its_paths() {
        assert!(is_picture_offer(1, "image/png"));
        assert!(is_picture_offer(1, "image/jpeg"));
        assert!(!is_picture_offer(2, "image/png"));
        assert!(!is_picture_offer(1, "image/svg+xml"));
        assert!(!is_picture_offer(1, ""));
    }

    #[test]
    fn the_accept_list_has_dots() {
        let e = |l: &[&str]| accept(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(e(&["png", ".jpg"]), ".png,.jpg");
        assert_eq!(e(&[]), "");
        assert_eq!(e(&["", " md "]), ".md");
    }

    #[test]
    fn a_page_writes_text_html_and_png_only() {
        let item = ClipboardItem {
            text: Some("t".into()),
            html: Some("<b>t</b>".into()),
            rtf: Some("{\\rtf}".into()),
            image: Some(ClipboardImage {
                format: ImageFormat::Tiff,
                data: vec![1],
            }),
            files: vec![PathBuf::from("/a")],
            oversized: false,
            concealed: false,
        };
        let w = written(&item);
        assert_eq!((w.text, w.html, w.png), (Some("t"), Some("<b>t</b>"), None));
        let item = ClipboardItem {
            image: Some(ClipboardImage {
                format: ImageFormat::Png,
                data: vec![9, 9],
            }),
            ..ClipboardItem::default()
        };
        assert_eq!(written(&item).png, Some(&[9u8, 9][..]));
    }

    #[test]
    fn a_paste_over_the_limit_is_marked_and_left_out() {
        let big = "x".repeat(CLIPBOARD_LIMIT + 1);
        let item = read_item(Some("ok".into()), Some(big), Some(vec![1]), true);
        assert_eq!(item.text.as_deref(), Some("ok"));
        assert_eq!(item.html, None);
        assert!(item.oversized && item.image.is_some());
        let item = read_item(None, None, Some(vec![1]), false);
        assert!(item.image.is_none() && !item.oversized);
    }
}
