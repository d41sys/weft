//! DevTools & Data Operations showcase (inspired by Datadog APM, Sentry, Stripe, PatternFly,
//! Notion, and Shopify Polaris): [`TraceWaterfall`], [`JsonViewer`], [`LogViewer`],
//! [`KanbanBoard`], and [`ContextualSaveBar`].

use weft::{Align, Cx, El, Role, col, row, text};
use weft_kit::{
    ContextualSaveBar, JsonValue, JsonViewer, KanbanBoard, LogEntry, LogLevel, LogViewer, Tone,
    TraceSpan, TraceWaterfall, apply_kanban_move,
};

use super::readout;
use crate::Kit;

pub fn devtools(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, sub: &str, body: El<Kit>| -> El<Kit> {
        col()
            .w_full()
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(
                col()
                    .gap(2.0)
                    .child(
                        text(title.to_string())
                            .role(Role::Heading)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(sub.to_string())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(body)
    };

    // 1. TraceWaterfall (Datadog / Sentry APM)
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
    let trace_panel = panel(
        "TraceWaterfall (APM Distributed Trace)",
        "Hierarchical span timing waterfall with ruler, duration bars, and span selection.",
        col()
            .w_full()
            .gap(8.0)
            .child(
                TraceWaterfall::new("dev-trace", spans)
                    .selected(s.dev_trace_sel.clone())
                    .on_select(|k: &mut Kit, _, id| {
                        k.dev_trace_sel = Some(id.clone());
                        k.dev_note = format!("Selected span `{id}`");
                    })
                    .build(cx),
            )
            .child(readout(
                t,
                "dev-note",
                if s.dev_note.is_empty() {
                    "Click a trace span, JSON branch, log level, or Kanban arrow".into()
                } else {
                    s.dev_note.clone()
                },
            )),
    );

    // 2. JsonViewer (Stripe / Sentry) + LogViewer (PatternFly / K8s)
    let payload = JsonValue::object([
        ("event", JsonValue::str("frame.committed")),
        ("fps", JsonValue::Number(120.0)),
        ("zero_unsafe", JsonValue::Bool(true)),
        (
            "metrics",
            JsonValue::object([
                ("p99_ms", JsonValue::Number(2.39)),
                ("crates", JsonValue::Number(151.0)),
                ("backend", JsonValue::str("Metal")),
            ]),
        ),
        (
            "themes",
            JsonValue::array([
                JsonValue::str("Zinc"),
                JsonValue::str("Penta"),
                JsonValue::str("Classic"),
            ]),
        ),
    ]);
    let json_panel = panel(
        "JsonViewer (Typed Tree)",
        "Collapsible JSON payload inspector with syntax-colored primitives and path copy.",
        JsonViewer::new("dev-json", payload, &s.dev_json_open)
            .max_height(228.0)
            .on_toggle(|k: &mut Kit, _, path| {
                if !k.dev_json_open.remove(&path) {
                    k.dev_json_open.insert(path.clone());
                }
                k.dev_note = format!("Toggled {path}");
            })
            .on_copy_path(|k: &mut Kit, _, path| {
                k.dev_note = format!("Copied path {path}");
            })
            .build(cx),
    );

    let logs = vec![
        LogEntry::new(
            "15:04:10.012",
            LogLevel::Info,
            "metal",
            "Command queue ready",
        ),
        LogEntry::new(
            "15:04:10.044",
            LogLevel::Info,
            "text",
            "CoreText atlas primed (2x)",
        ),
        LogEntry::new(
            "15:04:10.128",
            LogLevel::Warn,
            "layout",
            "Flex item clamped to min_w",
        ),
        LogEntry::new(
            "15:04:10.219",
            LogLevel::Error,
            "net",
            "Telemetry endpoint unreachable",
        ),
        LogEntry::new(
            "15:04:10.305",
            LogLevel::Info,
            "a11y",
            "AccessKit tree published",
        ),
    ];
    let log_panel = panel(
        "LogViewer (Filterable Stream)",
        "Severity filter chips, search bar, line numbers, and color-coded log lines.",
        LogViewer::new("dev-logs", logs)
            .level(s.dev_log_level)
            .query(&s.dev_log_query)
            .height(176.0)
            .on_level(|k: &mut Kit, _, lvl| {
                k.dev_log_level = lvl;
                k.dev_note = format!("Log level: {:?}", lvl);
            })
            .on_query(|k: &mut Kit, _, q| k.dev_log_query = q)
            .build(cx),
    );

    // 3. KanbanBoard (Notion / Linear) + ContextualSaveBar (Shopify Polaris)
    let kanban_panel = panel(
        "KanbanBoard & ContextualSaveBar",
        "Multi-column workflow board with card movement and dirty-state contextual save bar.",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                KanbanBoard::new("dev-kanban", s.dev_kanban.clone())
                    .on_move(|k: &mut Kit, _, mv| {
                        if apply_kanban_move(&mut k.dev_kanban, &mv) {
                            k.dev_dirty = true;
                            k.dev_note =
                                format!("Moved {} to column {}", mv.card_id, mv.to_col + 1);
                        }
                    })
                    .build(cx),
            )
            .child(
                ContextualSaveBar::new("dev-savebar", s.dev_dirty)
                    .message("Unsaved board changes")
                    .on_discard(|k: &mut Kit, _| {
                        k.dev_dirty = false;
                        k.dev_note = "Discarded board edits".into();
                    })
                    .on_save(|k: &mut Kit, _| {
                        k.dev_dirty = false;
                        k.dev_note = "Saved board changes".into();
                    })
                    .build(cx),
            ),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(trace_panel)
        .child(
            row()
                .w_full()
                .align(Align::Stretch)
                .gap(t.spacing.s4)
                .child(json_panel.w(0.0).grow(0.95))
                .child(log_panel.w(0.0).grow(1.15)),
        )
        .child(kanban_panel)
}
