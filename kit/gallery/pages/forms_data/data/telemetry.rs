//! Telemetry and spatial views: petals, token usage, endpoint health, the rotation ruler, the
//! section preview, the world map, the org chart and the trace waterfall.

use weft::{Cx, El};
use weft_kit::{
    ApiHealthMonitor, ContextAttachment, GeoArc, GeoMap, GeoPin, GeoPoint, HealthCheck,
    HealthState, OrgChart, OrgNode, PetalChart, PetalSlice, RotationRuler, SectionPreview,
    TokenDay, TokenModel, TokenUsageChart, Tone, TraceSpan, TraceWaterfall,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, note, say, with_note};

/// The files attached to the context meter's demo, as it starts and after a restore.
pub fn attachments() -> Vec<ContextAttachment> {
    vec![
        ContextAttachment::new("att-1", "kit/src/ai_ops.rs", 6_400),
        ContextAttachment::new("att-2", "core/src/layout.rs", 4_100),
        ContextAttachment::new("att-3", "kit/src/look.rs", 1_900),
    ]
}

pub fn petal_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let chart = PetalChart::new(
        "petal-chart-demo",
        "Runtime budgets",
        [
            PetalSlice::new("Layout", 92.0, "0.34 ms", Tone::Accent),
            PetalSlice::new("Text", 78.0, "0.52 ms", Tone::Success),
            PetalSlice::new("Shaders", 86.0, "0.61 ms", Tone::Warning),
            PetalSlice::new("Input", 96.0, "0.14 ms", Tone::Accent),
            PetalSlice::new("Audio", 68.0, "0.88 ms", Tone::Neutral),
            PetalSlice::new("Idle", 100.0, "0.00 ms", Tone::Success),
        ],
    )
    .center("0.42 ms", "Mean")
    .focused(d.petal)
    .hovered(d.petal_hover)
    .on_hover(|s: &mut App, _, idx| st(s).petal_hover = idx)
    .on_focus(|s: &mut App, _, idx| {
        st(s).petal = idx;
        say(
            s,
            "petal-chart",
            idx.map_or("Cleared the focus".into(), |i| format!("Focused petal {i}")),
        );
    })
    .build(cx);
    DocPage::of("petal-chart")
        .example(
            Example::new(
                "petal-chart-basic",
                "Budgets as petals",
                with_note(
                    cx,
                    chart,
                    note(s, cx, "petal-chart", "Hover or click a petal or a legend row."),
                ),
            )
            .description("Each petal's length is its value out of 100, over rings that measure it.")
            .code(
                r#"PetalChart::new("budgets", "Runtime budgets", [
    PetalSlice::new("Layout", 92.0, "0.34 ms", Tone::Accent),
    PetalSlice::new("Text", 78.0, "0.52 ms", Tone::Success),
])
.center("0.42 ms", "Mean")
.focused(s.petal)
.hovered(s.hover)
.on_hover(|s: &mut App, _, idx| s.hover = idx)
.on_focus(|s: &mut App, _, idx| s.petal = idx)
.build(cx)"#,
            )
            .note("The petals grow out of the hub one after another; the hub writes the petal under the pointer.")
            .note("Without center the hub writes the mean of the values as a percentage."),
        )
        .build(s, cx)
}

pub fn token_usage_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let chart = TokenUsageChart::new(
        "token-usage-chart-demo",
        [
            TokenModel::new("Pro", Tone::Accent, 3.50),
            TokenModel::new("Flash", Tone::Success, 0.45),
            TokenModel::new("Local", Tone::Warning, 0.00),
        ],
        [
            TokenDay::new("Mon", vec![180.0, 410.0, 220.0]),
            TokenDay::new("Tue", vec![240.0, 520.0, 190.0]),
            TokenDay::new("Wed", vec![210.0, 480.0, 260.0]),
            TokenDay::new("Thu", vec![310.0, 560.0, 210.0]),
            TokenDay::new("Fri", vec![285.0, 610.0, 240.0]),
            TokenDay::new("Sat", vec![140.0, 320.0, 180.0]),
            TokenDay::new("Sun", vec![195.0, 390.0, 205.0]),
        ],
    )
    .enabled(d.token_mask.clone())
    .selected_day(d.token_day)
    .on_toggle_model(|s: &mut App, _, idx| {
        if let Some(on) = st(s).token_mask.get_mut(idx) {
            *on = !*on;
        }
        let shown = st(s).token_mask.iter().filter(|on| **on).count();
        say(s, "token-usage-chart", format!("Models shown: {shown}"));
    })
    .on_select_day(|s: &mut App, _, idx| {
        st(s).token_day = idx;
        say(s, "token-usage-chart", format!("Selected day {idx}"));
    })
    .build(cx);
    DocPage::of("token-usage-chart")
        .example(
            Example::new(
                "token-usage-chart-basic",
                "Tokens per day by model",
                with_note(cx, chart, note(s, cx, "token-usage-chart", "Toggle a model or pick a day.")),
            )
            .description("Each day stacks the models' thousands of tokens; the readout prices the selected day.")
            .code(
                r#"TokenUsageChart::new(
    "tokens",
    [TokenModel::new("Pro", Tone::Accent, 3.50), TokenModel::new("Flash", Tone::Success, 0.45)],
    [TokenDay::new("Mon", vec![180.0, 410.0]), TokenDay::new("Tue", vec![240.0, 520.0])],
)
.enabled(s.models.clone()) // one bool per model
.selected_day(s.day)
.on_toggle_model(|s: &mut App, _, i| s.models[i] = !s.models[i])
.on_select_day(|s: &mut App, _, i| s.day = i)
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn api_health_monitor(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let monitor = ApiHealthMonitor::new(
        "api-health-monitor-demo",
        "api.weft.dev/v2/render",
        d.checks.clone(),
    )
    .selected(d.check)
    .incident_active(d.incident)
    .on_select(|s: &mut App, _, idx| {
        st(s).check = Some(idx);
        let ms = st(s).checks.get(idx).map_or(0, |c| c.latency_ms);
        say(
            s,
            "api-health-monitor",
            format!("Check {}: {ms} ms", idx + 1),
        );
    })
    .on_ping(|s: &mut App, _| {
        let down = st(s).incident;
        let (ms, code, state) = if down {
            (248, 503, HealthState::Outage)
        } else {
            (19, 200, HealthState::Healthy)
        };
        let d = st(s);
        if d.checks.len() >= 30 {
            d.checks.remove(0);
        }
        d.checks.push(HealthCheck::new("Just now", ms, code, state));
        d.check = Some(d.checks.len() - 1);
        say(
            s,
            "api-health-monitor",
            format!("Pinged: {ms} ms, HTTP {code}"),
        );
    })
    .on_toggle_incident(|s: &mut App, _| {
        let d = st(s);
        d.incident = !d.incident;
        let words = if d.incident {
            "Incident started"
        } else {
            "Incident resolved"
        };
        say(s, "api-health-monitor", words);
    })
    .build(cx);
    DocPage::of("api-health-monitor")
        .example(
            Example::new(
                "api-health-monitor-basic",
                "An endpoint's last 30 checks",
                with_note(
                    cx,
                    monitor,
                    note(s, cx, "api-health-monitor", "Ping, simulate an incident, or inspect a check."),
                ),
            )
            .description("A latency bar per check in the tone of its state, with uptime and p95 above.")
            .code(
                r#"ApiHealthMonitor::new("health", "api.weft.dev/v2/render", s.checks.clone())
    .selected(s.check)
    .incident_active(s.incident)
    .on_select(|s: &mut App, _, idx| s.check = Some(idx))
    .on_ping(|s: &mut App, _| s.checks.push(HealthCheck::new("Just now", 19, 200, HealthState::Healthy)))
    .on_toggle_incident(|s: &mut App, _| s.incident = !s.incident)
    .build(cx)"#,
            )
            .note("The monitor draws what it is given; the app does the pinging and keeps the checks."),
        )
        .build(s, cx)
}

pub fn rotation_ruler(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let ruler = RotationRuler::new("rotation-ruler-demo", "Horizon angle", d.rotation)
        .on_change(|s: &mut App, _, deg| {
            st(s).rotation = deg;
            say(s, "rotation-ruler", format!("Angle: {deg:.1}°"));
        })
        .build(cx);
    DocPage::of("rotation-ruler")
        .example(
            Example::new(
                "rotation-ruler-basic",
                "Straighten a photo",
                with_note(
                    cx,
                    ruler,
                    note(
                        s,
                        cx,
                        "rotation-ruler",
                        "Drag the ruler or use the arrow keys.",
                    ),
                ),
            )
            .description(
                "From -45° to 45° with a detent at 0°, over a preview of the tilted horizon.",
            )
            .code(
                r#"RotationRuler::new("horizon", "Horizon angle", s.degrees)
    .on_change(|s: &mut App, _, deg| s.degrees = deg)
    .build(cx)"#,
            )
            .note("Tools hear a slider from -45 to 45; the arrow keys turn it a degree."),
        )
        .build(s, cx)
}

pub fn section_preview(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let preview = SectionPreview::new("section-preview-demo", d.section, d.viewport)
        .chapter(d.chapter)
        .on_section(|s: &mut App, _, kind| {
            st(s).section = kind;
            say(s, "section-preview", format!("Section: {}", kind.label()));
        })
        .on_viewport(|s: &mut App, _, vp| {
            st(s).viewport = vp;
            say(s, "section-preview", format!("Viewport: {}", vp.label()));
        })
        .on_chapter(|s: &mut App, _, ch| {
            st(s).chapter = ch;
            say(s, "section-preview", format!("Chapter {}", ch + 1));
        })
        .on_action(|s: &mut App, _, words| say(s, "section-preview", words))
        .build(cx);
    DocPage::of("section-preview")
        .example(
            Example::new(
                "section-preview-basic",
                "Sections at three widths",
                with_note(cx, preview, note(s, cx, "section-preview", "Pick a section or a viewport.")),
            )
            .description("A live section on a stage the width of a desktop, a tablet or a phone.")
            .code(
                r#"SectionPreview::new("preview", s.section, s.viewport) // SectionKind, ViewportPreset
    .chapter(s.chapter)
    .on_section(|s: &mut App, _, kind| s.section = kind)
    .on_viewport(|s: &mut App, _, vp| s.viewport = vp)
    .on_chapter(|s: &mut App, _, ch| s.chapter = ch)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn geo_map(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let sfo = GeoPoint::new(37.77, -122.42);
    let nyc = GeoPoint::new(40.71, -74.01);
    let lon = GeoPoint::new(51.51, -0.13);
    let fra = GeoPoint::new(50.11, 8.68);
    let sin = GeoPoint::new(1.35, 103.82);
    let nrt = GeoPoint::new(35.68, 139.69);
    let syd = GeoPoint::new(-33.87, 151.21);
    let pin = |id: &str, name: &str, p: GeoPoint, ms: &str, tone: Tone| {
        GeoPin::new(id, name, p.lat, p.lon).metric(ms).tone(tone)
    };
    let map = GeoMap::new("geo-map-demo", "Edge regions")
        .size(680.0, 280.0)
        .pins([
            pin("sfo", "San Francisco", sfo, "11 ms", Tone::Accent),
            pin("nyc", "New York", nyc, "9 ms", Tone::Accent),
            pin("fra", "Frankfurt", fra, "14 ms", Tone::Success),
            pin("sin", "Singapore", sin, "22 ms", Tone::Warning),
            pin("nrt", "Tokyo", nrt, "18 ms", Tone::Success),
            pin("syd", "Sydney", syd, "26 ms", Tone::Warning),
        ])
        .arcs([
            GeoArc::new(sfo, nyc).tone(Tone::Accent),
            GeoArc::new(nyc, lon).tone(Tone::Accent),
            GeoArc::new(lon, fra).tone(Tone::Success),
            GeoArc::new(fra, sin)
                .tone(Tone::Warning)
                .label("Replication"),
            GeoArc::new(sin, nrt).tone(Tone::Success),
            GeoArc::new(sin, syd).tone(Tone::Warning),
        ])
        .selected(d.geo.clone())
        .on_select(|s: &mut App, _, id| {
            say(s, "geo-map", format!("Selected region {id}"));
            st(s).geo = Some(id);
        })
        .build(cx);
    DocPage::of("geo-map")
        .example(
            Example::new(
                "geo-map-basic",
                "Pins and routes",
                with_note(cx, map, note(s, cx, "geo-map", "Click a pin.")),
            )
            .description("A dotted world with a pin per place and curved arcs between them.")
            .code(
                r#"GeoMap::new("edges", "Edge regions")
    .size(680.0, 280.0)
    .pins([GeoPin::new("fra", "Frankfurt", 50.11, 8.68).metric("14 ms").tone(Tone::Success)])
    .arcs([GeoArc::new(GeoPoint::new(51.51, -0.13), GeoPoint::new(50.11, 8.68))])
    .selected(s.region.clone())
    .on_select(|s: &mut App, _, id| s.region = Some(id))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "geo-map-graticule",
                "With a graticule",
                GeoMap::new("geo-map-grid", "Offices")
                    .size(480.0, 200.0)
                    .graticule(true)
                    .pins([
                        pin("lon", "London", lon, "HQ", Tone::Accent),
                        pin("syd", "Sydney", syd, "APAC", Tone::Success),
                    ])
                    .build(cx),
            )
            .code(r#"GeoMap::new("offices", "Offices").size(480.0, 200.0).graticule(true).pins(pins).build(cx)"#),
        )
        .build(s, cx)
}

pub fn org_chart(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let root = OrgNode::new("ceo", "Elena Rostova", "Chief Executive")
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
    let chart = OrgChart::new("org-chart-demo", "Organization", root)
        .node_size(170.0, 64.0)
        .gaps(14.0, 30.0)
        .selected(d.org.clone())
        .collapsed(d.org_collapsed.iter().cloned())
        .on_select(|s: &mut App, _, id| {
            say(s, "org-chart", format!("Selected {id}"));
            st(s).org = Some(id);
        })
        .on_toggle(|s: &mut App, _, id| {
            let d = st(s);
            let words = if let Some(i) = d.org_collapsed.iter().position(|x| *x == id) {
                d.org_collapsed.remove(i);
                format!("Expanded {id}")
            } else {
                d.org_collapsed.push(id.clone());
                format!("Collapsed {id}")
            };
            say(s, "org-chart", words);
        })
        .build(cx);
    DocPage::of("org-chart")
        .example(
            Example::new(
                "org-chart-basic",
                "A team tree",
                with_note(
                    cx,
                    chart,
                    note(s, cx, "org-chart", "Click a person, or fold a branch."),
                ),
            )
            .description("A tidy top-down tree; a branch folds under its head.")
            .code(
                r#"let root = OrgNode::new("ceo", "Elena Rostova", "Chief Executive")
    .department("EXEC")
    .child(OrgNode::new("eng", "Marcus Chen", "VP Engineering").tone(Tone::Success));
OrgChart::new("org", "Organization", root)
    .node_size(170.0, 64.0)
    .gaps(14.0, 30.0)
    .selected(s.person.clone())
    .collapsed(s.folded.iter().cloned())
    .on_select(|s: &mut App, _, id| s.person = Some(id))
    .on_toggle(|s: &mut App, _, id| toggle(&mut s.folded, id))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn trace_waterfall(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let spans = vec![
        TraceSpan::new("req", "frame.render", 0, 0.0, 2.39)
            .service("weft")
            .tone(Tone::Accent),
        TraceSpan::new("diff", "tree.reconcile", 1, 0.08, 0.34)
            .service("core")
            .tone(Tone::Success),
        TraceSpan::new("text", "text.shape", 1, 0.42, 0.62)
            .service("coretext")
            .tone(Tone::Warning),
        TraceSpan::new("layout", "taffy.compute", 1, 1.04, 0.46)
            .service("layout")
            .tone(Tone::Accent),
        TraceSpan::new("metal", "metal.encode", 1, 1.50, 0.78)
            .service("gpu")
            .tone(Tone::Success),
        TraceSpan::new("present", "drawable.present", 2, 2.12, 0.27)
            .service("display")
            .tone(Tone::Danger),
    ];
    let chart = TraceWaterfall::new("trace-waterfall-demo", spans)
        .label_width(200.0)
        .selected(d.trace.clone())
        .on_select(|s: &mut App, _, id| {
            say(s, "trace-waterfall", format!("Selected span {id}"));
            st(s).trace = Some(id);
        })
        .build(cx);
    DocPage::of("trace-waterfall")
        .example(
            Example::new(
                "trace-waterfall-basic",
                "A trace",
                with_note(cx, chart, note(s, cx, "trace-waterfall", "Click a span.")),
            )
            .description(
                "Spans indented by depth, each bar placed by its start and duration on a ruler.",
            )
            .code(
                r#"TraceWaterfall::new("trace", vec![
    TraceSpan::new("req", "frame.render", 0, 0.0, 2.39).service("weft"),
    TraceSpan::new("text", "text.shape", 1, 0.42, 0.62).service("coretext").tone(Tone::Warning),
])
.label_width(200.0)
.selected(s.span.clone())
.on_select(|s: &mut App, _, id| s.span = Some(id))
.build(cx)"#,
            ),
        )
        .build(s, cx)
}
