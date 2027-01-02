//! A masked text field: dots where the text is, no copy, no cut, no word at a double click, no
//! value for an assistive tool, no input method, and a show toggle the app drives.

use accesskit::{Node, NodeId, Role as Ak, TreeUpdate};
use serde_json::Value;
use weft_core::{Color, Cx, El, KeyEvent, Mods, Runtime, col, el, text_area, text_field};
use weft_gfx::Cmd;

const SECRET: &str = "hunter2 correct horse";

#[derive(Default)]
struct Form {
    secret: String,
    plain: String,
    show: bool,
    changes: u32,
}

fn view(s: &Form, _: &Cx) -> El<Form> {
    col()
        .pad(20.0)
        .gap(12.0)
        .fill(Color::WHITE)
        .child(
            text_field("secret")
                .w(280.0)
                .pad(8.0)
                .masked(!s.show)
                .placeholder("Password")
                .value(&s.secret)
                .on_change(|s: &mut Form, _, new| {
                    s.secret = new.to_string();
                    s.changes += 1;
                }),
        )
        .child(
            text_field("plain")
                .w(280.0)
                .pad(8.0)
                .value(&s.plain)
                .on_change(|s: &mut Form, _, new| s.plain = new.to_string()),
        )
        .child(
            el().key("toggle")
                .size(60.0, 24.0)
                .focusable()
                .on_press(|s: &mut Form| s.show = !s.show),
        )
        .child(text_area("notes").w(200.0).pad(8.0))
}

fn rt() -> Runtime<Form> {
    Runtime::new(Form::default(), view, (320.0, 400.0), 1.0, false)
}

fn node(rt: &mut Runtime<Form>, key: &str) -> Value {
    fn find(n: &Value, key: &str) -> Option<Value> {
        if n["key"] == key {
            return Some(n.clone());
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    find(&rt.tree(), key).unwrap_or_else(|| panic!("no element {key}"))
}

fn chord(rt: &mut Runtime<Form>, name: &str, mods: Mods) {
    rt.key_down(&KeyEvent {
        key: name.to_string(),
        mods,
        repeat: false,
    });
}

const CMD: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
    cmd: true,
};
const ALT: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: true,
    cmd: false,
};

fn secret_typed() -> Runtime<Form> {
    let mut rt = rt();
    assert!(rt.focus("secret"));
    assert!(rt.type_text(SECRET));
    rt
}

/// The glyphs drawn for the text of the form: one `Text` command per field with something in
/// it; the dots' layout of the first field, and the widths of every text drawn.
fn drawn_texts(rt: &mut Runtime<Form>) -> Vec<(usize, f32)> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Text { layout, .. } => Some((layout.glyphs.len(), layout.size.w)),
            _ => None,
        })
        .collect()
}

#[test]
fn what_is_typed_reaches_the_app_and_is_drawn_as_dots() {
    let mut rt = secret_typed();
    assert_eq!(rt.state().secret, SECRET, "the app has what was typed");
    assert_eq!(rt.state().changes, 1);

    // The same dots a field that is not masked draws for as many dots.
    let n = SECRET.chars().count();
    let (glyphs, width) = drawn_texts(&mut rt)[0];
    assert_eq!(glyphs, n, "one dot for each character, and no other glyph");
    let mut other = Runtime::new(
        Form {
            plain: "\u{2022}".repeat(n),
            show: true,
            ..Form::default()
        },
        view,
        (320.0, 400.0),
        1.0,
        false,
    );
    let plain_dots = drawn_texts(&mut other)
        .into_iter()
        .find(|(g, _)| *g == n)
        .expect("the plain field's dots");
    assert_eq!(plain_dots, (n, width), "dots are dots");
}

#[test]
fn the_tree_says_masked_and_how_long_but_never_the_text() {
    let mut rt = secret_typed();
    let n = node(&mut rt, "secret");
    assert_eq!(n["masked"], true);
    assert_eq!(n["length"], SECRET.chars().count());
    assert!(n.get("value").is_none());
    assert!(
        !rt.tree().to_string().contains("hunter"),
        "nowhere in the tree dump"
    );
    assert_eq!(n["role"], "password");
    assert!(node(&mut rt, "plain").get("masked").is_none());
}

#[test]
fn copy_and_cut_do_nothing_and_leave_what_was_on_the_clipboard() {
    let mut rt = secret_typed();
    rt.set_clipboard_item(weft_core::ClipboardItem::text("something else"));
    chord(&mut rt, "a", CMD);
    chord(&mut rt, "c", CMD);
    assert_eq!(rt.clipboard().as_deref(), Some("something else"));
    chord(&mut rt, "x", CMD);
    assert_eq!(rt.clipboard().as_deref(), Some("something else"));
    assert_eq!(rt.state().secret, SECRET, "and a cut takes nothing out");
    assert!(!rt.copy_selection(), "no scripted or menu copy either");
}

#[test]
fn a_masked_field_is_edited_like_any_other_but_by_whole_text_where_words_would_tell() {
    let mut rt = secret_typed();
    // Paste works, and Backspace.
    rt.set_clipboard_item(weft_core::ClipboardItem::text("!!"));
    chord(&mut rt, "v", CMD);
    assert_eq!(rt.state().secret, format!("{SECRET}!!"));
    rt.key_down(&KeyEvent::new("Backspace"));
    rt.key_down(&KeyEvent::new("Backspace"));
    assert_eq!(rt.state().secret, SECRET);

    // Option-Backspace takes it all (there are no words to show where to stop) and so does a
    // double click select it all.
    chord(&mut rt, "Backspace", ALT);
    assert_eq!(rt.state().secret, "");
    assert!(rt.type_text("one two"));
    let r = rt.rect_of("secret").unwrap();
    let mid = r.y + r.h / 2.0;
    rt.press_at_with(r.x + 30.0, mid, 1, Mods::default());
    rt.press_at_with(r.x + 30.0, mid, 2, Mods::default());
    let n = node(&mut rt, "secret");
    assert_eq!(
        n["selection"],
        serde_json::json!([0, 7]),
        "no word: all of it"
    );
}

#[test]
fn the_caret_and_selection_follow_the_dots_not_the_bytes() {
    let mut rt = rt();
    rt.focus("secret");
    rt.type_text("héllo");
    chord(&mut rt, "ArrowLeft", Mods::default());
    chord(&mut rt, "ArrowLeft", Mods::default());
    chord(&mut rt, "ArrowLeft", Mods::default());
    chord(&mut rt, "ArrowLeft", Mods::default());
    let caret = rt.ime_cursor_rect();
    assert!(caret.is_none(), "no input method is told where it is");
    rt.type_text("X");
    assert_eq!(rt.state().secret, "hXéllo");
}

#[test]
fn no_input_method_is_given_the_field() {
    let mut rt = secret_typed();
    assert!(rt.ime_cursor_rect().is_none(), "the platform turns it off");
    assert!(rt.ime_text(0..4).is_none());
    assert!(rt.ime_selected_range().is_none());
    assert!(rt.ime_marked_range().is_none());
    assert!(!rt.ime_preedit("composed", None));
    assert_eq!(rt.state().secret, SECRET);
    // A field that is not masked still has one.
    assert!(rt.focus("plain"));
    assert!(rt.ime_cursor_rect().is_some());
}

#[test]
fn spelling_is_not_checked_in_it() {
    let mut rt = secret_typed();
    let n = node(&mut rt, "secret");
    assert!(
        n.get("misspelled").is_none() || n["misspelled"].as_array().unwrap().is_empty(),
        "nothing underlined"
    );
}

#[test]
fn the_show_toggle_turns_the_dots_into_the_text_and_back() {
    let mut rt = secret_typed();
    assert!(node(&mut rt, "secret").get("value").is_none());
    let hidden = drawn_texts(&mut rt)[0];

    assert!(rt.press_key("toggle"));
    let n = node(&mut rt, "secret");
    assert_eq!(n["value"], SECRET, "shown: an ordinary field");
    assert!(n.get("masked").is_none());
    assert_eq!(n["role"], "textbox");
    assert_ne!(drawn_texts(&mut rt)[0], hidden);
    // Copy is as in any field again.
    assert!(rt.focus("secret"));
    chord(&mut rt, "a", CMD);
    chord(&mut rt, "c", CMD);
    assert_eq!(rt.clipboard().as_deref(), Some(SECRET));

    assert!(rt.press_key("toggle"));
    assert!(node(&mut rt, "secret").get("value").is_none());
    assert_eq!(drawn_texts(&mut rt)[0], hidden, "dots again");
    // The copy the shown field made is no more than what was on the clipboard.
    rt.set_clipboard_item(weft_core::ClipboardItem::text("later"));
    rt.focus("secret");
    chord(&mut rt, "a", CMD);
    chord(&mut rt, "c", CMD);
    assert_eq!(rt.clipboard().as_deref(), Some("later"));
}

// ---- What an assistive tool is given ----

fn nodes(update: &TreeUpdate) -> impl Iterator<Item = &(NodeId, Node)> {
    update.nodes.iter()
}

#[test]
fn a_tool_is_told_it_is_a_password_field_and_given_no_text() {
    let mut rt = secret_typed();
    rt.set_a11y_active(true);
    let update = rt.a11y_update().expect("the whole tree");
    let field = rt
        .a11y_json()
        .map(|t| {
            fn find(n: &Value, key: &str) -> Option<Value> {
                if n["key"] == key {
                    return Some(n.clone());
                }
                n["children"].as_array()?.iter().find_map(|c| find(c, key))
            }
            find(&t, "secret").expect("the field")
        })
        .unwrap();
    assert_eq!(field["role"], "password-input");
    assert!(field.get("value").is_none(), "{field}");
    assert!(
        field["actions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a != "set-text-selection"),
        "no text to place a selection in"
    );

    let roles: Vec<Ak> = nodes(&update).map(|(_, n)| n.role()).collect();
    assert!(roles.contains(&Ak::PasswordInput));
    for (_, n) in nodes(&update) {
        for text in [n.value(), n.label(), n.description(), n.placeholder()]
            .into_iter()
            .flatten()
        {
            assert!(!text.contains("hunter") && !text.contains('•'), "{text:?}");
        }
    }
    let (_, pw) = nodes(&update)
        .find(|(_, n)| n.role() == Ak::PasswordInput)
        .unwrap();
    assert!(pw.children().is_empty(), "a masked field has no text runs");

    // Typing more is not told either.
    assert!(rt.type_text(" and more"));
    if let Some(update) = rt.a11y_update() {
        for (_, n) in nodes(&update) {
            assert!(!n.value().is_some_and(|v| v.contains("hunter")));
        }
    }
}

#[test]
fn an_empty_masked_field_still_has_its_placeholder() {
    let mut rt = rt();
    rt.set_a11y_active(true);
    let update = rt.a11y_update().unwrap();
    let pw = nodes(&update)
        .find(|(_, n)| n.role() == Ak::PasswordInput)
        .expect("a password field");
    assert_eq!(pw.1.placeholder(), Some("Password"));
}

#[test]
fn a_tool_cannot_select_in_it_either() {
    use accesskit::{Action, ActionData, ActionRequest, TextPosition, TextSelection, TreeId};
    let mut rt = secret_typed();
    rt.set_a11y_active(true);
    let update = rt.a11y_update().unwrap();
    let (id, _) = nodes(&update)
        .find(|(_, n)| n.role() == Ak::PasswordInput)
        .unwrap();
    let at = |character_index| TextPosition {
        node: *id,
        character_index,
    };
    let handled = rt.a11y_action(ActionRequest {
        action: Action::SetTextSelection,
        target_tree: TreeId::ROOT,
        target_node: *id,
        data: Some(ActionData::SetTextSelection(TextSelection {
            anchor: at(0),
            focus: at(3),
        })),
    });
    assert!(!handled);
}

#[test]
fn a_text_area_cannot_be_masked() {
    let result = std::panic::catch_unwind(|| {
        let _: El<()> = text_area("x").masked(true);
    });
    assert!(result.is_err(), "a masked field is a single line");
}
