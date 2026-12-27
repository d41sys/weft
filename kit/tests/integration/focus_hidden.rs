//! FocusTrap and VisuallyHidden: where Tab goes, and what is drawn of words for tools.

use crate::common;

use common::{focused, key, node, rect};
use weft::{Cx, El, KeyEvent, Runtime, col, row};
use weft_kit::{Button, FocusTrap, VisuallyHidden};

struct Ui {
    trapped: bool,
    escaped: u32,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let b = |k: &str| Button::new(k, k).build(cx);
    col()
        .size(400.0, 300.0)
        .child(b("before"))
        .child(
            FocusTrap::new("trap", row().child(b("a")).child(b("b")))
                .active(s.trapped)
                .on_escape(|s: &mut Ui, a| {
                    s.escaped += 1;
                    s.trapped = false;
                    a.focus("before");
                })
                .build(),
        )
        .child(b("after"))
        .child(VisuallyHidden::text("note", "Three results").build(cx))
        .child(
            VisuallyHidden::new(
                "skip",
                Button::new("skip:link", "Skip to content").build(cx),
            )
            .show_on_focus(true)
            .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            trapped: true,
            escaped: 0,
        },
        view,
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    rt
}

fn tab(rt: &mut Runtime<Ui>, back: bool) -> String {
    let ev = KeyEvent::new("Tab");
    rt.key_down(&if back { ev.shift() } else { ev });
    rt.advance(0.0);
    focused(rt)
}

#[test]
fn tab_stays_in_an_active_trap_and_escape_lets_it_go() {
    let mut rt = runtime();
    rt.update(|_, a| a.focus("a"));
    rt.advance(0.0);
    assert_eq!(tab(&mut rt, false), "b");
    assert_eq!(tab(&mut rt, false), "a");
    assert_eq!(tab(&mut rt, true), "b");
    key(&mut rt, "Escape");
    rt.advance(0.0);
    assert_eq!(rt.state().escaped, 1);
    assert_eq!(focused(&rt), "before");
    assert_eq!(tab(&mut rt, false), "a");
    assert_eq!(tab(&mut rt, false), "b");
    assert_eq!(tab(&mut rt, false), "after", "an ended trap lets Tab out");
}

#[test]
fn hidden_words_are_read_by_tools_and_take_no_room() {
    let mut rt = runtime();
    let n = node(&mut rt, "note");
    assert!(n.to_string().contains("Three results"), "{n}");
    let r = rect(&mut rt, "note");
    assert!(r.w <= 1.0 && r.h <= 1.0, "{r:?}");
    let after = rect(&mut rt, "after");
    let skip = rect(&mut rt, "skip");
    assert!(
        after.y + after.h <= 300.0 && skip.y < after.y,
        "out of the flow: {skip:?}"
    );
}

#[test]
fn a_skip_link_shows_while_the_focus_is_on_it() {
    let mut rt = runtime();
    assert!(rect(&mut rt, "skip").w <= 1.0);
    rt.update(|_, a| a.focus("skip:link"));
    rt.advance(0.0);
    assert_eq!(focused(&rt), "skip:link");
    let shown = rect(&mut rt, "skip");
    assert!(shown.w > 40.0 && shown.h > 20.0, "{shown:?}");
}
