//! Placing the caret and the selection of a text field from the app, after the app has set the
//! text, with and without the focus.

use serde_json::Value;
use weft::{Cx, El, Runtime, col, el, text_area, text_field};

#[derive(Default)]
struct Form {
    line: String,
    area: String,
}

fn view(s: &Form, _: &Cx) -> El<Form> {
    col()
        .pad(20.0)
        .gap(12.0)
        .child(
            text_field("line")
                .w(240.0)
                .pad(8.0)
                .value(&s.line)
                .on_change(|s: &mut Form, _, new| s.line = new.to_string()),
        )
        .child(
            text_area("area")
                .w(240.0)
                .pad(8.0)
                .value(&s.area)
                .on_change(|s: &mut Form, _, new| s.area = new.to_string()),
        )
        // Fills the line, and puts the caret where the test says.
        .child(
            el().key("fill-end")
                .size(20.0, 20.0)
                .on_press_with(|s: &mut Form, a| {
                    s.line = "hello world".into();
                    a.set_caret("line", s.line.len());
                }),
        )
        .child(
            el().key("fill-start")
                .size(20.0, 20.0)
                .on_press_with(|s: &mut Form, a| {
                    s.line = "hello world".into();
                    a.set_caret("line", 0);
                }),
        )
        .child(
            el().key("fill-select")
                .size(20.0, 20.0)
                .on_press_with(|s: &mut Form, a| {
                    s.line = "hello world".into();
                    a.set_selection("line", 6, 11);
                }),
        )
        .child(
            el().key("fill-focus")
                .size(20.0, 20.0)
                .on_press_with(|s: &mut Form, a| {
                    s.line = "hello world".into();
                    a.focus("line");
                    a.set_caret("line", 5);
                }),
        )
        .child(
            el().key("fill-area")
                .size(20.0, 20.0)
                .on_press_with(|s: &mut Form, a| {
                    s.area = "one\ntwo\nthree".into();
                    a.set_selection("area", 4, 7);
                }),
        )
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

fn selection(rt: &mut Runtime<Form>, key: &str) -> (u64, u64) {
    let n = node(rt, key);
    (
        n["selection"][0].as_u64().unwrap(),
        n["selection"][1].as_u64().unwrap(),
    )
}

fn caret(rt: &mut Runtime<Form>, key: &str) -> u64 {
    node(rt, key)["caret"].as_u64().unwrap()
}

#[test]
fn a_caret_set_with_the_text_lands_in_the_text_that_was_set() {
    let mut rt = rt();
    assert_eq!(caret(&mut rt, "line"), 0);
    assert!(rt.press_key("fill-end"));
    assert_eq!(node(&mut rt, "line")["value"], "hello world");
    assert_eq!(caret(&mut rt, "line"), 11);
    assert_eq!(selection(&mut rt, "line"), (11, 11), "no selection");

    assert!(rt.press_key("fill-start"));
    // The text is the same as it was: only the caret moves.
    assert_eq!(caret(&mut rt, "line"), 0);
    assert_eq!(selection(&mut rt, "line"), (0, 0));
}

#[test]
fn a_selection_is_the_range_with_the_caret_at_its_end() {
    let mut rt = rt();
    assert!(rt.press_key("fill-select"));
    assert_eq!(selection(&mut rt, "line"), (6, 11));
    assert_eq!(caret(&mut rt, "line"), 11);
    // An area counts graphemes across its lines.
    assert!(rt.press_key("fill-area"));
    assert_eq!(selection(&mut rt, "area"), (4, 7));
}

#[test]
fn placing_the_caret_does_not_take_the_focus() {
    let mut rt = rt();
    assert!(rt.focus("area"));
    assert!(rt.press_key("fill-end"));
    assert_eq!(rt.focused().map(|k| k.to_string()), Some("area".into()));
    assert_eq!(caret(&mut rt, "line"), 11);
    // The field that has the focus is not the one that was given a caret: typing goes to it.
    assert!(rt.type_text("x"));
    assert_eq!(rt.state().area, "x");
    assert_eq!(rt.state().line, "hello world");
}

#[test]
fn a_field_with_no_focus_keeps_its_caret_for_when_it_gets_it() {
    let mut rt = rt();
    assert!(rt.press_key("fill-select"));
    assert_eq!(rt.focused(), None);
    assert!(rt.focus("line"));
    assert_eq!(selection(&mut rt, "line"), (6, 11));
    assert!(rt.type_text("there"));
    assert_eq!(rt.state().line, "hello there");
}

#[test]
fn the_focus_can_be_asked_for_with_the_caret() {
    let mut rt = rt();
    assert!(rt.press_key("fill-focus"));
    assert_eq!(rt.focused().map(|k| k.to_string()), Some("line".into()));
    assert_eq!(caret(&mut rt, "line"), 5);
    assert!(rt.type_text(","));
    assert_eq!(rt.state().line, "hello, world");
    assert_eq!(caret(&mut rt, "line"), 6);
}

#[test]
fn an_offset_inside_a_letter_or_past_the_text_is_moved_back_to_a_place_the_caret_can_be() {
    let mut rt = rt();
    rt.update(|s, a| {
        s.line = "aé😀b".into();
        a.set_caret("line", 2);
    });
    // 'é' is two bytes at 1..3: byte 2 is inside it, and the place before it is 1.
    assert_eq!(caret(&mut rt, "line"), 1);
    rt.update(|_, a| a.set_caret("line", 1000));
    assert_eq!(caret(&mut rt, "line"), 4, "after the last of 4 graphemes");
}

#[test]
fn the_runtime_places_a_caret_at_once_and_says_whether_a_field_was_there() {
    let mut rt = rt();
    rt.update(|s, _| s.line = "abcdef".into());
    assert!(rt.set_caret("line", 3));
    assert_eq!(caret(&mut rt, "line"), 3);
    assert!(rt.select_range("line", 5, 1));
    assert_eq!(selection(&mut rt, "line"), (1, 5));
    assert_eq!(
        caret(&mut rt, "line"),
        1,
        "the caret is at the end it was given last"
    );
    assert!(!rt.set_caret("nothing", 1));
    assert_eq!(rt.focused(), None);
}
