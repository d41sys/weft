//! Dates and times: DateField, DatePicker with CalendarMonth, DateRangePicker, TimeField and
//! DateTimeField. Every demo is pinned to the same "today" so the pages read the same each day.

use weft::{Cx, El};
use weft_kit::{
    CalendarLabels, CalendarMonth, DateField, DateFieldModel, DateOrder, DatePicker,
    DatePickerModel, DateRange, DateRangeModel, DateRangePicker, DateTimeField, DateTimeValue,
    DateValue, HourCycle, TimeField, TimeValue,
};

use crate::App;
use crate::doc::{DocPage, Example, demos, readout, stack};

fn today() -> DateValue {
    DateValue::new(2026, 3, 18)
}

/// What the date and time pages keep.
pub struct DateState {
    pub release: DateFieldModel,
    pub due: DateFieldModel,
    pub picker: DatePickerModel,
    pub month: (i32, u8),
    pub day: Option<DateValue>,
    pub range: DateRange,
    pub range_model: DateRangeModel,
    pub time: TimeValue,
    pub alarm: TimeValue,
    pub meeting: DateTimeValue,
}

impl Default for DateState {
    fn default() -> DateState {
        DateState {
            release: DateFieldModel::new(DateValue::new(2026, 4, 1)),
            due: DateFieldModel::new(DateValue::new(2026, 3, 2)),
            picker: DatePickerModel::new(DateValue::new(2026, 3, 24)),
            month: (2026, 3),
            day: Some(DateValue::new(2026, 3, 9)),
            range: DateRange::new(DateValue::new(2026, 3, 9), DateValue::new(2026, 3, 15)),
            range_model: DateRangeModel::new(2026, 3),
            time: TimeValue::new(9, 30, 0),
            alarm: TimeValue::new(18, 45, 15),
            meeting: DateTimeValue::new(DateValue::new(2026, 3, 20), TimeValue::new(14, 0, 0)),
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
            .build(cx)
    };
    let late = st.due.value() < today();
    DocPage::of("date-input")
        .once_ui("form-controls/dateInput")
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
                r#"// s.release: DateFieldModel
DateField::new("release", "Release date", s.release.value())
    .bind(&s.release, |s: &mut App| &mut s.release)
    .build(cx)"#,
            )
            .note("A month of 4 is complete at once; 1 waits for a second digit.")
            .note("A digit that makes no date (00) is refused; a day past the end of the month is pulled back.")
            .note("Backspace drops a digit; leaving a segment keeps what its digits make."),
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
        .once_ui("form-controls/datePicker")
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
                        .placeholder("Pick a day")
                        .today(today())
                        .build(cx)
                        .w(260.0),
                        readout(
                            cx,
                            "date-picker-readout",
                            format!(
                                "Due: {}",
                                st.picker
                                    .selected()
                                    .map_or("none".to_string(), |d| d.to_iso())
                            ),
                        ),
                    ],
                ),
            )
            .description("A field that opens a month; picking a day closes it.")
            .code(
                r#"DatePicker::new("due", "Due date", &s.due, |s: &mut App| &mut s.due)
    .placeholder("Pick a day")
    .today(today)
    .build(cx)"#,
            ),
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
                            .on_select(|s: &mut App, _, d| ds(s).day = Some(d))
                            .on_navigate(|s: &mut App, _, ym| ds(s).month = ym)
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
            .description("The month grid inside the picker, for a calendar that is always shown.")
            .code(
                r#"CalendarMonth::new("month", s.year, s.month)
    .selected(s.day)
    .today(Some(today))
    .on_select(|s: &mut App, _, d| s.day = Some(d))
    .on_navigate(|s: &mut App, _, (y, m)| (s.year, s.month) = (y, m))
    .build(cx)"#,
            )
            .note("The arrow keys move a day or a week; Page Up and Page Down move a month."),
        )
        .example(
            Example::new(
                "date-picker-labels",
                "Words of another language",
                CalendarMonth::new("date-picker-fr", 2026, 3)
                    .labels(&french)
                    .selected(st.day)
                    .today(Some(today()))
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
        .once_ui("form-controls/datePicker")
        .example(
            Example::new(
                "date-range-picker-basic",
                "Two months and presets",
                stack(
                    cx,
                    [
                        DateRangePicker::new("date-range-picker-trip", st.range)
                            .today(t)
                            .presets([
                                ("Last 7 days", DateRange::new(t.add_days(-6), t)),
                                ("Last 30 days", DateRange::new(t.add_days(-29), t)),
                                ("Next 7 days", DateRange::new(t, t.add_days(6))),
                            ])
                            .bind(&st.range_model, |s: &mut App| &mut ds(s).range_model)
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
                "The first press starts the range and the second ends it; a preset jumps to one.",
            )
            .code(
                r#"DateRangePicker::new("trip", s.range)
    .today(today)
    .presets([
        ("Last 7 days", DateRange::new(today.add_days(-6), today)),
        ("Next 7 days", DateRange::new(today, today.add_days(6))),
    ])
    .bind(&s.model, |s: &mut App| &mut s.model)
    .on_change(|s: &mut App, _, r| s.range = r)
    .build(cx)"#,
            )
            .note("Once UI 3.0 folds this into DatePicker; here it is its own part."),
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
                        TimeField::new("time-field-start", "Start", st.time)
                            .on_change(|s: &mut App, _, v| ds(s).time = v)
                            .build(cx),
                        readout(cx, "time-field-readout", format!("Starts at {}", st.time)),
                    ],
                ),
            )
            .description("Hours and minutes as segments; the arrows step them and wrap round.")
            .code(
                r#"TimeField::new("start", "Start", s.time)
    .on_change(|s: &mut App, _, v| s.time = v)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "time-field-12h",
                "12-hour clock with seconds",
                TimeField::new("time-field-alarm", "Alarm", st.alarm)
                    .hour_cycle(HourCycle::H12)
                    .show_seconds(true)
                    .on_change(|s: &mut App, _, v| ds(s).alarm = v)
                    .build(cx),
            )
            .code(
                r#"TimeField::new("alarm", "Alarm", s.alarm)
    .hour_cycle(HourCycle::H12)
    .show_seconds(true)
    .build(cx)"#,
            )
            .note("The AM/PM segment flips with the arrows, A or P."),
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
                        DateTimeField::new("date-time-field-meeting", "Meeting", st.meeting)
                            .on_change(|s: &mut App, _, v| ds(s).meeting = v)
                            .build(cx),
                        readout(cx, "date-time-field-readout", format!("Meeting: {}", st.meeting)),
                    ],
                ),
            )
            .description("A date's segments then a time's, one value for both.")
            .code(
                r#"DateTimeField::new("meeting", "Meeting", s.meeting)
    .on_change(|s: &mut App, _, v| s.meeting = v)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "date-time-field-12h",
                "12-hour clock",
                DateTimeField::new("date-time-field-12", "Meeting", st.meeting)
                    .hour_cycle(HourCycle::H12)
                    .on_change(|s: &mut App, _, v| ds(s).meeting = v)
                    .build(cx),
            )
            .code(r#"DateTimeField::new("meeting", "Meeting", s.meeting).hour_cycle(HourCycle::H12).build(cx)"#),
        )
        .build(s, cx)
}
