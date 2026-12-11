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
    assert!(delay.is_finite() && delay > 0.0 && delay <= 86_400.0);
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
