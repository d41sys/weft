//! What runs by itself or by the focus: timers (`on_interval`), the steps of `Cx::phase`, the
//! handlers of `on_focus_change`, and where in an element a drag is.

use std::cell::Cell;

use weft_core::{Cx, DragEvent, DragPhase, El, KeyEvent, Point, Runtime, Size, col, el, row};

#[derive(Default)]
struct Ui {
    on: bool,
    ticks: u32,
    covered: f32,
    views: Cell<u32>,
    phase: Cell<u64>,
    focus_log: Vec<String>,
    drags: Vec<(DragPhase, Point, Size)>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    s.views.set(s.views.get() + 1);
    s.phase.set(cx.phase(0.1));
    let mut root = col().key("root").w(300.0).gap(8.0);
    if s.on {
        root = root.child(el().key("timer").size(10.0, 10.0).on_interval_with(
            0.5,
            |s: &mut Ui, a| {
                s.ticks += 1;
                s.covered += a.elapsed();
            },
        ));
    }
    root.child(
        row()
            .key("group")
            .gap(4.0)
            .on_focus_change_with(|s: &mut Ui, _, within| {
                s.focus_log.push(format!("group {within}"));
            })
            .child(el().key("a").size(40.0, 20.0).focusable())
            .child(el().key("b").size(40.0, 20.0).focusable()),
    )
    .child(el().key("c").size(40.0, 20.0).focusable())
    .child(
        el().key("pad")
            .size(120.0, 40.0)
            .on_drag_with(|s: &mut Ui, _, ev: DragEvent| s.drags.push((ev.phase, ev.at, ev.size))),
    )
}

fn runtime() -> Runtime<Ui> {
    Runtime::new(Ui::default(), view, (300.0, 300.0), 1.0, false)
}

#[test]
fn a_timer_runs_when_its_period_is_over_and_not_before() {
    let mut rt = runtime();
    rt.update(|s, _| s.on = true);
    rt.advance(0.3);
    assert_eq!(rt.state().ticks, 0);
    rt.advance(0.3);
    assert_eq!(rt.state().ticks, 1);
    // It ran at 0.5 s of the clock; at 0.9 s a period is not yet over.
    rt.advance(0.3);
    assert_eq!(rt.state().ticks, 1);
    rt.advance(0.2);
    assert_eq!(rt.state().ticks, 2);
}

#[test]
fn a_timer_taken_off_and_put_back_does_not_count_the_time_between() {
    fn view(on: &(bool, Vec<f32>), _: &Cx) -> El<(bool, Vec<f32>)> {
        let clock = el().key("clock").size(10.0, 10.0);
        col().child(if on.0 {
            clock.on_interval_with(1.0, |s: &mut (bool, Vec<f32>), a| s.1.push(a.elapsed()))
        } else {
            clock
        })
    }
    let mut rt = Runtime::new((true, Vec::new()), view, (100.0, 100.0), 1.0, false);
    rt.advance(0.1);
    rt.advance(0.5);
    rt.update(|s, _| s.0 = false);
    rt.advance(100.0);
    rt.update(|s, _| s.0 = true);
    rt.advance(0.1);
    assert!(rt.state().1.is_empty(), "{:?}", rt.state().1);
    rt.advance(1.0);
    assert_eq!(rt.state().1, [1.0]);
}

#[test]
fn a_timer_that_fell_behind_runs_once_and_says_how_long_it_covers() {
    let mut rt = runtime();
    rt.update(|s, _| s.on = true);
    rt.advance(0.1);
    rt.advance(5.0);
    assert_eq!(rt.state().ticks, 1);
    // Ten periods of 0.5 s went by: what a countdown takes away.
    assert!(
        (rt.state().covered - 5.0).abs() < 0.01,
        "{}",
        rt.state().covered
    );
}

#[test]
fn a_timer_is_gone_with_its_element() {
    let mut rt = runtime();
    rt.update(|s, _| s.on = true);
    rt.advance(0.6);
    assert_eq!(rt.state().ticks, 1);
    rt.update(|s, _| s.on = false);
    rt.advance(0.1);
    rt.advance(2.0);
    assert_eq!(rt.state().ticks, 1);
}

#[test]
fn a_phase_reruns_the_view_only_when_its_step_changes() {
    let mut rt = runtime();
    rt.advance(0.0);
    let start = rt.state().views.get();
    // One second at sixty frames a second: ten steps of 0.1 s, not sixty views.
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
    }
    let ran = rt.state().views.get() - start;
    assert!(
        (9..=11).contains(&ran),
        "the view ran {ran} times in a second"
    );
    assert!(rt.state().phase.get() >= 9);
}

#[test]
fn focus_change_hears_the_focus_come_in_and_go_out_but_not_move_within() {
    let mut rt = runtime();
    rt.advance(0.0);
    let tab = KeyEvent::new("Tab");
    rt.key_down(&tab);
    assert_eq!(rt.focused().unwrap().as_str(), "a");
    rt.key_down(&tab);
    assert_eq!(rt.focused().unwrap().as_str(), "b");
    rt.key_down(&tab);
    assert_eq!(rt.focused().unwrap().as_str(), "c");
    assert_eq!(rt.state().focus_log, ["group true", "group false"]);
}

#[test]
fn a_drag_says_where_in_the_element_the_pointer_is() {
    let mut rt = runtime();
    rt.advance(0.0);
    let r = rt.rect_of("pad").unwrap();
    rt.pointer_move(r.x + 30.0, r.y + 12.0);
    rt.pointer_down(r.x + 30.0, r.y + 12.0);
    rt.pointer_move(r.x + 90.0, r.y + 20.0);
    rt.pointer_up(r.x + 90.0, r.y + 20.0);
    let drags = &rt.state().drags;
    let (_, at, size) = drags
        .iter()
        .rev()
        .find(|(p, ..)| *p == DragPhase::Move)
        .expect("a move");
    assert!(
        (at.x - 90.0).abs() < 0.5 && (at.y - 20.0).abs() < 0.5,
        "{at:?}"
    );
    assert_eq!((size.w, size.h), (120.0, 40.0));
    assert_eq!(drags.last().unwrap().0, DragPhase::End);
}

#[test]
fn non_finite_and_extreme_phase_periods_keep_wake_delay_safe() {
    use weft_platform::Scene as _;

    for period in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut rt = Runtime::new(
            (period, Cell::new(0u32)),
            |s: &(f32, Cell<u32>), cx: &Cx| {
                s.1.set(s.1.get() + 1);
                assert_eq!(cx.phase(s.0), 0);
                el().size(10.0, 10.0)
            },
            (100.0, 100.0),
            1.0,
            false,
        );
        rt.advance(0.0);
        assert_eq!(
            rt.wake_delay(),
            None,
            "period {period} must not schedule a wake"
        );
        let views = rt.state().1.get();
        rt.advance(1.0);
        assert_eq!(
            rt.state().1.get(),
            views,
            "period {period} must not spin views"
        );
    }

    let mut rt = Runtime::new(
        (),
        |_: &(), cx: &Cx| {
            assert_eq!(cx.phase(f32::MAX), 0);
            el().size(10.0, 10.0)
        },
        (100.0, 100.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    let delay = rt.wake_delay().expect("clamped finite period wakes");
    assert!(delay.is_finite() && delay > 0.0 && delay <= 1.0e9);
    let _ = std::time::Duration::from_secs_f32(delay);
}

#[test]
fn non_finite_interval_and_phase_never_yield_infinite_delay() {
    use weft_platform::Scene;

    fn view(_: &u32, cx: &Cx) -> El<u32> {
        let _ = cx.phase(f32::INFINITY);
        col().child(el().key("inf").on_interval(f32::INFINITY, |s: &mut u32| {
            *s += 1;
        }))
    }
    let mut rt = Runtime::new(0u32, view, (100.0, 100.0), 1.0, false);
    rt.advance(0.0);
    assert_eq!(Scene::wake_delay(&*rt), None);
    rt.advance(10.0);
    assert_eq!(*rt.state(), 0);
    assert_eq!(Scene::wake_delay(&*rt), None);
}

#[test]
fn timer_inside_leaving_container_stops_firing_and_scheduling() {
    use weft_core::Transition;
    use weft_core::motion::Motion;
    use weft_platform::Scene;

    struct Panel {
        show: bool,
        ticks: u32,
    }

    fn view(s: &Panel, _: &Cx) -> El<Panel> {
        let mut root = col().key("root");
        if s.show {
            root = root.child(
                col()
                    .key("panel")
                    .exit(Transition::fade(Motion::ease(1.0)))
                    .child(
                        el().key("ticker")
                            .size(10.0, 10.0)
                            .on_interval(0.1, |s: &mut Panel| s.ticks += 1),
                    ),
            );
        }
        root
    }

    let mut rt = Runtime::new(
        Panel {
            show: true,
            ticks: 0,
        },
        view,
        (100.0, 100.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    assert!(Scene::wake_delay(&*rt).is_some());
    rt.advance(0.15);
    assert_eq!(rt.state().ticks, 1);

    // Unmount the parent container: it stays in the tree while exiting, but its child timer must
    // neither fire nor schedule wakeups.
    rt.update(|s, _| s.show = false);
    rt.advance(0.05);
    assert_eq!(Scene::wake_delay(&*rt), None);
    for _ in 0..5 {
        rt.advance(0.1);
    }
    assert_eq!(rt.state().ticks, 1);
    assert_eq!(Scene::wake_delay(&*rt), None);
}

/// What `Act::after` ran, in order.
#[derive(Default)]
struct Waits(Vec<&'static str>);

fn waits() -> Runtime<Waits> {
    fn view(_: &Waits, _: &Cx) -> El<Waits> {
        weft_core::col()
    }
    let mut rt = Runtime::new(Waits::default(), view, (100.0, 100.0), 1.0, false);
    rt.frame();
    rt
}

#[test]
fn after_runs_once_when_the_asking_has_stopped() {
    let mut rt = waits();
    assert_eq!(rt.timer_delay(), None);
    for _ in 0..3 {
        rt.update(|_, a| a.after("search", 0.25, |s: &mut Waits, _| s.0.push("search")));
        assert!((rt.timer_delay().unwrap() - 0.25).abs() < 1e-3);
        rt.advance(0.2);
    }
    assert!(rt.state().0.is_empty());
    rt.advance(0.06);
    assert_eq!(rt.state().0, ["search"]);
    assert_eq!(rt.timer_delay(), None);
    rt.advance(1.0);
    assert_eq!(rt.state().0, ["search"]);
}

#[test]
fn what_waits_runs_in_the_order_it_is_due_and_can_be_dropped() {
    let mut rt = waits();
    rt.update(|_, a| {
        a.after("late", 0.2, |s: &mut Waits, _| s.0.push("late"));
        a.after("early", 0.1, |s: &mut Waits, a| {
            s.0.push("early");
            // One that is due in the same step is dropped, and one of no wait is not run in it.
            a.cancel_after("dropped");
            a.after("again", 0.0, |s: &mut Waits, _| s.0.push("again"));
        });
        a.after("dropped", 0.15, |s: &mut Waits, _| s.0.push("dropped"));
    });
    rt.advance(0.5);
    assert_eq!(rt.state().0, ["early", "late"]);
    assert_eq!(rt.timer_delay(), Some(0.0));
    rt.advance(0.001);
    assert_eq!(rt.state().0, ["early", "late", "again"]);

    // A wait that is no number of seconds is none.
    rt.update(|_, a| a.after("odd", f32::NAN, |s: &mut Waits, _| s.0.push("odd")));
    rt.advance(0.001);
    assert_eq!(rt.state().0.last(), Some(&"odd"));
}

#[test]
fn time_that_went_by_before_the_asking_is_no_part_of_the_wait() {
    let mut rt = waits();
    // Another thread asks while the window sleeps, and the step that finds it is a long one.
    rt.proxy()
        .send(|_, a| a.after("save", 0.25, |s: &mut Waits, _| s.0.push("save")));
    rt.advance(5.0);
    assert!(rt.state().0.is_empty());
    rt.advance(0.2);
    assert!(rt.state().0.is_empty());
    rt.advance(0.06);
    assert_eq!(rt.state().0, ["save"]);

    // The host counts from the next frame, so one is asked for though nothing looks different.
    rt.frame();
    assert!(!rt.is_dirty());
    rt.update(|_, a| {
        a.view_unchanged();
        a.after("save", 0.25, |s: &mut Waits, _| s.0.push("again"));
    });
    assert!(rt.is_dirty());
}

#[test]
fn a_drag_from_the_press_keeps_its_handler_when_the_element_moves_or_goes() {
    // The place of the box, in steps of 10 px, and how often its drag ended.
    type Place = (i32, usize);
    fn view(s: &Place, _: &Cx) -> El<Place> {
        let (from, _) = *s;
        let pad = || {
            el().key("pad").size(60.0, 40.0).on_drag_from_press(
                move |s: &mut Place, _, ev: DragEvent| {
                    s.0 = from + (ev.dx / 10.0) as i32;
                    s.1 += usize::from(ev.phase == DragPhase::End);
                },
            )
        };
        // Under another parent from 2 on, and nowhere at 4.
        let side = |here: bool| col().children(here.then(pad));
        col()
            .child(side(from < 2).key("near"))
            .child(side((2..4).contains(&from)).key("far"))
    }
    let mut rt = Runtime::new((0, 0), view, (300.0, 300.0), 1.0, false);
    rt.frame();
    rt.pointer_down(20.0, 20.0);
    for (x, place) in [(30.0, 1), (40.0, 2), (60.0, 4), (50.0, 3), (30.0, 1)] {
        rt.pointer_move(x, 20.0);
        rt.frame();
        assert_eq!(*rt.state(), (place, 0));
    }
    rt.pointer_up(30.0, 20.0);
    assert_eq!(*rt.state(), (1, 1));
    // The next drag starts from where this one left the box.
    rt.frame();
    rt.pointer_down(20.0, 20.0);
    rt.pointer_move(30.0, 20.0);
    assert_eq!(*rt.state(), (2, 1));
}

#[test]
fn a_timer_another_thread_turns_on_does_not_count_the_time_before_it() {
    let mut rt = runtime();
    rt.frame();
    // The window slept for half a minute when the message came.
    rt.proxy().send(|s, _| s.on = true);
    rt.advance(30.0);
    assert_eq!(rt.state().ticks, 0);
    rt.advance(0.3);
    assert_eq!(rt.state().ticks, 0);
    rt.advance(0.3);
    assert_eq!(rt.state().ticks, 1);
}
