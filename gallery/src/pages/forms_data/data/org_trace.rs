//! The OrgChart and TraceWaterfall pages: trees of people and of timed spans.

use std::rc::Rc;

use weft::{Cx, El};
use weft_kit::{
    OrgChart, OrgLabels, OrgNode, Tone, TraceLabels, TraceSpan, TraceWaterfall, ValueFormat,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, note, say, with_note};

/// Adds `id` to `ids`, or takes it out when it is there; says which it did.
fn toggle(ids: &mut Vec<String>, id: &str) -> bool {
    if let Some(i) = ids.iter().position(|x| x == id) {
        ids.remove(i);
        false
    } else {
        ids.push(id.to_string());
        true
    }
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
                )
                .child(
                    OrgNode::new("text", "Jonas Berg", "Text Lead")
                        .department("TYPE")
                        .tone(Tone::Danger),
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
        .node_size(176.0, 64.0)
        .gaps(12.0, 36.0)
        .labels(OrgLabels {
            reports: Rc::new(|n| format!("{n} direct reports")),
            toggle: "Reports of".into(),
        })
        .selected(d.org.clone())
        .hovered(d.org_hover.clone())
        .collapsed(d.org_collapsed.iter().cloned())
        .on_select(|s: &mut App, _, id| {
            say(s, "org-chart", format!("Selected {id}"));
            st(s).org = Some(id);
        })
        .on_hover(|s: &mut App, _, id| st(s).org_hover = id)
        .on_toggle(|s: &mut App, _, id| {
            let folded = toggle(&mut st(s).org_collapsed, &id);
            let words = if folded { "Collapsed" } else { "Expanded" };
            say(s, "org-chart", format!("{words} {id}"));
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
                    note(s, cx, "org-chart", "Hover or click a person, or fold a branch."),
                ),
            )
            .description(
                "A tidy top-down tree; the line of reports from the person in hand up to the root is lit, and a branch folds into its manager.",
            )
            .code(
                r#"let root = OrgNode::new("ceo", "Elena Rostova", "Chief Executive")
    .department("EXEC")
    .child(OrgNode::new("eng", "Marcus Chen", "VP Engineering").tone(Tone::Success));
OrgChart::new("org", "Organization", root)
    .node_size(176.0, 64.0)
    .labels(OrgLabels { reports: Rc::new(|n| format!("{n} direct reports")), toggle: "Reports of".into() })
    .selected(s.person.clone())
    .hovered(s.hover.clone())
    .collapsed(s.folded.iter().cloned())
    .on_select(|s: &mut App, _, id| s.person = Some(id))
    .on_hover(|s: &mut App, _, id| s.hover = id)
    .on_toggle(|s: &mut App, _, id| toggle(&mut s.folded, &id))
    .build(cx)"#,
            )
            .note("The arrows walk the tree: up to the manager, down to the first report, along the level.")
            .note("Every connector and card edge is one stroke; the lit line is the accent."),
        )
        .build(s, cx)
}

fn trace_spans() -> Vec<TraceSpan> {
    vec![
        TraceSpan::new("req", "frame.render", 0, 0.0, 2.39)
            .service("weft")
            .attr("frame", "4812")
            .attr("window", "main"),
        TraceSpan::new("diff", "tree.reconcile", 1, 0.08, 0.34)
            .service("core")
            .attr("nodes.changed", "37"),
        TraceSpan::new("keys", "keys.match", 2, 0.10, 0.12).service("core"),
        TraceSpan::new("events", "events.route", 2, 0.24, 0.16).service("core"),
        TraceSpan::new("text", "text.shape", 1, 0.42, 0.62)
            .service("coretext")
            .attr("runs", "128")
            .attr("cache.hits", "121"),
        TraceSpan::new("layout", "taffy.compute", 1, 1.04, 0.46)
            .service("layout")
            .attr("boxes", "2 304"),
        TraceSpan::new("metal", "metal.encode", 1, 1.50, 0.78)
            .service("gpu")
            .attr("draws", "412")
            .attr("pipeline", "rounded_rect"),
        TraceSpan::new("atlas", "atlas.upload", 2, 1.52, 0.18).service("gpu"),
        TraceSpan::new("present", "drawable.present", 2, 2.12, 0.27)
            .service("display")
            .attr("vsync", "on"),
    ]
}

pub fn trace_waterfall(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let spans = trace_spans();
    let chart = TraceWaterfall::new("trace-waterfall-demo", "Frame 4812", spans)
        .labels(TraceLabels {
            span: "Span".into(),
            duration: "Duration".into(),
            start: "Start".into(),
            share: "Of the trace".into(),
            children: "Child spans of".into(),
            ms: ValueFormat::unit(" ms", 2),
        })
        .label_width(220.0)
        .selected(d.trace.clone())
        .hovered(d.trace_hover.clone())
        .collapsed(d.trace_collapsed.iter().cloned())
        .on_select(|s: &mut App, _, id| {
            say(s, "trace-waterfall", format!("Selected span {id}"));
            st(s).trace = Some(id);
        })
        .on_hover(|s: &mut App, _, id| st(s).trace_hover = id)
        .on_toggle(|s: &mut App, _, id| {
            let folded = toggle(&mut st(s).trace_collapsed, &id);
            let words = if folded { "Folded" } else { "Opened" };
            say(s, "trace-waterfall", format!("{words} {id}"));
        })
        .build(cx);
    DocPage::of("trace-waterfall")
        .example(
            Example::new(
                "trace-waterfall-basic",
                "A frame, span by span",
                with_note(
                    cx,
                    chart,
                    note(s, cx, "trace-waterfall", "Hover or click a span, or fold one."),
                ),
            )
            .description(
                "Spans as a tree, each bar placed on the time axis by its start and duration and coloured by its service.",
            )
            .code(
                r#"TraceWaterfall::new("trace", "Frame 4812", vec![
    TraceSpan::new("req", "frame.render", 0, 0.0, 2.39).service("weft"),
    TraceSpan::new("text", "text.shape", 1, 0.42, 0.62).service("coretext").attr("runs", "128"),
])
.labels(labels) // TraceLabels { span, duration, start, share, children, ms }
.selected(s.span.clone())
.hovered(s.hover.clone())
.collapsed(s.folded.iter().cloned())
.on_select(|s: &mut App, _, id| s.span = Some(id))
.on_hover(|s: &mut App, _, id| s.hover = id)
.on_toggle(|s: &mut App, _, id| toggle(&mut s.folded, &id))
.build(cx)"#,
            )
            .note("Spans come in the order of the tree: a span's children follow it, one level deeper.")
            .note("A fold opens and closes as every section of the kit does; the axis steps by round numbers."),
        )
        .build(s, cx)
}
