//! `Act::view_unchanged` speaks for the handler that calls it alone: where handlers share one
//! `Act` (a key that bubbles up), another handler's change still runs the view.

use weft_core::{Cx, El, KeyEvent, Runtime, el};

#[derive(Default)]
struct Count {
    presses: u32,
}

fn view(_: &Count, _: &Cx) -> El<Count> {
    el().size(200.0, 100.0)
        .on_key(|s: &mut Count, _| {
            s.presses += 1;
            true
        })
        .child(
            el().key("child")
                .size(50.0, 50.0)
                .focusable()
                .on_key_with(|_, a, _| {
                    a.view_unchanged();
                    false
                }),
        )
}

#[test]
fn a_child_that_changed_nothing_does_not_hide_its_parents_change() {
    let mut rt = Runtime::new(Count::default(), view, (200.0, 100.0), 1.0, false);
    rt.frame();
    assert!(rt.focus("child"));
    rt.frame();
    let runs = rt.stats().views_run;
    rt.key_down(&KeyEvent::new("a"));
    rt.frame();
    assert_eq!(rt.state().presses, 1);
    assert!(rt.stats().views_run > runs, "the parent's change is drawn");
}
