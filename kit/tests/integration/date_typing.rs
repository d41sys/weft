//! The date and time fields are typed in: digits of any script fill a segment and move on, a
//! separator ends one early, Backspace drops a digit and then goes back, the arrows step and
//! move (mirrored right to left), a day typed before its month is kept for it, and a whole
//! value pasted fills every segment. A value typed or pasted past the bounds is kept and shown
//! invalid; a step or a pick is held to them. A DatePicker's field and its calendar stay in step
//! both ways, at every level; a DateTimeField's calendar picks the day and keeps the time; a
//! DateRangePicker is typed in and picked in one calendar.

use crate::common;

use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
use common::{alt, focused, has, key, node};
use weft::{Cx, Direction, EditCommand, El, KeyEvent, Runtime, col};
use weft_kit::{
    CalendarLabels, CalendarLevel, DateField, DateOrder, DatePicker, DatePickerModel, DateRange,
    DateRangeModel, DateRangePicker, DateTimeField, DateTimeValue, DateValue, SegmentedModel,
    TimeField, TimeLabels, TimeValue,
};

struct Ui {
    date: SegmentedModel<DateValue>,
    dp: DatePickerModel,
    time: SegmentedModel<TimeValue>,
    clock: SegmentedModel<TimeValue>,
    dt: DatePickerModel<DateTimeValue>,
    range: DateRangeModel,
    heard: Vec<DateValue>,
}

fn labels() -> CalendarLabels {
    CalendarLabels::default()
        .calendar("Choose a date")
        .segment_names("Year", "Month", "Day")
}

fn day(y: i32, m: u8, d: u8) -> DateValue {
    DateValue::new(y, m, d)
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .size(900.0, 900.0)
        .pad(12.0)
        .gap(12.0)
        .child(
            DateField::new("df", "Start", s.date.value())
                .bind(&s.date, |st: &mut Ui| &mut st.date)
                .bounds(
                    Some(DateValue::new(2026, 1, 1)),
                    Some(DateValue::new(2026, 12, 31)),
                )
                .build(cx),
        )
        .child(
            DatePicker::new("dp", "Due", &s.dp, |st: &mut Ui| &mut st.dp)
                .order(DateOrder::Dmy)
                .labels(&labels())
                .bounds(
                    Some(DateValue::new(2020, 3, 10)),
                    Some(DateValue::new(2031, 6, 30)),
                )
                .on_change(|st: &mut Ui, _, d| st.heard.push(d))
                .build(cx),
        )
        .child(
            TimeField::new("tf", "Alarm", s.time.value())
                .bind(&s.time, |st: &mut Ui| &mut st.time)
                .twelve_hour("AM", "PM")
                .bounds(
                    Some(TimeValue::new(8, 0, 0)),
                    Some(TimeValue::new(18, 0, 0)),
                )
                .labels(&TimeLabels::default().segment_names("Hour", "Minute", "", ""))
                .build(cx),
        )
        .child(
            // Its two words start alike.
            TimeField::new("tk", "Clock", s.clock.value())
                .bind(&s.clock, |st: &mut Ui| &mut st.clock)
                .twelve_hour("\u{c624}\u{c804}", "\u{c624}\u{d6c4}")
                .build(cx),
        )
        .child(
            // No calendar name: the button takes the field's.
            DateTimeField::new("dt", "Meeting", s.dt.value())
                .bind(&s.dt, |st: &mut Ui| &mut st.dt)
                .bounds(
                    None,
                    Some(DateTimeValue::new(
                        day(2026, 6, 30),
                        TimeValue::new(12, 0, 0),
                    )),
                )
                .build(cx),
        )
        .child(
            DateRangePicker::new("dr", "Trip", &s.range, |st: &mut Ui| &mut st.range)
                .labels(&labels().range_names("Start", "End"))
                .length(|n| format!("{n}d"))
                .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            date: SegmentedModel::new(DateValue::new(2026, 4, 1)),
            dp: DatePickerModel::new(DateValue::new(2026, 3, 24)),
            time: SegmentedModel::new(TimeValue::new(9, 30, 0)),
            clock: SegmentedModel::new(TimeValue::new(9, 30, 0)),
            dt: DatePickerModel::new(DateTimeValue::new(
                DateValue::new(2026, 3, 20),
                TimeValue::new(14, 0, 0),
            )),
            range: DateRangeModel::new(DateRange::new(day(2026, 3, 2), day(2026, 3, 5))),
            heard: Vec::new(),
        },
        view,
        (900.0, 900.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

/// Types each character of `text` as a key of its own.
fn typed(rt: &mut Runtime<Ui>, text: &str) {
    for ch in text.chars() {
        rt.key_down(&KeyEvent::new(ch.to_string()));
        rt.advance(0.05);
    }
    rt.advance(1.0);
}

fn focus(rt: &mut Runtime<Ui>, k: &str) {
    assert!(rt.focus(k), "{k} takes the focus");
    rt.advance(0.1);
}

fn press(rt: &mut Runtime<Ui>, k: &str) {
    assert!(rt.press_key(k), "{k} takes the press");
    rt.advance(1.0);
}

#[test]
fn digits_fill_a_segment_and_move_on_and_a_separator_ends_one_early() {
    let mut rt = runtime();
    focus(&mut rt, "df:seg:0");
    typed(&mut rt, "2026");
    assert_eq!(
        focused(&rt),
        "df:seg:1",
        "a whole year moves on to the month"
    );
    typed(&mut rt, "7");
    assert_eq!(
        focused(&rt),
        "df:seg:2",
        "no month starts with 7 and a digit"
    );
    typed(&mut rt, "4");
    assert_eq!(rt.state().date.value(), DateValue::new(2026, 7, 4));

    focus(&mut rt, "df:seg:1");
    typed(&mut rt, "1");
    assert!(rt.state().date.is_typing(), "1 waits for a second digit");
    assert_eq!(focused(&rt), "df:seg:1");
    typed(&mut rt, "/");
    assert_eq!(focused(&rt), "df:seg:2", "the separator ends the month");
    assert_eq!(rt.state().date.value(), DateValue::new(2026, 1, 4));
    assert!(!rt.state().date.is_typing());
}

#[test]
fn backspace_drops_a_digit_then_goes_back_a_segment() {
    let mut rt = runtime();
    focus(&mut rt, "df:seg:2");
    assert!(key(&mut rt, "Backspace"));
    rt.advance(1.0);
    assert!(
        rt.state().date.is_typing(),
        "the day's one digit is dropped"
    );
    assert_eq!(focused(&rt), "df:seg:2");
    assert!(key(&mut rt, "Backspace"));
    rt.advance(1.0);
    assert_eq!(focused(&rt), "df:seg:1", "an empty segment goes back one");
    assert_eq!(
        rt.state().date.value(),
        DateValue::new(2026, 4, 1),
        "leaving an emptied segment puts the value back"
    );
}

#[test]
fn the_arrows_step_and_move_mirrored_right_to_left() {
    let mut rt = runtime();
    focus(&mut rt, "df:seg:1");
    assert!(key(&mut rt, "ArrowUp"));
    rt.advance(1.0);
    assert_eq!(rt.state().date.value(), DateValue::new(2026, 5, 1));
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "df:seg:2");

    rt.set_direction(Direction::Rtl);
    rt.advance(1.0);
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "df:seg:1", "right goes back toward the start");
    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(focused(&rt), "df:seg:2", "left goes on toward the end");
}

fn invalid(rt: &mut Runtime<Ui>, k: &str) -> bool {
    has(&node(rt, k), "invalid")
}

#[test]
fn a_value_typed_past_the_bounds_is_kept_invalid_and_a_step_is_held() {
    let mut rt = runtime();
    assert!(!invalid(&mut rt, "df"));
    focus(&mut rt, "df:seg:0");
    typed(&mut rt, "2030");
    assert_eq!(
        rt.state().date.value(),
        day(2030, 4, 1),
        "a year past the last day is kept as typed"
    );
    assert!(invalid(&mut rt, "df"), "and shown invalid");
    focus(&mut rt, "df:seg:0");
    assert!(key(&mut rt, "ArrowUp"));
    rt.advance(1.0);
    assert_eq!(rt.state().date.value(), day(2026, 12, 31), "a step is held");
    assert!(!invalid(&mut rt, "df"));

    // The 12-hour alarm is kept from 8 AM to 6 PM.
    focus(&mut rt, "tf:hh");
    typed(&mut rt, "7");
    assert_eq!(rt.state().time.value(), TimeValue::new(7, 30, 0));
    assert!(invalid(&mut rt, "tf"), "7:30 AM is before eight");
    focus(&mut rt, "tf:ampm");
    typed(&mut rt, "p");
    assert_eq!(rt.state().time.value(), TimeValue::new(19, 30, 0));
    assert!(invalid(&mut rt, "tf"), "7:30 PM is past six");
    focus(&mut rt, "tf:mm");
    assert!(key(&mut rt, "ArrowUp"));
    rt.advance(1.0);
    assert_eq!(rt.state().time.value(), TimeValue::new(18, 0, 0));
    assert!(!invalid(&mut rt, "tf"));
}

#[test]
fn a_day_typed_before_its_month_is_kept_for_it() {
    let mut rt = runtime();
    // Day first: 31 waits for March, though February is shown when it is typed.
    rt.update(|s, _| s.dp.set(day(2026, 2, 10)));
    rt.advance(1.0);
    focus(&mut rt, "dp:seg:0");
    typed(&mut rt, "31");
    assert_eq!(rt.state().dp.value(), day(2026, 2, 28));
    assert_eq!(focused(&rt), "dp:seg:1");
    typed(&mut rt, "03");
    assert_eq!(rt.state().dp.value(), day(2026, 3, 31));

    // A leap day waits for its year.
    rt.update(|s, _| s.dp.set(day(2026, 1, 1)));
    rt.advance(1.0);
    focus(&mut rt, "dp:seg:0");
    typed(&mut rt, "29");
    typed(&mut rt, "02");
    assert_eq!(rt.state().dp.value(), day(2026, 2, 28));
    typed(&mut rt, "2028");
    assert_eq!(rt.state().dp.value(), day(2028, 2, 29));

    // Leaving the field forgets it.
    focus(&mut rt, "tf:hh");
    focus(&mut rt, "dp:seg:2");
    typed(&mut rt, "2027");
    assert_eq!(rt.state().dp.value(), day(2027, 2, 28));
    focus(&mut rt, "dp:seg:2");
    typed(&mut rt, "2028");
    assert_eq!(rt.state().dp.value(), day(2028, 2, 28));
}

#[test]
fn digits_of_another_script_are_typed_and_pasted() {
    let mut rt = runtime();
    focus(&mut rt, "df:seg:0");
    typed(&mut rt, "\u{662}\u{660}\u{662}\u{666}\u{6F0}\u{6F9}");
    assert_eq!(rt.state().date.value(), day(2026, 9, 1));
    assert!(rt.paste_text("\u{662}\u{660}\u{662}\u{666}-\u{660}\u{663}-\u{660}\u{665}"));
    rt.advance(1.0);
    assert_eq!(rt.state().date.value(), day(2026, 3, 5));
}

#[test]
fn a_whole_value_pasted_fills_every_segment() {
    let mut rt = runtime();
    focus(&mut rt, "df:seg:1");
    assert!(rt.paste_text("2026-03-05"));
    rt.advance(1.0);
    assert_eq!(rt.state().date.value(), DateValue::new(2026, 3, 5));
    assert!(rt.paste_text("2026-02-30"), "the field takes the paste");
    rt.advance(1.0);
    assert_eq!(
        rt.state().date.value(),
        DateValue::new(2026, 3, 5),
        "a date that does not exist is refused"
    );
    assert!(rt.paste_text("1999-01-01"));
    rt.advance(1.0);
    assert_eq!(
        rt.state().date.value(),
        day(1999, 1, 1),
        "a date before the first day is kept"
    );
    assert!(invalid(&mut rt, "df"));

    // The picker reads its own order, day first; a whole year first is read as one.
    focus(&mut rt, "dp:seg:0");
    assert!(rt.paste_text("07/11/2027"));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.value(), DateValue::new(2027, 11, 7));
    assert!(rt.paste_text("2028-01-02"));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.value(), DateValue::new(2028, 1, 2));
    assert_eq!(rt.state().heard.last(), Some(&DateValue::new(2028, 1, 2)));
    // The calendar button is in the field: a paste there is the field's.
    focus(&mut rt, "dp:trigger");
    assert!(rt.paste_text("03/04/2029"));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.value(), day(2029, 4, 3));

    // The Paste command of a menu reads the clipboard, and is enabled in a segment.
    rt.update(|_, a| a.copy("2:45 PM"));
    focus(&mut rt, "tf:mm");
    assert!(rt.can_edit(EditCommand::Paste));
    assert!(rt.edit(EditCommand::Paste));
    rt.advance(1.0);
    assert_eq!(rt.state().time.value(), TimeValue::new(14, 45, 0));
    // The half of the day is read only right after the time: a zone is no "PM".
    assert!(rt.paste_text("2:45 Europe/Paris"));
    rt.advance(1.0);
    assert_eq!(rt.state().time.value(), TimeValue::new(2, 45, 0));
    assert!(rt.paste_text("9:05 p.m."));
    rt.advance(1.0);
    assert_eq!(rt.state().time.value(), TimeValue::new(21, 5, 0));

    // A date and a time, a date alone, which keeps the time, or a time alone.
    focus(&mut rt, "dt:time:hh");
    assert!(rt.paste_text("2026-05-06T09:15"));
    rt.advance(1.0);
    assert_eq!(
        rt.state().dt.value(),
        DateTimeValue::new(DateValue::new(2026, 5, 6), TimeValue::new(9, 15, 0))
    );
    assert!(rt.paste_text("2026-05-08"));
    rt.advance(1.0);
    assert_eq!(
        rt.state().dt.value(),
        DateTimeValue::new(DateValue::new(2026, 5, 8), TimeValue::new(9, 15, 0))
    );
    assert!(rt.paste_text("10:40"));
    rt.advance(1.0);
    assert_eq!(
        rt.state().dt.value(),
        DateTimeValue::new(DateValue::new(2026, 5, 8), TimeValue::new(10, 40, 0))
    );
}

#[test]
fn the_picker_field_and_its_calendar_stay_in_step_at_every_level() {
    let mut rt = runtime();
    // Typed while closed: the calendar opens on the typed month, the focus on its day.
    focus(&mut rt, "dp:seg:2");
    typed(&mut rt, "2029");
    assert_eq!(rt.state().dp.value(), DateValue::new(2029, 3, 24));
    press(&mut rt, "dp:trigger");
    assert!(rt.state().dp.is_open());
    assert_eq!(rt.state().dp.visible(), (2029, 3));
    assert_eq!(focused(&rt), "dp:cal:2029-03-24");
    assert!(has(&node(&mut rt, "dp:trigger"), "expanded"));
    assert_eq!(node(&mut rt, "dp:trigger")["name"], "Choose a date");

    // Up to the years and back down: a month and a year picked turn the page, not the value.
    press(&mut rt, "dp:cal:title");
    press(&mut rt, "dp:cal:title");
    assert_eq!(rt.state().dp.level(), CalendarLevel::Years);
    press(&mut rt, "dp:cal:year:2030");
    press(&mut rt, "dp:cal:month:8");
    assert_eq!(rt.state().dp.level(), CalendarLevel::Days);
    assert_eq!(rt.state().dp.value(), DateValue::new(2029, 3, 24));

    // A day picked is the field's date; the popover closes and the focus goes back.
    press(&mut rt, "dp:cal:2030-08-12");
    assert!(!rt.state().dp.is_open());
    assert_eq!(rt.state().dp.value(), DateValue::new(2030, 8, 12));
    assert_eq!(focused(&rt), "dp:trigger");
    let seg = node(&mut rt, "dp:seg:0");
    assert_eq!(seg["role"], "spin-button");
    assert_eq!(seg["name"], "Day");
    assert_eq!(seg["value"], "12");

    // Alt+Down opens it from a segment, on the field's day; a typed date turns the open page.
    focus(&mut rt, "dp:seg:1");
    assert!(alt(&mut rt, "ArrowDown"));
    rt.advance(1.0);
    assert!(rt.state().dp.is_open());
    assert_eq!(focused(&rt), "dp:cal:2030-08-12");
    // Alt+Down again, the calendar open: the focus goes back to its day.
    focus(&mut rt, "dp:seg:2");
    assert!(alt(&mut rt, "ArrowDown"));
    rt.advance(1.0);
    assert_eq!(focused(&rt), "dp:cal:2030-08-12");
    rt.update(|s, _| s.dp.set_level(CalendarLevel::Months));
    focus(&mut rt, "dp:seg:1");
    typed(&mut rt, "11");
    assert_eq!(rt.state().dp.value(), DateValue::new(2030, 11, 12));
    assert!(
        rt.state().dp.is_open(),
        "the focus in the field keeps it open"
    );
    assert_eq!(rt.state().dp.level(), CalendarLevel::Months);
    assert_eq!(
        rt.state().dp.visible(),
        (2030, 11),
        "the open page follows the typed month"
    );
}

#[test]
fn alt_down_keeps_the_digits_typed_before_it_opens() {
    let mut rt = runtime();
    focus(&mut rt, "dp:seg:1");
    typed(&mut rt, "1");
    assert!(rt.state().dp.is_typing());
    assert!(alt(&mut rt, "ArrowDown"));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.value(), day(2026, 1, 24));
    assert!(rt.state().dp.is_open());
    assert_eq!(rt.state().dp.visible(), (2026, 1));
    assert_eq!(focused(&rt), "dp:cal:2026-01-24");
}

#[test]
fn the_date_time_calendar_picks_the_day_and_keeps_the_time() {
    let mut rt = runtime();
    press(&mut rt, "dt:trigger");
    assert!(rt.state().dt.is_open());
    assert_eq!(focused(&rt), "dt:cal:2026-03-20");
    press(&mut rt, "dt:cal:title");
    press(&mut rt, "dt:cal:month:5");
    press(&mut rt, "dt:cal:2026-05-11");
    assert_eq!(
        rt.state().dt.value(),
        DateTimeValue::new(DateValue::new(2026, 5, 11), TimeValue::new(14, 0, 0))
    );
    assert!(!rt.state().dt.is_open());

    focus(&mut rt, "dt:mo");
    typed(&mut rt, "4");
    assert_eq!(rt.state().dt.value().date, DateValue::new(2026, 4, 11));
    press(&mut rt, "dt:trigger");
    assert_eq!(
        rt.state().dt.visible(),
        (2026, 4),
        "the calendar opens on the typed month"
    );
    press(&mut rt, "dt:trigger");
    focus(&mut rt, "dt:mo");
    typed(&mut rt, "9");
    assert!(
        invalid(&mut rt, "dt:date"),
        "September is past the last day"
    );
    assert_eq!(node(&mut rt, "dt:trigger")["name"], "Meeting");

    // Opened past the bounds, the calendar shows the last month it takes; a day picked is held
    // to the bounds of the whole value: the last day ends at noon.
    press(&mut rt, "dt:trigger");
    assert_eq!(rt.state().dt.visible(), (2026, 6));
    press(&mut rt, "dt:cal:2026-06-30");
    assert_eq!(
        rt.state().dt.value(),
        DateTimeValue::new(day(2026, 6, 30), TimeValue::new(12, 0, 0))
    );
}

#[test]
fn a_range_is_typed_pasted_and_picked() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "dr:end")["name"], "End");
    assert_eq!(node(&mut rt, "dr:field")["name"], "Trip");
    focus(&mut rt, "dr:end:seg:2");
    typed(&mut rt, "01");
    assert_eq!(
        rt.state().range.value(),
        DateRange {
            start: day(2026, 3, 2),
            end: day(2026, 3, 1)
        },
        "an end before the start is kept"
    );
    assert!(invalid(&mut rt, "dr:end"));
    typed(&mut rt, "\t");
    focus(&mut rt, "dr:end:seg:1");
    typed(&mut rt, "04");
    assert_eq!(rt.state().range.value().end, day(2026, 4, 1));
    assert!(!invalid(&mut rt, "dr:end"));

    focus(&mut rt, "dr:start:seg:0");
    assert!(rt.paste_text("2026-05-01 – 2026-05-09"));
    rt.advance(1.0);
    assert_eq!(
        rt.state().range.value(),
        DateRange::new(day(2026, 5, 1), day(2026, 5, 9))
    );

    // The month under the field: Alt+Down moves into it on the start; the first press starts
    // the range, the second ends it, and the focus stays in the month.
    assert!(alt(&mut rt, "ArrowDown"));
    rt.advance(1.0);
    assert_eq!(focused(&rt), "dr:cal:2026-05-01");
    press(&mut rt, "dr:cal:2026-05-20");
    assert_eq!(rt.state().range.pending(), Some(day(2026, 5, 20)));
    press(&mut rt, "dr:cal:2026-05-12");
    assert_eq!(
        rt.state().range.value(),
        DateRange::new(day(2026, 5, 12), day(2026, 5, 20))
    );
    assert_eq!(rt.state().range.pending(), None);
    assert!(focused(&rt).starts_with("dr:cal:"), "{}", focused(&rt));
}

#[test]
fn a_range_ended_in_a_later_month_stays_on_that_month_with_the_focus() {
    let mut rt = runtime();
    focus(&mut rt, "dr:cal:2026-03-10");
    assert!(key(&mut rt, "Enter"));
    rt.advance(1.0);
    assert_eq!(rt.state().range.pending(), Some(day(2026, 3, 10)));
    press(&mut rt, "dr:cal:next");
    assert_eq!(rt.state().range.visible(), (2026, 4));
    focus(&mut rt, "dr:cal:2026-04-10");
    assert!(key(&mut rt, "Enter"));
    rt.advance(1.0);
    assert_eq!(
        rt.state().range.value(),
        DateRange::new(day(2026, 3, 10), day(2026, 4, 10))
    );
    assert_eq!(
        rt.state().range.visible(),
        (2026, 4),
        "the month of the end"
    );
    assert_eq!(focused(&rt), "dr:cal:2026-04-10");
}

#[test]
fn clicking_into_the_range_keeps_a_half_picked_range() {
    let mut rt = runtime();
    press(&mut rt, "dr:cal:2026-03-20");
    let seg = rt
        .rect_of("dr:end:seg:2")
        .expect("the end's day is laid out");
    rt.press_at(seg.center().x, seg.center().y);
    rt.advance(1.0);
    assert_eq!(focused(&rt), "dr:end:seg:2");
    assert_eq!(rt.state().range.pending(), Some(day(2026, 3, 20)));
}

#[test]
fn typing_into_the_range_drops_a_half_picked_range() {
    let mut rt = runtime();
    press(&mut rt, "dr:cal:2026-03-20");
    assert_eq!(rt.state().range.pending(), Some(day(2026, 3, 20)));
    focus(&mut rt, "dr:end:seg:2");
    typed(&mut rt, "09");
    assert_eq!(rt.state().range.value().end, day(2026, 3, 9));
    assert_eq!(rt.state().range.pending(), None);
}

#[test]
fn a_range_that_ends_before_it_starts_shows_no_length() {
    let mut rt = runtime();
    assert!(rt.rect_of("dr:length").is_some());
    focus(&mut rt, "dr:end:seg:2");
    typed(&mut rt, "01");
    rt.advance(1.0);
    assert!(invalid(&mut rt, "dr:end"));
    assert!(
        rt.rect_of("dr:length").is_none(),
        "no length for an end before the start"
    );
}

#[test]
fn a_calendar_opened_on_a_value_past_the_bounds_opens_on_the_nearest_day() {
    let mut rt = runtime();
    focus(&mut rt, "dp:seg:2");
    typed(&mut rt, "2040");
    assert_eq!(rt.state().dp.value(), day(2040, 3, 24));
    assert!(alt(&mut rt, "ArrowDown"));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.visible(), (2031, 6));
    assert_eq!(focused(&rt), "dp:cal:2031-06-30");
    assert_eq!(
        rt.state().dp.value(),
        day(2040, 3, 24),
        "opening changes nothing"
    );
}

#[test]
fn a_pasted_clock_is_a_time_and_a_year_is_written_whole() {
    let mut rt = runtime();
    focus(&mut rt, "dt:yyyy");
    assert!(rt.paste_text("10:11:12"));
    rt.advance(1.0);
    assert_eq!(
        rt.state().dt.value(),
        DateTimeValue::new(day(2026, 3, 20), TimeValue::new(10, 11, 12))
    );
    focus(&mut rt, "dp:seg:0");
    assert!(rt.paste_text("24/3/26"));
    rt.advance(1.0);
    assert_eq!(
        rt.state().dp.value(),
        day(2026, 3, 24),
        "no year of the first century"
    );
}

#[test]
fn period_words_that_start_alike_flip_and_are_read_in_a_paste() {
    let mut rt = runtime();
    focus(&mut rt, "tk:ampm");
    typed(&mut rt, "\u{c624}");
    assert_eq!(rt.state().clock.value(), TimeValue::new(21, 30, 0));
    typed(&mut rt, "\u{c624}");
    assert_eq!(rt.state().clock.value(), TimeValue::new(9, 30, 0));
    assert!(rt.paste_text("2:30 \u{c624}\u{d6c4}"));
    rt.advance(1.0);
    assert_eq!(rt.state().clock.value(), TimeValue::new(14, 30, 0));
}

#[test]
fn a_value_set_by_assistive_tools_keeps_a_held_day() {
    let mut rt = runtime();
    rt.update(|s, _| s.dp.set(day(2026, 2, 10)));
    rt.advance(1.0);
    focus(&mut rt, "dp:seg:0");
    typed(&mut rt, "31");
    assert_eq!(rt.state().dp.value(), day(2026, 2, 28));
    let id = NodeId(node(&mut rt, "dp:seg:1")["id"].as_u64().unwrap());
    assert!(rt.a11y_action(ActionRequest {
        action: Action::SetValue,
        target_tree: TreeId::ROOT,
        target_node: id,
        data: Some(ActionData::NumericValue(3.0)),
    }));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.value(), day(2026, 3, 31));
}

#[test]
fn alt_down_from_the_time_opens_the_date_time_calendar() {
    let mut rt = runtime();
    focus(&mut rt, "dt:time:mm");
    assert!(alt(&mut rt, "ArrowDown"));
    rt.advance(1.0);
    assert!(rt.state().dt.is_open());
    assert_eq!(focused(&rt), "dt:cal:2026-03-20");
}
