//! The date and time fields are typed in: digits fill a segment and move on, a separator ends
//! one early, Backspace drops a digit and then goes back, the arrows step and move (mirrored
//! right to left), a whole value pasted fills every segment, and every value stays between the
//! bounds. A DatePicker's field and its calendar stay in step both ways, at every level, and a
//! DateTimeField's calendar picks the day and keeps the time.

mod common;

use common::{alt, focused, has, key, node};
use weft::{Cx, Direction, EditCommand, El, KeyEvent, Runtime, col};
use weft_kit::{
    CalendarLabels, CalendarLevel, DateField, DateOrder, DatePicker, DatePickerModel,
    DateTimeField, DateTimeValue, DateValue, HourCycle, SegmentedModel, TimeField, TimeValue,
};

struct Ui {
    date: SegmentedModel<DateValue>,
    dp: DatePickerModel,
    time: SegmentedModel<TimeValue>,
    dt: DatePickerModel<DateTimeValue>,
    heard: Vec<DateValue>,
}

fn labels() -> CalendarLabels {
    CalendarLabels::default().calendar("Choose a date")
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
                .hour_cycle(HourCycle::H12)
                .bounds(
                    Some(TimeValue::new(8, 0, 0)),
                    Some(TimeValue::new(18, 0, 0)),
                )
                .build(cx),
        )
        .child(
            DateTimeField::new("dt", "Meeting", s.dt.value())
                .bind(&s.dt, |st: &mut Ui| &mut st.dt)
                .labels(&labels())
                .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            date: SegmentedModel::new(DateValue::new(2026, 4, 1)),
            dp: DatePickerModel::new(DateValue::new(2026, 3, 24)),
            time: SegmentedModel::new(TimeValue::new(9, 30, 0)),
            dt: DatePickerModel::new(DateTimeValue::new(
                DateValue::new(2026, 3, 20),
                TimeValue::new(14, 0, 0),
            )),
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

#[test]
fn every_value_stays_between_the_bounds() {
    let mut rt = runtime();
    focus(&mut rt, "df:seg:0");
    typed(&mut rt, "2030");
    assert_eq!(
        rt.state().date.value(),
        DateValue::new(2026, 12, 31),
        "a year past the last day is held to it"
    );
    focus(&mut rt, "df:seg:0");
    assert!(key(&mut rt, "ArrowUp"));
    rt.advance(1.0);
    assert_eq!(rt.state().date.value(), DateValue::new(2026, 12, 31));

    // The 12-hour alarm is kept from 8 AM to 6 PM.
    focus(&mut rt, "tf:hh");
    typed(&mut rt, "7");
    assert_eq!(
        rt.state().time.value(),
        TimeValue::new(8, 0, 0),
        "7:30 AM is before eight"
    );
    focus(&mut rt, "tf:ampm");
    typed(&mut rt, "p");
    assert_eq!(
        rt.state().time.value(),
        TimeValue::new(18, 0, 0),
        "8 PM is past six"
    );
    focus(&mut rt, "tf:mm");
    assert!(key(&mut rt, "ArrowUp"));
    rt.advance(1.0);
    assert_eq!(rt.state().time.value(), TimeValue::new(18, 0, 0));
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
        DateValue::new(2026, 1, 1),
        "a date before the first day is held to it"
    );

    // The picker reads its own order, day first; a whole year first is read as one.
    focus(&mut rt, "dp:seg:0");
    assert!(rt.paste_text("07/11/2027"));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.value(), DateValue::new(2027, 11, 7));
    assert!(rt.paste_text("2028-01-02"));
    rt.advance(1.0);
    assert_eq!(rt.state().dp.value(), DateValue::new(2028, 1, 2));
    assert_eq!(rt.state().heard.last(), Some(&DateValue::new(2028, 1, 2)));

    // The Paste command of a menu reads the clipboard, and is enabled in a segment.
    rt.update(|_, a| a.copy("2:45 PM"));
    focus(&mut rt, "tf:mm");
    assert!(rt.can_edit(EditCommand::Paste));
    assert!(rt.edit(EditCommand::Paste));
    rt.advance(1.0);
    assert_eq!(rt.state().time.value(), TimeValue::new(14, 45, 0));

    // A date and a time, or a date alone, which keeps the time.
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
    let day = node(&mut rt, "dp:seg:0");
    assert_eq!(day["role"], "slider");
    assert_eq!(day["value"], "12");

    // Alt+Down opens it from a segment, on the field's day; a typed date turns the open page.
    focus(&mut rt, "dp:seg:1");
    assert!(alt(&mut rt, "ArrowDown"));
    rt.advance(1.0);
    assert!(rt.state().dp.is_open());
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
    typed(&mut rt, "9");
    assert_eq!(rt.state().dt.value().date, DateValue::new(2026, 9, 11));
    press(&mut rt, "dt:trigger");
    assert_eq!(
        rt.state().dt.visible(),
        (2026, 9),
        "the calendar opens on the typed month"
    );
}
