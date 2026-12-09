//! What only moves what is drawn waits while it cannot be seen: a motion that repeats for ever,
//! the steps of `Cx::phased` and the timers of `on_visible_interval_with` ask for no frame while
//! their element is scrolled out of its view or cut off by what clips around it, and go on when
//! it comes back. A timer of `on_interval` does work, and runs wherever its element is.

use std::cell::Cell;

use weft_core::motion::Motion;
use weft_core::{Cx, El, Repeat, Runtime, col, el};

#[derive(Default)]
struct Ui {
    /// The breathing dot is dimmed: its forever motion plays.
    dim: bool,
    /// How far down the scroll view the moving things are.
    below: f32,
    /// What is shown: 0 a breathing dot, 1 a phased spinner, 2 timers.
    show: u8,
    /// The phased step the view was last told.
    step: Cell<u64>,
    seen_ticks: u32,
    work_ticks: u32,
}

fn thing(s: &Ui, cx: &Cx) -> El<Ui> {
    match s.show {
        0 => el()
            .key("dot")
            .size(20.0, 20.0)
            .opacity(if s.dim { 0.2 } else { 1.0 })
            .animate(Motion::linear(1.0).repeat(Repeat::Forever, true)),
        1 => {
            s.step.set(cx.phased(0.1));
            el().key("spinner").size(20.0, 20.0).phased(0.1)
        }
        _ => col()
            .child(
                el().key("seen")
                    .size(20.0, 20.0)
                    .on_visible_interval_with(0.1, |s: &mut Ui, _| s.seen_ticks += 1),
            )
            .child(
                el().key("work")
                    .size(20.0, 20.0)
                    .on_interval(0.1, |s: &mut Ui| s.work_ticks += 1),
            ),
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().key("root").size(200.0, 200.0).child(
        col()
            .key("list")
            .size(200.0, 200.0)
            .scroll_y()
            .child(el().w(10.0).h(s.below))
            .child(thing(s, cx))
            .child(el().w(10.0).h(2000.0)),
    )
}

fn runtime(show: u8, below: f32) -> Runtime<Ui> {
    let ui = Ui {
        show,
        below,
        ..Ui::default()
    };
    let mut rt = Runtime::new(ui, view, (200.0, 200.0), 1.0, false);
    rt.frame();
    rt
}

const STEP: f32 = 1.0 / 60.0;

/// Steps the window as a window does: while it asks for frames, or until its next timer.
fn frames_in(rt: &mut Runtime<Ui>, seconds: f32) -> u32 {
    let (mut t, mut n) = (0.0, 0);
    while t < seconds {
        let dt = if rt.is_animating() {
            STEP
        } else if let Some(d) = rt.timer_delay() {
            d.max(0.001)
        } else {
            break;
        };
        rt.advance(dt);
        rt.frame();
        t += dt;
        n += 1;
    }
    n
}

/// Steps until nothing moves but what moves for ever (the bars of a scroll view fade).
fn settle(rt: &mut Runtime<Ui>) {
    for _ in 0..600 {
        if !rt.is_settling() {
            return;
        }
        rt.advance(STEP);
        rt.frame();
    }
    panic!("it settles");
}

fn breathing(below: f32) -> Runtime<Ui> {
    let mut rt = runtime(0, below);
    rt.update(|s, _| s.dim = true);
    rt.frame();
    rt
}

#[test]
fn a_breathing_dot_on_screen_keeps_breathing() {
    let mut rt = breathing(50.0);
    for _ in 0..30 {
        rt.advance(STEP * 4.0);
        rt.frame();
        assert!(rt.is_animating(), "it breathes on");
    }
    assert!(
        frames_in(&mut rt, 1.0) >= 59,
        "a frame at the display's rate"
    );
}

#[test]
fn a_breathing_dot_scrolled_out_of_view_asks_for_no_frame() {
    let mut rt = breathing(1000.0);
    rt.advance(STEP);
    rt.frame();
    assert!(!rt.is_animating(), "out of sight, nothing moves");
    assert_eq!(frames_in(&mut rt, 2.0), 0, "the window sleeps");
}

#[test]
fn a_breathing_dot_that_leaves_the_view_stops_and_one_that_comes_back_goes_on() {
    let mut rt = breathing(50.0);
    rt.advance(0.5);
    rt.frame();
    assert!(rt.is_animating());
    assert!(rt.scroll_by("list", 0.0, 500.0));
    rt.frame();
    settle(&mut rt);
    assert!(!rt.is_animating(), "scrolled away, it waits");
    assert_eq!(frames_in(&mut rt, 2.0), 0);

    // Scrolled back with no frame of time in between (a wheel wakes a window that slept): the
    // frame of the scroll is enough for it to ask for the next.
    assert!(rt.scroll_by("list", 0.0, -500.0));
    rt.frame();
    assert!(rt.is_animating(), "back in sight, it breathes again");
    settle(&mut rt);
    assert!(rt.is_animating(), "and goes on breathing");
}

#[test]
fn a_breathing_dot_cut_off_by_a_clip_waits_too() {
    fn clipped(s: &Ui, cx: &Cx) -> El<Ui> {
        col().key("root").size(200.0, 200.0).child(
            col()
                .key("box")
                .size(100.0, 40.0)
                .clip()
                .child(el().w(10.0).h(60.0).shrink(0.0))
                .child(thing(s, cx)),
        )
    }
    let mut rt = Runtime::new(Ui::default(), clipped, (200.0, 200.0), 1.0, false);
    rt.frame();
    rt.update(|s, _| s.dim = true);
    rt.frame();
    rt.advance(STEP);
    rt.frame();
    assert!(!rt.is_animating(), "below the clip of its box, it waits");
}

#[test]
fn a_phased_step_out_of_view_does_not_wake_the_window_and_runs_again_in_view() {
    let rt = runtime(1, 50.0);
    assert!(
        rt.timer_delay().is_some(),
        "in view, the next step wakes it"
    );
    let mut rt = runtime(1, 1000.0);
    assert_eq!(
        rt.timer_delay(),
        None,
        "out of view, nothing wakes the window"
    );
    rt.advance(1.05);
    rt.frame();
    assert_eq!(
        rt.state().step.get(),
        0,
        "its view did not run for the steps"
    );

    assert!(rt.scroll_by("list", 0.0, 900.0));
    rt.frame();
    assert_eq!(
        rt.state().step.get(),
        10,
        "in sight, the view runs with the step of the moment"
    );
    assert!(rt.timer_delay().is_some(), "and wakes for the next");
}

#[test]
fn a_phase_no_element_says_it_draws_wakes_as_ever() {
    fn bare(s: &Ui, cx: &Cx) -> El<Ui> {
        s.step.set(cx.phased(0.1));
        col().size(10.0, 10.0)
    }
    let mut rt = Runtime::new(Ui::default(), bare, (200.0, 200.0), 1.0, false);
    rt.frame();
    assert!(rt.timer_delay().is_some());
}

#[test]
fn a_visible_interval_out_of_view_waits_and_a_working_one_runs() {
    let mut rt = runtime(2, 1000.0);
    rt.advance(0.05);
    for _ in 0..10 {
        rt.advance(0.1);
        rt.frame();
    }
    assert_eq!(
        rt.state().seen_ticks,
        0,
        "out of sight, the visual timer waits"
    );
    assert!(
        rt.state().work_ticks >= 9,
        "the one that does work runs anyway"
    );

    assert!(rt.scroll_by("list", 0.0, 900.0));
    rt.frame();
    for _ in 0..10 {
        rt.advance(0.1);
        rt.frame();
    }
    assert!(rt.state().seen_ticks >= 9, "in sight, it runs");
}
