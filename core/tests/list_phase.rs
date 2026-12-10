//! A row of a list drawn from `Cx::phased` steps on the runtime's clock as the view does: its
//! step builds that list's rows again (not the view, nor another list's rows), and it wakes the
//! window only while the row can be seen.

use std::cell::Cell;

use weft_core::{Cx, El, Runtime, col, el, list};

#[derive(Default)]
struct Ui {
    /// The step row 0 of the phased list was last built with.
    step: Cell<u64>,
    /// Rows the phased list and the still list have built.
    phased_rows: Cell<u32>,
    still_rows: Cell<u32>,
}

fn view(_: &Ui, _: &Cx) -> El<Ui> {
    col()
        .key("root")
        .size(200.0, 400.0)
        .child(
            col().key("scroll").size(200.0, 200.0).scroll_y().child(
                list(
                    "phased",
                    40,
                    |i| format!("p{i}"),
                    |s: &Ui, cx: &Cx, i| {
                        s.phased_rows.set(s.phased_rows.get() + 1);
                        if i == 0 {
                            let phase = cx.phased(0.1);
                            s.step.set(phase.step);
                            el().h(40.0).w(200.0).phased(phase)
                        } else {
                            el().h(40.0).w(200.0)
                        }
                    },
                )
                .w(200.0)
                .estimate(|_| 40.0),
            ),
        )
        .child(
            col().key("other").size(200.0, 200.0).scroll_y().child(
                list(
                    "still",
                    40,
                    |i| format!("s{i}"),
                    |s: &Ui, _: &Cx, _| {
                        s.still_rows.set(s.still_rows.get() + 1);
                        el().h(40.0).w(200.0)
                    },
                )
                .w(200.0)
                .estimate(|_| 40.0),
            ),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::default(), view, (200.0, 400.0), 1.0, false);
    rt.frame();
    rt.frame();
    rt
}

#[test]
fn a_rows_phased_step_advances_and_builds_only_its_lists_rows() {
    let mut rt = runtime();
    let views = rt.stats().views_run;
    let still = rt.state().still_rows.get();
    let phased = rt.state().phased_rows.get();
    assert!(
        rt.timer_delay().is_some(),
        "the row's next step wakes the window"
    );
    rt.advance(0.25);
    rt.frame();
    assert_eq!(
        rt.state().step.get(),
        2,
        "the row was built with the step of now"
    );
    assert!(
        rt.state().phased_rows.get() > phased,
        "its list built its rows again"
    );
    assert_eq!(rt.state().still_rows.get(), still, "the other list did not");
    assert_eq!(rt.stats().views_run, views, "nor did the view run");
}

#[test]
fn a_rows_phased_step_stops_when_the_row_scrolls_out() {
    let mut rt = runtime();
    assert!(rt.scroll_by("scroll", 0.0, 1000.0));
    rt.frame();
    rt.frame();
    // The still list builds nothing on a clock, so nothing is left to wake the window.
    assert_eq!(
        rt.timer_delay(),
        None,
        "out of sight, the row's steps wake nothing"
    );
    let phased = rt.state().phased_rows.get();
    rt.advance(1.0);
    rt.frame();
    assert_eq!(
        rt.state().phased_rows.get(),
        phased,
        "a step that goes by out of sight builds nothing"
    );
}
