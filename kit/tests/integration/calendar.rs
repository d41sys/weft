//! `Calendar`: switching views and periods, and moving and resizing events by dragging.

use crate::common;

use common::{node, rect};
use weft::{Cx, El, Runtime, col};
use weft_kit::{
    Calendar, CalendarEntry, CalendarLabels, CalendarModel, CalendarTime, CalendarView, DateValue,
};

struct Ui {
    cal: CalendarModel,
    changed: Vec<String>,
}

fn labels() -> CalendarLabels {
    CalendarLabels::new(
        [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ],
        ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
    )
    .navigation("Back", "Forward")
    .today("Now")
    .calendar("Plans")
    .views(["M", "W", "D", "A"])
    .no_events("Free")
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().key("root").child(
        Calendar::new("c", &labels(), &s.cal, |s: &mut Ui| &mut s.cal)
            .today(DateValue::new(2026, 3, 11))
            .size(720.0, 2000.0)
            .hour_height(40.0)
            .on_change(|s, _, id| s.changed.push(id))
            .build(cx),
    )
}

fn day() -> DateValue {
    DateValue::new(2026, 3, 11)
}

fn app(view_as: CalendarView) -> Runtime<Ui> {
    let mut cal = CalendarModel::new(
        day(),
        vec![
            CalendarEntry::new(
                "standup",
                "Standup",
                CalendarTime::new(day(), 9, 0),
                CalendarTime::new(day(), 10, 0),
            ),
            CalendarEntry::new(
                "review",
                "Review",
                CalendarTime::new(day(), 9, 30),
                CalendarTime::new(day(), 11, 0),
            ),
        ],
    );
    cal.view = view_as;
    Runtime::new(
        Ui {
            cal,
            changed: Vec::new(),
        },
        view,
        (800.0, 2200.0),
        1.0,
        false,
    )
}

fn drag(rt: &mut Runtime<Ui>, from: (f32, f32), by: (f32, f32)) {
    rt.pointer_down(from.0, from.1);
    rt.pointer_move(from.0 + by.0 / 2.0, from.1 + by.1 / 2.0);
    rt.pointer_move(from.0 + by.0, from.1 + by.1);
    rt.pointer_up(from.0 + by.0, from.1 + by.1);
}

#[test]
fn the_toolbar_steps_periods_and_switches_views_in_the_apps_words() {
    let mut rt = app(CalendarView::Month);
    assert_eq!(node(&mut rt, "c:next")["name"], "Forward");
    assert!(rt.press_key("c:next"));
    assert_eq!(rt.state().cal.anchor, DateValue::new(2026, 4, 11));
    assert!(rt.press_key("c:view:1"));
    assert_eq!(rt.state().cal.view, CalendarView::Week);
    assert!(rt.press_key("c:prev"));
    assert_eq!(rt.state().cal.anchor, DateValue::new(2026, 4, 4));
    assert!(rt.press_key("c:today"));
    assert_eq!(rt.state().cal.anchor, day());
}

#[test]
fn overlapping_events_stand_side_by_side_in_the_hour_grid() {
    let mut rt = app(CalendarView::Day);
    let a = rect(&mut rt, "c:event:standup");
    let b = rect(&mut rt, "c:event:review");
    assert!(a.x + a.w <= b.x, "{a:?} {b:?}");
    assert!(
        (b.y - a.y - 20.0).abs() < 1.0,
        "half an hour is half of 40 px"
    );
    assert!((a.h - 38.0).abs() < 1.0);
}

#[test]
fn dragging_an_event_moves_it_in_quarter_hours_and_its_edge_resizes_it() {
    let mut rt = app(CalendarView::Day);
    let a = rect(&mut rt, "c:event:standup");
    // 37 px is 55.5 minutes: it snaps to an hour.
    drag(&mut rt, (a.x + 10.0, a.y + 10.0), (0.0, 37.0));
    let e = &rt.state().cal.events[0];
    assert_eq!(
        (e.start.clock(), e.end.clock()),
        ("10:00".into(), "11:00".into())
    );

    let edge = rect(&mut rt, "c:event:standup:end");
    // Up by 45 minutes: the event keeps its least length of 15.
    drag(&mut rt, (edge.x + 10.0, edge.y + 3.0), (0.0, -30.0));
    let e = &rt.state().cal.events[0];
    assert_eq!(
        (e.start.clock(), e.end.clock()),
        ("10:00".into(), "10:15".into())
    );
    assert_eq!(rt.state().changed, ["standup", "standup"]);
}

#[test]
fn in_the_week_an_event_is_dragged_to_another_day() {
    let mut rt = app(CalendarView::Week);
    let a = rect(&mut rt, "c:event:review");
    let col_w = (720.0 - 24.0 - 48.0) / 7.0;
    drag(&mut rt, (a.x + 5.0, a.y + 5.0), (2.0 * col_w, 0.0));
    let e = &rt.state().cal.events[1];
    assert_eq!(e.start.date, DateValue::new(2026, 3, 13));
    assert_eq!(e.start.clock(), "09:30");
}

#[test]
fn in_the_month_a_slow_drag_carries_an_event_across_days_and_tells_once() {
    let mut rt = app(CalendarView::Month);
    let chip = rect(&mut rt, "c:event:standup:2026-03-11");
    let cell = rect(&mut rt, "c:day:2026-03-11");
    let (x, y) = (chip.x + chip.w / 2.0, chip.y + chip.h / 2.0);
    rt.pointer_down(x, y);
    for step in 1..=12 {
        rt.pointer_move(x + 3.0 * cell.w * step as f32 / 12.0, y);
        rt.frame();
    }
    rt.pointer_up(x + 3.0 * cell.w, y);
    assert_eq!(
        rt.state().cal.events[0].start.date,
        DateValue::new(2026, 3, 14)
    );
    assert_eq!(rt.state().changed, ["standup"]);
}

#[test]
fn the_agenda_lists_days_with_events_and_says_so_when_there_are_none() {
    let mut rt = app(CalendarView::Agenda);
    assert!(rt.rect_of("c:event:standup:2026-03-11").is_some());
    rt.update(|s, _| s.cal.events.clear());
    let _ = rt.frame();
    assert!(rt.rect_of("c:event:standup:2026-03-11").is_none());
    rt.set_a11y_active(true);
    assert!(rt.a11y_json().unwrap().to_string().contains("\"Free\""));
}

#[test]
fn today_in_the_month_reads_on_its_accent_pill_in_light_and_dark() {
    use weft::{ColorExt, Theme};
    use weft_gfx::{Cmd, Paint};

    for theme in [Theme::light(), Theme::dark()] {
        let accent = theme.colors.accent;
        let mut rt = app(CalendarView::Month);
        rt.set_theme(theme);
        let cell = rect(&mut rt, "c:day:2026-03-11");
        let within = |x: f32, y: f32| {
            x >= cell.x && y >= cell.y && x <= cell.x + cell.w && y <= cell.y + cell.h
        };
        let list = rt.frame();
        let pill = list
            .cmds
            .iter()
            .find_map(|c| match c {
                Cmd::Rect {
                    rect,
                    paint: Paint::Solid(fill),
                    ..
                } if *fill == accent && within(rect.x, rect.y) => Some(*rect),
                _ => None,
            })
            .expect("today has an accent pill");
        let ink = list
            .cmds
            .iter()
            .find_map(|c| match c {
                Cmd::Text { origin, colors, .. }
                    if origin.x >= pill.x
                        && origin.y >= pill.y - 1.0
                        && origin.x <= pill.x + pill.w
                        && origin.y <= pill.y + pill.h =>
                {
                    colors.first().copied()
                }
                _ => None,
            })
            .expect("today's number is on its pill");
        let ratio = ink.with_alpha(1.0).contrast(accent);
        assert!(ratio >= 4.5, "today's number is {ratio:.2}:1 on its pill");
    }
}
