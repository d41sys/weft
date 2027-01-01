//! The CalendarSchedule page: a week and a day of meetings on an hour grid.

use weft::{Cx, El, col, wrap_row};
use weft_kit::foundations::{Travel, switch_in};
use weft_kit::{CalendarEvent, CalendarSchedule, ScheduleDay, Segmented, Tone};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, note, say, stack};

/// The week shown: Monday 7 to Sunday 13 December 2026, today the Wednesday.
const DAYS: [(&str, &str); 7] = [
    ("Mon", "7"),
    ("Tue", "8"),
    ("Wed", "9"),
    ("Thu", "10"),
    ("Fri", "11"),
    ("Sat", "12"),
    ("Sun", "13"),
];
const TODAY: usize = 2;
const NOW: f32 = 14.25;

pub(super) fn default_events() -> Vec<CalendarEvent> {
    vec![
        CalendarEvent::new("standup-mon", 0, 9.0, 9.5, "Standup").tone(Tone::Neutral),
        CalendarEvent::new("tokens", 0, 10.0, 11.5, "Design token review")
            .detail("Studio 2")
            .tone(Tone::Accent),
        CalendarEvent::new("metal", 0, 10.5, 12.0, "Metal profiling").tone(Tone::Success),
        CalendarEvent::new("standup-tue", 1, 9.0, 9.5, "Standup").tone(Tone::Neutral),
        CalendarEvent::new("hiring", 1, 11.0, 12.0, "Hiring sync").tone(Tone::Warning),
        CalendarEvent::new("a11y", 1, 13.0, 15.0, "Accessibility audit")
            .detail("VoiceOver pass")
            .tone(Tone::Warning),
        CalendarEvent::new("standup-wed", 2, 9.0, 9.5, "Standup").tone(Tone::Neutral),
        CalendarEvent::new("rc", 2, 11.0, 12.0, "Release candidate cut").tone(Tone::Danger),
        CalendarEvent::new("lunch", 2, 12.5, 13.5, "Lunch with Mara").tone(Tone::Success),
        CalendarEvent::new("review", 2, 13.0, 14.5, "Code review")
            .detail("weft#436")
            .tone(Tone::Accent),
        CalendarEvent::new("pair", 2, 14.0, 16.0, "Layout pairing")
            .detail("Room 4")
            .tone(Tone::Warning),
        CalendarEvent::new("standup-thu", 3, 9.0, 9.5, "Standup").tone(Tone::Neutral),
        CalendarEvent::new("launch", 3, 15.0, 16.5, "v0.2 launch").tone(Tone::Success),
        CalendarEvent::new("office", 4, 16.0, 17.5, "Office hours").tone(Tone::Accent),
        CalendarEvent::new("retro", 4, 10.0, 11.0, "Retro").tone(Tone::Warning),
    ]
}

pub fn calendar_schedule(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let t = cx.theme();
    let day_view = d.schedule_view == 1;
    let all = &d.schedule_events;
    let (days, shown): (Vec<ScheduleDay>, Vec<CalendarEvent>) = if day_view {
        let (w, n) = DAYS[TODAY];
        (
            vec![ScheduleDay::new(w, n).today(true)],
            all.iter()
                .filter(|e| e.day == TODAY)
                .map(|e| CalendarEvent {
                    day: 0,
                    ..e.clone()
                })
                .collect(),
        )
    } else {
        (
            DAYS.iter()
                .enumerate()
                .map(|(i, (w, n))| ScheduleDay::new(*w, *n).today(i == TODAY))
                .collect(),
            all.clone(),
        )
    };
    let view = Segmented::new("calendar-schedule-view", "View", ["Week", "Day"])
        .selected(Some(d.schedule_view))
        .on_select(|s: &mut App, _, i| {
            let d = st(s);
            d.schedule_from = Some(d.schedule_view);
            d.schedule_view = i;
        })
        .build(cx);
    let density = Segmented::new(
        "calendar-schedule-density",
        "Hour density",
        ["Compact", "Standard", "Tall"],
    )
    .selected(Some(d.schedule_density))
    .on_select(|s: &mut App, _, i| st(s).schedule_density = i)
    .build(cx);
    let hour_h = [38.0, 52.0, 68.0][d.schedule_density.min(2)];
    let label = if day_view {
        "Wednesday 9 December"
    } else {
        "Week of 7 December"
    };
    let schedule = CalendarSchedule::new("calendar-schedule-demo", label, days, shown)
        .hours(8, 18)
        .hour_height(hour_h)
        .now(if day_view { 0 } else { TODAY }, NOW)
        .selected(d.schedule_event.clone())
        .on_select(|s: &mut App, _, id| {
            let title = st(s)
                .schedule_events
                .iter()
                .find(|e| e.id == id)
                .map_or(String::new(), |e| e.title.clone());
            st(s).schedule_event = Some(id);
            say(s, "calendar-schedule", format!("Selected {title}"));
        })
        .on_move(move |s: &mut App, _, id, new_day, new_start, new_end| {
            let target_day = if day_view { TODAY } else { new_day };
            if let Some(ev) = st(s).schedule_events.iter_mut().find(|e| e.id == id) {
                ev.day = target_day;
                ev.start = new_start;
                ev.end = new_end;
                let msg = format!(
                    "Moved {} to {} {:02}:{:02}",
                    ev.title,
                    DAYS[target_day].0,
                    (new_start * 60.0).round() as i32 / 60,
                    (new_start * 60.0).round() as i32 % 60,
                );
                say(s, "calendar-schedule", msg);
            }
        })
        .on_resize(|s: &mut App, _, id, new_start, new_end| {
            if let Some(ev) = st(s).schedule_events.iter_mut().find(|e| e.id == id) {
                ev.start = new_start;
                ev.end = new_end;
                let msg = format!("Resized {} ({:.2}h)", ev.title, new_end - new_start);
                say(s, "calendar-schedule", msg);
            }
        })
        .on_slot_press(move |s: &mut App, _, slot_day, slot_h| {
            let target_day = if day_view { TODAY } else { slot_day };
            let d = st(s);
            let n = d.schedule_next_id;
            d.schedule_next_id += 1;
            let id = format!("new-{n}");
            let end = (slot_h + 1.0).min(18.0);
            d.schedule_events.push(
                CalendarEvent::new(id.clone(), target_day, slot_h, end, format!("Meeting #{n}"))
                    .tone(Tone::Accent),
            );
            d.schedule_event = Some(id);
            say(s, "calendar-schedule", format!("Added Meeting #{n}"));
        })
        .build(cx);
    let panel = switch_in(
        format!("calendar-schedule-panel:{}", d.schedule_view),
        Travel::between(d.schedule_from, d.schedule_view),
        t,
        col().w_full().child(schedule),
    );
    DocPage::of("calendar-schedule")
        .example(
            Example::new(
                "calendar-schedule-basic",
                "A week of meetings",
                stack(
                    cx,
                    [
                        wrap_row().gap(t.spacing.s2).child(view).child(density),
                        panel,
                        note(
                            s,
                            cx,
                            "calendar-schedule",
                            "Drag events to move, drag edges to resize, or click an empty slot to add.",
                        ),
                    ],
                ),
            )
            .description(
                "Controlled hour-grid primitive (lightweight companion to the stateful Month/Week/Day/Agenda Calendar module). Drag events across hours or days, resize top/bottom edges on 15-minute snaps, or click an empty slot to schedule.",
            )
            .code(
                r#"CalendarSchedule::new("schedule", "Week of 7 December", [
    ScheduleDay::new("Mon", "7"),
    ScheduleDay::new("Wed", "9").today(true),
], [
    CalendarEvent::new("tokens", 0, 10.0, 11.5, "Design token review").detail("Studio 2"),
    CalendarEvent::new("metal", 0, 10.5, 12.0, "Metal profiling").tone(Tone::Success),
])
.hours(8, 18)
.now(1, 14.25)
.selected(s.event.clone())
.on_select(|s: &mut App, _, id| s.event = Some(id))
.build(cx)"#,
            )
            .note("When the days do not fit they scroll sideways under the hours, which stay.")
            .note("Times are written as a 24-hour clock unless `time_format` says otherwise."),
        )
        .build(s, cx)
}
