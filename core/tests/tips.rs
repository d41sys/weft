//! Tooltips that wrap at a width and show on elements that are disabled.

use serde_json::Value;
use weft_core::{Cx, El, Runtime, col, el};

const LONG: &str = "This button is off until a name has been typed into the field above it, \
                    and a name has to be at least three letters long to be accepted here.";

struct App;

fn view(_: &App, _: &Cx) -> El<App> {
    col()
        .pad(20.0)
        .gap(20.0)
        .child(el().key("short").size(80.0, 24.0).tooltip("Saves"))
        .child(el().key("long").size(80.0, 24.0).tooltip(LONG))
        .child(
            el().key("narrow")
                .size(80.0, 24.0)
                .tooltip(LONG)
                .tooltip_max_width(120.0),
        )
        .child(
            el().key("off")
                .size(80.0, 24.0)
                .disabled(true)
                .tooltip("Type a name first"),
        )
        .child(
            col()
                .key("group off")
                .disabled(true)
                .tooltip("The whole group is off")
                .child(el().key("inside off").size(80.0, 24.0)),
        )
}

fn rt() -> Runtime<App> {
    Runtime::new(App, view, (500.0, 400.0), 1.0, false)
}

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

/// Rests the pointer on the element and waits for its tooltip: its box.
fn tip_of(rt: &mut Runtime<App>, key: &str) -> weft_core::Rect {
    rt.pointer_move(480.0, 380.0);
    rt.advance(1.0);
    let r = rt.rect_of(key).unwrap();
    rt.pointer_move(r.center().x, r.center().y);
    rt.advance(1.0);
    assert!(rt.tooltip_shown(), "{key} shows its tooltip");
    rt.rect_of("weft-tooltip").expect("the tooltip is there")
}

#[test]
fn a_short_tooltip_is_one_line_and_a_long_one_wraps_at_the_most_it_may_be() {
    let mut rt = rt();
    let short = tip_of(&mut rt, "short");
    let long = tip_of(&mut rt, "long");
    assert!(short.w < 100.0, "{short:?}");
    // The box is the most wide it may be, and the words go on more lines.
    assert!(long.w <= 280.0 && long.w > 250.0, "{long:?}");
    assert!(
        long.h >= short.h + 2.0 * 16.0,
        "{long:?} is taller than {short:?}"
    );
}

#[test]
fn a_tooltip_names_its_own_most_width() {
    let mut rt = rt();
    let wide = tip_of(&mut rt, "long");
    let narrow = tip_of(&mut rt, "narrow");
    assert!(narrow.w <= 120.0, "{narrow:?}");
    assert!(narrow.w > 100.0, "{narrow:?} is as wide as it may be");
    assert!(narrow.h > wide.h, "{narrow:?} wraps more than {wide:?}");
    // The words are all there, whatever the width.
    let tree = rt.tree();
    let tip = find(&tree, "weft-tooltip").unwrap();
    assert_eq!(tip["label"], LONG);
}

#[test]
fn a_disabled_element_shows_its_tooltip() {
    let mut rt = rt();
    let tip = tip_of(&mut rt, "off");
    assert!(tip.w > 100.0);
    let tree = rt.tree();
    let said = find(&tree, "weft-tooltip").unwrap();
    assert_eq!(said["label"], "Type a name first");
    // It is by the element, as any tooltip is.
    let off = rt.rect_of("off").unwrap();
    assert_eq!(tip.y, off.bottom() + 6.0);
    // A press on it does nothing, and hides the tooltip as any press does.
    rt.pointer_down(off.center().x, off.center().y);
    assert!(!rt.tooltip_shown());
}

#[test]
fn something_in_a_disabled_group_shows_the_tooltip_of_the_group() {
    let mut rt = rt();
    tip_of(&mut rt, "inside off");
    let tree = rt.tree();
    assert_eq!(
        find(&tree, "weft-tooltip").unwrap()["label"],
        "The whole group is off"
    );
}
