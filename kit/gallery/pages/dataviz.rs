//! DataViz & analytics page: RadarChart, FunnelChart, CandlestickChart, StackedBarChart,
//! and CalendarSchedule.

use weft::{Align, Cx, El, col, row};
use weft_kit::{
    BridgeWaterfall, CalendarEvent, CalendarSchedule, Candle, CandlestickChart, FunnelChart,
    FunnelStage, GeoArc, GeoMap, GeoPin, GeoPoint, OrgChart, OrgNode, RadarChart, RadarSeries,
    SlopeChart, SlopeItem, StackedBar, StackedBarChart, StackedSeries, Tone, WaterfallBar,
};

use super::readout;
use crate::Kit;

/// Builds the DataViz & analytics gallery page.
pub fn dataviz(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();

    let panel = |title: &str, subtitle: &str, body: El<Kit>| super::panel(t, title, subtitle, body);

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
    let sched_count = format!("{} events", sched_events.len());
    let calendar_panel = panel(
        "CalendarSchedule (Monthly Event Grid)",
        "Interactive Gregorian monthly event grid with colored dot indicators and selected-day agenda.",
        col()
            .w_full()
            .gap(8.0)
            .child(
                CalendarSchedule::new("dv-cal", 2026, 12, s.dv_cal_day, sched_events)
                    .labels(&super::en_calendar())
                    .summary(sched_count)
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

    let slope_panel = panel(
        "SlopeChart (Before / After)",
        "2-point retention shift across tiers with collision-free labels and interactive focus.",
        SlopeChart::new(
            "dv-slope",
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
        .size(376.0, 196.0)
        .value_suffix("%")
        .selected(s.dv_slope_sel.clone())
        .on_select(|k: &mut Kit, _, id| {
            k.dv_slope_sel = Some(id.clone());
            k.dv_note = format!("Selected slope series: {id}");
        })
        .build(cx),
    );

    let waterfall_panel = panel(
        "BridgeWaterfall (MRR Bridge)",
        "Vertical financial bridge with anchored totals, floating deltas, and dashed connector rails.",
        BridgeWaterfall::new(
            "dv-wf",
            "Quarterly MRR bridge",
            [
                WaterfallBar::total("start", "Start", 120.0),
                WaterfallBar::delta("new", "New", 46.0),
                WaterfallBar::delta("exp", "Expand", 28.0),
                WaterfallBar::delta("churn", "Churn", -18.0),
                WaterfallBar::delta("cnt", "Contr.", -8.0),
                WaterfallBar::subtotal("end", "End"),
            ],
        )
        .size(376.0, 196.0)
        .value_prefix("$")
        .value_suffix("k")
        .selected(s.dv_wf_sel.clone())
        .on_select(|k: &mut Kit, _, id| {
            k.dv_wf_sel = Some(id.clone());
            k.dv_note = format!("Selected waterfall step: {id}");
        })
        .build(cx),
    );

    let org_root = OrgNode::new("ceo", "Elena Rostova", "Chief Executive")
        .department("EXEC")
        .tone(Tone::Accent)
        .child(
            OrgNode::new("eng", "Marcus Chen", "VP Engineering")
                .department("CORE")
                .tone(Tone::Success)
                .child(
                    OrgNode::new("gpu", "Sora Sato", "Graphics Lead")
                        .department("METAL")
                        .tone(Tone::Accent),
                )
                .child(
                    OrgNode::new("a11y", "Nadia Al-Mansoor", "A11y Lead")
                        .department("ACCESS")
                        .tone(Tone::Warning),
                ),
        )
        .child(
            OrgNode::new("des", "Clara Lindqvist", "VP Design")
                .department("SYSTEMS")
                .tone(Tone::Warning)
                .child(
                    OrgNode::new("tok", "Tomasz Nowak", "Design Tokens")
                        .department("CRAFT")
                        .tone(Tone::Success),
                ),
        );

    let org_panel = panel(
        "OrgChart (Hierarchical Team Tree)",
        "Tidy top-down organization tree with weft::Path orthogonal connectors and collapsible branches.",
        OrgChart::new("dv-org", "Weft organization", org_root)
            .node_size(182.0, 68.0)
            .gaps(16.0, 32.0)
            .selected(s.dv_org_sel.clone())
            .collapsed(s.dv_org_collapsed.iter().cloned())
            .on_select(|k: &mut Kit, _, id| {
                k.dv_org_sel = Some(id.clone());
                k.dv_note = format!("Selected org member: {id}");
            })
            .on_toggle(|k: &mut Kit, _, id| {
                if let Some(pos) = k.dv_org_collapsed.iter().position(|x| x == &id) {
                    k.dv_org_collapsed.remove(pos);
                    k.dv_note = format!("Expanded org branch: {id}");
                } else {
                    k.dv_org_collapsed.push(id.clone());
                    k.dv_note = format!("Collapsed org branch: {id}");
                }
            })
            .build(cx),
    );

    let sfo = GeoPoint::new(37.77, -122.42);
    let nyc = GeoPoint::new(40.71, -74.01);
    let lon = GeoPoint::new(51.51, -0.13);
    let fra = GeoPoint::new(50.11, 8.68);
    let sin = GeoPoint::new(1.35, 103.82);
    let nrt = GeoPoint::new(35.68, 139.69);
    let syd = GeoPoint::new(-33.87, 151.21);

    let geo_panel = panel(
        "GeoMap (Dotted Vector World Map)",
        "Pure 2D weft::Path dotted landmass with interactive region pins and curved replication arcs (0 deps, 0 Hz idle).",
        GeoMap::new("dv-geo", "Global edge clusters")
            .size(760.0, 290.0)
            .pins([
                GeoPin::new("sfo", "San Francisco", sfo.lat, sfo.lon)
                    .metric("11 ms")
                    .tone(Tone::Accent),
                GeoPin::new("nyc", "New York", nyc.lat, nyc.lon)
                    .metric("9 ms")
                    .tone(Tone::Accent),
                GeoPin::new("fra", "Frankfurt", fra.lat, fra.lon)
                    .metric("14 ms")
                    .tone(Tone::Success),
                GeoPin::new("sin", "Singapore", sin.lat, sin.lon)
                    .metric("22 ms")
                    .tone(Tone::Warning),
                GeoPin::new("nrt", "Tokyo", nrt.lat, nrt.lon)
                    .metric("18 ms")
                    .tone(Tone::Success),
                GeoPin::new("syd", "Sydney", syd.lat, syd.lon)
                    .metric("26 ms")
                    .tone(Tone::Warning),
            ])
            .arcs([
                GeoArc::new(sfo, nyc).tone(Tone::Accent),
                GeoArc::new(nyc, lon).tone(Tone::Accent),
                GeoArc::new(lon, fra).tone(Tone::Success),
                GeoArc::new(fra, sin).tone(Tone::Warning),
                GeoArc::new(sin, nrt).tone(Tone::Success),
                GeoArc::new(sin, syd).tone(Tone::Warning),
            ])
            .selected(s.dv_geo_sel.clone())
            .on_select(|k: &mut Kit, _, id| {
                k.dv_geo_sel = Some(id.clone());
                k.dv_note = format!("Selected map region: {id}");
            })
            .build(cx),
    );

    col()
        .key("dv-scroll")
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
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(slope_panel))
                .child(col().w(0.0).grow(1.0).child(waterfall_panel)),
        )
        .child(org_panel)
        .child(geo_panel)
        .child(weft::el().h(16.0).shrink(0.0))
}
