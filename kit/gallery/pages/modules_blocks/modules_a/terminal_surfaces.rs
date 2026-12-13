//! Interactive gallery page for [`TerminalSurfaces`], [`TspHostModel`], and the allowlisted
//! `el`/CSS adapter.

use serde_json::json;
use weft::{Align, Cx, El, col, row};
use weft_kit::{
    Banner, Button, ButtonSize, ButtonVariant, Choice, DiffLabels, Segmented, TerminalSurfaces,
    TerminalSurfacesLabels, Tone, TspHostModel,
};
use weft_tsp::WireEvent;

use super::st;
use super::terminal_views::{ansi_labels, shell_viz_labels};
use crate::App;
use crate::doc::{DocPage, Example, readout};

fn apc(verb: &str, params: &str, body: &str) -> Vec<u8> {
    format!("\x1b_tsp;{verb};{params};{body}\x1b\\").into_bytes()
}

/// Constructs caller-supplied labels for [`TerminalSurfaces`].
pub fn tsp_labels() -> TerminalSurfacesLabels {
    TerminalSurfacesLabels {
        surface_label: "Terminal surfaces".into(),
        empty_title: "No open surfaces".into(),
        empty_detail: "Feed a TSP frame to render structured terminal UI.".into(),
        region_main: "Main region".into(),
        region_dock: "Dock region".into(),
        region_aside: "Aside region".into(),
        region_layer: "Layer overlay".into(),
        mode_inline: "Inline".into(),
        mode_screen: "Screen".into(),
        mode_flow: "Flow".into(),
        close: "Close".into(),
        submit: "Submit".into(),
        expand: "Expand".into(),
        collapse: "Collapse".into(),
        select_placeholder: "Select option".into(),
        search_placeholder: "Filter items".into(),
        table_label: "Surface data".into(),
        image_missing: "No blob image".into(),
        canvas_label: "Vector canvas".into(),
        command_palette_label: "Commands".into(),
        dialog_label: "Dialog".into(),
        popover_label: "Popover".into(),
        terminal: ansi_labels("Embedded Terminal"),
        shell_viz: shell_viz_labels("Pipeline"),
        diff: DiffLabels::default(),
    }
}

/// Seeds a multi-surface [`TspHostModel`] showcasing `Inline`, `Screen` (`main`/`aside`/`dock`/
/// `layer`), `Flow`, scoped CSS, allowlisted `el` `<form>`, `Diff`, `AnsiTerminal`, and `ShellViz`.
#[inline(never)]
pub fn sample_tsp_host() -> Box<TspHostModel> {
    let mut host = Box::new(TspHostModel::new(80, 18));

    // 1. Handshake + scoped CSS + initial ANSI output.
    host.feed_pty_bytes(&apc("query", "", ""));
    host.feed_pty_bytes(&apc(
        "style",
        "id=demo",
        ".tsp-form-card { padding: 10px; border: 1px var(--border); border-radius: 8px; background: var(--sunken); }\nlabel { color: var(--strong); }",
    ));
    host.feed_pty_bytes(
        b"\x1b[1;36m$\x1b[0m cargo test -p weft-tsp --locked\r\n\x1b[1;32m PASS \x1b[0m 52 protocol tests (0.4s)\r\n",
    );

    // 2. Inline surface with KPIs, chart, table, host block slot, and allowlisted `el` form.
    host.feed_pty_bytes(&apc(
        "open",
        "s=inline-demo",
        r#"{"mode":"inline","title":"Release Readiness"}"#,
    ));
    let el_form = concat!(
        r#"<div class="tsp-form-card">"#,
        r#"<form id="ship-form">"#,
        r#"<label>Release Tag</label>"#,
        r#"<input id="tag-in" name="tag" value="v1.4.0" placeholder="v1.4.0" />"#,
        r#"<checkbox id="dry-cb" name="dry_run" checked>Dry run before publish</checkbox>"#,
        r#"<radio id="ch-stable" name="channel" value="stable" checked>Stable</radio>"#,
        r#"<radio id="ch-beta" name="channel" value="beta">Beta</radio>"#,
        r#"<a id="notes-a" href="https://weft.dev/releases">View release notes</a>"#,
        r#"<button id="ship-btn" type="submit">Ship release</button>"#,
        r#"</form></div>"#,
    );
    let inline_ops = json!({
        "ops": [
            {"op": "add", "id": "in-root", "kind": "col", "props": {"gap": 10}},
            {"op": "add", "id": "slot-banner", "parent": "in-root", "kind": "box",
             "props": {"block": "host_banner", "title": "Host Block Slot", "message": "Rendered via TerminalSurfaces::on_block while sibling nodes use native 77-kind dispatch."}},
            {"op": "add", "id": "kpi-grid", "parent": "in-root", "kind": "grid", "props": {"columns": 3, "gap": 8}},
            {"op": "add", "id": "kpi-1", "parent": "kpi-grid", "kind": "stat",
             "props": {"label": "Node kinds", "value": "77 / 77", "delta": "100%", "tone": "success"}},
            {"op": "add", "id": "kpi-2", "parent": "kpi-grid", "kind": "stat",
             "props": {"label": "Frame budget", "value": "1,500", "caption": "Nodes / frame", "tone": "accent"}},
            {"op": "add", "id": "kpi-3", "parent": "kpi-grid", "kind": "stat",
             "props": {"label": "Latency p95", "value": "0.8 ms", "sparkline": [1.4, 1.1, 0.9, 1.0, 0.8], "tone": "accent"}},
            {"op": "add", "id": "checks-tbl", "parent": "in-root", "kind": "table",
             "props": {
                 "label": "Verification gates",
                 "columns": ["Gate", "Scope", "Result"],
                 "rows": [
                     ["fmt", "workspace", "pass"],
                     ["clippy -D warnings", "all targets", "pass"],
                     ["fuzz smoke", "el + css + apc", "pass"]
                 ]
             }},
            {"op": "add", "id": "el-box", "parent": "in-root", "kind": "box", "props": {"el": el_form}},
            {"op": "settle", "seq": 1}
        ]
    });
    host.feed_pty_bytes(&apc("frame", "s=inline-demo", &inline_ops.to_string()));

    // 3. Screen surface exercising all 4 regions: main, aside, dock, layer.
    host.feed_pty_bytes(&apc(
        "open",
        "s=screen-demo",
        r#"{"mode":"screen","title":"Operations Screen"}"#,
    ));
    let screen_ops = json!({
        "ops": [
            {"op": "add", "id": "sc-main", "kind": "col", "region": "main", "props": {"gap": 8}},
            {"op": "add", "id": "sc-hdr", "parent": "sc-main", "kind": "heading", "props": {"level": 3}, "text": "Live Terminal & Controls"},
            {"op": "add", "id": "sc-term", "parent": "sc-main", "kind": "terminal", "props": {"height": 130}},
            {"op": "add", "id": "sc-actions", "parent": "sc-main", "kind": "row", "props": {"gap": 8}},
            {"op": "add", "id": "run-check", "parent": "sc-actions", "kind": "button", "props": {"variant": "primary"}, "text": "Run Check"},
            {"op": "add", "id": "auto-tail", "parent": "sc-actions", "kind": "switch", "props": {"label": "Follow output", "checked": true}},
            {"op": "add", "id": "sc-aside", "kind": "panel", "region": "aside", "props": {"title": "Session Inspector"}},
            {"op": "add", "id": "sc-kv", "parent": "sc-aside", "kind": "key_value",
             "props": {"entries": [
                 {"key": "Protocol", "value": "TSP v1", "mono": true},
                 {"key": "Regions", "value": "4 active", "tone": "accent"},
                 {"key": "Credits", "value": "2 / 2", "tone": "success"}
             ]}},
            {"op": "add", "id": "sc-dock", "kind": "status_bar", "region": "dock",
             "props": {
                 "leading": [{"label": "screen", "tone": "accent"}, {"label": "main + aside + dock + layer"}],
                 "trailing": [{"label": "80x18", "mono": true}]
             }},
            {"op": "add", "id": "sc-layer", "kind": "toast", "region": "layer",
             "props": {"title": "Layer Overlay", "tone": "success"}, "text": "Anchored overlay active in Region::Layer."},
            {"op": "settle", "seq": 1}
        ]
    });
    host.feed_pty_bytes(&apc("frame", "s=screen-demo", &screen_ops.to_string()));

    // 4. Flow surface with Markdown, Diff, Code, and ShellViz.
    host.feed_pty_bytes(&apc(
        "open",
        "s=flow-demo",
        r#"{"mode":"flow","title":"Streaming Flow"}"#,
    ));
    let flow_ops = json!({
        "ops": [
            {"op": "add", "id": "fl-md", "kind": "markdown",
             "props": {"source": "### Structured Stream\nStreaming flow surfaces combine **Markdown**, `Code`, `Diff`, and `ShellViz` nodes in one bounded tree."}},
            {"op": "add", "id": "fl-diff", "kind": "diff",
             "props": {"title": "kit/src/lib.rs", "old": "mod tree_table;\nmod typography;\n", "new": "mod tree_table;\nmod tsp;\nmod typography;\n", "height": 110}},
            {"op": "add", "id": "fl-sv", "kind": "shell_viz",
             "props": {
                 "height": 190,
                 "presentation": {
                     "title": "verify.sh",
                     "mode": "raw",
                     "total_duration_ms": 900,
                     "rows": [
                         {"id": "s1", "index": 0, "raw": "cargo fmt --all -- --check", "pseudo": "Check formatting", "state": "ok", "started_ms": 0, "completed_ms": 300},
                         {"id": "s2", "index": 1, "raw": "cargo test -p weft-kit --test terminal_surfaces", "pseudo": "Run TSP host tests", "state": "ok", "started_ms": 300, "completed_ms": 900}
                     ]
                 }
             }},
            {"op": "settle", "seq": 1}
        ]
    });
    host.feed_pty_bytes(&apc("frame", "s=flow-demo", &flow_ops.to_string()));

    // Drain initial handshake/credit replies so the demo readout highlights interactive events.
    let _ = host.drain_outbound();
    host
}

fn format_wire_event(sid: &str, ev: &WireEvent) -> String {
    match ev {
        WireEvent::Click { id } => format!("{sid}: Click({id})"),
        WireEvent::Change { id, value } => format!("{sid}: Change({id} = {value})"),
        WireEvent::Submit { id, value } => format!(
            "{sid}: Submit({id} = {})",
            value
                .as_ref()
                .map_or_else(|| "null".to_string(), ToString::to_string)
        ),
        other => format!("{sid}: {}", other.to_json()),
    }
}

/// Gallery page for [`TerminalSurfaces`].
pub fn terminal_surfaces(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let surface_id = match m.tsp_mode {
        1 => "screen-demo",
        2 => "flow-demo",
        _ => "inline-demo",
    };

    let controls = row()
        .w_full()
        .align(Align::Center)
        .gap(t.spacing.s3)
        .child(
            Segmented::new(
                "tsp-mode-switch",
                "Surface mode",
                [
                    Choice::new("Inline"),
                    Choice::new("Screen"),
                    Choice::new("Flow"),
                ],
            )
            .selected(Some(m.tsp_mode))
            .size(ButtonSize::Small)
            .on_select(|s: &mut App, _, idx| {
                st(s).tsp_mode = idx;
                st(s).tsp_last_event = match idx {
                    1 => "Switched to Screen surface (main + aside + dock + layer)".into(),
                    2 => "Switched to Flow surface (markdown + diff + shell_viz)".into(),
                    _ => "Switched to Inline surface (KPIs + table + el form)".into(),
                };
            })
            .build(cx),
        )
        .child(
            Button::new("tsp-reset", "Reset session")
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small)
                .on_press(|s: &mut App, _| {
                    st(s).tsp_host = sample_tsp_host();
                    st(s).tsp_last_event = "Session reset".into();
                })
                .build(cx),
        );

    let renderer = TerminalSurfaces::new("tsp-demo", tsp_labels(), &m.tsp_host, |s: &mut App| {
        &mut *st(s).tsp_host
    })
    .surface(surface_id)
    .on_block(|sid, node, cx| {
        if node.props.get("block").and_then(|v| v.as_str()) == Some("host_banner") {
            let title = node
                .props
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Custom Block");
            let msg = node
                .props
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            Some(
                Banner::callout(format!("tsp-slot:{sid}:{}", node.id), Tone::Accent, msg)
                    .title(title)
                    .build(cx),
            )
        } else {
            None
        }
    })
    .on_open_url(|s: &mut App, _, url| {
        st(s).tsp_last_event = format!("Opened safe URL: {url}");
    })
    .on_outbound(|s: &mut App, _, sid, ev| {
        st(s).tsp_last_event = format_wire_event(&sid, &ev);
    })
    .build(cx);

    DocPage::of("terminal-surfaces")
        .example(
            Example::new(
                "tsp-host-modes",
                "77-Kind TSP Host Renderer & Allowlisted el/CSS Adapter",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(controls)
                    .child(renderer)
                    .child(readout(cx, "tsp-last-event", &m.tsp_last_event)),
            )
            .description(
                "Renders Terminal Surface Protocol v1 frames across Inline, Screen (main, aside, dock, layer), and Flow modes with exhaustive 77-kind dispatch, custom host block slots, allowlisted HTML/CSS forms, and outbound WireEvent encoding.",
            )
            .code(
                r#"TerminalSurfaces::new("tsp", labels, &s.host, |s| &mut s.host)
    .on_open_url(|s, _, url| s.opened = url)
    .on_outbound(|s, _, sid, ev| s.log(sid, ev))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
