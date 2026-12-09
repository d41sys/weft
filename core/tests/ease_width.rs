//! An element with `ease_width` takes the width it asks for over a motion and what follows it in
//! its row moves with it; and what an eased size moves is carried there, not chased by its own
//! `animate`.

use weft_core::motion::Motion;
use weft_core::{Cx, El, Runtime, col, el, row};

const FRAME: f32 = 1.0 / 60.0;

struct Ui {
    /// The width the easing box asks for.
    w: f32,
    /// The height the easing box asks for.
    h: f32,
}

fn runtime(view: fn(&Ui, &Cx) -> El<Ui>) -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui { w: 40.0, h: 40.0 }, view, (400.0, 400.0), 1.0, false);
    rt.frame();
    rt
}

fn rect(rt: &mut Runtime<Ui>, key: &str) -> weft_core::Rect {
    rt.rect_of(key).unwrap_or_else(|| panic!("{key} is there"))
}

/// A box that eases its width, and a box after it in the row.
fn widths(s: &Ui, _: &Cx) -> El<Ui> {
    row()
        .child(
            row()
                .key("box")
                .w(s.w)
                .h(20.0)
                .ease_width(Motion::ease(0.3)),
        )
        .child(el().key("after").w(20.0).h(20.0).shrink(0.0))
}

#[test]
fn a_width_eases_and_what_follows_moves_with_it() {
    let mut rt = runtime(widths);
    assert_eq!(rect(&mut rt, "box").w, 40.0);
    rt.update(|s, _| s.w = 120.0);
    rt.frame();
    assert_eq!(
        rect(&mut rt, "box").w,
        40.0,
        "the frame of the change keeps it"
    );
    let mut seen = vec![40.0];
    for _ in 0..8 {
        rt.advance(FRAME);
        rt.frame();
        let w = rect(&mut rt, "box").w;
        assert_eq!(rect(&mut rt, "after").x, w, "what follows is at its end");
        seen.push(w);
    }
    assert!(seen.windows(2).all(|p| p[1] > p[0]), "{seen:?}");
    assert!(*seen.last().unwrap() < 120.0, "{seen:?}");
    for _ in 0..120 {
        rt.advance(FRAME);
        rt.frame();
    }
    assert_eq!(rect(&mut rt, "box").w, 120.0);
    assert_eq!(rect(&mut rt, "after").x, 120.0);
}

/// A box that eases its height, and under it a box whose `animate` is much slower.
fn heights(s: &Ui, _: &Cx) -> El<Ui> {
    col()
        .child(
            col()
                .key("box")
                .ease_height(Motion::ease(0.3))
                .child(el().w(20.0).h(s.h).shrink(0.0)),
        )
        .child(
            el().key("below")
                .w(20.0)
                .h(20.0)
                .shrink(0.0)
                .animate(Motion::ease(2.0)),
        )
}

#[test]
fn what_an_eased_height_pushes_is_carried_with_it_not_chased() {
    let mut rt = runtime(heights);
    rt.update(|s, _| s.h = 140.0);
    rt.frame();
    for _ in 0..10 {
        rt.advance(FRAME);
        rt.frame();
        let h = rect(&mut rt, "box").h;
        assert!(h > 40.0 && h < 140.0, "{h}");
        assert_eq!(rect(&mut rt, "below").y, h, "drawn right under the box");
    }
}
