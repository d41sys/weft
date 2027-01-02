//! The inspector of elements: what it says of the element under the pointer, and that a press
//! while it is on copies the line of the source and does nothing else.

use serde_json::Value;
use weft_core::{Cx, El, Key, KeyEvent, Mods, Runtime, col, row, text};

#[derive(Default)]
struct App {
    presses: u32,
}

/// The line of the source `button` puts the button's words on.
const WORDS: u32 = line!() + 11;

fn button(s: &App, _: &Cx) -> El<App> {
    col().key("page").pad(20.0).child(
        row()
            .key("save")
            .focusable()
            .on_press(|s: &mut App| s.presses += 1)
            .w(100.0)
            .h(40.0)
            .pad(10.0)
            .child(text(format!("Save {}", s.presses))),
    )
}

fn runtime() -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), button, (800.0, 600.0), 1.0, false);
    rt.frame();
    rt
}

fn key(rt: &mut Runtime<App>, key: &str, mods: Mods) -> bool {
    rt.key_down(&KeyEvent {
        key: key.into(),
        mods,
        repeat: false,
    })
}

/// The words of the panel, one line each; `None` when there is no panel.
fn panel(rt: &mut Runtime<App>) -> Option<String> {
    fn find<'a>(tree: &'a Value, key: &str) -> Option<&'a Value> {
        if tree["key"] == key {
            return Some(tree);
        }
        let children = tree["children"].as_array()?;
        children.iter().find_map(|c| find(c, key))
    }
    fn words(tree: &Value, out: &mut String) {
        if let Some(text) = tree["text"].as_str() {
            out.push_str(text);
            out.push('\n');
        }
        for child in tree["children"].as_array().into_iter().flatten() {
            words(child, out);
        }
    }
    rt.frame();
    let tree = rt.tree();
    let mut out = String::new();
    words(find(&tree, "weft-inspector")?, &mut out);
    Some(out)
}

#[test]
fn the_panel_names_the_element_under_the_pointer_and_its_line() {
    let mut rt = runtime();
    assert_eq!(panel(&mut rt), None, "off to begin with");
    rt.set_inspecting(true);
    rt.pointer_move(35.0, 40.0);
    let said = panel(&mut rt).expect("a panel");
    assert!(said.starts_with("text  "), "{said}");
    assert!(said.contains("in box #save"), "{said}");
    assert!(said.contains("in box #page"), "{said}");
    if cfg!(debug_assertions) {
        assert!(
            said.contains(&format!("inspect.rs:{WORDS}\n")),
            "line {WORDS}: {said}"
        );
    }

    // Up to the button, which has the room around the words, and back.
    assert!(key(&mut rt, "ArrowUp", Mods::default()));
    let said = panel(&mut rt).expect("a panel");
    assert!(said.starts_with("box #save  100 × 40\n"), "{said}");
    assert!(said.contains("padding 10 10 10 10"), "{said}");
    for _ in 0..9 {
        key(&mut rt, "ArrowUp", Mods::default());
    }
    assert!(panel(&mut rt).unwrap().starts_with("box #page"), "the root");
    key(&mut rt, "ArrowDown", Mods::default());
    assert!(panel(&mut rt).unwrap().starts_with("box #save"));

    // Another element starts from its deepest again.
    rt.pointer_move(400.0, 500.0);
    assert!(panel(&mut rt).unwrap().starts_with("box #page"));
}

#[test]
fn a_press_copies_the_line_and_presses_nothing() {
    let mut rt = runtime();
    rt.set_inspecting(true);
    rt.press_at(35.0, 40.0);
    rt.context_click(35.0, 40.0);
    assert_eq!(rt.state().presses, 0);
    assert_eq!(rt.focused(), None::<Key>);
    if cfg!(debug_assertions) {
        let copied = rt.clipboard().expect("a line");
        assert!(copied.ends_with(&format!("inspect.rs:{WORDS}")), "{copied}");
        assert!(
            panel(&mut rt)
                .unwrap()
                .contains(&format!("Copied {copied}"))
        );
    }

    assert!(key(&mut rt, "Escape", Mods::default()));
    assert!(!rt.inspecting());
    assert_eq!(panel(&mut rt), None);
    rt.press_at(35.0, 40.0);
    assert_eq!(rt.state().presses, 1, "the button is a button again");
}

#[test]
fn a_chord_turns_it_on_in_a_debug_build() {
    let mut rt = runtime();
    let chord = Mods {
        cmd: cfg!(target_vendor = "apple"),
        ctrl: !cfg!(target_vendor = "apple"),
        alt: true,
        ..Mods::default()
    };
    key(&mut rt, "i", chord);
    assert_eq!(rt.inspecting(), cfg!(debug_assertions));
    key(&mut rt, "i", chord);
    assert!(!rt.inspecting());
}

#[test]
fn it_survives_the_element_it_shows_going_away() {
    fn view(s: &App, _: &Cx) -> El<App> {
        let page = col().key("page");
        if s.presses == 0 {
            page.child(text("Gone").key("gone"))
        } else {
            page
        }
    }
    let mut rt = Runtime::new(App::default(), view, (300.0, 200.0), 1.0, false);
    rt.frame();
    rt.set_inspecting(true);
    rt.pointer_move(5.0, 5.0);
    assert!(panel(&mut rt).unwrap().starts_with("text #gone"));
    rt.update(|s, _| s.presses = 1);
    rt.frame();
    assert!(panel(&mut rt).is_some());
    rt.pointer_move(6.0, 6.0);
    assert!(panel(&mut rt).unwrap().starts_with("box #page"));
}
