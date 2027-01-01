//! A thing dragged on a schedule or a roadmap stays under the pointer, however many steps the drag
//! has: the app stores the new place at every step, and the view is built again from it.

use crate::common::rect;
use weft::{Cx, Direction, El, Runtime, col, el, row};
use weft_kit::{CalendarEvent, CalendarSchedule, GanttChart, GanttTask, ScheduleDay};

struct Ui {
    event: CalendarEvent,
    task: GanttTask,
    gate: GanttTask,
}

fn ui() -> Ui {
    Ui {
        event: CalendarEvent::new("e", 0, 9.0, 10.0, "Review"),
        task: GanttTask::new("t", "Build", 1.0, 3.0, 0.5),
        gate: GanttTask::milestone("m", "Gate", 2.0),
    }
}

/// An hour is 40 px.
fn schedule(s: &Ui, cx: &Cx) -> El<Ui> {
    let days = ["Mon", "Tue", "Wed"].map(|d| ScheduleDay::new(d, "7"));
    col().w_full().child(
        CalendarSchedule::new("c", "Week", days, [s.event.clone()])
            .hours(8, 18)
            .hour_height(40.0)
            .on_move(|s: &mut Ui, _, _, day, start, end| {
                (s.event.day, s.event.start, s.event.end) = (day, start, end);
            })
            .on_resize(|s: &mut Ui, _, _, start, end| {
                (s.event.start, s.event.end) = (start, end);
            })
            .build(cx),
    )
}

/// A bucket is 100 px.
fn roadmap(s: &Ui, cx: &Cx) -> El<Ui> {
    let buckets = ["1", "2", "3", "4", "5", "6", "7", "8"];
    col().w_full().child(
        GanttChart::new("g", "Plan", buckets, [s.task.clone(), s.gate.clone()])
            .bucket_width(100.0)
            .on_move(|s: &mut Ui, _, id, start, end| {
                let task = if id == "m" { &mut s.gate } else { &mut s.task };
                (task.start, task.end) = (start, end);
            })
            .on_resize(|s: &mut Ui, _, _, start, end| {
                (s.task.start, s.task.end) = (start, end);
            })
            .on_progress(|s: &mut Ui, _, _, p| s.task.progress = p)
            .build(cx),
    )
}

/// The view once its first motion is over.
fn still(view: fn(&Ui, &Cx) -> El<Ui>) -> Runtime<Ui> {
    let mut rt = Runtime::new(ui(), view, (1200.0, 700.0), 1.0, false);
    rt.frame();
    rt.advance(1.0);
    rt.frame();
    rt
}

/// `still`, laid out right to left.
fn mirrored(view: fn(&Ui, &Cx) -> El<Ui>) -> Runtime<Ui> {
    let mut rt = still(view);
    rt.set_direction(Direction::Rtl);
    rt.advance(1.0);
    rt.frame();
    rt
}

/// Drags the element `key` by `way` from a point `off` its middle, in `steps`, each of them drawn.
fn dragged(
    view: fn(&Ui, &Cx) -> El<Ui>,
    key: &str,
    off: f32,
    way: (f32, f32),
    steps: u16,
) -> Runtime<Ui> {
    dragged_in(still(view), key, off, way, steps)
}

fn dragged_in(
    mut rt: Runtime<Ui>,
    key: &str,
    off: f32,
    way: (f32, f32),
    steps: u16,
) -> Runtime<Ui> {
    let r = rect(&mut rt, key);
    let (x, y) = (r.x + r.w / 2.0 + off, r.y + r.h / 2.0);
    rt.pointer_down(x, y);
    for i in 1..=steps {
        let part = f32::from(i) / f32::from(steps);
        rt.pointer_move(x + way.0 * part, y + way.1 * part);
        rt.frame();
    }
    rt.pointer_up(x + way.0, y + way.1);
    rt.frame();
    rt
}

#[test]
fn an_event_goes_as_far_as_the_pointer() {
    for steps in [1, 10] {
        let down = dragged(schedule, "c:ev:e", 0.0, (0.0, 80.0), steps);
        let e = &down.state().event;
        assert_eq!((e.day, e.start, e.end), (0, 11.0, 12.0), "{steps} steps");

        let day = rect(&mut still(schedule), "c:ev:e").w;
        // Through the next day to the one after it, and down an hour on the way.
        let across = dragged(schedule, "c:ev:e", 0.0, (day * 2.0, 40.0), steps);
        let e = &across.state().event;
        assert_eq!((e.day, e.start, e.end), (2, 10.0, 11.0), "{steps} steps");
    }
}

/// The days go from right to left, and the event is another element under each of them.
#[test]
fn an_event_goes_through_the_days_right_to_left() {
    let day = rect(&mut mirrored(schedule), "c:ev:e").w;
    for steps in [1, 10] {
        let rt = dragged_in(mirrored(schedule), "c:ev:e", 0.0, (-day * 2.0, 0.0), steps);
        assert_eq!(rt.state().event.day, 2, "{steps} steps");
    }
}

#[test]
fn an_edge_of_an_event_goes_as_far_as_the_pointer() {
    for steps in [1, 10] {
        let top = dragged(schedule, "c:ev:e:resize-top", 0.0, (0.0, -20.0), steps);
        let e = &top.state().event;
        assert_eq!((e.start, e.end), (8.5, 10.0), "{steps} steps");
        let bottom = dragged(schedule, "c:ev:e:resize-bottom", 0.0, (0.0, 80.0), steps);
        let e = &bottom.state().event;
        assert_eq!((e.start, e.end), (9.0, 12.0), "{steps} steps");
    }
}

#[test]
fn a_task_goes_as_far_as_the_pointer() {
    for steps in [1, 10] {
        let bar = dragged(roadmap, "g:bar:t", 30.0, (200.0, 0.0), steps);
        let t = &bar.state().task;
        assert_eq!((t.start, t.end), (3.0, 5.0), "{steps} steps");
        let gate = dragged(roadmap, "g:bar:m", 0.0, (200.0, 0.0), steps);
        assert_eq!(gate.state().gate.start, 4.0, "{steps} steps");
        let start = dragged(roadmap, "g:bar:t:resize-start", 0.0, (100.0, 0.0), steps);
        let t = &start.state().task;
        assert_eq!((t.start, t.end), (2.0, 3.0), "{steps} steps");
        let end = dragged(roadmap, "g:bar:t:resize-end", 0.0, (200.0, 0.0), steps);
        let t = &end.state().task;
        assert_eq!((t.start, t.end), (1.0, 5.0), "{steps} steps");
        let knob = dragged(roadmap, "g:bar:t:progress", 0.0, (50.0, 0.0), steps);
        assert_eq!(knob.state().task.progress, 0.75, "{steps} steps");
    }
}

#[test]
fn events_side_by_side_do_not_cover_each_other() {
    fn view(_: &Vec<String>, cx: &Cx) -> El<Vec<String>> {
        let events = ["a", "b", "c"].map(|id| CalendarEvent::new(id, 0, 9.0, 12.0, id));
        col().w_full().child(
            CalendarSchedule::new("c", "Day", [ScheduleDay::new("Mon", "7")], events)
                .hours(8, 18)
                .on_select(|s: &mut Vec<String>, _, id| s.push(id))
                .build(cx),
        )
    }
    let mut rt = Runtime::new(Vec::new(), view, (600.0, 700.0), 1.0, false);
    rt.frame();
    rt.advance(1.0);
    rt.frame();
    let boxes = ["a", "b", "c"].map(|id| rect(&mut rt, &format!("c:ev:{id}")));
    for pair in boxes.windows(2) {
        let gap = pair[1].x - (pair[0].x + pair[0].w);
        assert!((gap - 2.0).abs() < 0.01, "{gap} px between {pair:?}");
        assert!((pair[0].w - pair[1].w).abs() < 0.01, "{pair:?}");
    }
    for b in boxes {
        let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
    }
    assert_eq!(*rt.state(), ["a", "b", "c"]);
}

#[test]
fn a_roadmap_beside_something_else_is_dragged_by_its_own_width() {
    fn view(s: &Ui, cx: &Cx) -> El<Ui> {
        let chart = GanttChart::new(
            "g",
            "Plan",
            ["1", "2", "3", "4"],
            [s.task.clone(), s.gate.clone()],
        )
        .on_move(|s: &mut Ui, _, _, start, _| s.gate.start = start)
        .on_resize(|s: &mut Ui, _, _, _, end| s.task.end = end)
        .on_progress(|s: &mut Ui, _, _, p| s.task.progress = p)
        .build(cx);
        row()
            .w_full()
            .child(el().w(600.0).shrink(0.0))
            .child(col().w(0.0).grow(1.0).child(chart))
    }
    let bar = rect(&mut still(view), "g:bar:t").w;
    // The bar is two buckets long.
    let bucket = bar / 2.0;
    let end = dragged(view, "g:bar:t:resize-end", 0.0, (-bucket, 0.0), 10);
    assert_eq!(end.state().task.end, 2.0);
    let gate = dragged(view, "g:bar:m", 0.0, (bucket, 0.0), 10);
    assert_eq!(gate.state().gate.start, 3.0);
    let knob = dragged(view, "g:bar:t:progress", 0.0, (bucket / 2.0, 0.0), 10);
    assert_eq!(knob.state().task.progress, 0.75);
}

#[test]
fn a_task_goes_as_far_as_the_pointer_right_to_left() {
    let drag = |key, off, x| dragged_in(mirrored(roadmap), key, off, (x, 0.0), 10);
    let t = drag("g:bar:t", -30.0, -200.0);
    assert_eq!((t.state().task.start, t.state().task.end), (3.0, 5.0));
    let t = drag("g:bar:t:resize-start", 0.0, -100.0);
    assert_eq!((t.state().task.start, t.state().task.end), (2.0, 3.0));
    let t = drag("g:bar:t:resize-end", 0.0, -200.0);
    assert_eq!((t.state().task.start, t.state().task.end), (1.0, 5.0));
    assert_eq!(drag("g:bar:m", 0.0, -200.0).state().gate.start, 4.0);
    assert_eq!(
        drag("g:bar:t:progress", 0.0, -50.0).state().task.progress,
        0.75
    );
}

/// What is dragged stays under the pointer when the page scrolls meanwhile.
#[test]
fn an_event_follows_the_page_scrolling_under_the_pointer() {
    fn page(s: &Ui, cx: &Cx) -> El<Ui> {
        let page = col()
            .child(schedule(s, cx))
            .child(el().h(900.0).shrink(0.0));
        col()
            .h(500.0)
            .key("page")
            .scroll_y()
            .child(page.shrink(0.0))
    }
    let mut rt = still(page);
    let r = rect(&mut rt, "c:ev:e");
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_move(x, y + 40.0);
    rt.frame();
    assert!(rt.scroll_by("page", 0.0, 80.0));
    rt.advance(2.0);
    rt.frame();
    rt.pointer_up(x, y + 40.0);
    rt.frame();
    assert_eq!((rt.state().event.start, rt.state().event.end), (12.0, 13.0));
}

/// A press and a release on a page that still scrolls are a click, not a drag.
#[test]
fn a_click_while_the_page_scrolls_moves_no_event() {
    fn page(s: &Ui, cx: &Cx) -> El<Ui> {
        let page = col()
            .child(schedule(s, cx))
            .child(el().h(900.0).shrink(0.0));
        col()
            .h(500.0)
            .key("page")
            .scroll_y()
            .child(page.shrink(0.0))
    }
    let mut rt = still(page);
    let r = rect(&mut rt, "c:ev:e");
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.pointer_down(x, y);
    assert!(rt.scroll_by("page", 0.0, 80.0));
    rt.advance(2.0);
    rt.frame();
    rt.pointer_move(x + 1.0, y);
    rt.pointer_up(x + 1.0, y);
    rt.frame();
    assert_eq!((rt.state().event.start, rt.state().event.end), (9.0, 10.0));
}
