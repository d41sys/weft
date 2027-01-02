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
        repeat: false,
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

#[test]
fn rtl_selection_collapses_visually_left_to_end_and_right_to_start() {
    use weft_core::Direction;

    // Two Hebrew words: "שלום עולם" (4 + 1 + 4 = 9 chars).
    const P1: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd}";
    struct Rtl(Direction);
    fn rtl_view(s: &Rtl, _: &Cx) -> El<Rtl> {
        col().dir(s.0).child(text(P1).key("p1"))
    }
    fn key_rtl(rt: &mut Runtime<Rtl>, k: &str, mods: Mods) -> bool {
        rt.key_down(&KeyEvent {
            key: k.to_string(),
            mods,
            repeat: false,
        })
    }
    let shift = Mods {
        shift: true,
        ..PLAIN
    };

    for dir in [Direction::Auto, Direction::Rtl] {
        let mut rt = Runtime::new(Rtl(dir), rtl_view, (400.0, 200.0), 1.0, false);
        rt.frame();
        rt.set_caret_browsing(true);
        rt.set_a11y_active(true);
        rt.frame();

        // Select the first 4 letters ("שלום") going visually left (logically forward).
        for _ in 0..4 {
            assert!(key_rtl(&mut rt, "ArrowLeft", shift));
        }
        assert_eq!(
            rt.selected_text().as_deref(),
            Some("\u{5e9}\u{5dc}\u{5d5}\u{5dd}")
        );

        // Plain ArrowLeft in RTL collapses to the logical end (visual left, index 4).
        assert!(key_rtl(&mut rt, "ArrowLeft", PLAIN));
        assert_eq!(rt.selected_text(), None);
        let tree = rt.tree();
        assert_eq!(tree["selection"]["focus"]["offset"], 4);
        assert_eq!(tree["selection"]["anchor"]["offset"], 4);

        // Extend one step right (logically backward) selects the 4th letter ("ם"), then
        // plain ArrowRight collapses to logical start (visual right, index 3).
        assert!(key_rtl(&mut rt, "ArrowRight", shift));
        assert_eq!(rt.selected_text().as_deref(), Some("\u{5dd}"));
        assert!(key_rtl(&mut rt, "ArrowRight", PLAIN));
        assert_eq!(rt.selected_text(), None);
        let tree = rt.tree();
        assert_eq!(tree["selection"]["focus"]["offset"], 3);
        assert_eq!(tree["selection"]["anchor"]["offset"], 3);
        // Extending left from 3 re-selects the 4th letter ("ם").
        assert!(key_rtl(&mut rt, "ArrowLeft", shift));
        assert_eq!(rt.selected_text().as_deref(), Some("\u{5dd}"));
    }
}

#[test]
fn rtl_caret_crosses_paragraphs_left_forward_and_right_backward() {
    use weft_core::Direction;

    // "שלום עולם" (9 chars) and "בוקר טוב" (8 chars)
    const P1: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd}";
    const P2: &str = "\u{5d1}\u{5d5}\u{5e7}\u{5e8} \u{5d8}\u{5d5}\u{5d1}";
    struct Rtl;
    fn rtl_view(_: &Rtl, _: &Cx) -> El<Rtl> {
        col()
            .dir(Direction::Rtl)
            .child(text(P1).key("p1"))
            .child(text(P2).key("p2"))
    }
    fn key_rtl(rt: &mut Runtime<Rtl>, k: &str, mods: Mods) -> bool {
        rt.key_down(&KeyEvent {
            key: k.to_string(),
            mods,
            repeat: false,
        })
    }
    let shift = Mods {
        shift: true,
        ..PLAIN
    };
    let alt = Mods { alt: true, ..PLAIN };
    let cmd = Mods { cmd: true, ..PLAIN };

    let mut rt = Runtime::new(Rtl, rtl_view, (400.0, 200.0), 1.0, false);
    rt.frame();
    rt.set_caret_browsing(true);
    rt.frame();

    // Cmd+ArrowLeft goes to the visual left (logical end) of P1 without crossing to P2.
    assert!(key_rtl(&mut rt, "ArrowLeft", cmd));
    assert!(key_rtl(&mut rt, "ArrowLeft", cmd));
    // One plain ArrowLeft at end of P1 crosses forward to start of P2.
    assert!(key_rtl(&mut rt, "ArrowLeft", PLAIN));
    assert!(key_rtl(&mut rt, "ArrowLeft", shift));
    assert_eq!(rt.selected_text().as_deref(), Some("\u{5d1}"));

    // Collapse to logical start (visual right) of P2 with ArrowRight, then another ArrowRight
    // crosses backward to the end of P1.
    assert!(key_rtl(&mut rt, "ArrowRight", PLAIN));
    assert!(key_rtl(&mut rt, "ArrowRight", PLAIN));
    assert!(key_rtl(&mut rt, "ArrowRight", shift));
    assert_eq!(rt.selected_text().as_deref(), Some("\u{5dd}"));

    // Collapse back to end of P1 with ArrowLeft, then Alt+ArrowLeft (VisualWordLeft) crosses
    // forward to start of P2.
    assert!(key_rtl(&mut rt, "ArrowLeft", PLAIN));
    assert!(key_rtl(&mut rt, "ArrowLeft", alt));
    assert!(key_rtl(&mut rt, "ArrowLeft", shift));
    assert_eq!(rt.selected_text().as_deref(), Some("\u{5d1}"));

    // Collapse to start of P2 with ArrowRight, then Alt+ArrowRight (VisualWordRight) crosses
    // backward to end of P1.
    assert!(key_rtl(&mut rt, "ArrowRight", PLAIN));
    assert!(key_rtl(&mut rt, "ArrowRight", alt));
    assert!(key_rtl(&mut rt, "ArrowRight", shift));
    assert_eq!(rt.selected_text().as_deref(), Some("\u{5dd}"));

    // Home / End stay within their paragraph and do not cross.
    assert!(key_rtl(&mut rt, "Home", PLAIN));
    assert!(key_rtl(&mut rt, "Home", PLAIN));
    assert!(key_rtl(&mut rt, "ArrowLeft", shift));
    assert_eq!(rt.selected_text().as_deref(), Some("\u{5e9}"));
}
