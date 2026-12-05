//! DataViz & analytics page: RadarChart, FunnelChart, CandlestickChart, StackedBarChart,
//! and CalendarSchedule.

use weft::{Align, Cx, El, Role, col, row, text};
use weft_kit::{
    CalendarEvent, CalendarSchedule, Candle, CandlestickChart, FunnelChart, FunnelStage,
    RadarChart, RadarSeries, StackedBar, StackedBarChart, StackedSeries, Tone,
};

use super::readout;
use crate::Kit;

/// Builds the DataViz & analytics gallery page.
pub fn dataviz(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, blurb: &str, body: El<Kit>| {
        col()
            .w_full()
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(
                col()
                    .gap(3.0)
                    .child(
                        text(title)
                            .role(Role::Heading)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(text(blurb).font_size(t.text.xs.size).color(c.text_muted)),
            )
            .child(body)
    };

    let radar_panel = panel(
        "RadarChart (Spider / Polygon)",
        "Multi-series GPU vector polygon radar with concentric web rings and interactive vertex hover.",
        RadarChart::new(
            "dv-radar",
            "Engine benchmarks",
            ["FPS", "Memory", "Latency", "Text", "A11y", "Safety"],
            [
                RadarSeries::new("Metal", [98.0, 88.0, 94.0, 92.0, 95.0, 100.0], Tone::Accent),
                RadarSeries::new(
                    "WebGPU",
                    [78.0, 74.0, 70.0, 80.0, 85.0, 92.0],
                    Tone::Success,
                ),
            ],
        )
        .size(216.0)
        .active_axis(s.dv_radar_axis)
        .on_hover_axis(|k: &mut Kit, _, idx| k.dv_radar_axis = idx)
        .build(cx),
    );

    let funnel_panel = panel(
        "FunnelChart (Conversion Stages)",
        "Proportional conversion pipeline with stage volume labels and right-aligned retention percentages.",
        FunnelChart::new(
            "dv-funnel",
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
    );

    let candles = [
        Candle::new("Mon", 142.0, 148.5, 139.0, 146.2, 62.0),
        Candle::new("Tue", 146.2, 151.0, 144.0, 149.8, 78.0),
        Candle::new("Wed", 149.8, 152.4, 143.5, 145.1, 91.0),
        Candle::new("Thu", 145.1, 149.0, 141.8, 148.4, 68.0),
        Candle::new("Fri", 148.4, 156.2, 147.5, 154.9, 110.0),
        Candle::new("Sat", 154.9, 158.0, 151.2, 152.6, 54.0),
        Candle::new("Sun", 152.6, 161.4, 152.0, 159.8, 96.0),
    ];
    let candle_panel = panel(
        "CandlestickChart (OHLC + Volume)",
        "Financial OHLC wicks, bullish/bearish bodies, volume histogram strip, and live hover readout.",
        CandlestickChart::new("dv-candle", "WFT price", candles)
            .height(144.0)
            .active(s.dv_candle_hover)
            .on_hover(|k: &mut Kit, _, idx| k.dv_candle_hover = idx)
            .build(cx),
    );

    let stacked_panel = panel(
        "StackedBarChart (Multi-Series Breakdown)",
        "Proportional stacked columns with semantic series legend and live hover breakdown.",
        StackedBarChart::new(
            "dv-stacked",
            "Monthly render time",
            [
                StackedSeries::new("Layout", Tone::Accent),
                StackedSeries::new("Text", Tone::Success),
                StackedSeries::new("GPU", Tone::Warning),
            ],
            [
                StackedBar::new("Q1", [28.0, 34.0, 22.0]),
                StackedBar::new("Q2", [24.0, 31.0, 26.0]),
                StackedBar::new("Q3", [22.0, 28.0, 35.0]),
                StackedBar::new("Q4", [18.0, 25.0, 42.0]),
            ],
        )
        .height(140.0)
        .active(s.dv_stacked_hover)
        .on_hover(|k: &mut Kit, _, idx| k.dv_stacked_hover = idx)
        .build(cx),
    );

    let sched_events = [
        CalendarEvent::new(4, "Design token review", "10:00", Tone::Accent),
        CalendarEvent::new(4, "Metal 120 Hz profiling", "14:30", Tone::Success),
        CalendarEvent::new(9, "Accessibility audit", "11:00", Tone::Warning),
        CalendarEvent::new(12, "Release candidate cut", "16:00", Tone::Danger),
        CalendarEvent::new(18, "Weft v0.2 launch", "09:00", Tone::Success),
        CalendarEvent::new(22, "Community office hours", "17:00", Tone::Accent),
    ];
    let calendar_panel = panel(
        "CalendarSchedule (Monthly Event Grid)",
        "Interactive Gregorian monthly event grid with colored dot indicators and selected-day agenda.",
        col()
            .w_full()
            .gap(8.0)
            .child(
                CalendarSchedule::new("dv-cal", 2026, 12, s.dv_cal_day, sched_events)
                    .on_select_day(|k: &mut Kit, _, d| {
                        k.dv_cal_day = d;
                        k.dv_note = format!("Selected Dec {d}");
                    })
                    .build(cx),
            )
            .child(readout(
                t,
                "dv-note",
                if s.dv_note.is_empty() {
                    "Click any day cell to inspect scheduled events".into()
                } else {
                    s.dv_note.clone()
                },
            )),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(radar_panel))
                .child(col().w(0.0).grow(1.0).child(funnel_panel)),
        )
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(candle_panel))
                .child(col().w(0.0).grow(1.0).child(stacked_panel)),
        )
        .child(calendar_panel)
        .child(weft::el().h(16.0).shrink(0.0))
}
