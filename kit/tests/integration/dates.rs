//! The parts of `dates`: what a person sees and can do with them.

use crate::common;

use common::{focused, key};
use weft::{Cx, El, Runtime, col};
use weft_kit::{
    CalendarLabels, Clock, DatePreset, DateValue, DurationInput, DurationModel, DurationUnits,
    MonthPicker, MonthValue, Period, PeriodLabels, PeriodModel, QuarterValue, SlotGroup, TimeSlot,
    TimeSlots, TimeValue, WeekPicker, WeekStrip, WeekStripModel, WeekValue, YearInDays, YearValue,
    day_of_year, format_duration, parse_duration, week_start_of, weeks_in_year,
};

fn day(y: i32, m: u8, d: u8) -> DateValue {
    DateValue::new(y, m, d)
}

#[test]
fn periods_hold_through_leap_years_and_year_ends() {
    assert_eq!(MonthValue::new(2024, 2).last_day(), day(2024, 2, 29));
    assert_eq!(MonthValue::new(2100, 2).last_day(), day(2100, 2, 28));
    assert_eq!(MonthValue::new(2000, 2).last_day(), day(2000, 2, 29));
    assert_eq!(MonthValue::new(2026, 12).step(1), MonthValue::new(2027, 1));
    assert_eq!(MonthValue::new(2026, 1).step(-1), MonthValue::new(2025, 12));
    assert_eq!(
        QuarterValue::new(2026, 4).step(1),
        QuarterValue::new(2027, 1)
    );
    assert_eq!(QuarterValue::new(2024, 1).last_day(), day(2024, 3, 31));
    assert_eq!(YearValue::new(2024).last_day(), day(2024, 12, 31));
    assert_eq!(day_of_year(day(2024, 12, 31)), 366);
    assert_eq!(day_of_year(day(2026, 3, 1)), 60);
}

#[test]
fn iso_weeks_cross_the_year_and_some_years_have_53() {
    for (year, weeks) in [(2015, 53), (2020, 53), (2021, 52), (2024, 52), (2026, 53)] {
        assert_eq!(weeks_in_year(year), weeks, "{year}");
    }
    assert_eq!(WeekValue::of(day(2027, 1, 3)), WeekValue::new(2026, 53));
    assert_eq!(WeekValue::of(day(2027, 1, 4)), WeekValue::new(2027, 1));
    assert_eq!(WeekValue::of(day(2025, 12, 29)), WeekValue::new(2026, 1));
    assert_eq!(WeekValue::new(2026, 53).first_day(), day(2026, 12, 28));
    assert_eq!(WeekValue::new(2026, 53).step(1), WeekValue::new(2027, 1));
    assert_eq!(WeekValue::new(2027, 1).step(-1), WeekValue::new(2026, 53));
}

#[test]
fn a_week_starts_on_the_day_it_is_told_to() {
    // A Thursday.
    let new_year = day(2026, 1, 1);
    assert_eq!(week_start_of(new_year, 0), day(2025, 12, 28));
    assert_eq!(week_start_of(new_year, 1), day(2025, 12, 29));
    assert_eq!(week_start_of(new_year, 6), day(2025, 12, 27));
    assert_eq!(week_start_of(new_year, 4), new_year);
}

#[test]
fn presets_count_from_today() {
    let ends = |p: DatePreset, today| {
        let r = p.range(today, 1);
        (r.start, r.end)
    };
    assert_eq!(
        ends(DatePreset::Last(7), day(2026, 3, 2)),
        (day(2026, 2, 24), day(2026, 3, 2))
    );
    assert_eq!(
        ends(DatePreset::LastMonth, day(2024, 3, 15)),
        (day(2024, 2, 1), day(2024, 2, 29))
    );
    assert_eq!(
        ends(DatePreset::LastQuarter, day(2026, 2, 1)),
        (day(2025, 10, 1), day(2025, 12, 31))
    );
    assert_eq!(
        ends(DatePreset::Yesterday, day(2026, 1, 1)),
        (day(2025, 12, 31), day(2025, 12, 31))
    );
}

#[test]
fn a_length_is_read_the_ways_people_type_it_and_bad_words_are_not() {
    let units = DurationUnits::new("h", "m");
    for (words, minutes) in [
        ("1h 30m", 90),
        ("90m", 90),
        ("1:30", 90),
        ("1.5h", 90),
        ("1h30", 90),
        (" 45 ", 45),
        ("2H", 120),
    ] {
        assert_eq!(parse_duration(words, &units), Some(minutes), "{words}");
    }
    for bad in [
        "",
        "  ",
        "soon",
        "1:75",
        "1:",
        ":30",
        "-5",
        "30m 1h",
        "1h 2h",
        "nan",
        "inf",
        "1x",
        "99999999999999999999",
        "9999999999:00",
    ] {
        assert_eq!(parse_duration(bad, &units), None, "{bad:?}");
    }
    assert_eq!(format_duration(90, &units), "1h 30m");
    assert_eq!(format_duration(120, &units), "2h 00m");
    assert_eq!(format_duration(45, &units), "45m");
}

struct Ui {
    month: PeriodModel<MonthValue>,
    week: PeriodModel<WeekValue>,
    strip: WeekStripModel,
    slot: Option<TimeValue>,
    length: DurationModel,
    day: Option<DateValue>,
}

fn labels() -> CalendarLabels {
    CalendarLabels::new(
        [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
    )
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let periods = PeriodLabels::new(labels(), ["Q1", "Q2", "Q3", "Q4"], "Week");
    col()
        .size(900.0, 1400.0)
        .pad(12.0)
        .gap(12.0)
        .child(
            MonthPicker::new("mp", &s.month, |s: &mut Ui| &mut s.month, &periods)
                .range(true)
                .build(cx),
        )
        .child(WeekPicker::new("wp", &s.week, |s: &mut Ui| &mut s.week, &periods).build(cx))
        .child(
            WeekStrip::new("ws", "Day", &s.strip, |s: &mut Ui| &mut s.strip, &labels()).build(cx),
        )
        .child(
            TimeSlots::new(
                "ts",
                "Times",
                [SlotGroup::new(
                    "Morning",
                    [
                        TimeSlot::free(9, 0),
                        TimeSlot::taken(9, 30),
                        TimeSlot::free(10, 0),
                    ],
                )],
                "taken",
            )
            .selected(s.slot)
            .on_select(|s: &mut Ui, _, t| s.slot = Some(t))
            .build(cx),
        )
        .child(
            DurationInput::new(
                "du",
                "Length",
                &s.length,
                |s: &mut Ui| &mut s.length,
                &DurationUnits::new("h", "m"),
            )
            .invalid_words("Not a length")
            .bounds(0, 600)
            .build(cx),
        )
        .child(Clock::new("ck", "Studio", TimeValue::new(10, 9, 30)).build(cx))
        .child(
            YearInDays::new("yd", "Year", 2024, &labels())
                .selected(s.day)
                .on_change(|s: &mut Ui, _, d| s.day = Some(d))
                .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let today = day(2026, 3, 18);
    let mut rt = Runtime::new(
        Ui {
            month: PeriodModel::empty(MonthValue::of(today)),
            week: PeriodModel::empty(WeekValue::of(day(2026, 12, 15))),
            strip: WeekStripModel::new(today),
            slot: None,
            length: DurationModel::new(90),
            day: Some(day(2024, 2, 28)),
        },
        view,
        (900.0, 1400.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

fn press(rt: &mut Runtime<Ui>, k: &str) {
    assert!(rt.press_key(k), "{k} takes the press");
    rt.advance(1.0);
}

fn tap(rt: &mut Runtime<Ui>, name: &str) {
    key(rt, name);
    rt.advance(1.0);
}

#[test]
fn two_presses_make_a_range_and_the_keys_turn_the_page() {
    let mut rt = runtime();
    press(&mut rt, "mp:cell:2026-06");
    assert_eq!(rt.state().month.value(), None);
    press(&mut rt, "mp:cell:2026-02");
    let chosen = rt.state().month.value().expect("a range");
    assert_eq!(
        (chosen.start, chosen.end),
        (MonthValue::new(2026, 2), MonthValue::new(2026, 6))
    );
    assert!(rt.focus("mp:cell:2026-12"));
    tap(&mut rt, "ArrowRight");
    assert_eq!(focused(&rt), "mp:cell:2027-01");
}

#[test]
fn week_53_is_picked_like_any_other() {
    let mut rt = runtime();
    press(&mut rt, "wp:cell:2026-W53");
    let chosen = rt.state().week.value().expect("a week");
    assert_eq!(chosen.start, WeekValue::new(2026, 53));
    assert_eq!(chosen.days(), (day(2026, 12, 28), day(2027, 1, 3)));
}

#[test]
fn the_week_strip_walks_into_the_next_week() {
    let mut rt = runtime();
    assert!(rt.focus("ws:day:2026-03-18"));
    tap(&mut rt, "PageDown");
    assert_eq!(rt.state().strip.selected(), day(2026, 3, 25));
    assert_eq!(focused(&rt), "ws:day:2026-03-25");
}

#[test]
fn the_arrows_pass_over_taken_times() {
    let mut rt = runtime();
    assert!(!rt.press_key("ts:slot:0930") || rt.state().slot.is_none());
    assert!(rt.focus("ts:slot:0900"));
    tap(&mut rt, "ArrowRight");
    assert_eq!(focused(&rt), "ts:slot:1000");
    tap(&mut rt, "Enter");
    assert_eq!(rt.state().slot, Some(TimeValue::new(10, 0, 0)));
}

#[test]
fn a_length_is_stepped_typed_and_refused() {
    let mut rt = runtime();
    assert!(rt.focus("du:field"));
    tap(&mut rt, "ArrowUp");
    assert_eq!(rt.state().length.minutes(), 95);
    rt.select_all();
    assert!(rt.type_text("2h 45m"));
    tap(&mut rt, "Enter");
    assert_eq!(rt.state().length.minutes(), 165);
    rt.select_all();
    assert!(rt.type_text("later"));
    tap(&mut rt, "Enter");
    assert!(rt.state().length.is_invalid());
    assert_eq!(rt.state().length.minutes(), 165);
    assert_eq!(common::node(&mut rt, "du:error")["name"], "Not a length");
}

#[test]
fn the_clock_says_its_time_and_the_year_grid_is_walked_over_a_leap_day() {
    let mut rt = runtime();
    assert_eq!(common::node(&mut rt, "ck")["value"], "10:09");
    assert!(rt.focus("yd"));
    tap(&mut rt, "ArrowDown");
    assert_eq!(rt.state().day, Some(day(2024, 2, 29)));
    tap(&mut rt, "ArrowRight");
    assert_eq!(rt.state().day, Some(day(2024, 3, 7)));
    tap(&mut rt, "End");
    assert_eq!(rt.state().day, Some(day(2024, 12, 31)));
    tap(&mut rt, "ArrowDown");
    assert_eq!(rt.state().day, Some(day(2024, 12, 31)));
}
