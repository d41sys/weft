//! The pages of the kit's `dates`: choosing a month, a week, a quarter, a time slot, a time zone
//! or a length of time.

use weft::{Align, Cx, El, col, row, wrap_row};
use weft_kit::{
    CalendarLabels, Clock, ClockModel, ClockPicker, ClockPickerLabels, DatePreset, DatePresets,
    DateRange, DateRangeModel, DateTile, DateValue, DurationInput, DurationModel, DurationUnits,
    MonthPicker, MonthValue, Period, PeriodLabels, PeriodModel, QuarterPicker, QuarterValue,
    SlotGroup, Switch, TimeSlot, TimeSlots, TimeValue, TimeZone, TimeZoneModel, TimeZoneSelect,
    WeekPicker, WeekStrip, WeekStripModel, WeekValue, YearInDays, YearPicker, YearValue,
};

use crate::App;
use crate::doc::{DocPage, Example, MONTHS, WEEKDAYS, note, readout, say};

const TODAY: DateValue = DateValue {
    year: 2026,
    month: 3,
    day: 18,
};

/// The demo models of these pages.
pub struct State {
    month: PeriodModel<MonthValue>,
    month_range: PeriodModel<MonthValue>,
    quarter: PeriodModel<QuarterValue>,
    quarter_pop: PeriodModel<QuarterValue>,
    year: PeriodModel<YearValue>,
    year_pop: PeriodModel<YearValue>,
    week: PeriodModel<WeekValue>,
    week_pop: PeriodModel<WeekValue>,
    presets: DateRangeModel,
    strip: WeekStripModel,
    slot: Option<TimeValue>,
    zone: TimeZoneModel,
    length: DurationModel,
    second: u32,
    running: bool,
    alarm: ClockModel,
    alarm12: ClockModel,
    day: Option<DateValue>,
    tile: DateValue,
}

impl Default for State {
    fn default() -> Self {
        State {
            month: PeriodModel::new(MonthValue::of(TODAY)),
            month_range: PeriodModel::empty(MonthValue::of(TODAY)),
            quarter: PeriodModel::new(QuarterValue::of(TODAY)),
            quarter_pop: PeriodModel::empty(QuarterValue::of(TODAY)),
            year: PeriodModel::new(YearValue::of(TODAY)),
            year_pop: PeriodModel::empty(YearValue::of(TODAY)),
            week: PeriodModel::new(WeekValue::new(2026, 53)),
            week_pop: PeriodModel::empty(WeekValue::of(TODAY)),
            presets: DateRangeModel::new(DatePreset::Last(7).range(TODAY, 1)),
            strip: WeekStripModel::new(TODAY),
            slot: Some(TimeValue::new(10, 30, 0)),
            zone: TimeZoneModel::new("lisbon"),
            length: DurationModel::new(90),
            second: (10 * 60 + 9) * 60 + 30,
            running: false,
            alarm: ClockModel::new(TimeValue::new(9, 30, 0)),
            alarm12: ClockModel::new(TimeValue::new(16, 45, 0)),
            day: None,
            tile: TODAY,
        }
    }
}

fn calendar() -> CalendarLabels {
    CalendarLabels::new(MONTHS, WEEKDAYS)
        .navigation("Previous", "Next")
        .year_navigation("Previous year", "Next year")
        .year_page_navigation("Earlier years", "Later years")
        .calendar("Calendar")
}

fn periods() -> PeriodLabels {
    PeriodLabels::new(calendar(), ["Q1", "Q2", "Q3", "Q4"], "Week")
}

fn state(s: &mut App) -> &mut State {
    &mut s.library.dates
}

fn span(a: DateValue, b: DateValue) -> String {
    if a == b {
        a.to_iso()
    } else {
        format!("{} to {}", a.to_iso(), b.to_iso())
    }
}

fn side_by_side(items: Vec<El<App>>) -> El<App> {
    wrap_row()
        .w_full()
        .gap(24.0)
        .align(Align::Start)
        .children(items)
}

fn stack(items: Vec<El<App>>) -> El<App> {
    col().w_full().gap(12.0).align(Align::Start).children(items)
}

/// Items in a column of their own width, to stand beside another.
fn column(items: Vec<El<App>>) -> El<App> {
    col().gap(12.0).align(Align::Start).children(items)
}

macro_rules! period_page {
    ($id:literal, $s:ident, $cx:ident, $picker:ident, $inline:ident, $pop:ident, $pop_range:literal,
     $inline_range:literal, $label:literal, $placeholder:literal) => {{
        let labels = periods();
        let d = &$s.library.dates;
        let shown = |m: Option<weft_kit::PeriodRange<_>>| {
            m.map_or_else(
                || "Nothing picked".to_owned(),
                |r| {
                    let (a, b) = r.days();
                    span(a, b)
                },
            )
        };
        let inline = stack(vec![
            $picker::new(
                concat!($id, "-inline"),
                &d.$inline,
                |s: &mut App| &mut state(s).$inline,
                &labels,
            )
            .today(TODAY)
            .range($inline_range)
            .build($cx),
            readout($cx, concat!($id, "-readout"), shown(d.$inline.value())),
        ]);
        let popup = stack(vec![
            $picker::new(
                concat!($id, "-popup"),
                &d.$pop,
                |s: &mut App| &mut state(s).$pop,
                &labels,
            )
            .today(TODAY)
            .range($pop_range)
            .popup($label, $placeholder)
            .build($cx),
            readout($cx, concat!($id, "-popup-readout"), shown(d.$pop.value())),
        ]);
        DocPage::of($id)
            .example(
                Example::new(
                    concat!($id, "-inline-card"),
                    "Inline",
                    inline,
                )
                .description("The arrows walk the cells and turn the page past its edge."),
            )
            .example(
                Example::new(concat!($id, "-popup-card"), "In a popover", popup).code(concat!(
                    stringify!($picker),
                    "::new(\"period\", &s.period, |s| &mut s.period, &labels)\n    .popup(\"Period\", \"Choose\")\n    .range(true)\n    .build(cx)"
                )),
            )
    }};
}

fn months(s: &App, cx: &Cx) -> DocPage {
    period_page!(
        "month-picker",
        s,
        cx,
        MonthPicker,
        month,
        month_range,
        true,
        false,
        "Billing months",
        "Choose months"
    )
}

fn quarters(s: &App, cx: &Cx) -> DocPage {
    period_page!(
        "quarter-picker",
        s,
        cx,
        QuarterPicker,
        quarter,
        quarter_pop,
        false,
        false,
        "Quarter",
        "Choose a quarter"
    )
}

fn years(s: &App, cx: &Cx) -> DocPage {
    period_page!(
        "year-picker",
        s,
        cx,
        YearPicker,
        year,
        year_pop,
        true,
        false,
        "Years",
        "Choose years"
    )
}

fn weeks(s: &App, cx: &Cx) -> DocPage {
    period_page!(
        "week-picker",
        s,
        cx,
        WeekPicker,
        week,
        week_pop,
        true,
        false,
        "Sprint weeks",
        "Choose weeks"
    )
}

fn presets(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.dates;
    let value = d.presets.value();
    let demo = stack(vec![
        DatePresets::new(
            "presets",
            "Report range",
            &d.presets,
            |s: &mut App| &mut state(s).presets,
            TODAY,
            &calendar(),
        )
        .preset(DatePreset::Today, "Today")
        .preset(DatePreset::Yesterday, "Yesterday")
        .preset(DatePreset::Last(7), "Last 7 days")
        .preset(DatePreset::Last(30), "Last 30 days")
        .preset(DatePreset::ThisMonth, "This month")
        .preset(DatePreset::LastMonth, "Last month")
        .preset(DatePreset::ThisQuarter, "This quarter")
        .preset(DatePreset::ThisYear, "This year")
        .build(cx),
        readout(cx, "presets-readout", span(value.start, value.end)),
    ]);
    DocPage::of("date-presets").example(
        Example::new("presets-card", "Ranges from today", demo)
            .description("A name picks its days; two presses in the calendar make your own.")
            .code("DatePresets::new(\"range\", \"Range\", &s.range, |s| &mut s.range, today, &labels)\n    .preset(DatePreset::Last(7), \"Last 7 days\")\n    .build(cx)"),
    )
}

fn strip(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.dates;
    let demo = col()
        .w_full()
        .max_w(380.0)
        .gap(12.0)
        .child(
            WeekStrip::new(
                "strip",
                "Agenda day",
                &d.strip,
                |s: &mut App| &mut state(s).strip,
                &calendar(),
            )
            .today(TODAY)
            .marked([TODAY.add_days(1), TODAY.add_days(3), TODAY.add_days(9)])
            .build(cx),
        )
        .child(readout(cx, "strip-readout", d.strip.selected().to_iso()));
    DocPage::of("week-strip").example(
        Example::new("strip-card", "A week at a time", demo)
            .description("Dots mark days with something on them. Page Down is a week on.")
            .code("WeekStrip::new(\"agenda\", \"Day\", &s.strip, |s| &mut s.strip, &labels)\n    .today(today)\n    .marked(days)\n    .build(cx)"),
    )
}

fn slots(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.dates;
    let groups = [
        SlotGroup::new(
            "Morning",
            [
                TimeSlot::taken(9, 0),
                TimeSlot::free(9, 30),
                TimeSlot::free(10, 0),
                TimeSlot::free(10, 30),
                TimeSlot::taken(11, 0),
                TimeSlot::free(11, 30),
            ],
        ),
        SlotGroup::new(
            "Afternoon",
            [
                TimeSlot::free(13, 0),
                TimeSlot::taken(13, 30),
                TimeSlot::taken(14, 0),
                TimeSlot::free(14, 30),
                TimeSlot::free(15, 0),
                TimeSlot::free(16, 30),
            ],
        ),
    ];
    let demo = col()
        .w_full()
        .max_w(360.0)
        .gap(12.0)
        .child(
            TimeSlots::new("slots", "Free times", groups, "taken")
                .length("30 minute call")
                .zone("Times in Lisbon (UTC+00:00)")
                .selected(d.slot)
                .on_select(|s: &mut App, _, v| state(s).slot = Some(v))
                .build(cx),
        )
        .child(readout(
            cx,
            "slots-readout",
            d.slot.map_or_else(
                || "No time".to_owned(),
                |v| format!("{:02}:{:02}", v.hour, v.minute),
            ),
        ));
    DocPage::of("time-slots").example(
        Example::new("slots-card", "Book a call", demo)
            .description("Taken times are struck out and the arrows pass over them.")
            .code("TimeSlots::new(\"slots\", \"Free times\", groups, \"taken\")\n    .length(\"30 minute call\")\n    .selected(s.slot)\n    .on_select(|s, _, time| s.slot = Some(time))\n    .build(cx)"),
    )
}

fn zones() -> Vec<TimeZone> {
    [
        ("honolulu", "Honolulu", "Hawaii time", -600),
        ("vancouver", "Vancouver", "Pacific time", -420),
        ("chicago", "Chicago", "Central time", -300),
        ("halifax", "Halifax", "Atlantic time", -180),
        ("lisbon", "Lisbon", "Western European time", 0),
        ("berlin", "Berlin", "Central European time", 60),
        ("cairo", "Cairo", "Eastern European time", 120),
        ("nairobi", "Nairobi", "East Africa time", 180),
        ("delhi", "Delhi", "India time", 330),
        ("kathmandu", "Kathmandu", "Nepal time", 345),
        ("hanoi", "Hanoi", "Indochina time", 420),
        ("tokyo", "Tokyo", "Japan time", 540),
        ("auckland", "Auckland", "New Zealand time", 780),
    ]
    .map(|(id, city, name, off)| TimeZone::new(id, city, name, off))
    .to_vec()
}

fn zone(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.dates;
    let demo = col()
        .w_full()
        .max_w(320.0)
        .gap(12.0)
        .child(
            TimeZoneSelect::new(
                "zone",
                "Time zone",
                zones(),
                &d.zone,
                |s: &mut App| &mut state(s).zone,
                TimeValue::new(14, 5, 0),
                ("Search city or offset", "No zone matches"),
            )
            .placeholder("Choose a zone")
            .build(cx),
        )
        .child(readout(
            cx,
            "zone-readout",
            d.zone.value().unwrap_or("none").to_owned(),
        ));
    DocPage::of("time-zone-select").example(
        Example::new("zone-card", "Search by city or offset", demo)
            .description("Try “tok”, “+7” or “utc+5:45”.")
            .code("TimeZoneSelect::new(\"zone\", \"Time zone\", zones, &s.zone, |s| &mut s.zone, utc_now,\n    (\"Search city or offset\", \"No zone matches\"))\n    .build(cx)"),
    )
}

fn duration(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.dates;
    let units = DurationUnits::new("h", "m");
    let demo = col()
        .w(220.0)
        .gap(8.0)
        .child(
            DurationInput::new(
                "length",
                "Meeting length",
                &d.length,
                |s: &mut App| &mut state(s).length,
                &units,
            )
            .invalid_words("Write it like 1h 30m, 90m or 1:30")
            .bounds(0, 24 * 60)
            .build(cx),
        )
        .child(readout(
            cx,
            "length-readout",
            format!("{} minutes", d.length.minutes()),
        ));
    DocPage::of("duration-input").example(
        Example::new("length-card", "Typed or stepped", demo)
            .description("Up and Down step the hours or the minutes, whichever holds the caret.")
            .code("DurationInput::new(\"length\", \"Length\", &s.length, |s| &mut s.length,\n    &DurationUnits::new(\"h\", \"m\"))\n    .invalid_words(\"Write it like 1h 30m\")\n    .build(cx)"),
    )
}

fn clocks(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.dates;
    let at = d.second % 86_400;
    let time = TimeValue::new((at / 3600) as u8, (at % 3600 / 60) as u8, (at % 60) as u8);
    let mut demo = col().w_full().gap(16.0).child(side_by_side(vec![
        Clock::new("clock-large", "Studio time", time)
            .size(180.0)
            .build(cx),
        Clock::new("clock-smooth", "Smooth time", time)
            .size(128.0)
            .smooth(true)
            .build(cx),
        Clock::new("clock-small", "Small time", time)
            .size(64.0)
            .seconds(false)
            .build(cx),
    ]));
    if d.running {
        demo = demo.on_visible_interval_with(1.0, |s: &mut App, _| state(s).second += 1);
    }
    demo = demo.child(
        row()
            .gap(12.0)
            .align(Align::Center)
            .child(
                Switch::new("clock-run", "Run the clock")
                    .on(d.running)
                    .on_change(|s: &mut App, _, on| state(s).running = on)
                    .build(cx),
            )
            .child(readout(
                cx,
                "clock-readout",
                format!("{:02}:{:02}:{:02}", time.hour, time.minute, time.second),
            )),
    );
    DocPage::of("clock").example(
        Example::new("clock-card", "Faces and sizes", demo)
            .description("The app sets the time; the hands tick or glide to it.")
            .code("Clock::new(\"clock\", \"Time\", now).size(180.0).smooth(true).build(cx)"),
    )
}

fn clock_picker(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.dates;
    let labels = ClockPickerLabels::new("Hour", "Minute");
    let words = |t: TimeValue| format!("{:02}:{:02}", t.hour, t.minute);
    let full = column(vec![
        ClockPicker::new(
            "alarm",
            "Alarm",
            &d.alarm,
            |s: &mut App| &mut state(s).alarm,
            &labels,
        )
        .build(cx),
        readout(cx, "alarm-readout", words(d.alarm.time())),
    ]);
    let half = column(vec![
        ClockPicker::new(
            "pickup",
            "Pick up time",
            &d.alarm12,
            |s: &mut App| &mut state(s).alarm12,
            &labels,
        )
        .twelve_hour("AM", "PM")
        .minute_step(5)
        .build(cx),
        readout(cx, "pickup-readout", words(d.alarm12.time())),
    ]);
    DocPage::of("clock-picker").example(
        Example::new("clock-picker-card", "Hour, then minute", side_by_side(vec![full, half]))
            .description("Press or drag on the dial. The arrows step the part being chosen.")
            .code("ClockPicker::new(\"alarm\", \"Alarm\", &s.alarm, |s| &mut s.alarm, &labels)\n    .twelve_hour(\"AM\", \"PM\")\n    .build(cx)"),
    )
}

fn year_days(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.dates;
    let jan = DateValue::new(2026, 1, 1);
    let counts = (0..365).map(|i| {
        let day = jan.add_days(i);
        let busy = (i * 7 + i / 3) % 11;
        let rest = u32::from(day.weekday().is_multiple_of(6));
        (day, (busy as u32).saturating_sub(4 + rest * 4))
    });
    let demo = stack(vec![
        YearInDays::new("year", "Commits in 2026", 2026, &calendar())
            .counts(counts)
            .today(TODAY)
            .selected(d.day)
            .scale("Less", "More")
            .day_words(|day, n| {
                format!(
                    "{n} commits on {} {}",
                    MONTHS[usize::from(day.month - 1)],
                    day.day
                )
            })
            .on_change(|s: &mut App, _, day| {
                state(s).day = Some(day);
                say(s, "year", format!("Chose {}", day.to_iso()));
            })
            .build(cx),
        note(s, cx, "year", "Press a day"),
    ]);
    let last = DateRange::new(TODAY.add_days(-119), TODAY);
    let recent = YearInDays::new("year-span", "Reviews in 120 days", 2026, &calendar())
        .span(last)
        .counts((0..120).map(|i| (last.start.add_days(i), (i * 5 % 9) as u32)))
        .thresholds([1, 3, 5, 7])
        .scale("0", "7 or more")
        .build(cx);
    DocPage::of("year-in-days").example(
        Example::new("year-card", "A year of activity", demo)
            .description("One tab stop: Up and Down move a day, Left and Right a week.")
            .code("YearInDays::new(\"year\", \"Commits\", 2026, &labels)\n    .counts(counts)\n    .week_start(1)\n    .on_change(|s, _, day| s.day = Some(day))\n    .build(cx)"),
    )
    .example(
        Example::new("year-span-card", "The last 120 days, on a fixed scale", recent)
            .description("span shows any days in place of a year; thresholds are the least count of each shade.")
            .code("YearInDays::new(\"reviews\", \"Reviews\", 2026, &labels)\n    .span(DateRange::new(today.add_days(-119), today))\n    .counts(counts)\n    .thresholds([1, 3, 5, 7])\n    .build(cx)"),
    )
}

fn tiles(s: &App, cx: &Cx) -> DocPage {
    let d = &s.library.dates;
    let labels = calendar();
    let demo = stack(vec![
        side_by_side(vec![
            DateTile::new("tile", d.tile, &labels)
                .weekday(true)
                .build(cx),
            DateTile::new("tile-small", d.tile, &labels)
                .size(44.0)
                .build(cx),
            DateTile::new("tile-large", d.tile, &labels)
                .size(88.0)
                .weekday(true)
                .build(cx),
        ]),
        weft_kit::Button::new("tile-next", "Next day")
            .on_press(|s: &mut App, _| {
                let d = state(s);
                d.tile = d.tile.add_days(1);
            })
            .build(cx),
        readout(cx, "tile-readout", d.tile.to_iso()),
    ]);
    DocPage::of("date-tile").example(
        Example::new("tile-card", "A leaf of the calendar", demo)
            .code("DateTile::new(\"due\", date, &labels).weekday(true).build(cx)"),
    )
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let page = match id {
        "month-picker" => months(s, cx),
        "quarter-picker" => quarters(s, cx),
        "year-picker" => years(s, cx),
        "week-picker" => weeks(s, cx),
        "date-presets" => presets(s, cx),
        "week-strip" => strip(s, cx),
        "time-slots" => slots(s, cx),
        "time-zone-select" => zone(s, cx),
        "duration-input" => duration(s, cx),
        "clock" => clocks(s, cx),
        "clock-picker" => clock_picker(s, cx),
        "year-in-days" => year_days(s, cx),
        "date-tile" => tiles(s, cx),
        _ => return None,
    };
    Some(page.build(s, cx))
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}
