//! Caret browsing: a caret moved by the keyboard through text that is not in a field, across
//! paragraphs, with Shift selecting and Cmd+C copying.

use weft_core::{Cx, El, KeyEvent, Mods, Runtime, col, text};

struct Ui;

fn view(_: &Ui, _: &Cx) -> El<Ui> {
    col()
        .child(text("First paragraph here."))
        .child(text("Second one."))
        .child(text("Third."))
}

const PLAIN: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
    cmd: false,
};

fn key(rt: &mut Runtime<Ui>, k: &str, mods: Mods) -> bool {
    rt.key_down(&KeyEvent {
        key: k.to_string(),
        mods,
    })
}

fn browsing() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui, view, (400.0, 300.0), 1.0, false);
    rt.frame();
    rt.set_caret_browsing(true);
    rt.frame();
    rt
}

#[test]
fn arrows_do_nothing_to_text_until_the_mode_is_on() {
    let mut rt = Runtime::new(Ui, view, (400.0, 300.0), 1.0, false);
    rt.frame();
    key(&mut rt, "ArrowRight", PLAIN);
    assert_eq!(rt.selected_text(), None);
    assert!(rt.tree().get("caret_browsing").is_none());
}

#[test]
fn f7_toggles_the_mode_when_the_system_expects_it() {
    let mut rt = Runtime::new(Ui, view, (400.0, 300.0), 1.0, false);
    rt.frame();
    assert!(key(&mut rt, "F7", PLAIN));
    assert!(rt.caret_browsing());
    assert_eq!(rt.tree()["caret_browsing"], true);
    rt.set_caret_browsing_key(false);
    assert!(!key(&mut rt, "F7", PLAIN));
    assert!(rt.caret_browsing());
}

#[test]
fn the_caret_walks_letters_and_crosses_paragraphs() {
    let mut rt = browsing();
    let shift = Mods {
        shift: true,
        ..PLAIN
    };
    for _ in 0..5 {
        key(&mut rt, "ArrowRight", shift);
    }
    assert_eq!(rt.selected_text().as_deref(), Some("First"));
    // Collapsing with Left puts the caret at the start of what was selected.
    key(&mut rt, "ArrowLeft", PLAIN);
    assert_eq!(rt.selected_text(), None);
    // To the end of the paragraph, then one step more is the start of the next.
    key(&mut rt, "End", PLAIN);
    key(&mut rt, "ArrowRight", PLAIN);
    for _ in 0..6 {
        key(&mut rt, "ArrowRight", shift);
    }
    assert_eq!(rt.selected_text().as_deref(), Some("Second"));
}

#[test]
fn down_keeps_its_column_and_shift_selects_across_paragraphs() {
    let mut rt = browsing();
    for _ in 0..4 {
        key(&mut rt, "ArrowRight", PLAIN);
    }
    key(&mut rt, "ArrowDown", PLAIN);
    key(
        &mut rt,
        "ArrowDown",
        Mods {
            shift: true,
            ..PLAIN
        },
    );
    let got = rt.selected_text().expect("a selection");
    assert!(got.starts_with("ond one."), "{got:?}");
    assert!(got.contains("\n\n"), "{got:?}");
    assert!(rt.copy_selection());
}

#[test]
fn paragraph_and_document_moves() {
    let mut rt = browsing();
    key(&mut rt, "ArrowDown", Mods { cmd: true, ..PLAIN });
    key(
        &mut rt,
        "ArrowUp",
        Mods {
            cmd: true,
            shift: true,
            ..PLAIN
        },
    );
    assert_eq!(
        rt.selected_text().as_deref(),
        Some("First paragraph here.\n\nSecond one.\n\nThird.")
    );
}

#[test]
fn a_tool_finds_the_caret_in_the_text_runs() {
    let mut rt = browsing();
    rt.set_a11y_active(true);
    for _ in 0..3 {
        key(&mut rt, "ArrowRight", PLAIN);
    }
    let update = rt.a11y_update().expect("a tree");
    let sel = update
        .nodes
        .iter()
        .find_map(|(_, n)| n.text_selection().copied())
        .expect("a node with a text selection");
    assert_eq!(sel.focus.character_index, 3);
    assert_eq!(sel.anchor, sel.focus);
}
