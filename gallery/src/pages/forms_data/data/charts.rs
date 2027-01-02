//! Charts: bars, lines, pies, radars, funnels, candles, stacks, diverging bars, treemaps,
//! heatmaps, contribution calendars and Gantt charts.

use std::rc::Rc;

use weft::{Builtin, Color, Cx, Date, El, col, row};
use weft_kit::{
    BarChart, BarEntrance, BarLayout, BarPoint, Button, ButtonSize, ButtonVariant, Candle,
    CandlestickChart, ContributionCalendar, DataTheme, DateFormat, DivergingBars, DivergingItem,
    FunnelChart, FunnelStage, GanttChart, GanttTask, Heatmap, HeatmapRow, IconButton, LineBarChart,
    LineBarPoint, LineChart, LineReference, LineSeries, LineSpan, PieChart, PieLabels, PieSlice,
    RadarChart, RadarSeries, RadialBars, RadialItem, Segmented, SeriesMark, StackedBar,
    StackedBarChart, StackedSeries, TimeAxis, Tone, Treemap, TreemapTile, ValueFormat,
    toggle_hidden,
};

use super::{st, variants};
use crate::App;
use crate::doc::{DocPage, Example, demos, note, say, stack, stage_w, with_note};

pub fn bar_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let c = &cx.theme().colors;
    let basic = BarChart::new(
        "bar-chart-demo",
        "GPU scroll p99 latency",
        [
            BarPoint::new("Metal", 2.39),
            BarPoint::new("wgpu", 4.49),
            BarPoint::new("Vulkan", 3.12),
            BarPoint::new("GL", 6.80),
            BarPoint::new("Budget", 8.33),
        ],
    )
    .unit("ms")
    .height(180.0)
    .active(d.bar_hover)
    .on_hover(|s: &mut App, _, idx| st(s).bar_hover = idx)
    .on_select(|s: &mut App, _, idx| say(s, "bar-chart", format!("Selected bar {idx}")))
    .build(cx);
    let quarter = |key: &str, tone: Tone, values: bool| {
        BarChart::new(
            key.to_string(),
            "Quarterly signups",
            [
                BarPoint::new("Q1", 420.0),
                BarPoint::new("Q2", 610.0),
                BarPoint::new("Q3", 540.0),
                BarPoint::new("Q4", 780.0),
            ],
        )
        .tone(tone)
        .show_values(values)
        .height(140.0)
        .build(cx)
        .w(220.0)
    };
    let states = ["Data", "Loading", "Error", "Empty"];
    let state_pick = Segmented::new("bar-chart-state", "State", states)
        .selected(Some(d.bar_state))
        .on_select(|s: &mut App, _, i| st(s).bar_state = i)
        .build(cx);
    let points = if d.bar_state == 3 {
        Vec::new()
    } else {
        vec![
            BarPoint::new("Mon", 182.0),
            BarPoint::new("Tue", 240.0),
            BarPoint::new("Wed", 210.0),
            BarPoint::new("Thu", 305.0),
            BarPoint::new("Fri", 280.0),
        ]
    };
    let framed = BarChart::new("bar-chart-framed", "Deploys", points)
        .title("Deploys")
        .description("Per weekday, this week")
        .header_action(
            Button::new("bar-chart-refresh", "Refresh")
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Small)
                .on_press(|s: &mut App, _| say(s, "bar-chart", "Refreshed"))
                .build(cx),
        )
        .loading(d.bar_state == 1, "Loading deploys")
        .error(
            d.bar_state == 2,
            "The deploy log did not answer. Try again.",
        )
        .empty_state("No deploys this week")
        .height(160.0)
        .build(cx);
    let traced = BarChart::new(
        "bar-chart-traced",
        "Revenue by month",
        [
            ("Jan", 612.0),
            ("Feb", 548.0),
            ("Mar", 731.0),
            ("Apr", 690.0),
            ("May", 802.0),
            ("Jun", 764.0),
            ("Jul", 655.0),
            ("Aug", 924.0),
            ("Sep", 871.0),
            ("Oct", 838.0),
            ("Nov", 893.0),
            ("Dec", 706.0),
        ]
        .map(|(month, v)| BarPoint::new(month, v)),
    )
    .trace("Revenue")
    .value_format(ValueFormat::currency("$", 0))
    .height(200.0)
    .active(d.bar_trace)
    .on_hover(|s: &mut App, _, idx| st(s).bar_trace = idx)
    .build(cx);
    let estimated = BarChart::new(
        "bar-chart-estimated",
        "Requests by month",
        [
            BarPoint::new("Mar", 41.0),
            BarPoint::new("Apr", 46.0),
            BarPoint::new("May", 52.0),
            BarPoint::new("Jun", 49.0),
            BarPoint::new("Jul (est.)", 58.0).estimated(true),
            BarPoint::new("Aug (est.)", 63.0).estimated(true),
        ],
    )
    .unit("M")
    .height(180.0)
    .build(cx);
    let lying = BarChart::new(
        "bar-chart-lying",
        "Time by crate",
        [
            BarPoint::new("weft-kit", 41.2),
            BarPoint::new("weft-core", 23.8),
            BarPoint::new("weft-platform", 17.5),
            BarPoint::new("weft-text", 9.1),
            BarPoint::new("weft-base", 1.6),
        ],
    )
    .unit("s")
    .horizontal(true)
    .on_select(|s: &mut App, _, i| say(s, "bar-chart", format!("Selected crate {i}")))
    .build(cx);
    const ENTRANCES: [(&str, BarEntrance); 5] = [
        ("Start", BarEntrance::Start),
        ("End", BarEntrance::End),
        ("Middle", BarEntrance::Middle),
        ("Edges", BarEntrance::Edges),
        ("Together", BarEntrance::Together),
    ];
    let entrance_pick = Segmented::new(
        "bar-chart-entrance",
        "Entrance",
        ENTRANCES.map(|(name, _)| name),
    )
    .selected(Some(d.bar_entrance))
    .on_select(|s: &mut App, _, i| st(s).bar_entrance = i)
    .build(cx);
    // Named after its entrance, so another one is a new chart, which grows in.
    let growing = BarChart::new(
        format!("bar-chart-growing-{}", d.bar_entrance),
        "Visits by hour",
        [
            14.0, 9.0, 7.0, 12.0, 26.0, 44.0, 61.0, 72.0, 66.0, 58.0, 49.0, 31.0,
        ]
        .iter()
        .enumerate()
        .map(|(i, v)| BarPoint::new(format!("{:02}", i * 2), *v)),
    )
    .entrance(ENTRANCES[d.bar_entrance].1)
    .show_values(false)
    .height(150.0)
    .build(cx);
    DocPage::of("bar-chart")
        .example(
            Example::new(
                "bar-chart-basic",
                "Basic",
                with_note(cx, basic, note(s, cx, "bar-chart", "Hover or click a bar.")),
            )
            .description("One value per category; hovering lights a bar, clicking selects it.")
            .code(
                r#"BarChart::new("latency", "GPU scroll p99 latency", [
    BarPoint::new("Metal", 2.39),
    BarPoint::new("wgpu", 4.49),
    BarPoint::new("Budget", 8.33),
])
.unit("ms")
.height(180.0)
.active(s.hover)
.on_hover(|s: &mut App, _, idx| s.hover = idx)
.on_select(|s: &mut App, _, idx| s.selected = Some(idx))
.build(cx)"#,
            )
            .note("The keyboard moves between bars with the arrow keys; the selection is announced."),
        )
        .example(
            Example::new("bar-chart-trace", "One bar read off the axis", traced)
                .description("trace writes the figure of the bar under the pointer over the plot and runs a line from its tip to its value at the axis.")
                .code(r#"BarChart::new("revenue", "Revenue by month", points)
    .trace("Revenue")
    .value_format(ValueFormat::currency("$", 0))
    .active(s.hover)
    .on_hover(|s: &mut App, _, idx| s.hover = idx)
    .build(cx)"#)
                .note("With no bar active it reads the largest, so nothing jumps when the pointer leaves."),
        )
        .example(
            Example::new("bar-chart-estimate", "Values that are not settled", estimated)
                .description("estimated hatches a bar: a month still under way, a forecast.")
                .code(r#"BarChart::new("requests", "Requests by month", [
    BarPoint::new("Jun", 49.0),
    BarPoint::new("Jul (est.)", 58.0).estimated(true),
])
.unit("M")
.build(cx)"#)
                .note("Say it in the label too: tools hear the label, not the hatching."),
        )
        .example(
            Example::new("bar-chart-horizontal", "Lying bars", lying)
                .description("For names that are long, or a list in order of size.")
                .code(r#"BarChart::new("crates", "Time by crate", points)
    .unit("s")
    .horizontal(true)
    .build(cx)"#)
                .note("Without a height the chart is as high as its rows."),
        )
        .example(
            Example::new(
                "bar-chart-entrances",
                "How the bars grow in",
                stack(cx, [entrance_pick, growing]),
            )
            .description("When a chart comes into view its bars grow from the axis, one after another in this order.")
            .code(r#"BarChart::new("visits", "Visits by hour", points)
    .entrance(BarEntrance::Middle)
    .build(cx)"#)
            .note("BarEntrance::Still leaves it out, and so does the system's reduced motion."),
        )
        .example(
            Example::new(
                "bar-chart-tones",
                "Tones and values",
                variants(
                    cx,
                    vec![
                        ("Tone::Accent", quarter("bar-chart-accent", Tone::Accent, false)),
                        ("Tone::Success + values", quarter("bar-chart-success", Tone::Success, true)),
                        ("Tone::Warning + values", quarter("bar-chart-warning", Tone::Warning, true)),
                    ],
                ),
            )
            .description("A tone colours every bar; show_values writes each value over its bar.")
            .code(r#"BarChart::new("signups", "Quarterly signups", points)
    .tone(Tone::Success)
    .show_values(true)
    .height(140.0)
    .build(cx)"#),
        )
        .example(
            Example::new(
                "bar-chart-colors",
                "Colour per bar and a fixed scale",
                BarChart::new(
                    "bar-chart-budget",
                    "Frame budget",
                    [
                        BarPoint::new("Layout", 1.2).color(c.accent),
                        BarPoint::new("Text", 2.1).color(c.success),
                        BarPoint::new("Paint", 3.4).color(c.warning),
                        BarPoint::new("Present", 0.8).color(c.danger),
                    ],
                )
                .unit("ms")
                .max_value(8.33)
                .show_values(true)
                .height(150.0)
                .build(cx),
            )
            .description("max_value pins the top of the scale, here the 8.33 ms of a 120 Hz frame.")
            .code(r#"BarChart::new("budget", "Frame budget", [
    BarPoint::new("Layout", 1.2).color(c.accent),
    BarPoint::new("Text", 2.1).color(c.success),
    BarPoint::new("Paint", 3.4).color(c.warning),
])
.max_value(8.33)
.show_values(true)
.build(cx)"#),
        )
        .example(
            Example::new(
                "bar-chart-states",
                "Header and states",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(state_pick)
                    .child(framed),
            )
            .description("Every chart takes a title, a description and an action, and shows loading, error and empty in place of its plot.")
            .code(r#"BarChart::new("deploys", "Deploys", points)
    .title("Deploys")
    .description("Per weekday, this week")
    .header_action(Button::new("refresh", "Refresh").build(cx))
    .loading(s.loading, "Loading deploys")
    .error(s.failed, "The deploy log did not answer. Try again.")
    .empty_state("No deploys this week") // shown when points is empty
    .build(cx)"#)
            .note("The states hold the plot's height, so the page does not jump when the data lands."),
        )
        .build(s, cx)
}

/// Days from 1970-01-01 to 2026-01-01, a Thursday: the first hour of the sample year.
const YEAR_START_DAY: i64 = 20_454;
/// Hours in the sample year.
const YEAR_HOURS: usize = 8760;
/// The first hour of the sample week, Monday 15 June.
const WEEK_FROM: usize = 165 * 24;

/// The sample year's hours in universal time, read on a clock one hour ahead in winter and two
/// in summer: the clocks go forward at 01:00 on 29 March and back at 01:00 on 25 October.
fn year_axis() -> TimeAxis {
    TimeAxis::new(YEAR_START_DAY * 86_400 - 3600, 3600).offsets([
        (i64::MIN, 3600),
        (20_541 * 86_400 + 3600, 7200),
        (20_751 * 86_400 + 3600, 3600),
    ])
}

/// The first and last samples of day `day` of the year (0 is 1 January) on the wall clock:
/// 23 or 25 of them on the days the clocks change.
fn day_window(axis: &TimeAxis, day: i64) -> (usize, usize) {
    let at = |d: i64| axis.sample_at((YEAR_START_DAY + d) * 86_400);
    (at(day), at(day + 1).saturating_sub(1).min(YEAR_HOURS - 1))
}

/// The day of the year sample `i` falls on.
fn day_of(axis: &TimeAxis, i: usize) -> i64 {
    let guess = (i as i64 + 2) / 24;
    (guess - 1..=guess + 1)
        .find(|&d| {
            let (a, b) = day_window(axis, d);
            (a..=b).contains(&i)
        })
        .unwrap_or(guess)
        .clamp(0, 364)
}

/// The day the zoom shows, when it shows one whole day and nothing else.
fn day_shown(axis: &TimeAxis, window: Option<(usize, usize)>) -> Option<i64> {
    let (a, b) = window?;
    let d = day_of(axis, a);
    (day_window(axis, d) == (a, b)).then_some(d)
}

/// `v` to one place.
fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// The community's electric load in kW at `hour` of the year: higher in winter, an evening
/// peak, a little more on weekdays.
fn load_kw(hour: usize) -> f64 {
    let (day, h) = ((hour / 24) as f64, (hour % 24) as f64);
    let tau = std::f64::consts::TAU;
    let seasonal = 1.0 + 0.35 * (tau * (day - 15.0) / 365.0).cos();
    let diurnal = 0.55
        + 0.25 * (std::f64::consts::PI * (h - 6.0) / 12.0).sin()
        + 0.45 * (-(h - 19.0).powi(2) / 6.0).exp();
    // 2026 starts on a Thursday, the fourth day of a week from Monday.
    let weekday = if (hour / 24 + 3) % 7 < 5 { 1.05 } else { 0.92 };
    round1(310.0 * seasonal * diurnal * weekday)
}

/// What 480 kWp of rooftop panels at 52° north give in kW at `hour` of the year.
fn pv_kw(hour: usize) -> f64 {
    let (day, h) = ((hour / 24) as f64, (hour % 24) as f64);
    let tau = std::f64::consts::TAU;
    let length = 12.0 + 4.3 * (tau * (day - 80.0) / 365.0).sin();
    let (rise, set) = (12.5 - length / 2.0, 12.5 + length / 2.0);
    if h < rise || h > set {
        return 0.0;
    }
    let elevation = (std::f64::consts::PI * (h - rise) / length).sin();
    let peak = 0.45 + 0.35 * (tau * (day - 80.0) / 365.0).sin();
    let cloud = 0.7 + 0.3 * (day * 1.7).sin().abs();
    round1(480.0 * peak * elevation * cloud)
}

/// The sample year's load and solar, hour by hour, worked out once: a view does not work out
/// 17,520 values again.
static YEAR: std::sync::LazyLock<[Vec<f64>; 2]> = std::sync::LazyLock::new(|| {
    [
        (0..YEAR_HOURS).map(load_kw).collect(),
        (0..YEAR_HOURS).map(pv_kw).collect(),
    ]
});

/// The state of charge in % of a 250 kWh battery over `hours`: it charges from the panels'
/// surplus and covers part of the load from late afternoon to dawn, between 10% and 95%.
fn soc_percent(hours: std::ops::Range<usize>) -> Vec<f64> {
    let capacity = 250.0;
    let mut energy = 0.4 * capacity;
    hours
        .map(|h| {
            let surplus = pv_kw(h) - load_kw(h) * 0.8;
            let evening = !(6..17).contains(&(h % 24));
            energy = if surplus > 0.0 {
                (energy + surplus.min(30.0) * 0.95).min(capacity * 0.95)
            } else if evening {
                (energy - 12.0).max(capacity * 0.10)
            } else {
                energy
            };
            round1(energy / capacity * 100.0)
        })
        .collect()
}

/// The day-ahead price in EUR/kWh on 16 June, quarter hour by quarter hour: dear in the
/// evening, cheap at midday when the panels flood the market.
fn price_eur_kwh(quarter: usize) -> f64 {
    let h = quarter as f64 / 4.0;
    let evening = 0.055 * (-(h - 19.5).powi(2) / 4.0).exp();
    let morning = 0.022 * (-(h - 8.0).powi(2) / 2.0).exp();
    let midday = -0.052 * (-(h - 13.0).powi(2) / 5.0).exp();
    let ripple = 0.004 * (quarter as f64 * 1.3).sin();
    ((0.098 + evening + morning + midday + ripple) * 1000.0).round() / 1000.0
}

/// The gallery writes dates on time axes as `Jun 16`.
fn short_date() -> DataTheme {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    DataTheme::current().date_format(DateFormat::Custom(Rc::new(|d: Date| {
        format!("{} {}", MONTHS[usize::from(d.month) - 1], d.day)
    })))
}

/// The energy series' colours, one hue each and lighter on a dark ground: load, panels, battery.
fn energy_colors(cx: &Cx) -> [Color; 3] {
    if cx.theme().scheme.is_dark() {
        [
            Color::rgba8(129, 140, 248, 255),
            Color::rgba8(251, 191, 36, 255),
            Color::rgba8(52, 211, 153, 255),
        ]
    } else {
        [
            Color::rgba8(79, 70, 229, 255),
            Color::rgba8(217, 119, 6, 255),
            Color::rgba8(5, 150, 105, 255),
        ]
    }
}

pub fn line_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let t = cx.theme();
    let c = &t.colors;
    let [load_c, pv_c, soc_c] = energy_colors(cx);
    let hour = 3600;

    // A week of the community's energy: the hero.
    let week = WEEK_FROM..WEEK_FROM + 7 * 24;
    let zoomed = d.energy_zoom.window().is_some();
    let show_all = Button::new("line-chart-energy-all", "Show the week")
        .variant(ButtonVariant::Outline)
        .size(ButtonSize::Small)
        .disabled(!zoomed)
        .on_press(|s: &mut App, _| st(s).energy_zoom.reset())
        .build(cx);
    let energy = LineChart::new(
        "line-chart-energy",
        "Community energy, one week",
        [
            LineSeries::new("Load", week.clone().map(load_kw))
                .color(load_c)
                .area(true)
                .unit("kW")
                .format(ValueFormat::Number(1)),
            LineSeries::new("Solar", week.clone().map(pv_kw))
                .color(pv_c)
                .area(true)
                .unit("kW")
                .format(ValueFormat::Number(1)),
            LineSeries::new("Battery", soc_percent(week.clone()))
                .color(soc_c)
                .unit("%")
                .end_axis(true),
        ],
    )
    .title("Community energy")
    .description("Load, solar and battery charge, 15 to 21 June, hourly")
    .header_action(show_all)
    .data_theme(short_date())
    .value_format(ValueFormat::Number(0))
    .time_axis(TimeAxis::new((YEAR_START_DAY + 165) * 86_400, hour))
    .reference(LineReference::new(20.0, "Reserve").end_axis(true))
    .height(260.0)
    .hidden(d.energy_hidden.iter().copied())
    .on_toggle(|s: &mut App, _, i| toggle_hidden(&mut st(s).energy_hidden, i))
    .emphasis(d.energy_lit)
    .on_emphasis(|s: &mut App, _, i| st(s).energy_lit = i)
    .zoom(
        &d.energy_zoom,
        |s: &mut App| &mut st(s).energy_zoom,
        "Days shown",
    )
    .active(d.energy_hover)
    .on_hover(|s: &mut App, _, idx| st(s).energy_hover = idx)
    .build(cx);

    // A day of load and solar, to compare the curves.
    const CURVES: [&str; 3] = ["Smooth", "Straight", "Stepped"];
    let curve = Segmented::new("line-chart-curve", "Curve", CURVES)
        .selected(Some(d.line_curve))
        .on_select(|s: &mut App, _, i| {
            st(s).line_curve = i;
            say(s, "line-chart", format!("Curve: {}", CURVES[i]));
        })
        .build(cx);
    let day = WEEK_FROM + 24..WEEK_FROM + 48;
    let chart = LineChart::new(
        "line-chart-demo",
        "Load and solar, 16 June",
        [
            LineSeries::new("Load", day.clone().map(load_kw))
                .color(load_c)
                .unit("kW"),
            LineSeries::new("Solar", day.map(pv_kw))
                .color(pv_c)
                .area(true)
                .unit("kW"),
        ],
    )
    .value_format(ValueFormat::Number(0))
    .data_theme(short_date())
    .time_axis(TimeAxis::new((YEAR_START_DAY + 166) * 86_400, hour))
    .height(200.0)
    .smooth(d.line_curve == 0)
    .stepped(d.line_curve == 2)
    .hidden(d.line_hidden.iter().copied())
    .on_toggle(|s: &mut App, _, i| {
        toggle_hidden(&mut st(s).line_hidden, i);
        say(s, "line-chart", format!("Toggled series {i}"));
    })
    .active(d.line_hover)
    .on_hover(|s: &mut App, _, idx| st(s).line_hover = idx)
    .on_select(|s: &mut App, _, idx| say(s, "line-chart", format!("Selected point {idx}")))
    .build(cx);

    // A day of solar output in kW, hour by hour: the forecast with its P10–P90 interval, and
    // what was measured up to 15:00 (the 09:00 reading is missing).
    let hours: Vec<String> = (0..24).map(|h| format!("{h:02}:00")).collect();
    let forecast: Vec<f64> = (0..24)
        .map(|h| {
            let x = (h as f64 - 13.0) / 3.4;
            if (6..=20).contains(&h) {
                (5.2 * (-x * x / 2.0).exp() * 100.0).round() / 100.0
            } else {
                0.0
            }
        })
        .collect();
    let actual: Vec<f64> = forecast
        .iter()
        .enumerate()
        .map(|(h, f)| match h {
            9 | 16.. => f64::NAN,
            _ => (f * (1.0 + 0.14 * (h as f64 * 1.7).sin()) * 100.0).round() / 100.0,
        })
        .collect();
    let error: Vec<f64> = actual.iter().zip(&forecast).map(|(a, f)| a - f).collect();
    let p10: Vec<f64> = forecast.iter().map(|f| f * 0.72).collect();
    let p90: Vec<f64> = forecast.iter().map(|f| f * 1.22).collect();
    let forecast_chart = LineChart::new(
        "line-chart-forecast",
        "Solar output, forecast and measured",
        [
            LineSeries::new("Measured", actual).color(load_c).unit("kW"),
            LineSeries::new("Forecast", forecast)
                .color(pv_c)
                .dashed(true)
                .unit("kW"),
            LineSeries::new("P10–P90", p90)
                .band(p10)
                .color(pv_c)
                .unit("kW"),
            LineSeries::new("Error", error)
                .bars(true)
                .color(c.success)
                .negative_color(c.danger)
                .format(ValueFormat::Number(2))
                .unit("kW"),
        ],
    )
    .title("Solar output")
    .description("Today, hourly")
    .value_format(ValueFormat::Number(1))
    .x_labels(hours)
    .span(LineSpan::new(0, 12, "Training").color(c.text_muted))
    .span(LineSpan::new(12, 14, "Test"))
    .span(LineSpan::new(15, 15, "Now"))
    .reference(LineReference::new(6.0, "Export limit"))
    .height(240.0)
    .hidden(d.forecast_hidden.iter().copied())
    .on_toggle(|s: &mut App, _, i| toggle_hidden(&mut st(s).forecast_hidden, i))
    .tooltip(true)
    .active(d.forecast_hover)
    .on_hover(|s: &mut App, _, idx| st(s).forecast_hover = idx)
    .build(cx);

    // A day of quarter-hour prices, stepped, with its low, high and mean.
    let price_chart = LineChart::new(
        "line-chart-price-demo",
        "Day-ahead price, 16 June",
        [LineSeries::new("Price", (0..96).map(price_eur_kwh))
            .color(load_c)
            .unit("EUR/kWh")
            .format(ValueFormat::Number(3))
            .area(true)
            .mark(SeriesMark::Min, "Low")
            .mark(SeriesMark::Max, "High")
            .mark(SeriesMark::Mean, "Mean")],
    )
    .data_theme(short_date())
    .time_axis(TimeAxis::new((YEAR_START_DAY + 166) * 86_400, 900))
    .stepped(true)
    .height(200.0)
    .active(d.price_hover)
    .on_hover(|s: &mut App, _, idx| st(s).price_hover = idx)
    .build(cx);

    // A year of hourly load and solar: 8,760 samples a series, drawn through the extremes of
    // each day. The switch zooms to a day and back, the arrows step a day, and a click on the
    // year opens its day. The switch picks neither while the zoom is not a day.
    let axis = year_axis();
    let shown_day = day_shown(&axis, d.year_zoom.window());
    let view = match (d.year_zoom.window(), shown_day) {
        (None, _) => Some(0),
        (_, Some(_)) => Some(1),
        _ => None,
    };
    let view_pick = Segmented::new("line-chart-view", "View", ["Year", "Day"])
        .selected(view)
        .on_select(|s: &mut App, _, i| {
            let d = st(s);
            if i == 1 {
                let axis = year_axis();
                let day = day_of(&axis, d.year_hover.unwrap_or(WEEK_FROM + 24));
                let (a, b) = day_window(&axis, day);
                d.year_zoom.show(a, b);
            } else {
                d.year_zoom.reset();
            }
        })
        .build(cx);
    let step_day = |by: i64| {
        move |s: &mut App, _: &mut weft::Act| {
            let d = st(s);
            let axis = year_axis();
            if let Some(day) = day_shown(&axis, d.year_zoom.window()) {
                let (a, b) = day_window(&axis, (day + by).clamp(0, 364));
                d.year_zoom.show(a, b);
            }
        }
    };
    let stepper = |key: &str, words: &str, glyph: Builtin, by: i64, at_end: bool| {
        IconButton::new(key, words, glyph)
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Small)
            .disabled(shown_day.is_none() || at_end)
            .on_press(step_day(by))
            .build(cx)
    };
    let year_controls = row()
        .w_full()
        .gap(t.spacing.s2)
        .child(view_pick.grow(1.0))
        .child(stepper(
            "line-chart-day-prev",
            "Previous day",
            Builtin::ChevronLeft,
            -1,
            shown_day == Some(0),
        ))
        .child(stepper(
            "line-chart-day-next",
            "Next day",
            Builtin::ChevronRight,
            1,
            shown_day == Some(364),
        ));
    let year = LineChart::new(
        "line-chart-year",
        "Load and solar, 2026, hourly",
        [
            LineSeries::new("Load", YEAR[0].iter().copied())
                .color(load_c)
                .unit("kW"),
            LineSeries::new("Solar", YEAR[1].iter().copied())
                .color(pv_c)
                .unit("kW"),
        ],
    )
    .data_theme(short_date())
    .value_format(ValueFormat::Number(0))
    .time_axis(axis.clone())
    .height(200.0)
    .zoom(
        &d.year_zoom,
        |s: &mut App| &mut st(s).year_zoom,
        "Hours shown",
    )
    .active(d.year_hover)
    .on_hover(|s: &mut App, _, idx| st(s).year_hover = idx)
    .on_select(|s: &mut App, a, idx| {
        let d = st(s);
        if d.year_zoom.window().is_some() {
            a.view_unchanged();
        } else {
            let axis = year_axis();
            let (from, to) = day_window(&axis, day_of(&axis, idx));
            d.year_zoom.show(from, to);
        }
    })
    .build(cx);

    // The states, which keep the plot's height.
    let states = ["Data", "Loading", "Error", "Empty"];
    let state_pick = Segmented::new("line-chart-state", "State", states)
        .selected(Some(d.line_state))
        .on_select(|s: &mut App, _, i| st(s).line_state = i)
        .build(cx);
    let state_values: Vec<f64> = if d.line_state == 3 {
        Vec::new()
    } else {
        (WEEK_FROM..WEEK_FROM + 24).map(load_kw).collect()
    };
    let framed = LineChart::new(
        "line-chart-framed",
        "Load, 15 June",
        [LineSeries::new("Load", state_values)
            .color(load_c)
            .area(true)
            .unit("kW")],
    )
    .title("Load")
    .description("15 June, hourly")
    .data_theme(short_date())
    .value_format(ValueFormat::Number(0))
    .time_axis(TimeAxis::new((YEAR_START_DAY + 165) * 86_400, hour))
    .loading(d.line_state == 1, "Loading the load")
    .error(d.line_state == 2, "The meter did not answer.")
    .on_retry("Try again", |s: &mut App, _| st(s).line_state = 0)
    .empty_state("No readings for this day")
    .height(160.0)
    .build(cx);

    DocPage::of("line-chart")
        .example(
            Example::new("line-chart-week", "Energy over a week", energy)
                .description("Load and solar in kW with the battery's charge in % on a second axis. Hover and the legend reads out each value under a badge with the time; point at or tab to a legend entry to light its series, press one to hide it, and drag across the plot or the strip under it to zoom.")
                .code(
                    r#"LineChart::new("energy", "Community energy, one week", [
    LineSeries::new("Load", load).area(true).unit("kW")
        .format(ValueFormat::Number(1)),
    LineSeries::new("Solar", solar).area(true).unit("kW")
        .format(ValueFormat::Number(1)),
    LineSeries::new("Battery", soc).unit("%").end_axis(true),
])
.reference(LineReference::new(20.0, "Reserve").end_axis(true))
.time_axis(TimeAxis::new(start_secs, 3600))
.hidden(s.hidden.iter().copied())
.on_toggle(|s: &mut App, _, i| toggle_hidden(&mut s.hidden, i))
.emphasis(s.lit)
.on_emphasis(|s: &mut App, _, i| s.lit = i)
.zoom(&s.zoom, |s: &mut App| &mut s.zoom, "Days shown")
.active(s.hover)
.on_hover(|s: &mut App, _, idx| s.hover = idx)
.build(cx)"#,
                )
                .note("The time axis ticks on round times, every three hours to every four weeks, and writes the date at midnight.")
                .note("The legend is the readout: its figures roll to each value in a slot that never moves, and a hidden series' entry fades. on_emphasis fades every other series while an entry is pointed at or focused.")
                .note("A fill is as strong as it is high on the axis, so equal heights fill alike; lines morph to new values, as when a series is hidden and the axes change, and redraw at once when the window moves.")
                .note("The second axis' ticks fall on the first one's gridlines, and each axis names its units once above it.")
                .note("A double click on the plot or Escape on the strip shows everything again; the strip takes the arrows, Home, End, + and −."),
        )
        .example(
            Example::new(
                "line-chart-basic",
                "Curves",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(curve)
                    .child(chart)
                    .child(note(s, cx, "line-chart", "Pick a curve, or hover and click the plot.")),
            )
            .description("A smooth curve never overshoots its values, so a peak stays a peak; steps hold each value until the next.")
            .code(
                r#"LineChart::new("day", "Load and solar, 16 June", [
    LineSeries::new("Load", load).unit("kW"),
    LineSeries::new("Solar", solar).area(true).unit("kW"),
])
.time_axis(TimeAxis::new(start_secs, 3600))
.smooth(true) // the default; .smooth(false) is straight, .stepped(true) steps
.on_select(|s: &mut App, _, idx| s.picked = Some(idx))
.build(cx)"#,
            ),
        )
        .example(
            Example::new("line-chart-solar", "Forecast against measured", forecast_chart)
                .description("A dashed forecast with its P10–P90 band, the measured line with a gap where a reading is missing, the error as bars, a training and a test window, and a limit.")
                .code(
                    r#"LineChart::new("solar", "Solar output, forecast and measured", [
    LineSeries::new("Measured", measured).unit("kW"), // NaN leaves a gap
    LineSeries::new("Forecast", forecast).dashed(true).unit("kW"),
    LineSeries::new("P10–P90", p90).band(p10).unit("kW"),
    LineSeries::new("Error", error)
        .bars(true)
        .negative_color(c.danger)
        .format(ValueFormat::Number(2))
        .unit("kW"),
])
.x_labels(hours)
.span(LineSpan::new(0, 12, "Training").color(c.text_muted))
.span(LineSpan::new(12, 14, "Test"))
.span(LineSpan::new(15, 15, "Now")) // one sample
.reference(LineReference::new(6.0, "Export limit"))
.build(cx)"#,
                )
                .note("tooltip(true) adds a readout card beside the crosshair, which keeps to the side with room."),
        )
        .example(
            Example::new("line-chart-price", "Marks and a format per series", price_chart)
                .description("Quarter-hour prices in three places, stepped, with the day's low, high and mean marked.")
                .code(
                    r#"LineSeries::new("Price", prices)
    .unit("EUR/kWh")
    .format(ValueFormat::Number(3))
    .mark(SeriesMark::Min, "Low")
    .mark(SeriesMark::Max, "High")
    .mark(SeriesMark::Mean, "Mean")"#,
                ),
        )
        .example(
            Example::new(
                "line-chart-hourly",
                "A year of hourly values",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(year_controls)
                    .child(year),
            )
                .description("8,760 samples a series: past 1,200 in view a line runs through the lowest and highest value of each day, so every peak shows and the paths stay small, and hovering reads out a day's means. Click a day, or switch to Day, to zoom in; the arrows step a day.")
                .code(
                    r#"// Hours in universal time on a clock that changes in March and October.
let axis = TimeAxis::new(jan_1_utc, 3600).offsets([
    (i64::MIN, 3600),
    (mar_29_0100_utc, 7200),
    (oct_25_0100_utc, 3600),
]);
// The samples of a day on the wall clock: 23 or 25 when the clocks change.
let day = |d: i64| (axis.sample_at(midnight(d)), axis.sample_at(midnight(d + 1)) - 1);
LineChart::new("year", "Load and solar, 2026, hourly", [
    LineSeries::new("Load", load).unit("kW"),   // 8,760 values
    LineSeries::new("Solar", solar).unit("kW"),
])
.time_axis(axis)
.zoom(&s.zoom, |s: &mut App| &mut s.zoom, "Hours shown")
.build(cx)"#,
                )
                .note("On a time axis with offsets, the labels and ticks keep to the wall clock across a change of clocks: 29 March has 23 hours and 25 October 25."),
        )
        .example(
            Example::new(
                "line-chart-states",
                "Header and states",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(state_pick)
                    .child(framed),
            )
            .description("Loading pulses where the plot will be, an error offers to try again, and empty is a dashed outline: each takes the chart's place at its height, so the card never jumps.")
            .code(r#"LineChart::new("load", "Load, 15 June", [LineSeries::new("Load", values)])
    .title("Load")
    .loading(s.loading, "Loading the load")
    .error(s.failed, "The meter did not answer.")
    .on_retry("Try again", |s: &mut App, _| s.failed = false)
    .empty_state("No readings for this day") // shown when values is empty
    .build(cx)"#),
        )
        .build(s, cx)
}

pub fn line_bar_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    // Energy delivered per month in MWh, and the average price paid in EUR/MWh.
    let points = || {
        [
            LineBarPoint::new("Jan", 142.0, 118.0),
            LineBarPoint::new("Feb", 128.0, 109.0),
            LineBarPoint::new("Mar", 121.0, 94.0),
            LineBarPoint::new("Apr", 104.0, 81.0),
            LineBarPoint::new("May", 96.0, 72.0),
            LineBarPoint::new("Jun", 91.0, 69.0),
            LineBarPoint::new("Jul", 93.0, 74.0),
            LineBarPoint::new("Aug", 95.0, 78.0),
            LineBarPoint::new("Sep", 103.0, 88.0),
            LineBarPoint::new("Oct", 117.0, 99.0),
            LineBarPoint::new("Nov", 131.0, 112.0),
            LineBarPoint::new("Dec", 145.0, 124.0),
        ]
    };
    let chart = LineBarChart::new(
        "line-bar-chart-demo",
        "Energy and price by month",
        "Energy",
        "Price",
        points(),
    )
    .units("MWh", "EUR/MWh")
    .tones(Tone::Success, Tone::Warning)
    .height(220.0)
    .active(d.line_bar)
    .on_hover(|s: &mut App, _, idx| st(s).line_bar = idx)
    .on_select(|s: &mut App, _, idx| say(s, "line-bar-chart", format!("Selected month {idx}")))
    .build(cx);
    DocPage::of("line-bar-chart")
        .example(
            Example::new(
                "line-bar-chart-basic",
                "Bars and a line",
                with_note(
                    cx,
                    chart,
                    note(s, cx, "line-bar-chart", "Hover or click a month."),
                ),
            )
            .description(
                "Volume as bars and a rate as a line, each on its own axis and with its unit above it, over one x axis.",
            )
            .code(
                r#"LineBarChart::new("energy", "Energy and price by month", "Energy", "Price", [
    LineBarPoint::new("Jan", 142.0, 118.0),
    LineBarPoint::new("Feb", 128.0, 109.0),
])
.units("MWh", "EUR/MWh")
.tones(Tone::Success, Tone::Warning)
.height(220.0)
.on_select(|s: &mut App, _, idx| s.month = Some(idx))
.build(cx)"#,
            )
            .note("It is a LineChart with a bar series and a line on the end axis, so it hovers and reads out the same way."),
        )
        .example(
            Example::new(
                "line-bar-chart-tones",
                "Other tones",
                LineBarChart::new(
                    "line-bar-chart-alt",
                    "Budget and spend by month",
                    "Budget",
                    "Spend",
                    points(),
                )
                .units("kEUR", "kEUR")
                    .tones(Tone::Accent, Tone::Danger)
                    .height(160.0)
                    .build(cx),
            )
            .code(
                r#"LineBarChart::new("spend", "Budget and spend by month", "Budget", "Spend", points)
.units("kEUR", "kEUR")
.tones(Tone::Accent, Tone::Danger)"#,
            ),
        )
        .build(s, cx)
}

pub fn pie_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let slices = || {
        [
            PieSlice::new("Text shaping", 38.0, Tone::Accent),
            PieSlice::new("Layout pass", 27.0, Tone::Success),
            PieSlice::new("Metal encode", 22.0, Tone::Warning),
            PieSlice::new("Idle", 13.0, Tone::Danger),
        ]
    };
    let donut = PieChart::new("pie-chart-donut", "Frame time breakdown", slices())
        .center("2.39 ms", "p99 frame")
        .active(d.pie_hover)
        .on_hover(|s: &mut App, _, idx| {
            st(s).pie_hover = idx;
            if let Some(i) = idx {
                say(s, "pie-chart", format!("Hovering slice {i}"));
            }
        })
        .build(cx);
    let small = |key: &str, inner: f32, gap: f32| {
        PieChart::new(key.to_string(), "Frame time breakdown", slices())
            .size(150.0)
            .ring(inner, 100.0)
            .gap(gap)
            .show_legend(false)
            .build(cx)
    };
    let labelled = |key: &str, labels: PieLabels| {
        PieChart::new(key.to_string(), "Frame time breakdown", slices())
            .size(180.0)
            .ring(0.0, 100.0)
            .labels(labels)
            .show_legend(false)
            .build(cx)
    };
    DocPage::of("pie-chart")
        .example(
            Example::new(
                "pie-chart-donut-example",
                "Donut with a centre",
                with_note(cx, donut, note(s, cx, "pie-chart", "Hover a slice or a legend row.")),
            )
            .description("A ring of slices with a figure in its middle and a legend beside it.")
            .code(
                r#"PieChart::new("frame", "Frame time breakdown", [
    PieSlice::new("Text shaping", 38.0, Tone::Accent),
    PieSlice::new("Layout pass", 27.0, Tone::Success),
    PieSlice::new("Metal encode", 22.0, Tone::Warning),
])
.center("2.39 ms", "p99 frame")
.active(s.hover)
.on_hover(|s: &mut App, _, idx| s.hover = idx)
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "pie-chart-shapes",
                "Pie, ring and gaps",
                variants(
                    cx,
                    vec![
                        ("ring(0, 100)", small("pie-chart-pie", 0.0, 0.0)),
                        ("ring(55, 100) · gap(2)", small("pie-chart-ring", 55.0, 2.0)),
                        ("ring(85, 100) · gap(4)", small("pie-chart-thin", 85.0, 4.0)),
                    ],
                ),
            )
            .description("ring sets the hole and the rim as percentages of the radius; gap opens room between slices.")
            .code(r#"PieChart::new("pie", "Frame time breakdown", slices)
    .size(150.0)
    .ring(55.0, 100.0) // percent of the radius; 0 is a solid pie
    .gap(2.0)
    .show_legend(false)
    .build(cx)"#)
            .note("A pie of more than five slices is hard to read; a BreakdownList ranks them instead."),
        )
        .example(
            Example::new(
                "pie-chart-labels",
                "Labels on the slices",
                variants(
                    cx,
                    vec![
                        ("PieLabels::Percent", labelled("pie-chart-percent", PieLabels::Percent)),
                        ("PieLabels::Value", labelled("pie-chart-value", PieLabels::Value)),
                    ],
                ),
            )
            .description("labels writes each slice's share, or its value, on the slice itself.")
            .code(r#"PieChart::new("pie", "Frame time breakdown", slices)
    .size(180.0)
    .ring(0.0, 100.0)
    .labels(PieLabels::Percent) // or PieLabels::Value
    .show_legend(false)
    .build(cx)"#),
        )
        .build(s, cx)
}

pub fn radar_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let axes = ["FPS", "Memory", "Latency", "Text", "A11y", "Safety"];
    let chart = RadarChart::new(
        "radar-chart-demo",
        "Engine benchmarks",
        axes,
        [
            RadarSeries::new("Metal", [98.0, 88.0, 94.0, 92.0, 95.0, 100.0], Tone::Accent),
            RadarSeries::new(
                "WebGPU",
                [78.0, 74.0, 70.0, 80.0, 85.0, 92.0],
                Tone::Success,
            ),
        ],
    )
    .size(280.0)
    .active_axis(d.radar_axis)
    .on_hover_axis(|s: &mut App, _, idx| {
        st(s).radar_axis = idx;
        if let Some(i) = idx {
            say(s, "radar-chart", format!("Axis {i}"));
        }
    })
    .build(cx);
    DocPage::of("radar-chart")
        .example(
            Example::new(
                "radar-chart-basic",
                "Two series",
                with_note(cx, chart, note(s, cx, "radar-chart", "Hover an axis.")),
            )
            .description("One polygon per series over shared axes; hovering an axis reads every series on it.")
            .code(
                r#"RadarChart::new(
    "bench",
    "Engine benchmarks",
    ["FPS", "Memory", "Latency", "Text", "A11y", "Safety"],
    [
        RadarSeries::new("Metal", [98.0, 88.0, 94.0, 92.0, 95.0, 100.0], Tone::Accent),
        RadarSeries::new("WebGPU", [78.0, 74.0, 70.0, 80.0, 85.0, 92.0], Tone::Success),
    ],
)
.size(280.0)
.active_axis(s.axis)
.on_hover_axis(|s: &mut App, _, idx| s.axis = idx)
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "radar-chart-scale",
                "A fixed scale",
                RadarChart::new(
                    "radar-chart-skills",
                    "Team skills",
                    ["Design", "Rust", "GPU", "Docs", "Tests"],
                    [RadarSeries::new("Team", [3.0, 4.5, 2.5, 4.0, 3.5], Tone::Warning)],
                )
                .max_value(5.0)
                .size(200.0)
                .build(cx),
            )
            .description("max_value sets the outer ring, here a score out of 5.")
            .code(r#"RadarChart::new("skills", "Team skills", axes, [series])
    .max_value(5.0)
    .size(200.0)
    .build(cx)"#),
        )
        .build(s, cx)
}

pub fn funnel_chart(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("funnel-chart")
        .example(
            Example::new(
                "funnel-chart-basic",
                "Conversion",
                FunnelChart::new(
                    "funnel-chart-demo",
                    "Activation funnel",
                    [
                        FunnelStage::new("Visitors", 12_400.0, Tone::Accent),
                        FunnelStage::new("Downloads", 6_820.0, Tone::Accent),
                        FunnelStage::new("Active devs", 3_410.0, Tone::Success),
                        FunnelStage::new("Shipped apps", 1_490.0, Tone::Warning),
                        FunnelStage::new("Enterprise", 420.0, Tone::Success),
                    ],
                )
                .build(cx),
            )
            .description("Each stage's bar is its share of the first; the right column is what the stage kept.")
            .code(
                r#"FunnelChart::new("activation", "Activation funnel", [
    FunnelStage::new("Visitors", 12_400.0, Tone::Accent),
    FunnelStage::new("Downloads", 6_820.0, Tone::Accent),
    FunnelStage::new("Active devs", 3_410.0, Tone::Success),
])
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "funnel-chart-short",
                "Three stages",
                FunnelChart::new(
                    "funnel-chart-checkout",
                    "Checkout",
                    [
                        FunnelStage::new("Cart", 980.0, Tone::Neutral),
                        FunnelStage::new("Payment", 610.0, Tone::Warning),
                        FunnelStage::new("Paid", 540.0, Tone::Success),
                    ],
                )
                .build(cx),
            )
            .code(r#"FunnelChart::new("checkout", "Checkout", [
    FunnelStage::new("Cart", 980.0, Tone::Neutral),
    FunnelStage::new("Payment", 610.0, Tone::Warning),
    FunnelStage::new("Paid", 540.0, Tone::Success),
])
.build(cx)"#),
        )
        .build(s, cx)
}

pub fn candlestick_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let candles = [
        Candle::new("Mon", 142.0, 148.5, 139.0, 146.2, 62.0),
        Candle::new("Tue", 146.2, 151.0, 144.0, 149.8, 78.0),
        Candle::new("Wed", 149.8, 152.4, 143.5, 145.1, 91.0),
        Candle::new("Thu", 145.1, 149.0, 141.8, 148.4, 68.0),
        Candle::new("Fri", 148.4, 156.2, 147.5, 154.9, 110.0),
        Candle::new("Sat", 154.9, 158.0, 151.2, 152.6, 54.0),
        Candle::new("Sun", 152.6, 161.4, 152.0, 159.8, 96.0),
    ];
    let chart = CandlestickChart::new("candlestick-chart-demo", "WFT price", candles)
        .height(200.0)
        .active(d.candle_hover)
        .on_hover(|s: &mut App, _, idx| {
            st(s).candle_hover = idx;
            if let Some(i) = idx {
                say(s, "candlestick-chart", format!("Candle {i}"));
            }
        })
        .build(cx);
    DocPage::of("candlestick-chart")
        .example(
            Example::new(
                "candlestick-chart-basic",
                "Open, high, low, close",
                with_note(
                    cx,
                    chart,
                    note(s, cx, "candlestick-chart", "Hover a candle."),
                ),
            )
            .description(
                "A body from open to close, a wick from low to high, and the volume under it.",
            )
            .code(
                r#"CandlestickChart::new("price", "WFT price", [
    Candle::new("Mon", 142.0, 148.5, 139.0, 146.2, 62.0), // open, high, low, close, volume
    Candle::new("Tue", 146.2, 151.0, 144.0, 149.8, 78.0),
])
.height(200.0)
.active(s.hover)
.on_hover(|s: &mut App, _, idx| s.hover = idx)
.build(cx)"#,
            )
            .note("A candle that closes above its open is drawn in success, one below in danger."),
        )
        .build(s, cx)
}

pub fn radial_bars(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let items = || {
        [
            RadialItem::new("Chrome", 275.0),
            RadialItem::new("Safari", 200.0),
            RadialItem::new("Firefox", 187.0),
            RadialItem::new("Edge", 173.0),
            RadialItem::new("Other", 90.0),
        ]
    };
    let rings = RadialBars::new("radial-bars-demo", "Visitors by browser", items())
        .max_value(300.0)
        .center("925", "Visitors")
        .active(d.radial_hover)
        .hidden(d.radial_hidden.iter().copied())
        .on_hover(|s: &mut App, _, idx| {
            st(s).radial_hover = idx;
            if let Some(i) = idx {
                say(s, "radial-bars", format!("Ring {i}"));
            }
        })
        .on_toggle(|s: &mut App, _, i| toggle_hidden(&mut st(s).radial_hidden, i))
        .build(cx);
    let half = |key: &str, n: usize| {
        RadialBars::new(
            key.to_string(),
            "Storage by team",
            [
                RadialItem::new("Design", 82.0),
                RadialItem::new("Engine", 64.0),
                RadialItem::new("Docs", 31.0),
            ]
            .into_iter()
            .take(n),
        )
        .max_value(100.0)
        .value_format(ValueFormat::unit("%", 0))
        .half(true)
        .size(180.0)
        .show_legend(false)
        .framed(false)
        .center("82%", "Design")
        .build(cx)
        .w(180.0)
    };
    DocPage::of("radial-bars")
        .example(
            Example::new(
                "radial-bars-basic",
                "A ring for each value",
                with_note(cx, rings, note(s, cx, "radial-bars", "Hover a ring or a legend row.")),
            )
            .description("Each ring is as long as its value against max_value, or against the largest.")
            .code(
                r#"RadialBars::new("browsers", "Visitors by browser", [
    RadialItem::new("Chrome", 275.0),
    RadialItem::new("Safari", 200.0),
    RadialItem::new("Firefox", 187.0),
])
.max_value(300.0)
.center("925", "Visitors")
.active(s.hover)
.on_hover(|s: &mut App, _, idx| s.hover = idx)
.build(cx)"#,
            )
            .note("Once the rings have the focus the arrow keys walk them, and Escape puts them out."),
        )
        .example(
            Example::new(
                "radial-bars-half",
                "Half a turn",
                variants(
                    cx,
                    vec![
                        ("three values", half("radial-bars-three", 3)),
                        ("one value", half("radial-bars-one", 1)),
                    ],
                ),
            )
            .description("half draws the rings from the left to the right over their middle.")
            .code(r#"RadialBars::new("storage", "Storage by team", items)
    .max_value(100.0)
    .value_format(ValueFormat::unit("%", 0))
    .half(true)
    .build(cx)"#)
            .note("An outer ring is longer than an inner one of the same value: compare values that are close as bars."),
        )
        .build(s, cx)
}

pub fn stacked_bar_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let series = || {
        [
            StackedSeries::new("Layout", Tone::Accent),
            StackedSeries::new("Text", Tone::Success),
            StackedSeries::new("GPU", Tone::Warning),
        ]
    };
    let bars = || {
        [
            StackedBar::new("Q1", [28.0, 34.0, 22.0]),
            StackedBar::new("Q2", [24.0, 31.0, 26.0]),
            StackedBar::new("Q3", [22.0, 28.0, 35.0]),
            StackedBar::new("Q4", [18.0, 25.0, 42.0]),
        ]
    };
    let chart = StackedBarChart::new("stacked-bar-chart-demo", "Render time", series(), bars())
        .height(180.0)
        .active(d.stacked_hover)
        .on_hover(|s: &mut App, _, idx| {
            st(s).stacked_hover = idx;
            if let Some(i) = idx {
                say(s, "stacked-bar-chart", format!("Hovering column {i}"));
            }
        })
        .build(cx);
    let pick = StackedBarChart::new("stacked-bar-chart-pick", "Render time", series(), bars())
        .height(160.0)
        .active(d.stacked_pick)
        .on_select(|s: &mut App, _, idx| {
            st(s).stacked_pick = Some(idx);
            say(s, "stacked-bar-chart", format!("Selected column {idx}"));
        })
        .build(cx);
    const LAYOUTS: [(&str, BarLayout); 3] = [
        ("Stacked", BarLayout::Stacked),
        ("Grouped", BarLayout::Grouped),
        ("Share", BarLayout::Share),
    ];
    let layout_pick = Segmented::new(
        "stacked-bar-chart-layout",
        "Layout",
        LAYOUTS.map(|(name, _)| name),
    )
    .selected(Some(d.stacked_layout))
    .on_select(|s: &mut App, _, i| st(s).stacked_layout = i)
    .build(cx);
    let lying_pick = Segmented::new(
        "stacked-bar-chart-direction",
        "Direction",
        ["Standing", "Lying"],
    )
    .selected(Some(d.stacked_lying))
    .on_select(|s: &mut App, _, i| st(s).stacked_lying = i)
    .build(cx);
    let [q1, q2, q3, q4] = bars();
    let laid = StackedBarChart::new(
        "stacked-bar-chart-laid",
        "Render time",
        series(),
        [q1, q2, q3, q4.estimated(true)],
    )
    .layout(LAYOUTS[d.stacked_layout].1)
    .horizontal(d.stacked_lying == 1)
    .height(200.0)
    .active(d.stacked_lit)
    .hidden(d.stacked_hidden.iter().copied())
    .on_hover(|s: &mut App, _, idx| st(s).stacked_lit = idx)
    .on_toggle(|s: &mut App, _, i| toggle_hidden(&mut st(s).stacked_hidden, i))
    .build(cx);
    DocPage::of("stacked-bar-chart")
        .example(
            Example::new(
                "stacked-bar-chart-basic",
                "Series, legend and totals",
                with_note(cx, chart, note(s, cx, "stacked-bar-chart", "Hover a column, or select one below.")),
            )
            .description("Each column stacks the series in order; the legend names them and totals sit on top.")
            .code(
                r#"StackedBarChart::new(
    "render",
    "Render time",
    [
        StackedSeries::new("Layout", Tone::Accent),
        StackedSeries::new("Text", Tone::Success),
        StackedSeries::new("GPU", Tone::Warning),
    ],
    [
        StackedBar::new("Q1", [28.0, 34.0, 22.0]),
        StackedBar::new("Q2", [24.0, 31.0, 26.0]),
    ],
)
.height(180.0)
.active(s.hover)
.on_hover(|s: &mut App, _, idx| s.hover = idx)
.build(cx)"#,
            )
            .note("show_legend(false) and show_totals(false) drop the legend and the totals."),
        )
        .example(
            Example::new(
                "stacked-bar-chart-layouts",
                "Stacked, side by side or as shares",
                stack(cx, [demos(cx).child(layout_pick).child(lying_pick), laid]),
            )
            .description("Stacked compares the totals, Grouped the series with one another, Share what each is made of.")
            .code(r#"StackedBarChart::new("render", "Render time", series, bars)
    .layout(BarLayout::Grouped)
    .horizontal(true)
    .build(cx)"#)
            .note("StackedBar::estimated hatches the bars of a category whose values are not settled, here Q4."),
        )
        .example(
            Example::new("stacked-bar-chart-select", "Selectable columns", pick)
                .description("With on_select each column is also a button named by its bar, and the selected one is lit.")
                .code(r#"StackedBarChart::new("render", "Render time", series, bars)
    .height(160.0)
    .active(s.column)
    .on_select(|s: &mut App, _, idx| s.column = Some(idx))
    .build(cx)"#)
                .note("The legend, the totals and on_hover stay as they are."),
        )
        .build(s, cx)
}

pub fn diverging_bars(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let chart = DivergingBars::new(
        "diverging-bars-demo",
        "Frame time against the baseline",
        [
            DivergingItem::new("atlas", "Glyph atlas", 18.4).detail("Cache hit gain"),
            DivergingItem::new("batch", "Draw batching", 11.2).detail("Fewer submits"),
            DivergingItem::new("blur", "Backdrop blur", -8.6).detail("Extra pass"),
            DivergingItem::new("clip", "Clip stack", 5.4).detail("Tighter scissor"),
            DivergingItem::new("video", "Video decode", -14.2).detail("4K frame copy"),
        ],
    )
    .unit("%")
    .side_labels("Regression", "Improvement")
    .selected(d.diverging.clone())
    .on_select(|s: &mut App, _, id| {
        say(s, "diverging-bars", format!("Selected row {id}"));
        st(s).diverging = Some(id);
    })
    .build(cx);
    DocPage::of("diverging-bars")
        .example(
            Example::new(
                "diverging-bars-basic",
                "Gains and losses",
                with_note(cx, chart, note(s, cx, "diverging-bars", "Click a row.")),
            )
            .description(
                "Gains grow right of one shared zero, losses left, each value beside its bar.",
            )
            .code(
                r#"DivergingBars::new("delta", "Frame time against the baseline", [
    DivergingItem::new("atlas", "Glyph atlas", 18.4).detail("Cache hit gain"),
    DivergingItem::new("blur", "Backdrop blur", -8.6).detail("Extra pass"),
])
.unit("%")
.side_labels("Regression", "Improvement")
.selected(s.row.clone())
.on_select(|s: &mut App, _, id| s.row = Some(id))
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "diverging-bars-plain",
                "Without side labels",
                DivergingBars::new(
                    "diverging-bars-ms",
                    "Latency change",
                    [
                        DivergingItem::new("eu", "Frankfurt", -3.0),
                        DivergingItem::new("us", "Virginia", 1.5),
                        DivergingItem::new("ap", "Singapore", 6.0),
                    ],
                )
                .unit(" ms")
                .build(cx),
            )
            .code(
                r#"DivergingBars::new("latency", "Latency change", items).unit(" ms").build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn treemap(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let tiles = || {
        [
            TreemapTile::new("gpu", "GPU core", 42_800.0, 6.4).category("Renderer"),
            TreemapTile::new("layout", "Layout", 28_500.0, 3.1).category("Taffy"),
            TreemapTile::new("shaders", "Shaders", 19_200.0, -2.4).category("WGSL"),
            TreemapTile::new("text", "Text shaping", 14_600.0, 1.8).category("Glyphs"),
            TreemapTile::new("media", "Media", 9_400.0, -4.6).category("AV"),
            TreemapTile::new("a11y", "AccessKit", 7_100.0, 0.0).category("Assistive"),
            TreemapTile::new("audio", "Audio", 5_200.0, 2.9).category("DSP"),
        ]
    };
    let chart = Treemap::new("treemap-demo", "Runtime budget", tiles())
        .size(stage_w(cx, 680.0), 240.0)
        .value_prefix("$")
        .selected(d.treemap.clone())
        .on_select(|s: &mut App, _, id| {
            say(s, "treemap", format!("Selected tile {id}"));
            st(s).treemap = Some(id);
        })
        .build(cx);
    DocPage::of("treemap")
        .example(
            Example::new(
                "treemap-basic",
                "Sized by value, coloured by change",
                with_note(cx, chart, note(s, cx, "treemap", "Click a tile.")),
            )
            .description("A tile's area is its value; green grew, red shrank, grey held.")
            .code(
                r#"Treemap::new("budget", "Runtime budget", [
    TreemapTile::new("gpu", "GPU core", 42_800.0, 6.4).category("Renderer"),
    TreemapTile::new("shaders", "Shaders", 19_200.0, -2.4).category("WGSL"),
])
.size(680.0, 240.0)
.value_prefix("$")
.selected(s.tile.clone())
.on_select(|s: &mut App, _, id| s.tile = Some(id))
.build(cx)"#,
            )
            .note("Every tile takes the focus; Enter selects it."),
        )
        .example(
            Example::new(
                "treemap-small",
                "Small",
                Treemap::new("treemap-mini", "Runtime budget", tiles())
                    .size(320.0, 160.0)
                    .build(cx),
            )
            .description(
                "Tiles too small for their words keep only the value, then only the colour.",
            )
            .code(
                r#"Treemap::new("budget", "Runtime budget", tiles).size(320.0, 160.0).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn heatmap(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let hours = ["0h", "3h", "6h", "9h", "12h", "15h", "18h", "21h"];
    let rows = [
        ("Mon", [2.0, 1.0, 4.0, 18.0, 26.0, 31.0, 22.0, 9.0]),
        ("Tue", [1.0, 0.0, 6.0, 21.0, 29.0, 35.0, 24.0, 8.0]),
        ("Wed", [3.0, 1.0, 5.0, 24.0, 33.0, 38.0, 27.0, 12.0]),
        ("Thu", [2.0, 2.0, 7.0, 20.0, 30.0, 34.0, 25.0, 10.0]),
        ("Fri", [4.0, 1.0, 3.0, 16.0, 22.0, 26.0, 30.0, 19.0]),
    ];
    let chart = Heatmap::new(
        "heatmap-demo",
        "Visits by hour",
        hours,
        rows.iter().map(|(day, v)| HeatmapRow::new(*day, *v)),
    )
    .scale("Fewer", "More")
    .details(move |r, c| {
        let (day, v) = rows[r];
        vec![format!("{day} {}", hours[c]), format!("{} visits", v[c])]
    })
    .active(d.heatmap)
    .on_hover(|s: &mut App, _, cell| st(s).heatmap = cell)
    .on_select(|s: &mut App, _, (r, c)| say(s, "heatmap", format!("Selected row {r}, column {c}")))
    .build(cx);
    DocPage::of("heatmap")
        .example(
            Example::new(
                "heatmap-basic",
                "Rows by columns",
                with_note(cx, chart, note(s, cx, "heatmap", "Hover or click a cell.")),
            )
            .description("Each cell is one of five steps of one hue against the largest value.")
            .code(
                r#"Heatmap::new(
    "visits",
    "Visits by hour",
    ["0h", "3h", "6h", "9h"],
    [HeatmapRow::new("Mon", [2.0, 1.0, 4.0, 18.0])],
)
.scale("Fewer", "More")
.details(|row, col| vec![format!("{} visits", values[row][col])])
.on_select(|s: &mut App, _, (row, col)| s.cell = Some((row, col)))
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "heatmap-sparse",
                "Gaps and a tone",
                Heatmap::new(
                    "heatmap-dividends",
                    "Dividends by month",
                    ["Jan", "Feb", "Mar", "Apr", "May", "Jun"],
                    [
                        HeatmapRow::sparse(
                            "2024",
                            [Some(12.0), None, Some(18.0), None, None, Some(22.0)],
                        ),
                        HeatmapRow::sparse(
                            "2025",
                            [Some(14.0), None, Some(21.0), Some(4.0), None, Some(26.0)],
                        ),
                    ],
                )
                .tone(Tone::Success)
                .cell_height(28.0)
                .build(cx),
            )
            .description("A missing value is an empty cell, not a zero.")
            .code(
                r#"HeatmapRow::sparse("2024", [Some(12.0), None, Some(18.0)])
Heatmap::new("dividends", "Dividends by month", months, rows)
    .tone(Tone::Success)
    .cell_height(28.0)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn contribution_calendar(s: &App, cx: &Cx) -> El<App> {
    let activity = |seed: u32| -> Vec<u32> {
        (0..112u32)
            .map(|i| {
                let v = (i * 17 + (i % 7) * 5 + seed) % 13;
                v.saturating_sub(2)
            })
            .collect()
    };
    DocPage::of("contribution-calendar")
        .example(
            Example::new(
                "contribution-calendar-basic",
                "Sixteen weeks",
                ContributionCalendar::new("Commit activity", activity(3))
                    .key("contribution-calendar-demo")
                    .tone(Tone::Success)
                    .build(cx),
            )
            .description("A column per week, a row per day, each cell's shade its count against the busiest day.")
            .code(
                r#"ContributionCalendar::new("Commit activity", counts) // one count per day
    .key("commits")
    .tone(Tone::Success)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "contribution-calendar-variants",
                "Tone, cell size and legend",
                variants(
                    cx,
                    vec![
                        (
                            "Tone::Accent · cell_size(10)",
                            ContributionCalendar::new("Reviews", activity(7))
                                .key("contribution-calendar-small")
                                .tone(Tone::Accent)
                                .cell_size(10.0)
                                .build(cx),
                        ),
                        (
                            "Tone::Warning · no legend",
                            ContributionCalendar::new("Incidents", activity(11))
                                .key("contribution-calendar-bare")
                                .tone(Tone::Warning)
                                .cell_size(10.0)
                                .show_legend(false)
                                .build(cx),
                        ),
                    ],
                ),
            )
            .code(r#"ContributionCalendar::new("Reviews", counts)
    .tone(Tone::Accent)
    .cell_size(10.0)
    .show_legend(false)
    .build(cx)"#)
            .note("rows sets how many days a column holds; 7 is a week."),
        )
        .build(s, cx)
}

pub(super) fn default_gantt_tasks() -> Vec<GanttTask> {
    vec![
        GanttTask::new("core", "Core and layout", 0.0, 1.8, 1.0)
            .owner("Engine")
            .tone(Tone::Success),
        GanttTask::new("kit", "Kit components", 1.1, 3.2, 0.82)
            .owner("Design")
            .depends_on("core")
            .tone(Tone::Accent),
        GanttTask::new("audit", "Visual QA", 2.4, 3.9, 0.45)
            .owner("Perf")
            .depends_on("kit")
            .tone(Tone::Warning),
        GanttTask::milestone("ship", "v1.0 release", 3.85)
            .owner("Release")
            .depends_on("audit")
            .tone(Tone::Danger),
    ]
}

pub fn gantt_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let t = cx.theme();
    let zoom_pick = Segmented::new("gantt-zoom", "Zoom", ["Fit", "Expanded"])
        .selected(Some(d.gantt_zoom))
        .on_select(|s: &mut App, _, i| st(s).gantt_zoom = i)
        .build(cx);
    let mut builder = GanttChart::new(
        "gantt-chart-demo",
        "Project roadmap",
        ["W1", "W2", "W3", "W4"],
        d.gantt_tasks.clone(),
    )
    .header_label("Milestone")
    .today(2.65)
    .selected(d.gantt.clone())
    .on_select(|s: &mut App, _, id| {
        say(s, "gantt-chart", format!("Selected task {id}"));
        st(s).gantt = Some(id);
    })
    .on_move(|s: &mut App, _, id, ns, ne| {
        if let Some(tk) = st(s).gantt_tasks.iter_mut().find(|tk| tk.id == id) {
            tk.start = ns;
            tk.end = ne;
            let msg = format!("Moved {} to W{:.2}–W{:.2}", tk.name, ns + 1.0, ne + 1.0);
            say(s, "gantt-chart", msg);
        }
    })
    .on_resize(|s: &mut App, _, id, ns, ne| {
        if let Some(tk) = st(s).gantt_tasks.iter_mut().find(|tk| tk.id == id) {
            tk.start = ns;
            tk.end = ne;
            let msg = format!("Resized {} ({:.2}–{:.2})", tk.name, ns + 1.0, ne + 1.0);
            say(s, "gantt-chart", msg);
        }
    })
    .on_progress(|s: &mut App, _, id, p| {
        if let Some(tk) = st(s).gantt_tasks.iter_mut().find(|tk| tk.id == id) {
            tk.progress = p;
            let msg = format!("{} at {:.0}%", tk.name, p * 100.0);
            say(s, "gantt-chart", msg);
        }
    });
    if d.gantt_zoom == 1 {
        builder = builder.bucket_width(220.0);
    }
    let chart = col()
        .w_full()
        .gap(t.spacing.s3)
        .child(row().child(zoom_pick))
        .child(builder.build(cx));
    DocPage::of("gantt-chart")
        .example(
            Example::new(
                "gantt-chart-basic",
                "Tasks, dependencies, direct drag & milestones",
                with_note(
                    cx,
                    chart,
                    note(
                        s,
                        cx,
                        "gantt-chart",
                        "Drag bars to shift, drag edges to resize, or drag the progress handle.",
                    ),
                ),
            )
            .description("Bars run from start to end in bucket units with orthogonal dependency arrows, draggable rescheduling, edge resizing, and live progress scrubbing.")
            .code(
                r#"GanttChart::new("roadmap", "Project roadmap", ["W1", "W2", "W3", "W4"], [
    GanttTask::new("core", "Core and layout", 0.0, 1.8, 1.0).owner("Engine").tone(Tone::Success),
    GanttTask::new("kit", "Kit components", 1.1, 3.2, 0.82).owner("Design").depends_on("core"),
    GanttTask::milestone("ship", "v1.0 release", 3.85).depends_on("kit").tone(Tone::Danger),
])
.today(2.65)
.on_move(|s: &mut App, _, id, ns, ne| s.move_task(id, ns, ne))
.on_resize(|s: &mut App, _, id, ns, ne| s.resize_task(id, ns, ne))
.on_progress(|s: &mut App, _, id, p| s.set_progress(id, p))
.build(cx)"#,
            ),
        )
        .build(s, cx)
}
