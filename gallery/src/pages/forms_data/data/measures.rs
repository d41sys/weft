//! Gauges, meters and the small charts of dashboards: gauges, sparklines, breakdowns,
//! waterfalls, slopes, category and delta bars, trackers, stat cards, the level, usage and
//! context meters, rankings, cost waterfalls and guardrail funnels.

use weft::{Align, Builtin, Cx, El, Justify, col, icon, row, wrap_row};
use weft_kit::{
    BreakdownItem, BreakdownList, BreakdownScale, BridgeWaterfall, Button, ButtonSize,
    ButtonVariant, CategoryBar, CategorySlice, ContextMeter, ContextSegment, CostStage,
    CostWaterfall, Delta, DeltaBar, DeltaLabels, DotColumns, DotGlobe, Gauge, GaugeLabels,
    GuardrailFunnel, GuardrailGate, LevelMeter, LinearGauge, MetricCard, RankingChart,
    RankingEntry, Segmented, Slider, SlopeChart, SlopeItem, Sparkline, StatCard, Text, TextInk,
    Tone, Tracker, TrackerSlice, TrendPlot, TypeSize, UsageMeter, UsageQuota, WaterfallBar,
};

use super::{st, telemetry, variants};
use crate::App;
use crate::doc::{DocPage, Example, note, say, stack, stage_w, with_note};

pub fn gauge(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let value = d.gauge.value();
    let tone = if value >= 90.0 {
        Tone::Danger
    } else if value >= 75.0 {
        Tone::Warning
    } else {
        Tone::Accent
    };
    let live = col()
        .w_full()
        .gap(cx.theme().spacing.s3)
        .align(Align::Start)
        .child(
            Gauge::new("gauge-demo", "GPU load", value)
                .unit("%")
                .size(160.0)
                .tone(tone)
                .build(cx),
        )
        .child(
            Slider::new("gauge-value", "GPU load")
                .range(0.0, 100.0)
                .step(1.0)
                .bind(&d.gauge, |s: &mut App| &mut s.forms_data.data.gauge)
                .build(cx)
                .w(stage_w(cx, 320.0)),
        );
    DocPage::of("gauge")
        .example(
            Example::new("gauge-live", "A live value", live)
                .description(
                    "The arc fills to the value; the tone here follows thresholds of 75 and 90.",
                )
                .code(
                    r#"Gauge::new("gpu", "GPU load", s.load.value())
    .unit("%")
    .size(160.0)
    .tone(if s.load.value() >= 90.0 { Tone::Danger } else { Tone::Accent })
    .build(cx)"#,
                )
                .note("Drag the slider or use the arrow keys on it."),
        )
        .example(
            Example::new(
                "gauge-sizes",
                "Sizes and tones",
                variants(
                    cx,
                    vec![
                        (
                            "size(96)",
                            Gauge::new("gauge-cpu", "CPU", 42.0)
                                .unit("%")
                                .size(96.0)
                                .build(cx),
                        ),
                        (
                            "size(120) · Success",
                            Gauge::new("gauge-mem", "Memory", 71.0)
                                .unit("%")
                                .size(120.0)
                                .tone(Tone::Success)
                                .build(cx),
                        ),
                        (
                            "size(144) · stroke(14)",
                            Gauge::new("gauge-vram", "VRAM", 91.0)
                                .unit("%")
                                .size(144.0)
                                .stroke(14.0)
                                .tone(Tone::Danger)
                                .build(cx),
                        ),
                    ],
                ),
            )
            .code(
                r#"Gauge::new("vram", "VRAM", 91.0)
    .unit("%")
    .size(144.0)
    .stroke(14.0)
    .tone(Tone::Danger)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "gauge-range",
                "A range with bounds",
                Gauge::new("gauge-temp", "Core temperature", 68.0)
                    .range(20.0, 105.0)
                    .unit("°C")
                    .size(150.0)
                    .show_bounds(true)
                    .tone(Tone::Warning)
                    .build(cx),
            )
            .description("range maps any scale onto the arc; show_bounds writes its two ends.")
            .code(
                r#"Gauge::new("temp", "Core temperature", 68.0)
    .range(20.0, 105.0)
    .unit("°C")
    .show_bounds(true)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn linear_gauge(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let value = d.linear.value() as f32;
    let live = stack(
        cx,
        [
            LinearGauge::new("Cache quota", value)
                .key("linear-gauge-demo")
                .thresholds(0.7, 0.9)
                .readout(format!("{:.0}%", value * 100.0))
                .build(cx),
            Slider::new("linear-gauge-value", "Cache quota")
                .range(0.0, 1.0)
                .step(0.01)
                .bind(&d.linear, |s: &mut App| &mut s.forms_data.data.linear)
                .build(cx)
                .w(stage_w(cx, 320.0)),
        ],
    );
    DocPage::of("linear-gauge")
        .example(
            Example::new("linear-gauge-live", "Thresholds", live)
                .description("Past 70 % the ticks turn warning, past 90 % danger.")
                .code(
                    r#"LinearGauge::new("Cache quota", s.quota.value() as f32) // 0..=1
    .thresholds(0.7, 0.9)
    .readout(format!("{:.0}%", s.quota.value() * 100.0))
    .build(cx)"#,
                ),
        )
        .example(
            Example::new(
                "linear-gauge-variants",
                "Ticks, segments and labels",
                stack(
                    cx,
                    [
                        LinearGauge::new("CPU budget", 0.42).readout("2.39 ms").build(cx),
                        LinearGauge::new("Memory pressure", 0.78)
                            .segments(12)
                            .readout("56 MiB")
                            .build(cx),
                        LinearGauge::new("Upload", 0.55)
                            .ticks(24)
                            .labels(GaugeLabels::Percentage)
                            .base_tone(Tone::Success)
                            .build(cx),
                        LinearGauge::new("Health", 0.66)
                            .labels(GaugeLabels::Custom(vec![
                                "Poor".into(),
                                "Fair".into(),
                                "Good".into(),
                            ]))
                            .labels_above(true)
                            .ticks(30)
                            .build(cx),
                        Text::new("bar_only(true): the track alone")
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .mono(true)
                            .build(cx),
                        LinearGauge::new("Disk", 0.31).bar_only(true).height(8.0).build(cx),
                    ],
                ),
            )
            .note("Labels are written along ticks, so they need ticks(n).")
            .code(r#"LinearGauge::new("Memory pressure", 0.78).segments(12).readout("56 MiB").build(cx)
LinearGauge::new("Upload", 0.55).ticks(24).labels(GaugeLabels::Percentage).build(cx)
LinearGauge::new("Health", 0.66)
    .labels(GaugeLabels::Custom(vec!["Poor".into(), "Fair".into(), "Good".into()]))
    .labels_above(true)
    .ticks(30)
    .build(cx)
LinearGauge::new("Disk", 0.31).bar_only(true).height(8.0).build(cx)"#),
        )
        .build(s, cx)
}

pub fn sparkline(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let t = cx.theme();
    let spark_row = |idx: usize, label: &str, data: [f64; 9], delta: &str, tone: Tone| {
        let mut line = Sparkline::new(format!("sparkline-{idx}"), label.to_string(), data)
            .size(160.0, 28.0)
            .tone(tone)
            .delta(delta)
            .active(d.spark_hover[idx])
            .on_hover(move |s: &mut App, _, h| st(s).spark_hover[idx] = h);
        line = match idx {
            1 => line.area(true),
            2 => line.stepped(true),
            _ => line,
        };
        row()
            .w_full()
            .gap(t.spacing.s3)
            .align(Align::Center)
            .child(Text::new(label).build(cx).w(160.0))
            .child(line.build(cx))
    };
    DocPage::of("sparkline")
        .example(
            Example::new(
                "sparkline-rows",
                "Line, area and steps",
                stack(
                    cx,
                    [
                        spark_row(
                            0,
                            "Frames per second",
                            [116.0, 118.0, 119.0, 120.0, 118.5, 120.0, 120.0, 119.5, 120.0],
                            "+2.1%",
                            Tone::Success,
                        ),
                        spark_row(
                            1,
                            "p99 latency",
                            [4.4, 4.1, 3.8, 3.5, 3.1, 2.9, 2.7, 2.5, 2.39],
                            "-46%",
                            Tone::Accent,
                        ),
                        spark_row(
                            2,
                            "Open incidents",
                            [1.0, 1.0, 2.0, 2.0, 4.0, 3.0, 3.0, 1.0, 0.0],
                            "0 now",
                            Tone::Warning,
                        ),
                    ],
                ),
            )
            .description("A trend without axes, for tables and tiles; hovering reads one point.")
            .code(
                r#"Sparkline::new("fps", "Frames per second", values)
    .size(160.0, 28.0)
    .tone(Tone::Success)
    .delta("+2.1%")
    .area(true)      // or .stepped(true)
    .active(s.hover)
    .on_hover(|s: &mut App, _, idx| s.hover = idx)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "sparkline-color",
                "A colour of its own",
                Sparkline::new(
                    "sparkline-custom",
                    "Revenue",
                    [3.0, 5.0, 4.0, 6.0, 8.0, 7.0, 9.0, 11.0],
                )
                .size(240.0, 40.0)
                .color(t.colors.danger)
                .area(true)
                .build(cx),
            )
            .code(r#"Sparkline::new("revenue", "Revenue", values).size(240.0, 40.0).color(c.danger).area(true).build(cx)"#),
        )
        .build(s, cx)
}

pub fn breakdown_list(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let glyph = |b: Builtin| icon(b).size(14.0).color(t.colors.text_muted).el();
    let pages = BreakdownList::new(
        "breakdown-list-demo",
        "Top pages",
        [
            BreakdownItem::new("/docs", 4_820.0).prefix(glyph(Builtin::Folder)),
            BreakdownItem::new("/", 3_910.0).prefix(glyph(Builtin::Search)),
            BreakdownItem::new("/pricing", 1_270.0).prefix(glyph(Builtin::Play)),
            BreakdownItem::new("/blog", 860.0).prefix(glyph(Builtin::Folder)),
            BreakdownItem::new("/changelog", 410.0).prefix(glyph(Builtin::Clock)),
        ],
    )
    .headings("Page", "Visits")
    .on_press(|s: &mut App, _, idx| say(s, "breakdown-list", format!("Opened row {idx}")))
    .build(cx);
    let spend = BreakdownList::new(
        "breakdown-list-spend",
        "Spend by category",
        [
            BreakdownItem::new("Compute", 1_840.0),
            BreakdownItem::new("Storage", 420.0),
            BreakdownItem::new("Egress", 960.0),
            BreakdownItem::new("Support", 120.0),
            BreakdownItem::new("Logs", 80.0),
            BreakdownItem::new("DNS", 12.0),
        ],
    )
    .headings("Category", "USD")
    .scale(BreakdownScale::Total)
    .show_share(true)
    .sort(true)
    .limit(4, "Other")
    .color(t.colors.success)
    .build(cx);
    DocPage::of("breakdown-list")
        .example(
            Example::new(
                "breakdown-list-basic",
                "Ranked rows",
                with_note(cx, pages, note(s, cx, "breakdown-list", "Click a row.")),
            )
            .description(
                "A bar behind each row against the largest, with a prefix before its name.",
            )
            .code(
                r#"BreakdownList::new("pages", "Top pages", [
    BreakdownItem::new("/docs", 4_820.0).prefix(icon(Builtin::Folder).size(14.0).el()),
    BreakdownItem::new("/", 3_910.0),
])
.headings("Page", "Visits")
.on_press(|s: &mut App, _, idx| s.opened = Some(idx))
.build(cx)"#,
            ),
        )
        .example(
            Example::new("breakdown-list-share", "Shares, sorting and a limit", spend)
                .description(
                    "Against the total, sorted, with the rows past four gathered into Other.",
                )
                .code(
                    r#"BreakdownList::new("spend", "Spend by category", items)
    .scale(BreakdownScale::Total)
    .show_share(true)
    .sort(true)
    .limit(4, "Other")
    .color(c.success)
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

pub fn bridge_waterfall(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let chart = BridgeWaterfall::new(
        "bridge-waterfall-demo",
        "Quarterly MRR bridge",
        [
            WaterfallBar::total("start", "Start", 120.0),
            WaterfallBar::delta("new", "New", 46.0),
            WaterfallBar::delta("exp", "Expand", 28.0),
            WaterfallBar::delta("churn", "Churn", -18.0),
            WaterfallBar::delta("cnt", "Contract", -8.0),
            WaterfallBar::subtotal("end", "End"),
        ],
    )
    .size(stage_w(cx, 640.0), 240.0)
    .value_prefix("$")
    .value_suffix("k")
    .selected(d.waterfall.clone())
    .on_select(|s: &mut App, _, id| {
        say(s, "bridge-waterfall", format!("Selected step {id}"));
        st(s).waterfall = Some(id);
    })
    .build(cx);
    DocPage::of("bridge-waterfall")
        .example(
            Example::new(
                "bridge-waterfall-basic",
                "From a start to an end",
                with_note(cx, chart, note(s, cx, "bridge-waterfall", "Click a step.")),
            )
            .description("Totals stand on the axis, deltas float from the running sum, and a subtotal closes it.")
            .code(
                r#"BridgeWaterfall::new("mrr", "Quarterly MRR bridge", [
    WaterfallBar::total("start", "Start", 120.0),
    WaterfallBar::delta("new", "New", 46.0),
    WaterfallBar::delta("churn", "Churn", -18.0),
    WaterfallBar::subtotal("end", "End"),
])
.size(640.0, 240.0)
.value_prefix("$")
.value_suffix("k")
.on_select(|s: &mut App, _, id| s.step = Some(id))
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn slope_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let chart = SlopeChart::new(
        "slope-chart-demo",
        "Retention shift",
        "Q1",
        "Q4",
        [
            SlopeItem::new("ent", "Enterprise", 64.0, 86.0),
            SlopeItem::new("team", "Teams", 49.0, 61.0),
            SlopeItem::new("pro", "Pro", 41.0, 44.0),
            SlopeItem::new("free", "Starter", 33.0, 26.0),
        ],
    )
    .height(240.0)
    .value_suffix("%")
    .selected(d.slope.clone())
    .hovered(d.slope_hover.clone())
    .on_hover(|s: &mut App, _, id| st(s).slope_hover = id)
    .on_select(|s: &mut App, _, id| {
        say(s, "slope-chart", format!("Selected series {id}"));
        st(s).slope = Some(id);
    })
    .build(cx);
    DocPage::of("slope-chart")
        .example(
            Example::new(
                "slope-chart-basic",
                "Before and after",
                with_note(cx, chart, note(s, cx, "slope-chart", "Hover or click a series.")),
            )
            .description("One line per item between two rails; rises are success, falls danger.")
            .code(
                r#"SlopeChart::new("retention", "Retention shift", "Q1", "Q4", [
    SlopeItem::new("ent", "Enterprise", 64.0, 86.0),
    SlopeItem::new("free", "Starter", 33.0, 26.0),
])
.height(240.0)
.value_suffix("%")
.hovered(s.hover.clone())
.on_hover(|s: &mut App, _, id| s.hover = id)
.on_select(|s: &mut App, _, id| s.series = Some(id))
.build(cx)"#,
            )
            .note("The chart fills its width; the rails sit beside the longest words.")
            .note("Lines draw in from the first rail; the series under the pointer lights up and the others step back.")
            .note("Labels that would collide are pushed apart along each rail."),
        )
        .example(
            Example::new(
                "slope-chart-tones",
                "Tones of their own",
                SlopeChart::new(
                    "slope-chart-price",
                    "Price per seat",
                    "2025",
                    "2026",
                    [
                        SlopeItem::new("basic", "Basic", 8.0, 10.0).tone(Tone::Accent),
                        SlopeItem::new("plus", "Plus", 18.0, 20.0).tone(Tone::Accent),
                    ],
                )
                .height(180.0)
                .value_prefix("$")
                .build(cx),
            )
            .code(r#"SlopeItem::new("basic", "Basic", 8.0, 10.0).tone(Tone::Accent)"#),
        )
        .build(s, cx)
}

pub fn category_bar(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let bar = CategoryBar::new(
        "category-bar-demo",
        "Disk usage",
        [
            CategorySlice::new("Apps", 182.0).tone(Tone::Accent),
            CategorySlice::new("Photos", 96.0).tone(Tone::Success),
            CategorySlice::new("System", 41.0).tone(Tone::Warning),
            CategorySlice::new("Other", 27.0).tone(Tone::Neutral),
        ],
    )
    .total(512.0)
    .unit("GB")
    .selected(d.category)
    .on_select(|s: &mut App, _, idx| {
        st(s).category = idx;
        say(
            s,
            "category-bar",
            idx.map_or("Cleared".into(), |i| format!("Selected slice {i}")),
        );
    })
    .build(cx);
    DocPage::of("category-bar")
        .example(
            Example::new(
                "category-bar-basic",
                "Parts of a capacity",
                with_note(cx, bar, note(s, cx, "category-bar", "Click a slice or a legend row.")),
            )
            .description("Each slice is its share of the total; what is left of the total stays empty.")
            .code(
                r#"CategoryBar::new("disk", "Disk usage", [
    CategorySlice::new("Apps", 182.0).tone(Tone::Accent),
    CategorySlice::new("Photos", 96.0).tone(Tone::Success),
])
.total(512.0)
.unit("GB")
.selected(s.slice)
.on_select(|s: &mut App, _, idx| s.slice = idx)
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "category-bar-variants",
                "A budget cap and details",
                stack(
                    cx,
                    [
                        CategoryBar::new(
                            "category-bar-budget",
                            "Monthly budget",
                            [
                                CategorySlice::new("Compute", 1_840.0),
                                CategorySlice::new("Storage", 420.0),
                                CategorySlice::new("Egress", 960.0),
                            ],
                        )
                        .currency("$")
                        .cap(4_000.0)
                        .build(cx),
                        CategoryBar::new(
                            "category-bar-bundle",
                            "Bundle footprint",
                            [
                                CategorySlice::new("Renderer", 46.0).detail("46%"),
                                CategorySlice::new("Text", 24.0).detail("24%"),
                                CategorySlice::new("Kit", 19.0).detail("19%"),
                                CategorySlice::new("Media", 11.0).detail("11%"),
                            ],
                        )
                        .height(12.0)
                        .build(cx),
                    ],
                ),
            )
            .description("cap turns the bar into a budget card: allocated, remaining, and what runs over.")
            .code(r#"CategoryBar::new("budget", "Monthly budget", slices).currency("$").cap(4_000.0).build(cx)
CategoryBar::new("bundle", "Bundle footprint", [CategorySlice::new("Renderer", 46.0).detail("46%")])
    .height(12.0)
    .build(cx)"#),
        )
        .example(
            Example::new(
                "category-bar-storage",
                "How full a place is",
                stack(
                    cx,
                    [
                        CategoryBar::<App>::new(
                            "category-bar-storage-bar",
                            "Storage",
                            [
                                CategorySlice::new("Photos", 38.0).detail("38 GB"),
                                CategorySlice::new("Video", 21.0).detail("21 GB"),
                                CategorySlice::new("Other", 0.3).detail("300 MB"),
                            ],
                        )
                        .total(100.0)
                        .headline("59.3 GB of 100 GB used")
                        .free("Free", "40.7 GB")
                        .build(cx),
                        CategoryBar::<App>::new(
                            "category-bar-storage-over",
                            "Storage over the quota",
                            [
                                CategorySlice::new("Photos", 76.0).detail("76 GB"),
                                CategorySlice::new("Video", 42.0).detail("42 GB"),
                            ],
                        )
                        .total(100.0)
                        .headline("118 GB of 100 GB used")
                        .free("Free", "0 GB")
                        .build(cx),
                    ],
                ),
            )
            .description("headline says it first, in the danger colour once the slices pass the total; free ends the legend.")
            .code(
                r#"CategoryBar::new("storage", "Storage", slices)
    .total(100.0)
    .headline("59.3 GB of 100 GB used")
    .free("Free", "40.7 GB")
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn delta_bar(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let value = d.delta.value();
    let live = stack(
        cx,
        [
            DeltaBar::new("delta-bar-demo", "Throughput against last week", value)
                .max_abs(50.0)
                .build(cx),
            Slider::new("delta-bar-value", "Change")
                .range(-50.0, 50.0)
                .step(1.0)
                .bind(&d.delta, |s: &mut App| &mut s.forms_data.data.delta)
                .build(cx)
                .w(stage_w(cx, 320.0)),
        ],
    );
    DocPage::of("delta-bar")
        .example(
            Example::new("delta-bar-live", "A change around zero", live)
                .description("The bar grows right for a rise and left for a fall, out of max_abs.")
                .code(
                    r#"DeltaBar::new("throughput", "Throughput against last week", s.change.value())
    .max_abs(50.0)
    .build(cx)"#,
                ),
        )
        .example(
            Example::new(
                "delta-bar-direction",
                "When a fall is good",
                stack(
                    cx,
                    [
                        DeltaBar::new("delta-bar-fps", "Frames per second", 42.5)
                            .max_abs(100.0)
                            .build(cx),
                        DeltaBar::new("delta-bar-latency", "Frame p99 latency", -28.0)
                            .max_abs(100.0)
                            .increase_is_positive(false)
                            .build(cx),
                    ],
                ),
            )
            .description(
                "increase_is_positive(false) colours a fall in success, as for latency or cost.",
            )
            .code(
                r#"DeltaBar::new("latency", "Frame p99 latency", -28.0)
    .max_abs(100.0)
    .increase_is_positive(false)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn tracker(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let days = |bad: &[usize], slow: &[usize]| -> Vec<TrackerSlice> {
        (0..30)
            .map(|i| {
                let tone = if bad.contains(&i) {
                    Tone::Danger
                } else if slow.contains(&i) {
                    Tone::Warning
                } else {
                    Tone::Success
                };
                TrackerSlice::new(tone, format!("Day {}", i + 1))
            })
            .collect()
    };
    let strip = Tracker::new(
        "tracker-demo",
        "API gateway · 30 days",
        days(&[11], &[12, 21]),
    )
    .summary("99.94% uptime")
    .height(28.0)
    .selected(d.tracker)
    .on_select(|s: &mut App, _, idx| {
        st(s).tracker = Some(idx);
        say(s, "tracker", format!("Selected day {}", idx + 1));
    })
    .build(cx);
    DocPage::of("tracker")
        .example(
            Example::new(
                "tracker-basic",
                "Uptime",
                with_note(cx, strip, note(s, cx, "tracker", "Click a day.")),
            )
            .description("One slice per period in the tone of its state, with a summary in the header.")
            .code(
                r#"Tracker::new("gateway", "API gateway · 30 days", slices) // TrackerSlice::new(Tone::Success, "Day 1")
    .summary("99.94% uptime")
    .height(28.0)
    .selected(s.day)
    .on_select(|s: &mut App, _, idx| s.day = Some(idx))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "tracker-heights",
                "Heights and no header",
                Tracker::new("tracker-load", "Load", days(&[], &[4, 5, 6]))
                    .height(36.0)
                    .height_ratios((0..30).map(|i| 0.3 + ((i * 7) % 10) as f32 / 14.0))
                    .show_header(false)
                    .build(cx),
            )
            .description("height_ratios gives each slice its own height, as a bar strip of load.")
            .code(r#"Tracker::new("load", "Load", slices)
    .height(36.0)
    .height_ratios(ratios) // 0..=1 per slice
    .show_header(false)
    .build(cx)"#),
        )
        .build(s, cx)
}

pub fn stat_card(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    // Beside each other where there is room for three, else under each other.
    let narrow = crate::narrow(cx);
    let third = || {
        if narrow {
            col().w_full()
        } else {
            col().w(0.0).grow(1.0)
        }
    };
    let cards = if narrow { col() } else { row() }
        .w_full()
        .gap(t.spacing.s3)
        .child(
            third().child(
                StatCard::new("Frame p99", "2.39 ms")
                    .delta("-46%", Tone::Success)
                    .caption("120 Hz budget: 8.33 ms")
                    .sparkline([4.4, 3.8, 3.1, 2.7, 2.5, 2.39], Tone::Success)
                    .build(cx),
            ),
        )
        .child(
            third().child(
                StatCard::new("Error rate", "0.42%")
                    .delta("+0.1 pt", Tone::Danger)
                    .caption("Last 24 hours")
                    .sparkline([0.2, 0.25, 0.3, 0.28, 0.35, 0.42], Tone::Danger)
                    .build(cx),
            ),
        )
        .child(
            third().child(
                StatCard::new("Components", "340")
                    .delta("12 new", Tone::Accent)
                    .caption("Across 17 groups")
                    .build(cx),
            ),
        );
    DocPage::of("stat-card")
        .example(
            Example::new("stat-card-row", "A row of figures", cards)
                .description("A label, the figure, its change in a tone, a line of context and an optional trend.")
                .code(
                    r#"StatCard::new("Frame p99", "2.39 ms")
    .delta("-46%", Tone::Success)
    .caption("120 Hz budget: 8.33 ms")
    .sparkline([4.4, 3.8, 3.1, 2.7, 2.5, 2.39], Tone::Success)
    .build(cx)"#,
                )
                .note("The tone of the delta says whether the change is good, not which way it went."),
        )
        .example(
            Example::new(
                "stat-card-plain",
                "Figure only",
                col().w(240.0).child(StatCard::new("Open tickets", "18").build(cx)),
            )
            .code(r#"StatCard::new("Open tickets", "18").build(cx)"#),
        )
        .build(s, cx)
}

pub fn level_meter(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let live = stack(
        cx,
        [
            LevelMeter::new("level-meter-demo", "Input level")
                .level(d.level.value() as f32)
                .build(cx),
            Slider::new("level-meter-value", "Input level")
                .range(0.0, 1.0)
                .step(0.05)
                .bind(&d.level, |s: &mut App| &mut s.forms_data.data.level)
                .build(cx)
                .w(stage_w(cx, 320.0)),
        ],
    );
    let fixed = stack(
        cx,
        [0.1_f32, 0.5, 0.95].iter().enumerate().map(|(i, v)| {
            row()
                .w_full()
                .gap(cx.theme().spacing.s3)
                .align(Align::Center)
                .child(
                    Text::new(format!("level({v})"))
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .mono(true)
                        .build(cx)
                        .w(90.0),
                )
                .child(
                    LevelMeter::new(format!("level-meter-{i}"), format!("Level {v}"))
                        .level(*v)
                        .build(cx)
                        .w(0.0)
                        .grow(1.0),
                )
        }),
    );
    DocPage::of("level-meter")
        .example(
            Example::new("level-meter-live", "A live level", live)
                .description("Feed it the recording's level, 0 to 1, as it comes; the slider stands in for a microphone here.")
                .code(
                    r#"LevelMeter::new("mic", "Input level")
    .level(recording.level) // 0..=1
    .build(cx)"#,
                )
                .note("Tools hear it as a progress indicator named by its label."),
        )
        .example(
            Example::new("level-meter-levels", "Quiet, speaking, loud", fixed)
                .code(r#"LevelMeter::new("mic", "Input level").level(0.95).build(cx)"#),
        )
        .build(s, cx)
}

pub fn usage_meter(s: &App, cx: &Cx) -> El<App> {
    let meter = UsageMeter::new(
        "usage-meter-demo",
        "Pro workspace",
        "Resets in 11 days",
        [
            UsageQuota::new("AI tokens", 6.4, 10.0, "M"),
            UsageQuota::new("Build minutes", 840.0, 1000.0, "min"),
            UsageQuota::new("Artifact storage", 48.2, 50.0, "GB"),
        ],
    )
    .on_upgrade(|s: &mut App, _| say(s, "usage-meter", "Upgrade flow opened"))
    .build(cx);
    DocPage::of("usage-meter")
        .example(
            Example::new(
                "usage-meter-basic",
                "Quotas of a plan",
                with_note(cx, meter, note(s, cx, "usage-meter", "Press Upgrade.")),
            )
            .description("Each quota's bar turns warning, then danger, as it nears its limit.")
            .code(
                r#"UsageMeter::new("usage", "Pro workspace", "Resets in 11 days", [
    UsageQuota::new("AI tokens", 6.4, 10.0, "M"),
    UsageQuota::new("Build minutes", 840.0, 1000.0, "min"),
    UsageQuota::new("Artifact storage", 48.2, 50.0, "GB"),
])
.on_upgrade(|s: &mut App, _| s.upgrading = true)
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "usage-meter-quiet",
                "Plenty left",
                UsageMeter::new(
                    "usage-meter-free",
                    "Free",
                    "Resets tomorrow",
                    [UsageQuota::new("Requests", 120.0, 1000.0, "")],
                )
                .build(cx),
            )
            .code(r#"UsageMeter::new("usage", "Free", "Resets tomorrow", [UsageQuota::new("Requests", 120.0, 1000.0, "")]).build(cx)"#),
        )
        .build(s, cx)
}

pub fn context_meter(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let meter = ContextMeter::new(
        "context-meter-demo",
        "Atlas 4.5 Pro",
        128_000,
        [
            ContextSegment::new("System", 12_400, Tone::Accent),
            ContextSegment::new("Tools", 18_200, Tone::Success),
            ContextSegment::new("History", 41_600, Tone::Warning),
            ContextSegment::new("Cache", 9_800, Tone::Neutral),
        ],
    )
    .attachments(d.attachments.clone())
    .on_remove(|s: &mut App, _, id| {
        st(s).attachments.retain(|a| a.id != id);
        say(s, "context-meter", format!("Removed {id}"));
    })
    .on_compact(|s: &mut App, _| {
        st(s).attachments.truncate(1);
        say(s, "context-meter", "Compacted the context");
    })
    .build(cx);
    let reset = Button::new("context-meter-reset", "Restore attachments")
        .variant(ButtonVariant::Outline)
        .on_press(|s: &mut App, _| {
            st(s).attachments = telemetry::attachments();
            say(s, "context-meter", "Restored the attachments");
        })
        .build(cx);
    DocPage::of("context-meter")
        .example(
            Example::new(
                "context-meter-basic",
                "A context window",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .align(Align::Start)
                    .child(meter)
                    .child(reset)
                    .child(note(s, cx, "context-meter", "Remove a file or compact.")),
            )
            .description("What fills the model's window, by kind, with the attached files as removable pills.")
            .code(
                r#"ContextMeter::new("ctx", "Atlas 4.5 Pro", 128_000, [
    ContextSegment::new("System", 12_400, Tone::Accent),
    ContextSegment::new("History", 41_600, Tone::Warning),
])
.attachments(s.files.clone()) // ContextAttachment::new("att-1", "kit/src/ai_ops.rs", 6_400)
.on_remove(|s: &mut App, _, id| s.files.retain(|a| a.id != id))
.on_compact(|s: &mut App, _| s.files.truncate(1))
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "context-meter-compact",
                "A ring for the composer",
                wrap_row().gap(cx.theme().spacing.s4).children(
                    [("a", 42_000), ("b", 164_000), ("c", 193_000)].map(|(key, used)| {
                        ContextMeter::<App>::new(
                            format!("context-meter-ring-{key}"),
                            "Atlas 4.5 Pro",
                            200_000,
                            [ContextSegment::new("Used", used, Tone::Accent)],
                        )
                        .compact(true)
                        .build(cx)
                    }),
                ),
            )
            .description("compact keeps the ring and its percent; it warns as the room runs out.")
            .code(r#"ContextMeter::new("ctx", "Atlas 4.5 Pro", 200_000, segments).compact(true).build(cx)"#),
        )
        .build(s, cx)
}

pub fn ranking_chart(s: &App, cx: &Cx) -> El<App> {
    const PERIODS: [&str; 2] = ["This week", "Last week"];
    let period = s.forms_data.data.ranking_period;
    let entries = if period == 0 {
        [
            RankingEntry::new("Weft Metal", 120.0, "120 FPS", Tone::Success),
            RankingEntry::new("Weft wgpu", 108.0, "108 FPS", Tone::Accent),
            RankingEntry::new("WebGL canvas", 74.0, "74 FPS", Tone::Warning),
            RankingEntry::new("Browser DOM", 48.0, "48 FPS", Tone::Neutral),
        ]
    } else {
        [
            RankingEntry::new("Weft wgpu", 96.0, "96 FPS", Tone::Accent),
            RankingEntry::new("WebGL canvas", 81.0, "81 FPS", Tone::Warning),
            RankingEntry::new("Weft Metal", 78.0, "78 FPS", Tone::Success),
            RankingEntry::new("Browser DOM", 52.0, "52 FPS", Tone::Neutral),
        ]
    };
    let t = cx.theme();
    DocPage::of("ranking-chart")
        .example(
            Example::new(
                "ranking-chart-basic",
                "A leaderboard",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Segmented::new("ranking-chart-period", "Period", PERIODS)
                            .selected(Some(period))
                            .on_select(|s: &mut App, _, i| st(s).ranking_period = i)
                            .build(cx),
                    )
                    .child(
                        RankingChart::new("ranking-chart-demo", "Frame rate by renderer", entries)
                            .build(cx),
                    ),
            )
            .description("Rows in rank order, each bar against the leader.")
            .code(
                r#"RankingChart::new("bench", "Frame rate by renderer", [
    RankingEntry::new("Weft Metal", 120.0, "120 FPS", Tone::Success),
    RankingEntry::new("Weft wgpu", 108.0, "108 FPS", Tone::Accent),
    RankingEntry::new("WebGL canvas", 74.0, "74 FPS", Tone::Warning),
])
.build(cx)"#,
            )
            .note("Give the entries in rank order: the chart numbers them as they come and does not sort.")
            .note("Rows are keyed by name: switch the period and each one slides to its new rank."),
        )
        .build(s, cx)
}

pub fn cost_waterfall(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("cost-waterfall")
        .example(
            Example::new(
                "cost-waterfall-basic",
                "The cost of a run",
                CostWaterfall::new(
                    "cost-waterfall-demo",
                    [
                        CostStage::new("Prompt", 0.0042, Tone::Accent),
                        CostStage::new("Reasoning", 0.0118, Tone::Success),
                        CostStage::new("Tool I/O", 0.0054, Tone::Warning),
                        CostStage::new("Output", 0.0026, Tone::Accent),
                    ],
                )
                .build(cx),
            )
            .description(
                "Each stage starts where the one before ended; the header adds them up in USD.",
            )
            .code(
                r#"CostWaterfall::new("run", [
    CostStage::new("Prompt", 0.0042, Tone::Accent),
    CostStage::new("Reasoning", 0.0118, Tone::Success),
    CostStage::new("Tool I/O", 0.0054, Tone::Warning),
])
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn guardrail_funnel(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("guardrail-funnel")
        .example(
            Example::new(
                "guardrail-funnel-basic",
                "Policy gates",
                GuardrailFunnel::new(
                    "guardrail-funnel-demo",
                    "Guardrail pipeline",
                    [
                        GuardrailGate::new("PII redaction", 412, 0),
                        GuardrailGate::new("Schema validator", 410, 2),
                        GuardrailGate::new("Tool sandbox", 409, 1),
                        GuardrailGate::new("Output policy", 401, 8),
                    ],
                )
                .headings("Passed", "Blocked")
                .build(cx),
            )
            .description("Requests pass through each gate in order; each shows what passed and what it blocked.")
            .code(
                r#"GuardrailFunnel::new("gates", "Guardrail pipeline", [
    GuardrailGate::new("PII redaction", 412, 0), // name, passed, blocked
    GuardrailGate::new("Schema validator", 410, 2),
    GuardrailGate::new("Tool sandbox", 409, 1),
])
.headings("Passed", "Blocked")
.build(cx)"#,
            )
            .note("Each bar is what passed the gate, then what it blocked, against what entered the first gate."),
        )
        .build(s, cx)
}

/// The ranges of the demo card: a name, how a step of it is said, and the shape of its line.
const RANGES: [(&str, &str, u32); 3] = [
    ("1D", "min ago", 5),
    ("1W", "h ago", 3),
    ("1M", "days ago", 9),
];

/// 48 prices that end at 152.75, a different walk for each `seed`.
fn prices(seed: u32) -> Vec<f64> {
    let mut noise = seed.wrapping_mul(2_654_435_761);
    let walk: Vec<f64> = (0..48)
        .scan(0.0, |at, i| {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let step = f64::from(noise % 1000) / 1000.0 - 0.42;
            *at += step + 0.5 * (f64::from(i) * 0.4).sin() * 0.5;
            Some(*at)
        })
        .collect();
    let end = walk[47];
    walk.into_iter().map(|v| 152.75 + (v - end) * 1.6).collect()
}

const HOURS: [f64; 24] = [
    12.0, 9.0, 7.0, 5.0, 4.0, 6.0, 14.0, 28.0, 47.0, 63.0, 71.0, 68.0, 59.0, 66.0, 74.0, 81.0,
    77.0, 69.0, 58.0, 49.0, 41.0, 33.0, 24.0, 16.0,
];

pub fn metric_card(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let t = cx.theme();
    let way = DeltaLabels::new("Up", "Down", "No change");
    let wide = stage_w(cx, 480.0);

    let (_, ago, seed) = RANGES[d.metric_range];
    let values = prices(seed);
    let read = d.metric_read.unwrap_or(values.len() - 1);
    let (from, now) = (values[0], values[read]);
    let when = match (values.len() - 1 - read) * [30, 3, 1][d.metric_range] {
        0 => "Now".to_owned(),
        n => format!("{n} {ago}"),
    };
    let change = (now / from - 1.0) * 100.0;
    let tone = if values[values.len() - 1] >= from {
        Tone::Success
    } else {
        Tone::Danger
    };
    let trend = MetricCard::new("metric-card-trend", "ORBT", now)
        .number(|n| n.decimals(2))
        .mark(
            icon(Builtin::Globe)
                .size(18.0)
                .color(t.colors.text_muted)
                .el(),
        )
        .control(
            Segmented::new("metric-card-range", "Range", RANGES.map(|r| r.0))
                .size(ButtonSize::Small)
                .selected(Some(d.metric_range))
                .on_select(|s: &mut App, _, i| {
                    let d = st(s);
                    d.metric_range = i;
                    d.metric_read = None;
                })
                .build(cx),
        )
        .delta(
            Delta::new("metric-card-delta", change, &way)
                .decimals(2)
                .suffix("%"),
        )
        .caption(when.clone())
        .canvas(
            TrendPlot::new("metric-card-plot", "Price", values)
                .tone(tone)
                .baseline(from)
                .active(d.metric_read)
                .value_text(format!("{now:.2}, {when}"))
                .on_hover(|s: &mut App, _, i| st(s).metric_read = i)
                .build(cx),
        )
        .build(cx);

    let total: f64 = HOURS.iter().sum();
    let hour = d.metric_hour;
    let (count, of) = hour.map_or((total, "Today".to_owned()), |h| {
        (HOURS[h], format!("{h:02}:00 to {:02}:00", (h + 1) % 24))
    });
    let mut runs = MetricCard::new("metric-card-runs", "Agent runs", count);
    if hour.is_none() {
        // The change is of the whole day, not of the hour being read.
        runs = runs.delta(Delta::new("metric-card-runs-delta", 12.4, &way).suffix("%"));
    }
    let runs = runs
        .caption(of.clone())
        .canvas_inset(
            DotColumns::new("metric-card-hours", "Runs per hour", HOURS)
                .active(hour)
                .value_text(format!("{count}, {of}"))
                .on_hover(|s: &mut App, _, i| st(s).metric_hour = i)
                .build(cx),
        )
        .figure("Busiest hour", "15:00")
        .figure("Per hour", "41")
        .figure("Failed", "0.8%")
        .build(cx);

    let regions = MetricCard::new("metric-card-regions", "Requests", 48_210.0)
        .caption("Six regions, last hour")
        .canvas_inset(
            row().w_full().justify(Justify::Center).child(
                DotGlobe::new("metric-card-globe", "Regions", &d.globe, |s: &mut App| {
                    &mut st(s).globe
                })
                .size(240.0)
                .build(cx),
            ),
        )
        .build(cx);

    let held = |card: El<App>| col().w(wide).child(card);
    DocPage::of("metric-card")
        .example(
            Example::new("metric-card-basic", "A line that is read", held(trend))
                .description("Move over the plot, or give it the focus and use the arrow keys: the number, its change and the line under it follow. The canvas runs to the edges of the card.")
                .code(
                    r#"MetricCard::new("price", "ORBT", s.prices[read])
    .number(|n| n.decimals(2))
    .control(range)
    .delta(Delta::new("change", change, &way).suffix("%"))
    .caption(when)
    .canvas(
        TrendPlot::new("plot", "Price", s.prices.clone())
            .tone(Tone::Success)
            .baseline(s.prices[0])
            .active(s.read)
            .on_hover(|s: &mut App, _, i| s.read = i)
            .build(cx),
    )
    .build(cx)"#,
                )
                .note("The app keeps the index the plot is read at and gives the card its value, so one number is never said in two places."),
        )
        .example(
            Example::new("metric-card-columns", "Amounts per hour", held(runs))
                .description("DotColumns has a board of dots of its own, so it goes in canvas_inset, in line with the words. figure adds a small one to the row at the foot.")
                .code(
                    r#"MetricCard::new("runs", "Agent runs", count)
    .caption(when)
    .canvas_inset(
        DotColumns::new("hours", "Runs per hour", s.hours)
            .active(s.hour)
            .on_hover(|s: &mut App, _, i| s.hour = i)
            .build(cx),
    )
    .figure("Busiest hour", "15:00")
    .build(cx)"#,
                ),
        )
        .example(
            Example::new("metric-card-globe-demo", "Any element as the canvas", held(regions))
                .code(r#"MetricCard::new("requests", "Requests", 48_210.0).canvas_inset(globe).build(cx)"#),
        )
        .build(s, cx)
}
