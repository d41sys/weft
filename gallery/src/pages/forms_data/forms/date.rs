//! Dates and times: DateField, DatePicker with CalendarMonth, DateRangePicker, TimeField and
//! DateTimeField. Every demo is pinned to the same "today" so the pages read the same each day.

use weft::{Cx, El};
use weft_kit::{
    CalendarLabels, CalendarLevel, CalendarMonth, DateField, DateOrder, DatePicker,
    DatePickerModel, DateRange, DateRangeModel, DateRangePicker, DateTimeField, DateTimeValue,
    DateValue, SegmentedModel, TimeField, TimeLabels, TimeValue,
};

use crate::App;
use crate::doc::{DocPage, Example, demos, readout, stack};

fn today() -> DateValue {
    DateValue::new(2026, 3, 18)
}

/// The words of the calendars on these pages: the kit has none of its own.
fn english() -> CalendarLabels {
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
        ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
    )
    .navigation("Previous month", "Next month")
    .year_navigation("Previous year", "Next year")
    .year_page_navigation("Earlier years", "Later years")
    .calendar("Calendar")
    .segment_names("Year", "Month", "Day")
    .range_names("Start date", "End date")
}

/// The words of the time fields on these pages.
fn clock() -> TimeLabels {
    TimeLabels::default()
        .segment_names("Hour", "Minute", "Second", "Period")
        .time("Time")
}

/// What the date and time pages keep.
pub struct DateState {
    pub release: SegmentedModel<DateValue>,
    pub due: SegmentedModel<DateValue>,
    pub picker: DatePickerModel,
    pub month: (i32, u8),
    pub level: CalendarLevel,
    pub day: Option<DateValue>,
    pub range: DateRange,
    pub range_model: DateRangeModel,
    pub time: SegmentedModel<TimeValue>,
    pub alarm: SegmentedModel<TimeValue>,
    pub meeting: DatePickerModel<DateTimeValue>,
    pub call: DatePickerModel<DateTimeValue>,
    pub window: SegmentedModel<DateValue>,
    pub shift: SegmentedModel<TimeValue>,
}

impl Default for DateState {
    fn default() -> DateState {
        DateState {
            release: SegmentedModel::new(DateValue::new(2026, 4, 1)),
            due: SegmentedModel::new(DateValue::new(2026, 3, 2)),
            picker: DatePickerModel::new(DateValue::new(2026, 3, 24)),
            month: (2026, 3),
            level: CalendarLevel::Days,
            day: Some(DateValue::new(2026, 3, 9)),
            range: DateRange::new(DateValue::new(2026, 3, 9), DateValue::new(2026, 3, 15)),
            range_model: DateRangeModel::new(DateRange::new(
                DateValue::new(2026, 3, 9),
                DateValue::new(2026, 3, 15),
            )),
            time: SegmentedModel::new(TimeValue::new(9, 30, 0)),
            alarm: SegmentedModel::new(TimeValue::new(18, 45, 15)),
            meeting: DatePickerModel::new(DateTimeValue::new(
                DateValue::new(2026, 3, 20),
                TimeValue::new(14, 0, 0),
            )),
            call: DatePickerModel::new(DateTimeValue::new(
                DateValue::new(2026, 3, 23),
                TimeValue::new(16, 30, 0),
            )),
            window: SegmentedModel::new(DateValue::new(2026, 3, 18)),
            shift: SegmentedModel::new(TimeValue::new(9, 0, 0)),
        }
    }
}

fn ds(s: &mut App) -> &mut DateState {
    &mut s.forms_data.forms.date
}

pub fn date_input(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.date;
    let order = |key: &str, words: &str, order: DateOrder| {
        DateField::new(key, words, st.release.value())
            .bind(&st.release, |s: &mut App| &mut ds(s).release)
            .order(order)
            .labels(&english())
            .build(cx)
    };
    let late = st.due.value() < today();
    DocPage::of("date-input")
        .example(
            Example::new(
                "date-input-basic",
                "Typed in segments",
                stack(
                    cx,
                    [
                        order("date-input-release", "Release date", DateOrder::Ymd),
                        readout(
                            cx,
                            "date-input-readout",
                            format!("Release: {}", st.release.value().to_iso()),
                        ),
                    ],
                ),
            )
            .description("Year, month and day are separate segments: type the digits and the focus moves on by itself, or step a segment with the up and down arrows.")
            .code(
                r#"// s.release: SegmentedModel<DateValue>
DateField::new("release", "Release date", s.release.value())
    .bind(&s.release, |s: &mut App| &mut s.release)
    .build(cx)"#,
            )
            .note("A month of 4 is complete at once; 1 waits for a second digit.")
            .note("A digit that makes no date (00) is refused; a day typed before its month is kept for it (31 then 03 is the 31st of March).")
            .note("Backspace drops a digit; leaving a segment keeps what its digits make.")
            .note("A separator typed after the digits (3/) ends the segment early.")
            .note("Pasting a whole date (2026-05-01, or in the field's order) fills every segment."),
        )
        .example(
            Example::new(
                "date-input-bounds",
                "Bounds",
                stack(
                    cx,
                    [
                        DateField::new("date-input-window", "Booking date", st.window.value())
                            .bind(&st.window, |s: &mut App| &mut ds(s).window)
                            .bounds(Some(today()), Some(today().add_days(90)))
                            .labels(&english())
                            .build(cx),
                        readout(
                            cx,
                            "date-input-window-readout",
                            format!("Booking: {}", st.window.value().to_iso()),
                        ),
                    ],
                ),
            )
            .description("The first and the last date the field takes: a date typed or pasted past one is kept and marked invalid, and a step stops at it.")
            .code(
                r#"DateField::new("booking", "Booking date", s.booking.value())
    .bind(&s.booking, |s: &mut App| &mut s.booking)
    .bounds(Some(today), Some(today.add_days(90)))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "date-input-validation",
                "Validation",
                stack(
                    cx,
                    [
                        DateField::new("date-input-due", "Due date", st.due.value())
                            .bind(&st.due, |s: &mut App| &mut ds(s).due)
                            .invalid(late)
                            .labels(&english())
                            .build(cx),
                        readout(
                            cx,
                            "date-input-due-readout",
                            if late {
                                format!("{} is before today, {}", st.due.value().to_iso(), today().to_iso())
                            } else {
                                format!("Due {}", st.due.value().to_iso())
                            },
                        ),
                    ],
                ),
            )
            .description("The app checks the date it is given and marks the field invalid.")
            .code(
                r#"DateField::new("due", "Due date", s.due.value())
    .bind(&s.due, |s: &mut App| &mut s.due)
    .invalid(s.due.value() < today)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "date-input-orders",
                "Orders",
                demos(cx).children([
                    order("date-input-mdy", "US order", DateOrder::Mdy),
                    order("date-input-dmy", "European order", DateOrder::Dmy),
                    DateField::new("date-input-disabled", "Disabled", st.release.value())
                        .disabled(true)
                        .labels(&english())
                        .build(cx),
                ]),
            )
            .code(
                r#"DateField::new("k", "US order", v).order(DateOrder::Mdy).build(cx);
DateField::new("k", "European order", v).order(DateOrder::Dmy).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn date_picker(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.date;
    let french = CalendarLabels::new(
        [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ],
        ["lu", "ma", "me", "je", "ve", "sa", "di"],
    )
    .navigation("Mois précédent", "Mois suivant")
    .today("Aujourd’hui");
    DocPage::of("date-picker")
        .example(
            Example::new(
                "date-picker-popover",
                "In a popover",
                stack(
                    cx,
                    [
                        DatePicker::new(
                            "date-picker-due",
                            "Due date",
                            &st.picker,
                            |s: &mut App| &mut ds(s).picker,
                        )
                        .today(today())
                        .labels(&english())
                        .bounds(Some(DateValue::new(2020, 1, 1)), Some(DateValue::new(2035, 12, 31)))
                        .build(cx),
                        readout(
                            cx,
                            "date-picker-readout",
                            format!("Due: {}", st.picker.value().to_iso()),
                        ),
                    ],
                ),
            )
            .description("A date typed in segments, with a button that opens a month. The two stay in step: a typed date turns the calendar to it, and a day picked fills the segments.")
            .code(
                r#"// s.due: DatePickerModel
DatePicker::new("due", "Due date", &s.due, |s: &mut App| &mut s.due)
    .today(today)
    .labels(&labels)
    .bounds(Some(first_day), Some(last_day))
    .build(cx)"#,
            )
            .note("Type, step, or paste a whole date into the segments, as in a DateInput.")
            .note("The button, or Alt+Down in the field, opens the calendar on the field's day.")
            .note("The title opens the months, then a page of years; picking one comes back down, and Escape goes back a level."),
        )
        .example(
            Example::new(
                "date-picker-calendar",
                "CalendarMonth on its own",
                stack(
                    cx,
                    [
                        CalendarMonth::new("date-picker-month", st.month.0, st.month.1)
                            .selected(st.day)
                            .today(Some(today()))
                            .labels(&english())
                            .bounds(Some(DateValue::new(2020, 1, 1)), Some(DateValue::new(2030, 12, 31)))
                            .level(st.level)
                            .on_select(|s: &mut App, _, d| ds(s).day = Some(d))
                            .on_navigate(|s: &mut App, _, ym| ds(s).month = ym)
                            .on_level(|s: &mut App, _, l| ds(s).level = l)
                            .build(cx),
                        readout(
                            cx,
                            "date-picker-month-readout",
                            format!(
                                "Picked: {}",
                                st.day.map_or("none".to_string(), |d| d.to_iso())
                            ),
                        ),
                    ],
                ),
            )
            .description("The month grid inside the picker, for a calendar that is always shown. Kept between two bounds: the days, months and years past them are dimmed.")
            .code(
                r#"CalendarMonth::new("month", s.year, s.month)
    .selected(s.day)
    .today(Some(today))
    .bounds(Some(first_day), Some(last_day))
    .level(s.level)
    .on_select(|s: &mut App, _, d| s.day = Some(d))
    .on_navigate(|s: &mut App, _, (y, m)| (s.year, s.month) = (y, m))
    .on_level(|s: &mut App, _, level| s.level = level)
    .build(cx)"#,
            )
            .note("The arrow keys move a cell or a row; Page Up and Page Down turn the page; Enter picks; Escape goes back a level."),
        )
        .example(
            Example::new(
                "date-picker-labels",
                "Words of another language",
                CalendarMonth::new("date-picker-fr", st.month.0, st.month.1)
                    .labels(&french)
                    .selected(st.day)
                    .today(Some(today()))
                    .level(st.level)
                    .on_select(|s: &mut App, _, d| ds(s).day = Some(d))
                    .on_navigate(|s: &mut App, _, ym| ds(s).month = ym)
                    .on_level(|s: &mut App, _, l| ds(s).level = l)
                    .build(cx),
            )
            .code(
                r#"let labels = CalendarLabels::new(["janvier", …], ["lu", "ma", …])
    .navigation("Mois précédent", "Mois suivant");
CalendarMonth::new("month", 2026, 3).labels(&labels).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn date_range_picker(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.date;
    let t = today();
    DocPage::of("date-range-picker")
        .example(
            Example::new(
                "date-range-picker-basic",
                "Typed, or picked in a month",
                stack(
                    cx,
                    [
                        DateRangePicker::new(
                            "date-range-picker-trip",
                            "Trip",
                            &st.range_model,
                            |s: &mut App| &mut ds(s).range_model,
                        )
                            .today(t)
                            .length(|n| format!("{n}d"))
                            .labels(&english())
                            .presets([
                                ("Last 7 days", DateRange::new(t.add_days(-6), t)),
                                ("Last 30 days", DateRange::new(t.add_days(-29), t)),
                                ("Next 7 days", DateRange::new(t, t.add_days(6))),
                            ])
                            .on_change(|s: &mut App, _, r| ds(s).range = r)
                            .build(cx),
                        readout(
                            cx,
                            "date-range-picker-readout",
                            format!(
                                "{} → {} ({} days)",
                                st.range.start.to_iso(),
                                st.range.end.to_iso(),
                                st.range.len_days()
                            ),
                        ),
                    ],
                ),
            )
            .description(
                "A start and an end typed in one field, or picked in the month under it: the first press starts the range and the second ends it; a preset sets one.",
            )
            .code(
                r#"// s.model: DateRangeModel
DateRangePicker::new("trip", "Trip", &s.model, |s: &mut App| &mut s.model)
    .today(today)
    .length(|n| format!("{n}d"))
    .labels(&labels)
    .presets([
        ("Last 7 days", DateRange::new(today.add_days(-6), today)),
        ("Next 7 days", DateRange::new(today, today.add_days(6))),
    ])
    .on_change(|s: &mut App, _, r| s.range = r)
    .build(cx)"#,
            )
            .note("Picks a start and an end; DatePicker picks one day.")
            .note("A range that ends before it starts is kept and marked invalid.")
            .note("Pasting two dates (2026-03-02 – 2026-03-05) fills both ends."),
        )
        .build(s, cx)
}

pub fn time_field(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.date;
    DocPage::of("time-field")
        .example(
            Example::new(
                "time-field-basic",
                "24-hour clock",
                stack(
                    cx,
                    [
                        TimeField::new("time-field-start", "Start", st.time.value())
                            .bind(&st.time, |s: &mut App| &mut ds(s).time)
                            .labels(&clock())
                            .build(cx),
                        readout(
                            cx,
                            "time-field-readout",
                            format!("Starts at {}", st.time.value()),
                        ),
                    ],
                ),
            )
            .description("Hours and minutes as segments. Type the digits, or step with the arrows; they wrap round.")
            .code(
                r#"// s.time: SegmentedModel<TimeValue>
TimeField::new("start", "Start", s.time.value())
    .bind(&s.time, |s: &mut App| &mut s.time)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "time-field-12h",
                "12-hour clock with seconds",
                TimeField::new("time-field-alarm", "Alarm", st.alarm.value())
                    .twelve_hour("AM", "PM")
                    .show_seconds(true)
                    .bind(&st.alarm, |s: &mut App| &mut ds(s).alarm)
                    .labels(&clock())
                    .build(cx),
            )
            .code(
                r#"TimeField::new("alarm", "Alarm", s.alarm.value())
    .bind(&s.alarm, |s: &mut App| &mut s.alarm)
    .twelve_hour("AM", "PM")
    .show_seconds(true)
    .build(cx)"#,
            )
            .note("The period segment shows the app's words, and flips with the arrows or their first letters.")
            .note("Pasting a whole time (2:30 PM, 14:30:15) fills every segment."),
        )
        .example(
            Example::new(
                "time-field-bounds",
                "Bounds",
                stack(
                    cx,
                    [
                        TimeField::new("time-field-shift", "Shift start", st.shift.value())
                            .bind(&st.shift, |s: &mut App| &mut ds(s).shift)
                            .bounds(Some(TimeValue::new(8, 0, 0)), Some(TimeValue::new(18, 0, 0)))
                            .labels(&clock())
                            .build(cx),
                        readout(
                            cx,
                            "time-field-shift-readout",
                            format!("Shift starts at {}", st.shift.value()),
                        ),
                    ],
                ),
            )
            .description("The earliest and the latest time the field takes: a time typed or pasted past one is kept and marked invalid, and a step stops at it.")
            .code(
                r#"TimeField::new("shift", "Shift start", s.shift.value())
    .bind(&s.shift, |s: &mut App| &mut s.shift)
    .bounds(Some(TimeValue::new(8, 0, 0)), Some(TimeValue::new(18, 0, 0)))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn date_time_field(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.date;
    DocPage::of("date-time-field")
        .example(
            Example::new(
                "date-time-field-basic",
                "Date and time",
                stack(
                    cx,
                    [
                        DateTimeField::new("date-time-field-meeting", "Meeting", st.meeting.value())
                            .bind(&st.meeting, |s: &mut App| &mut ds(s).meeting)
                            .today(today())
                            .labels(&english())
                            .time_labels(&clock())
                            .build(cx),
                        readout(
                            cx,
                            "date-time-field-readout",
                            format!("Meeting: {}", st.meeting.value()),
                        ),
                    ],
                ),
            )
            .description("A date's segments then a time's, one value for both. Typing runs on from the day into the hour; the calendar button picks the day and keeps the time.")
            .code(
                r#"// s.meeting: DatePickerModel<DateTimeValue>
DateTimeField::new("meeting", "Meeting", s.meeting.value())
    .bind(&s.meeting, |s: &mut App| &mut s.meeting)
    .today(today)
    .labels(&labels)
    .build(cx)"#,
            )
            .note("Pasting a date and a time (2026-03-20 14:00), or either alone, fills the segments."),
        )
        .example(
            Example::new(
                "date-time-field-12h",
                "12-hour clock",
                DateTimeField::new("date-time-field-12", "Call", st.call.value())
                    .twelve_hour("AM", "PM")
                    .bind(&st.call, |s: &mut App| &mut ds(s).call)
                    .labels(&english())
                    .time_labels(&clock())
                    .build(cx),
            )
            .code(r#"DateTimeField::new("call", "Call", s.call.value())
    .bind(&s.call, |s: &mut App| &mut s.call)
    .twelve_hour("AM", "PM")
    .labels(&labels)
    .build(cx)"#),
        )
        .build(s, cx)
}
