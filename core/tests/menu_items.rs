//! What a menu item can carry: an icon, a badge, a danger style, a check mark, and a heading above
//! a group. The words of the items line up whichever of them have a picture or a check.

use weft_core::{Builtin, Color, Cx, El, KeyEvent, MenuItem, Runtime, col, el, menu};
use weft_gfx::{Cmd, Paint};

struct App {
    log: Vec<&'static str>,
}

fn view(_: &App, cx: &Cx) -> El<App> {
    col()
        .size(400.0, 400.0)
        .child(el().key("anchor").size(60.0, 20.0))
        .child(menu(
            cx,
            "m",
            "anchor",
            vec![
                MenuItem::heading("Group"),
                MenuItem::new("Plain").on_press(|s: &mut App| s.log.push("plain")),
                MenuItem::new("Copy")
                    .icon(Builtin::Copy)
                    .on_press(|s: &mut App| s.log.push("copy")),
                MenuItem::new("Inbox").badge("3"),
                MenuItem::new("Wrap").checked(true),
                MenuItem::separator(),
                MenuItem::new("Delete")
                    .icon(Builtin::Trash)
                    .danger(true)
                    .on_press(|s: &mut App| s.log.push("delete")),
            ],
            |_: &mut App| {},
        ))
}

fn rt() -> Runtime<App> {
    let mut rt = Runtime::new(App { log: Vec::new() }, view, (400.0, 400.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.frame();
    rt
}

fn name(rt: &mut Runtime<App>, key: &str) -> String {
    fn find(n: &serde_json::Value, key: &str) -> Option<serde_json::Value> {
        if n["key"] == key {
            return Some(n.clone());
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    let tree = rt.a11y_json().unwrap();
    find(&tree, key).unwrap()["name"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn a_heading_takes_no_focus_and_a_line_is_skipped_and_the_first_item_has_the_focus() {
    let mut rt = rt();
    assert_eq!(rt.focused().unwrap().as_str(), "m:1");
    rt.key_down(&KeyEvent::new("End"));
    assert_eq!(rt.focused().unwrap().as_str(), "m:6");
    rt.key_down(&KeyEvent::new("ArrowUp"));
    assert_eq!(rt.focused().unwrap().as_str(), "m:4", "past the line");
    assert!(!rt.press_key("m:0"), "the heading is not an item");
}

#[test]
fn a_badge_is_told_to_tools_after_the_label() {
    let mut rt = rt();
    let said = name(&mut rt, "m:3");
    assert!(said.starts_with("Inbox") && said.contains('3'), "{said}");
}

#[test]
fn the_words_line_up_when_some_items_have_a_picture_and_a_check_has_the_same_room() {
    use serde_json::Value;
    fn find<'a>(n: &'a Value, key: &str) -> Option<&'a Value> {
        if n["key"] == key {
            return Some(n);
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    /// Where the text node with these words starts.
    fn words_x(n: &Value, words: &str) -> Option<f64> {
        if n["role"] == "text" && n["text"] == words {
            return n["bounds"]["x"].as_f64();
        }
        n["children"]
            .as_array()?
            .iter()
            .find_map(|c| words_x(c, words))
    }
    let mut rt = rt();
    let tree = rt.tree();
    let x = |key: &str, words: &str| words_x(find(&tree, key).unwrap(), words).unwrap();
    let plain = x("m:1", "Plain");
    assert_eq!(plain, x("m:2", "Copy"), "with a picture");
    assert_eq!(plain, x("m:4", "Wrap"), "with a check");
    assert_eq!(
        plain,
        x("m:6", "Delete"),
        "with a picture and the danger style"
    );
}

fn settle(rt: &mut Runtime<App>) {
    rt.frame();
    let mut elapsed = 0.0;
    while rt.is_animating() && elapsed < 2.0 {
        rt.advance(1.0 / 60.0);
        rt.frame();
        elapsed += 1.0 / 60.0;
    }
    assert!(!rt.is_animating(), "menu item transition settles");
}

#[test]
fn a_danger_item_is_lit_in_the_danger_colour_when_it_has_the_focus_and_not_otherwise() {
    let mut rt = rt();
    settle(&mut rt);
    let danger_tint = rt.theme().colors.danger.with_alpha(0.10);
    let hover_bg = Color::BLACK.with_alpha(0.06);
    let count = |rt: &mut Runtime<App>, c| {
        rt.frame()
            .cmds
            .iter()
            .filter(|cmd| matches!(cmd, Cmd::Rect { paint: Paint::Solid(p), .. } if *p == c))
            .count()
    };
    let initial_hover = count(&mut rt, hover_bg);
    assert!(
        initial_hover >= 1,
        "the first item is lit in the neutral hover fill"
    );
    assert_eq!(count(&mut rt, danger_tint), 0);
    rt.key_down(&KeyEvent::new("End"));
    settle(&mut rt);
    assert_eq!(
        count(&mut rt, danger_tint),
        1,
        "the danger item is lit in its tinted danger colour"
    );
    assert_eq!(count(&mut rt, hover_bg), initial_hover - 1);
    assert!(rt.press_key("m:6"));
    assert_eq!(rt.state().log, ["delete"]);
}
