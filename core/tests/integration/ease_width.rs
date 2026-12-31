//! An element with `ease_width` takes the width it asks for over a motion and what follows it in
//! its row moves with it; and what an eased size moves is carried there, not chased by its own
//! `animate`.

use weft_core::motion::Motion;
use weft_core::{Cx, El, Runtime, col, el, row, text};

const FRAME: f32 = 1.0 / 60.0;

struct Ui {
    /// The width the easing box asks for.
    w: f32,
    /// The height the easing box asks for.
    h: f32,
    /// Bumped by a timer of the app: the view is made again, and nothing in it changes.
    ticks: u32,
}

fn runtime(view: fn(&Ui, &Cx) -> El<Ui>) -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            w: 40.0,
            h: 40.0,
            ticks: 0,
        },
        view,
        (400.0, 400.0),
        1.0,
        false,
    );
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

#[test]
fn a_view_made_again_while_it_unfolds_still_carries_what_it_pushes() {
    let mut rt = runtime(heights);
    rt.update(|s, _| s.h = 140.0);
    rt.frame();
    for _ in 0..10 {
        rt.advance(FRAME);
        // A timer fires between the step and the frame: the view runs again.
        rt.update(|s, _| s.ticks += 1);
        rt.frame();
        let h = rect(&mut rt, "box").h;
        assert_eq!(rect(&mut rt, "below").y, h, "drawn right under the box");
    }
}

/// Steps until nothing moves, at most two seconds; true when it came to rest.
fn rests(rt: &mut Runtime<Ui>) -> bool {
    for _ in 0..120 {
        rt.advance(FRAME);
        rt.frame();
        if !rt.is_animating() {
            return true;
        }
    }
    false
}

/// A column with no width of its own around a row of content that is `w` wide.
fn content(s: &Ui, _: &Cx) -> El<Ui> {
    row().child(
        col()
            .key("box")
            .ease_width(Motion::ease(0.3))
            .child(row().child(el().w(s.w).h(10.0).shrink(0.0))),
    )
}

#[test]
fn a_column_without_a_width_eases_to_its_content_and_rests() {
    let mut rt = runtime(content);
    rt.update(|s, _| s.w = 100.0);
    assert!(rests(&mut rt));
    assert_eq!(rect(&mut rt, "box").w, 100.0);
    rt.update(|s, _| s.w = 150.0);
    rt.frame();
    rt.advance(FRAME);
    rt.frame();
    let mid = rect(&mut rt, "box").w;
    assert!(mid > 100.0 && mid < 150.0, "{mid}");
    assert!(rests(&mut rt), "it comes to rest");
    assert_eq!(rect(&mut rt, "box").w, 150.0);
}

/// A box of its own width, at most 120, in a row too narrow for it.
fn capped(s: &Ui, _: &Cx) -> El<Ui> {
    row()
        .w(200.0)
        .child(
            el().key("box")
                .w(s.w)
                .max_w(120.0)
                .h(10.0)
                .ease_width(Motion::ease(0.3)),
        )
        .child(el().w(150.0).h(10.0))
}

#[test]
fn a_width_of_its_own_under_a_cap_and_a_shrink_rests_within_them() {
    let mut rt = runtime(capped);
    assert!(rests(&mut rt));
    assert_eq!(rect(&mut rt, "box").w, 40.0);
    rt.update(|s, _| s.w = 150.0);
    assert!(rests(&mut rt), "it comes to rest");
    assert_eq!(rect(&mut rt, "box").w, 120.0);
}

/// A pane of a fixed height that eases its width, over a body that scrolls.
fn pane(s: &Ui, _: &Cx) -> El<Ui> {
    row().child(
        col()
            .key("pane")
            .w(s.w)
            .h(100.0)
            .ease_width(Motion::ease(0.3))
            .child(
                col()
                    .key("body")
                    .grow(1.0)
                    .scroll_y()
                    .child(el().w(20.0).h(400.0).shrink(0.0))
                    .child(text("end")),
            ),
    )
}

#[test]
fn a_body_that_scrolls_in_a_pane_that_eases_its_width_keeps_to_the_pane() {
    let mut rt = runtime(pane);
    assert_eq!(rect(&mut rt, "body").h, 100.0, "it scrolls, not grows");
    rt.update(|s, _| s.w = 140.0);
    rt.frame();
    rt.advance(FRAME);
    rt.frame();
    assert_eq!(rect(&mut rt, "body").h, 100.0, "and while the pane eases");
}

/// A box of its own width that would also grow, in a row with room to spare.
fn roomy(s: &Ui, _: &Cx) -> El<Ui> {
    row()
        .w(200.0)
        .child(
            el().key("box")
                .w(s.w)
                .h(10.0)
                .grow(1.0)
                .ease_width(Motion::ease(0.3)),
        )
        .child(el().w(50.0).h(10.0))
}

#[test]
fn a_width_of_its_own_that_could_grow_is_kept_and_rests() {
    let mut rt = runtime(roomy);
    rt.update(|s, _| s.w = 100.0);
    assert!(rests(&mut rt), "it comes to rest");
    assert_eq!(
        rect(&mut rt, "box").w,
        100.0,
        "the width it asks for, not the room"
    );
}

/// A column with no width of its own: a stretched bar over content that is `w` wide.
fn stretched(s: &Ui, _: &Cx) -> El<Ui> {
    row().child(
        col()
            .key("box")
            .ease_width(Motion::ease(0.3))
            .child(row().key("bar").h(4.0))
            .child(el().w(s.w).h(10.0).shrink(0.0)),
    )
}

#[test]
fn what_is_stretched_in_a_width_that_eases_fills_it_on_every_frame() {
    let mut rt = runtime(stretched);
    rt.update(|s, _| s.w = 150.0);
    rt.frame();
    for _ in 0..10 {
        rt.advance(FRAME);
        rt.frame();
        let w = rect(&mut rt, "box").w;
        assert!(w > 40.0 && w < 150.0, "{w}");
        assert_eq!(rect(&mut rt, "bar").w, w, "the bar fills the held width");
    }
    assert!(rests(&mut rt));
    assert_eq!(rect(&mut rt, "bar").w, 150.0);
}

/// A box as wide as the window, at most `w`.
fn windowed(s: &Ui, _: &Cx) -> El<Ui> {
    col().child(
        col()
            .key("box")
            .w_full()
            .max_w(s.w)
            .h(10.0)
            .ease_width(Motion::ease(0.3)),
    )
}

#[test]
fn a_window_made_narrower_while_a_width_eases_is_the_new_end() {
    let mut rt = runtime(windowed);
    rt.update(|s, _| s.w = 300.0);
    rt.frame();
    for _ in 0..3 {
        rt.advance(FRAME);
        rt.frame();
    }
    assert!(rect(&mut rt, "box").w < 200.0, "it is still on its way");
    rt.advance(FRAME);
    rt.resize((200.0, 400.0), 1.0);
    rt.frame();
    for _ in 0..120 {
        rt.advance(FRAME);
        rt.frame();
        let w = rect(&mut rt, "box").w;
        assert!(
            w <= 200.0 + 0.01,
            "it eases to the window's width, not past it: {w}"
        );
    }
    assert!(!rt.is_animating());
    assert_eq!(rect(&mut rt, "box").w, 200.0);
}

/// A box that eases both its sizes, in a pane that eases its width, and one that eases its
/// height beside it there.
fn both(s: &Ui, _: &Cx) -> El<Ui> {
    let inside = |key: &str, h: f32| {
        col()
            .key(key)
            .ease_height(Motion::ease(0.3))
            .child(el().w(20.0).h(h).shrink(0.0))
    };
    col()
        .key("pane")
        .w(s.w)
        .ease_width(Motion::ease(0.3))
        .child(inside("own", s.h).w(s.w).ease_width(Motion::ease(0.3)))
        .child(inside("around", s.h).w_full())
}

#[test]
fn a_height_goes_on_easing_while_the_width_does() {
    let mut rt = runtime(both);
    rt.update(|s, _| (s.w, s.h) = (120.0, 140.0));
    rt.frame();
    for _ in 0..8 {
        rt.advance(FRAME);
        rt.frame();
        for key in ["own", "around"] {
            let h = rect(&mut rt, key).h;
            assert!(h > 40.0 && h < 140.0, "{key} is {h} high on its way");
        }
    }
    assert!(rests(&mut rt));
    assert_eq!(rect(&mut rt, "own").h, 140.0);
    assert_eq!(rect(&mut rt, "around").h, 140.0);
}
