//! Charts: bars, lines, pies, radars, funnels, candles, stacks, diverging bars, treemaps,
//! heatmaps, contribution calendars, Gantt charts and the month schedule.

use weft::{Cx, El, col};
use weft_kit::{
    BarChart, BarPoint, Button, ButtonSize, ButtonVariant, CalendarEvent, CalendarLabels,
    CalendarSchedule, Candle, CandlestickChart, ContributionCalendar, DivergingBars, DivergingItem,
    FunnelChart, FunnelStage, GanttChart, GanttTask, Heatmap, HeatmapRow, LineBarChart,
    LineBarPoint, LineChart, LineSeries, LineSpan, PieChart, PieLabels, PieSlice, RadarChart,
    RadarSeries, Segmented, StackedBar, StackedBarChart, StackedSeries, Tone, Treemap, TreemapTile,
    ValueFormat, toggle_hidden,
};

use super::{st, variants};
use crate::App;
use crate::doc::{DocPage, Example, MONTHS, WEEKDAYS, note, say, with_note};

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
    DocPage::of("bar-chart")
        .once_ui("data/barChart")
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

pub fn line_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    const CURVES: [&str; 3] = ["Smooth", "Straight", "Stepped"];
    let curve = Segmented::new("line-chart-curve", "Curve", CURVES)
        .selected(Some(d.line_curve))
        .on_select(|s: &mut App, _, i| {
            st(s).line_curve = i;
            say(s, "line-chart", format!("Curve: {}", CURVES[i]));
        })
        .build(cx);
    let chart = LineChart::new(
        "line-chart-demo",
        "Frame throughput",
        [
            LineSeries::new(
                "Metal FPS",
                [
                    104.0, 112.0, 118.0, 120.0, 116.0, 119.8, 120.0, 117.0, 109.0, 114.0, 119.0,
                    120.0,
                ],
            )
            .area(true),
            LineSeries::new(
                "CPU headroom",
                [
                    72.0, 84.0, 90.0, 96.0, 88.0, 97.0, 98.0, 92.0, 80.0, 86.0, 94.0, 99.0,
                ],
            ),
        ],
    )
    .x_labels([
        "0s", "5s", "10s", "15s", "20s", "25s", "30s", "35s", "40s", "45s", "50s", "55s",
    ])
    .height(220.0)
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
    let t = cx.theme();
    let c = &t.colors;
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
            LineSeries::new("Measured", actual)
                .color(c.accent)
                .unit("kW"),
            LineSeries::new("Forecast", forecast)
                .color(c.warning)
                .dashed(true)
                .unit("kW"),
            LineSeries::new("P10–P90", p90)
                .band(p10)
                .color(c.warning)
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
    .x_labels(hours.clone())
    .span(LineSpan::new(0, 12, "Training").color(c.text_muted))
    .span(LineSpan::new(12, 15, "Test"))
    .reference(6.0, "Export limit")
    .height(240.0)
    .hidden(d.forecast_hidden.iter().copied())
    .on_toggle(|s: &mut App, _, i| toggle_hidden(&mut st(s).forecast_hidden, i))
    .active(d.forecast_hover)
    .on_hover(|s: &mut App, _, idx| st(s).forecast_hover = idx)
    .build(cx);
    let prices = [
        0.212, 0.198, 0.187, 0.181, 0.184, 0.203, 0.246, 0.291, 0.274, 0.231, 0.189, 0.152, 0.138,
        0.141, 0.167, 0.205, 0.262, 0.316, 0.341, 0.307, 0.268, 0.241, 0.226, 0.219,
    ];
    let mean = prices.iter().sum::<f64>() / prices.len() as f64;
    let price_chart = LineChart::new(
        "line-chart-price-demo",
        "Day-ahead price",
        [LineSeries::new("Price", prices)
            .unit("EUR/kWh")
            .format(ValueFormat::Number(3))
            .area(true)],
    )
    .x_labels(hours)
    .stepped(true)
    .reference((mean * 1000.0).round() / 1000.0, "Mean")
    .height(180.0)
    .active(d.price_hover)
    .on_hover(|s: &mut App, _, idx| st(s).price_hover = idx)
    .build(cx);
    DocPage::of("line-chart")
        .once_ui("data/lineChart")
        .example(
            Example::new(
                "line-chart-basic",
                "Series and curves",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(curve)
                    .child(chart)
                    .child(note(s, cx, "line-chart", "Pick a curve, or hover and click the plot.")),
            )
            .description("One line per series over shared x labels; a series can fill the area under it.")
            .code(
                r#"LineChart::new("fps", "Frame throughput", [
    LineSeries::new("Metal FPS", [104.0, 112.0, 118.0, 120.0]).area(true),
    LineSeries::new("CPU headroom", [72.0, 84.0, 90.0, 96.0]),
])
.x_labels(["0s", "5s", "10s", "15s"])
.height(220.0)
.smooth(true) // the default; .smooth(false) is straight, .stepped(true) steps
.active(s.hover)
.on_hover(|s: &mut App, _, idx| s.hover = idx)
.build(cx)"#,
            )
            .note("The chart fills the width it is given; the height is the data theme's unless set.")
            .note("The crosshair glides between samples and the legend writes every series' value under it; idle, it writes the latest.")
            .note("Smooth curves never overshoot their values, so a peak stays a peak.")
            .note("With on_toggle each legend entry hides and shows its series; toggle_hidden flips one in a set."),
        )
        .example(
            Example::new("line-chart-energy", "Forecast against measured", forecast_chart)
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
.value_format(ValueFormat::Number(1))
.x_labels(hours)
.span(LineSpan::new(0, 12, "Training").color(c.text_muted))
.span(LineSpan::new(12, 15, "Test"))
.reference(6.0, "Export limit")
.build(cx)"#,
                )
                .note("A value that is not a number is a gap: the line breaks there and the legend writes a dash.")
                .note("Each legend value sits in a slot as wide as the series' widest value, so hovering never moves the legend.")
                .note("The units of the shown series are named once above the value axis."),
        )
        .example(
            Example::new("line-chart-price", "A format per series", price_chart)
                .description("Prices in three places, stepped, against their mean.")
                .code(
                    r#"LineChart::new("price", "Day-ahead price", [
    LineSeries::new("Price", prices)
        .unit("EUR/kWh")
        .format(ValueFormat::Number(3)),
])
.stepped(true)
.reference(mean, "Mean")
.build(cx)"#,
                ),
        )
        .example(
            Example::new(
                "line-chart-single",
                "One series in a card",
                LineChart::new(
                    "line-chart-stroke",
                    "Active users",
                    [LineSeries::new("Users", [12.0, 18.0, 15.0, 24.0, 31.0, 29.0, 38.0])
                        .area(true)],
                )
                .title("Active users")
                .description("Last seven days")
                .x_labels(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"])
                .height(160.0)
                .stroke_width(2.5)
                .build(cx),
            )
            .code(r#"LineChart::new("users", "Active users", [
    LineSeries::new("Users", values).area(true),
])
.title("Active users")
.description("Last seven days")
.height(160.0)
.stroke_width(2.5)
.build(cx)"#),
        )
        .build(s, cx)
}

pub fn line_bar_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let points = || {
        [
            LineBarPoint::new("Jan", 2_400.0, 48.0),
            LineBarPoint::new("Feb", 3_100.0, 44.0),
            LineBarPoint::new("Mar", 4_800.0, 52.0),
            LineBarPoint::new("Apr", 4_200.0, 39.0),
            LineBarPoint::new("May", 5_600.0, 34.0),
            LineBarPoint::new("Jun", 6_100.0, 31.0),
        ]
    };
    let chart = LineBarChart::new("line-bar-chart-demo", "Requests and p95 latency", points())
        .series_names("Requests", "p95 latency")
        .units("", "ms")
        .tones(Tone::Accent, Tone::Warning)
        .size(640.0, 200.0)
        .active(d.line_bar)
        .on_hover(|s: &mut App, _, idx| st(s).line_bar = idx)
        .on_select(|s: &mut App, _, idx| say(s, "line-bar-chart", format!("Selected month {idx}")))
        .build(cx);
    DocPage::of("line-bar-chart")
        .once_ui("data/lineBarChart")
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
                "Volume as bars and a rate as a line, each on its own scale, over one x axis.",
            )
            .code(
                r#"LineBarChart::new("traffic", "Requests and p95 latency", [
    LineBarPoint::new("Jan", 2_400.0, 48.0),
    LineBarPoint::new("Feb", 3_100.0, 44.0),
])
.series_names("Requests", "p95 latency")
.units("", "ms")
.tones(Tone::Accent, Tone::Warning)
.size(640.0, 200.0)
.on_select(|s: &mut App, _, idx| s.month = Some(idx))
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "line-bar-chart-tones",
                "Other tones",
                LineBarChart::new("line-bar-chart-alt", "Budget and spend", points())
                    .series_names("Budget", "Spend")
                    .units("$", "k")
                    .tones(Tone::Success, Tone::Danger)
                    .size(640.0, 160.0)
                    .build(cx),
            )
            .code(
                r#".series_names("Budget", "Spend")
.units("$", "k")
.tones(Tone::Success, Tone::Danger)"#,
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
        .once_ui("data/pieChart")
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
        .once_ui("data/divergingBars")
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
        .size(680.0, 240.0)
        .value_prefix("$")
        .selected(d.treemap.clone())
        .on_select(|s: &mut App, _, id| {
            say(s, "treemap", format!("Selected tile {id}"));
            st(s).treemap = Some(id);
        })
        .build(cx);
    DocPage::of("treemap")
        .once_ui("data/treemap")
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
        .once_ui("data/heatmap")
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

pub fn gantt_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let chart = GanttChart::new(
        "gantt-chart-demo",
        ["W1", "W2", "W3", "W4"],
        [
            GanttTask::new("core", "Core and layout", 0.0, 1.8, 1.0)
                .owner("Engine")
                .tone(Tone::Success),
            GanttTask::new("kit", "Kit components", 1.1, 3.2, 0.82)
                .owner("Design")
                .tone(Tone::Accent),
            GanttTask::new("audit", "Visual QA", 2.4, 3.9, 0.45)
                .owner("Perf")
                .tone(Tone::Warning),
            GanttTask::milestone("ship", "v1.0 release", 3.85)
                .owner("Release")
                .tone(Tone::Danger),
        ],
    )
    .today(2.65)
    .selected(d.gantt.clone())
    .on_select(|s: &mut App, _, id| {
        say(s, "gantt-chart", format!("Selected task {id}"));
        st(s).gantt = Some(id);
    })
    .build(cx);
    DocPage::of("gantt-chart")
        .example(
            Example::new(
                "gantt-chart-basic",
                "Tasks, progress and a milestone",
                with_note(cx, chart, note(s, cx, "gantt-chart", "Click a task.")),
            )
            .description("Bars run from start to end in bucket units, filled to their progress; the line is today.")
            .code(
                r#"GanttChart::new("roadmap", ["W1", "W2", "W3", "W4"], [
    GanttTask::new("core", "Core and layout", 0.0, 1.8, 1.0).owner("Engine").tone(Tone::Success),
    GanttTask::new("kit", "Kit components", 1.1, 3.2, 0.82).owner("Design"),
    GanttTask::milestone("ship", "v1.0 release", 3.85).tone(Tone::Danger),
])
.today(2.65)
.selected(s.task.clone())
.on_select(|s: &mut App, _, id| s.task = Some(id))
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// English month and weekday names for the schedule.
fn calendar_labels() -> CalendarLabels {
    CalendarLabels::new(MONTHS, WEEKDAYS)
        .navigation("Previous month", "Next month")
        .today("Today")
        .no_events("Nothing planned")
}

pub fn calendar_schedule(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let events = [
        CalendarEvent::new(4, "Design token review", "10:00", Tone::Accent),
        CalendarEvent::new(4, "Metal profiling", "14:30", Tone::Success),
        CalendarEvent::new(9, "Accessibility audit", "11:00", Tone::Warning),
        CalendarEvent::new(12, "Release candidate cut", "16:00", Tone::Danger),
        CalendarEvent::new(18, "v0.2 launch", "09:00", Tone::Success),
        CalendarEvent::new(22, "Office hours", "17:00", Tone::Accent),
    ];
    let chart = CalendarSchedule::new("calendar-schedule-demo", 2026, 12, d.calendar_day, events)
        .labels(&calendar_labels())
        .summary("6 events")
        .on_select_day(|s: &mut App, _, day| {
            st(s).calendar_day = day;
            say(s, "calendar-schedule", format!("Selected Dec {day}"));
        })
        .build(cx);
    DocPage::of("calendar-schedule")
        .once_ui("modules/calendar")
        .example(
            Example::new(
                "calendar-schedule-basic",
                "A month of events",
                with_note(cx, chart, note(s, cx, "calendar-schedule", "Click a day.")),
            )
            .description("A dot per event in its day; the selected day lists its events.")
            .code(
                r#"CalendarSchedule::new("schedule", 2026, 12, s.day, [
    CalendarEvent::new(4, "Design token review", "10:00", Tone::Accent),
    CalendarEvent::new(12, "Release candidate cut", "16:00", Tone::Danger),
])
.labels(&labels) // CalendarLabels::new(months, weekdays)
.summary("6 events")
.on_select_day(|s: &mut App, _, day| s.day = day)
.build(cx)"#,
            )
            .note("Without labels the months are written as numbers; give it the app's own words."),
        )
        .build(s, cx)
}
