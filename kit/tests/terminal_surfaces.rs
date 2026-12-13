//! End-to-end integration tests for `TerminalSurfaces<S>`, `TspHostModel`, the allowlisted `el`/CSS
//! adapter, 77-kind exhaustive rendering, mutated-corpus fuzz smoke tests, and JSONL replay tape
//! verification with outbound TSP `e` event assertions.

#![forbid(unsafe_code)]

mod common;

use serde_json::{Value, json};
use weft::{Cx, El, Runtime, Theme, col};
use weft_kit::{
    AnsiTerminalLabels, CssDisplay, CssParseError, DiffLabels, ElParseError, ElTag, MAX_CSS_BYTES,
    MAX_CSS_DECLS_PER_RULE, MAX_CSS_RULES, MAX_EL_CHILDREN, MAX_EL_DEPTH, MAX_OUTBOUND_EVENTS,
    MAX_UI_STATE_ENTRIES, ShellVizLabels, TSP_MAX_RENDER_NODES, TerminalSurfaces,
    TerminalSurfacesLabels, TspHostModel, parse_css_color, parse_el_tree, parse_inline_style,
    parse_scoped_css, resolve_el_css,
};
use weft_tsp::{ApcEvent, ApcParser, NodeKind, ReplayTape, WireEvent};

fn demo_labels() -> TerminalSurfacesLabels {
    TerminalSurfacesLabels {
        surface_label: "Terminal surfaces".into(),
        empty_title: "No active surfaces".into(),
        empty_detail: "Waiting for TSP frames".into(),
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
        select_placeholder: "Choose option".into(),
        search_placeholder: "Search".into(),
        table_label: "Data table".into(),
        image_missing: "Unavailable image".into(),
        canvas_label: "Vector canvas".into(),
        command_palette_label: "Command palette".into(),
        dialog_label: "Dialog".into(),
        popover_label: "Popover".into(),
        terminal: AnsiTerminalLabels {
            title: "Terminal".into(),
            copy: "Copy".into(),
            copied: "Copied".into(),
            expand: "Expand".into(),
            collapse: "Collapse".into(),
            jump_to_tail: "Jump to end".into(),
            output_list: "Terminal output".into(),
        },
        shell_viz: ShellVizLabels {
            title: "Shell pipeline".into(),
            mode_group: "Mode".into(),
            mode_raw: "Raw".into(),
            mode_pseudo: "Pseudo".into(),
            layers_group: "Layers".into(),
            layer_color: "Color".into(),
            layer_inline: "Inline".into(),
            layer_idioms: "Idioms".into(),
            layer_effects: "Effects".into(),
            layer_unwrap: "Unwrap".into(),
            play: "Play".into(),
            pause: "Pause".into(),
            step_back: "Step back".into(),
            step_forward: "Step forward".into(),
            reset: "Reset".into(),
            live: "Live".into(),
            scrubber: "Timeline".into(),
            speed_group: "Speed".into(),
            speeds: vec![(1.0, "1x".into())],
            rows_list: "Steps".into(),
            inspector_title: "Inspector".into(),
            inspector_command: "Command".into(),
            inspector_status: "Status".into(),
            inspector_watches: "Watches".into(),
            inspector_effects: "Effects".into(),
            inspector_output: "Output".into(),
            state_pending: "Pending".into(),
            state_running: "Running".into(),
            state_ok: "Ok".into(),
            state_fail: "Fail".into(),
            state_skipped: "Skipped".into(),
            expand: "Expand".into(),
            collapse: "Collapse".into(),
        },
        diff: DiffLabels::default(),
    }
}

fn apc_frame(verb: &str, params: &str, body: &str) -> Vec<u8> {
    format!("\x1b_tsp;{verb};{params};{body}\x1b\\").into_bytes()
}

struct HostApp {
    host: TspHostModel,
    opened_urls: Vec<String>,
    events: Vec<(String, WireEvent)>,
}

fn host_view(s: &HostApp, cx: &Cx) -> El<HostApp> {
    col().w_full().pad(8.0).child(
        TerminalSurfaces::new("tsp", demo_labels(), &s.host, |app: &mut HostApp| {
            &mut app.host
        })
        .on_open_url(|app, _, url| app.opened_urls.push(url))
        .on_outbound(|app, _, sid, ev| app.events.push((sid, ev)))
        .build(cx),
    )
}

#[test]
fn all_77_node_kinds_render_without_panic_and_expose_a11y() {
    assert_eq!(NodeKind::ALL.len(), 77, "TSP v1 defines 77 node kinds");

    let mut host = TspHostModel::new(100, 30);
    host.feed_pty_bytes(&apc_frame(
        "open",
        "s=all77",
        r#"{"mode":"flow","title":"All 77 Kinds"}"#,
    ));

    let mut ops = Vec::new();
    ops.push(json!({"op": "add", "id": "root", "kind": "col", "props": {"gap": 4}}));

    for (idx, kind) in NodeKind::ALL.iter().enumerate() {
        let id = format!("k-{idx}-{}", kind.as_str());
        let props = match kind {
            NodeKind::Link => json!({"href": "https://weft.dev/docs"}),
            NodeKind::Sparkline => json!({"values": [1.0, 3.0, 2.0, 5.0]}),
            NodeKind::BarChart => {
                json!({"points": [{"label": "a", "value": 4.0}, {"label": "b", "value": 9.0}]})
            }
            NodeKind::LineChart => json!({"series": [{"name": "s1", "values": [1.0, 2.0, 4.0]}]}),
            NodeKind::RadioGroup | NodeKind::Select | NodeKind::Combobox | NodeKind::Segmented => {
                json!({"label": id, "options": ["one", "two"], "value": "one"})
            }
            NodeKind::Slider => json!({"label": id, "min": 0.0, "max": 10.0, "value": 5.0}),
            NodeKind::Progress => json!({"label": id, "value": 0.65}),
            NodeKind::Table => json!({"columns": ["A", "B"], "rows": [["1", "2"]]}),
            NodeKind::Canvas => json!({
                "width": 120,
                "height": 60,
                "shapes": [
                    {"kind": "rect", "x": 4, "y": 4, "w": 30, "h": 20, "fill": "#3b82f6"},
                    {"kind": "line", "x": 0, "y": 50, "x2": 120, "y2": 10, "stroke": "var(--accent)"}
                ]
            }),
            NodeKind::Diff => json!({"old": "a\n", "new": "b\n", "height": 80}),
            NodeKind::Code => json!({"lang": "rust", "source": "fn main() {}"}),
            NodeKind::Markdown => json!({"source": "**bold** and `code`"}),
            NodeKind::Math => json!({"tex": "x^2 + y^2 = z^2"}),
            NodeKind::Kbd => json!({"keys": ["Cmd", "K"]}),
            NodeKind::Stat => {
                json!({"label": "Throughput", "value": "99.4%", "delta": "+1.2%", "tone": "success"})
            }
            NodeKind::KeyValue => json!({"entries": [{"key": "Mode", "value": "flow"}]}),
            NodeKind::Timeline => json!({"items": [{"title": "Boot", "time": "00:01"}]}),
            NodeKind::Breadcrumb => json!({"items": ["root", "tsp", "view"]}),
            NodeKind::CommandPalette => json!({"label": "Commands", "options": ["Build", "Test"]}),
            NodeKind::Icon | NodeKind::IconButton => json!({"icon": "search", "label": "Find"}),
            _ => json!({"label": id}),
        };
        ops.push(json!({
            "op": "add",
            "id": id,
            "parent": "root",
            "kind": kind.as_str(),
            "props": props,
            "text": format!("node {}", kind.as_str()),
        }));
    }
    ops.push(json!({"op": "settle", "seq": 1}));

    let frame_body = json!({"ops": ops}).to_string();
    host.feed_pty_bytes(&apc_frame("frame", "s=all77", &frame_body));
    assert_eq!(host.error_count(), 0, "all 77 node kinds applied cleanly");

    let mut rt = Runtime::new(
        HostApp {
            host,
            opened_urls: Vec::new(),
            events: Vec::new(),
        },
        host_view,
        (1100.0, 2400.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    let _ = rt.frame();

    // Spot-check rendered geometry across every taxonomy category.
    assert!(rt.rect_of("tsp:s:all77").is_some());
    assert!(rt.rect_of("tsp:s:all77:n:k-0-box").is_some());
    assert!(rt.rect_of("tsp:s:all77:n:k-38-button").is_some());
    assert!(rt.rect_of("tsp:s:all77:n:k-76-shell_viz").is_some());
    let a11y = rt.a11y_json().expect("a11y tree available");
    assert!(!a11y.to_string().is_empty());
}

#[test]
fn replay_tsp_session_fixture_and_assert_outbound_events() {
    let fixture_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tsp_session.jsonl");
    let tape = ReplayTape::load(&fixture_path).expect("load tsp_session.jsonl fixture");
    assert!(tape.records.len() >= 8);

    let mut host = TspHostModel::new(100, 32);
    host.feed_replay_tape(&tape).expect("replay tape");
    assert_eq!(
        host.error_count(),
        0,
        "fixture must replay with zero errors"
    );

    // Verify handshake hello + frame credit replies were queued.
    let initial_frames = host.drain_outbound();
    assert!(
        initial_frames.len() >= 3,
        "expected hello + credit replies, got {}",
        initial_frames.len()
    );
    let mut reply_parser = ApcParser::new();
    let mut saw_hello = false;
    let mut saw_credit = false;
    for raw in &initial_frames {
        for ev in reply_parser.feed(raw) {
            if let ApcEvent::Message(msg) = ev {
                if msg.verb == "hello" {
                    saw_hello = true;
                } else if msg.verb == "event"
                    && let Ok(val) = serde_json::from_slice::<Value>(&msg.body)
                    && matches!(WireEvent::from_json(&val), Ok(WireEvent::Credit { .. }))
                {
                    saw_credit = true;
                }
            }
        }
    }
    assert!(saw_hello, "query must produce hello reply");
    assert!(saw_credit, "settle ops must produce credit replies");

    // Verify both surfaces, scoped stylesheet, verified image blob, ANSI screen, and pruning.
    assert!(host.document.surfaces.contains_key("run-inline"));
    assert!(host.document.surfaces.contains_key("ops-screen"));
    assert_eq!(host.parsed_stylesheets().len(), 1);
    assert_eq!(host.document.blobs.len(), 1);
    assert!(host.terminal.plain_text().contains("cargo test"));
    assert!(
        !host.document.surfaces["ops-screen"]
            .nodes
            .contains_key("temp-ephemeral"),
        "deleted node must be absent"
    );

    // Mount in Runtime, verify 4 screen regions, and interact with TSP button + `el` form submit.
    let mut rt = Runtime::new(
        HostApp {
            host,
            opened_urls: Vec::new(),
            events: Vec::new(),
        },
        host_view,
        (1100.0, 2200.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    let _ = rt.frame();

    assert!(rt.rect_of("tsp:s:ops-screen:region:main").is_some());
    assert!(rt.rect_of("tsp:s:ops-screen:region:aside").is_some());
    assert!(rt.rect_of("tsp:s:ops-screen:region:dock").is_some());
    assert!(rt.rect_of("tsp:s:ops-screen:region:layer").is_some());

    // 1. Click native TSP button `run-check` on `ops-screen`.
    assert!(rt.press_key("tsp:s:ops-screen:n:run-check"));
    let _ = rt.frame();

    // 2. Click allowlisted `el` `<a href="https://weft.dev/releases">` (path 0.0.5 inside el-host).
    assert!(rt.press_key("tsp:s:run-inline:n:el-host:el:0.0.5"));
    let _ = rt.frame();
    assert_eq!(
        rt.state().opened_urls,
        vec!["https://weft.dev/releases".to_string()]
    );

    // 3. Submit allowlisted `el` `<form id="release-form">` via `<button type="submit">` (path 0.0.7).
    assert!(rt.press_key("tsp:s:run-inline:n:el-host:el:0.0.7"));
    let _ = rt.frame();

    // Verify outbound events recorded and encoded as valid TSP `e` APC frames!
    let evs = &rt.state().events;
    assert!(
        evs.iter().any(|(s, e)| s == "ops-screen"
            && *e
                == WireEvent::Click {
                    id: "run-check".into()
                }),
        "expected Click event for run-check, got {evs:?}"
    );
    let submit_ev = evs
        .iter()
        .find_map(|(s, e)| match e {
            WireEvent::Submit { id, value } if s == "run-inline" && id == "release-form" => {
                value.clone()
            }
            _ => None,
        })
        .expect("expected Submit event from el release-form");
    assert_eq!(submit_ev["tag"], json!("v1.4.0"));
    assert_eq!(submit_ev["dry_run"], json!(true));
    assert_eq!(submit_ev["channel"], json!("stable"));

    // Verify wire frames in outbound queue decode back via ApcParser cleanly.
    let mut host_copy = rt.state().host.clone();
    let encoded = host_copy.drain_outbound();
    assert!(!encoded.is_empty());
    let mut p = ApcParser::new();
    let mut decoded_submit = false;
    for raw in &encoded {
        for ev in p.feed(raw) {
            if let ApcEvent::Message(msg) = ev
                && msg.verb == "event"
                && let Ok(v) = serde_json::from_slice::<Value>(&msg.body)
                && matches!(WireEvent::from_json(&v), Ok(WireEvent::Submit { .. }))
            {
                decoded_submit = true;
            }
        }
    }
    assert!(
        decoded_submit,
        "encoded outbound APC frame must decode to WireEvent::Submit"
    );
}

#[test]
fn el_and_css_bounds_sanitization_and_safe_urls() {
    assert_eq!(ElTag::ALL.len(), 15);

    // Pre-allocation byte cap on CSS.
    let huge_css = "a { color: #fff; }".repeat((MAX_CSS_BYTES / 18) + 8);
    assert!(matches!(
        parse_scoped_css(&huge_css),
        Err(CssParseError::InputTooLarge { .. })
    ));

    // Rule count cap on CSS.
    let mut many_rules = String::new();
    for i in 0..=MAX_CSS_RULES {
        many_rules.push_str(&format!(".c{i} {{ gap: 4px; }}\n"));
    }
    assert_eq!(
        parse_scoped_css(&many_rules),
        Err(CssParseError::TooManyRules {
            limit: MAX_CSS_RULES
        })
    );

    // Declaration cap per rule.
    let many_decls = "gap: 4px; ".repeat(MAX_CSS_DECLS_PER_RULE + 1);
    assert_eq!(
        parse_inline_style(&many_decls),
        Err(CssParseError::TooManyDecls {
            limit: MAX_CSS_DECLS_PER_RULE
        })
    );

    // Disallowed CSS functions (`url(...)`, `expression(...)`, `@import`) stripped safely.
    let sheet = parse_scoped_css(
        "@import url(https://evil.test/x.css); .card { background: url(https://evil.test/a.png); padding: 12px; display: flex; }",
    )
    .expect("sanitized css");
    let theme = Theme::light();
    let resolved = resolve_el_css("div", None, &["card".into()], None, &[&sheet], &theme);
    assert_eq!(resolved.display, Some(CssDisplay::FlexRow));
    assert_eq!(resolved.padding, Some(12.0));
    assert_eq!(resolved.background, None);

    // Depth cap on HTML.
    let deep = format!(
        "{}{}",
        "<div>".repeat(MAX_EL_DEPTH + 1),
        "</div>".repeat(MAX_EL_DEPTH + 1)
    );
    assert_eq!(
        parse_el_tree(&deep),
        Err(ElParseError::MaxDepthExceeded {
            limit: MAX_EL_DEPTH
        })
    );

    // Children cap on HTML.
    let wide = format!(
        "<div>{}</div>",
        "<span>x</span>".repeat(MAX_EL_CHILDREN + 1)
    );
    assert_eq!(
        parse_el_tree(&wide),
        Err(ElParseError::TooManyChildren {
            limit: MAX_EL_CHILDREN
        })
    );

    // Script/iframe stripping, on* handler stripping, and control-char / scheme rejection on href.
    let dirty = concat!(
        r#"<div onclick="alert(1)"><script>evil()</script><iframe src="https://evil.test">x</iframe>"#,
        r#"<a href="javascript:alert(1)">bad1</a>"#,
        r#"<a href="&#10;https://weft.dev">bad2</a>"#,
        "<a href=\"\r\nhttps://weft.dev\">bad3</a>",
        r#"<a href="file:///etc/passwd">bad4</a>"#,
        r#"<a href="//evil.test/x">bad5</a>"#,
        r#"<a href="https://weft.dev/ok">good</a>"#,
        r#"<img src="/etc/passwd" alt="blocked" /></div>"#,
    );
    let parsed = parse_el_tree(dirty).expect("sanitized html");
    assert!(!parsed.attrs.contains_key("onclick"));
    let links: Vec<_> = parsed
        .children
        .iter()
        .filter(|n| n.tag == ElTag::A)
        .collect();
    assert_eq!(links.len(), 6);
    assert!(!links[0].attrs.contains_key("href"));
    assert!(!links[1].attrs.contains_key("href"));
    assert!(!links[2].attrs.contains_key("href"));
    assert!(!links[3].attrs.contains_key("href"));
    assert!(!links[4].attrs.contains_key("href"));
    assert_eq!(
        links[5].attrs.get("href").map(String::as_str),
        Some("https://weft.dev/ok")
    );

    // Host blob lookup never resolves filesystem paths.
    let host = TspHostModel::new(80, 24);
    assert!(host.resolve_blob_picture("/etc/passwd").is_none());
    assert!(
        host.resolve_blob_picture("https://example.com/a.png")
            .is_none()
    );
}

#[test]
fn host_state_pruning_and_bounded_queues() {
    let mut host = TspHostModel::new(80, 24);
    host.feed_pty_bytes(&apc_frame("open", "s=s1", r#"{"mode":"inline"}"#));
    host.feed_pty_bytes(&apc_frame(
        "frame",
        "s=s1",
        r#"{"ops":[{"op":"add","id":"n1","kind":"input"},{"op":"add","id":"n2","kind":"input"},{"op":"settle","seq":1}]}"#,
    ));

    host.set_state("s1", "n1", |st| st.text_value = Some("keep".into()));
    host.set_state("s1", "n2", |st| st.text_value = Some("drop".into()));
    assert_eq!(host.ui_state_len(), 2);

    // FrameOp::Del prunes n2's local UI state.
    host.feed_pty_bytes(&apc_frame(
        "frame",
        "s=s1",
        r#"{"ops":[{"op":"del","id":"n2"},{"op":"settle","seq":2}]}"#,
    ));
    assert_eq!(host.ui_state_len(), 1);
    assert!(host.get_state("s1", "n1").is_some());
    assert!(host.get_state("s1", "n2").is_none());

    // TspVerb::Close prunes remaining surface state.
    host.feed_pty_bytes(&apc_frame("close", "s=s1", ""));
    assert_eq!(host.ui_state_len(), 0);

    // Outbound event queue strictly caps at MAX_OUTBOUND_EVENTS.
    let _ = host.drain_outbound();
    for i in 0..(MAX_OUTBOUND_EVENTS + 40) {
        host.emit_event(
            "s1",
            WireEvent::Click {
                id: format!("b{i}"),
            },
        );
    }
    assert_eq!(host.outbound_len(), MAX_OUTBOUND_EVENTS);
    assert_eq!(host.drain_outbound_events().len(), MAX_OUTBOUND_EVENTS);

    // UI state map strictly caps at MAX_UI_STATE_ENTRIES.
    host.feed_pty_bytes(&apc_frame("open", "s=cap", r#"{"mode":"inline"}"#));
    for i in 0..(MAX_UI_STATE_ENTRIES + 64) {
        host.set_state("cap", &format!("k{i}"), |st| st.bool_value = Some(true));
    }
    assert!(host.ui_state_len() <= MAX_UI_STATE_ENTRIES);
}

#[test]
fn render_budget_caps_large_surface_without_panic() {
    let mut host = TspHostModel::new(80, 24);
    host.feed_pty_bytes(&apc_frame("open", "s=big", r#"{"mode":"flow"}"#));
    host.feed_pty_bytes(&apc_frame(
        "frame",
        "s=big",
        r#"{"ops":[{"op":"add","id":"root","kind":"col"},{"op":"settle","seq":1}]}"#,
    ));
    let total = TSP_MAX_RENDER_NODES + 200;
    let mut seq = 2u64;
    for chunk_start in (0..total).step_by(250) {
        let chunk_end = (chunk_start + 250).min(total);
        let mut ops = Vec::with_capacity(251);
        for i in chunk_start..chunk_end {
            ops.push(json!({
                "op": "add",
                "id": format!("t{i}"),
                "parent": "root",
                "kind": "text",
                "text": "item"
            }));
        }
        ops.push(json!({"op": "settle", "seq": seq}));
        seq += 1;
        host.feed_pty_bytes(&apc_frame(
            "frame",
            "s=big",
            &json!({"ops": ops}).to_string(),
        ));
    }
    assert_eq!(host.error_count(), 0, "all batched frames applied cleanly");

    let mut rt = Runtime::new(
        HostApp {
            host,
            opened_urls: Vec::new(),
            events: Vec::new(),
        },
        host_view,
        (800.0, 600.0),
        1.0,
        false,
    );
    let _ = rt.frame();
    // First nodes exist; nodes well past TSP_MAX_RENDER_NODES were capped before building.
    assert!(rt.rect_of("tsp:s:big:n:t0").is_some());
    assert!(
        rt.rect_of(&format!("tsp:s:big:n:t{}", TSP_MAX_RENDER_NODES + 100))
            .is_none()
    );
}

#[test]
fn mutated_corpus_el_css_fuzz_smoke_never_panics() {
    let theme = Theme::light();
    let seeds: &[&[u8]] = &[
        b"",
        b"#\xc3\xa9a",
        b"#\xc3\xa9\xc3\xa9\xc3\xa9",
        b"div { color: #\xc3\xa9a; background: rgb(1,2,3); padding: 1e99px; }",
        b"/* unterminated comment .a { color: #fff; }",
        b"@media (min-width: 1px) { .a { color: #123; } } .b { flex: NaN; gap: -5px; }",
        b"<div><p>hello &amp; <a href=\"\x00https://weft.dev\">x</a></p>",
        b"<form id=f><input type=checkbox name=c checked><button>Go</button></form>",
        b"{\"tag\":\"div\",\"children\":[{\"tag\":\"script\"},\"hi\"]}",
        b"<<<<<<<>>>>>>>=====\"\"\"'''<!--",
    ];

    // Deterministic xorshift64 mutations across seed corpus (zero external RNG deps).
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next_u64 = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };

    for seed in seeds {
        let s = String::from_utf8_lossy(seed);
        let sheet = parse_scoped_css(&s).ok();
        let _ = parse_inline_style(&s);
        let _ = parse_css_color(&s, &theme);
        if let Ok(node) = parse_el_tree(&s) {
            let sheets: Vec<_> = sheet.iter().collect();
            let _ = resolve_el_css(
                node.tag.as_str(),
                node.id.as_deref(),
                &node.classes,
                node.style.as_deref(),
                &sheets,
                &theme,
            );
        }

        for _ in 0..40 {
            let mut buf = seed.to_vec();
            let mutations = (next_u64() % 6) + 1;
            for _ in 0..mutations {
                match next_u64() % 4 {
                    0 if !buf.is_empty() => {
                        let idx = (next_u64() as usize) % buf.len();
                        buf[idx] ^= (next_u64() & 0xff) as u8;
                    }
                    1 => {
                        let idx = (next_u64() as usize) % (buf.len() + 1);
                        let byte = (next_u64() & 0xff) as u8;
                        buf.insert(idx, byte);
                    }
                    2 if !buf.is_empty() => {
                        let idx = (next_u64() as usize) % buf.len();
                        buf.remove(idx);
                    }
                    _ => {
                        let tok = match next_u64() % 6 {
                            0 => b"<div>".as_slice(),
                            1 => b"</div>",
                            2 => b"{ color: #\xc3\xa9a; }",
                            3 => b"url(x)",
                            4 => b"\x00\r\n",
                            _ => b"<!--",
                        };
                        buf.extend_from_slice(tok);
                    }
                }
            }
            let mutated = String::from_utf8_lossy(&buf);
            let sheet = parse_scoped_css(&mutated).ok();
            let _ = parse_inline_style(&mutated);
            let _ = parse_css_color(&mutated, &theme);
            if let Ok(node) = parse_el_tree(&mutated) {
                let sheets: Vec<_> = sheet.iter().collect();
                let _ = resolve_el_css(
                    node.tag.as_str(),
                    node.id.as_deref(),
                    &node.classes,
                    node.style.as_deref(),
                    &sheets,
                    &theme,
                );
            }
        }
    }
}
