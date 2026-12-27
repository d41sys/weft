//! What a frame costs while something only loops, and a list pinned to its end in a subtree whose
//! parts change height at once.

use weft_core::motion::Motion;
use weft_core::{Color, Cx, El, Repeat, Runtime, col, el, list};

const FRAME: f32 = 1.0 / 60.0;

struct Spin {
    dim: bool,
}

fn spinner(s: &Spin, _: &Cx) -> El<Spin> {
    col()
        .child(
            el().key("dot")
                .size(10.0, 10.0)
                .fill(Color::BLACK)
                .opacity(if s.dim { 0.2 } else { 1.0 })
                .animate(Motion::linear(1.0).repeat(Repeat::Forever, true)),
        )
        .children((0..50).map(|i| el().key(format!("r{i}")).h(20.0)))
}

#[test]
fn a_frame_of_a_loop_runs_neither_the_view_nor_the_layout() {
    let mut rt = Runtime::new(Spin { dim: false }, spinner, (200.0, 300.0), 1.0, false);
    rt.frame();
    rt.update(|s, _| s.dim = true);
    rt.frame();
    let before = rt.stats();
    for _ in 0..30 {
        rt.advance(FRAME);
        rt.frame();
        assert!(rt.is_animating());
    }
    let after = rt.stats();
    assert_eq!(after.views_run, before.views_run, "the view did not run");
    assert_eq!(
        after.layouts_run, before.layouts_run,
        "nothing was laid out"
    );
    assert_eq!(after.texts_shaped, before.texts_shaped);
}

/// A log that sticks to its end, in a subtree whose rows change height at once (no easing).
struct Log {
    count: usize,
    last: f32,
}

fn log(s: &Log, _: &Cx) -> El<Log> {
    let last = s.last;
    col().child(
        col()
            .key("log")
            .h(200.0)
            .scroll_y()
            .stick_to_end()
            .child(list(
                "rows",
                s.count,
                |i| format!("r{i}"),
                move |s: &Log, _: &Cx, i| col().h(if i + 1 == s.count { last } else { 30.0 }),
            )),
    )
}

#[test]
fn a_list_pinned_to_its_end_stays_there_while_its_last_row_changes_height_at_once() {
    let mut rt = Runtime::new(
        Log {
            count: 500,
            last: 30.0,
        },
        log,
        (300.0, 400.0),
        1.0,
        false,
    );
    rt.scroll_to_end("log");
    for _ in 0..8 {
        rt.frame();
        rt.advance(FRAME);
    }
    assert!(rt.scroll_state("log").unwrap().at_end);
    for last in [60.0, 150.0, 30.0, 400.0] {
        rt.update(|s, _| s.last = last);
        // Every frame between the change and the rest is on the end, as its last row is.
        for _ in 0..6 {
            rt.frame();
            let s = rt.scroll_state("log").unwrap();
            assert!(s.at_end, "last row {last}: {s:?}");
            let r = rt.rect_of("r499").unwrap();
            assert!(
                (r.y + r.h - 200.0).abs() < 0.01 || r.y + r.h < 200.0,
                "{r:?}"
            );
            rt.advance(FRAME);
        }
        assert_eq!(rt.rect_of("r499").unwrap().h, last);
    }
    // And more rows: the end moves with them.
    rt.update(|s, _| s.count += 10);
    rt.frame();
    assert!(rt.scroll_state("log").unwrap().at_end);
    assert!(rt.rect_of("r509").is_some());
}
