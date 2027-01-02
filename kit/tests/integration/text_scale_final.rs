//! Verifies WCAG 2.2 SC 1.4.4 (`text_scale`) scaling, non-clipping layout expansion, and
//! `0 Hz` idle across the final 12 `kit/src/` modules: `node_graph`, `kanban`, `gantt`,
//! `heatmap`, `gauge`, `chart`, `donut_chart`, `signature_pad`, `status_bar`, `strength`,
//! `prompt_grid`, and `date_range`.

use weft::{Builtin, Cx, El, Runtime, SystemSettings, col};
use weft_gfx::{Cmd, DisplayList};
use weft_kit::{
    ContributionCalendar, DateRange, DateRangeModel, DateRangePicker, DateValue, GanttChart,
    GanttTask, Gauge, GraphEdge, GraphNode, KanbanBoard, KanbanCard, KanbanColumn, LineChart,
    LineSeries, NodeGraph, PasswordStrength, PieChart, PieSlice, PromptCard, PromptGrid,
    SignatureModel, SignaturePad, Spoiler, StatusBar, StatusBarItem, Tone,
};

struct SigState {
    sig: SignatureModel,
}

fn text_line_height_bounds(list: &DisplayList) -> (f32, f32) {
    let mut min_h = f32::INFINITY;
    let mut max_h = 0.0f32;
    for cmd in &list.cmds {
        if let Cmd::Text { layout, .. } = cmd {
            for line in &layout.lines {
                if line.height > 0.0 {
                    min_h = min_h.min(line.height);
                    max_h = max_h.max(line.height);
                }
            }
        }
    }
    assert!(
        min_h.is_finite() && max_h > 0.0,
        "expected at least one rendered text command in display list"
    );
    (min_h, max_h)
}

fn assert_scales_text<S: 'static>(
    name: &str,
    state: S,
    view: fn(&S, &Cx) -> El<S>,
    check_max: bool,
) {
    let mut rt = Runtime::new(state, view, (1100.0, 900.0), 2.0, false);
    rt.set_system(SystemSettings {
        text_scale: 1.0,
        ..SystemSettings::default()
    });
    let (min1, max1) = text_line_height_bounds(rt.frame());

    rt.set_system(SystemSettings {
        text_scale: 2.0,
        ..SystemSettings::default()
    });
    rt.frame();
    rt.advance(1.0);
    let (min2, max2) = text_line_height_bounds(rt.frame());

    assert!(
        min2 > min1 * 1.5,
        "{name}: smallest rendered text height must scale > 1.5x at text_scale 2.0 (1x={min1:.2}px, 2x={min2:.2}px)"
    );
    if check_max {
        assert!(
            max2 > max1 * 1.5,
            "{name}: largest rendered text height must scale > 1.5x at text_scale 2.0 (1x={max1:.2}px, 2x={max2:.2}px)"
        );
    }

    assert!(
        !rt.is_animating(),
        "{name}: idle widget must not animate continuously"
    );
    assert!(
        rt.frame_delay().is_none(),
        "{name}: idle widget must schedule zero wakeups (0 Hz idle)"
    );
}

fn view_node_graph(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        NodeGraph::new(
            "ng",
            [
                GraphNode::new("a", "Prompt", 20.0, 20.0)
                    .subtitle("System")
                    .inputs(["in"])
                    .outputs(["out"]),
                GraphNode::new("b", "Model", 240.0, 20.0)
                    .inputs(["text"])
                    .outputs(["tokens"]),
            ],
            [GraphEdge::new("a", 0, "b", 0)],
        )
        .build(cx),
    )
}

fn view_kanban(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        KanbanBoard::new(
            "kb",
            [
                KanbanColumn::new(
                    "todo",
                    "Todo",
                    Tone::Accent,
                    [KanbanCard::new("W-1", "Ship text scale")
                        .tag("a11y", Tone::Success)
                        .assignee("AL")],
                ),
                KanbanColumn::new("done", "Done", Tone::Success, []),
            ],
        )
        .build(cx),
    )
}

fn view_gantt(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        GanttChart::new(
            "gt",
            "Text scale plan",
            ["W1", "W2", "W3", "W4"],
            [GanttTask::new("t1", "Text scale sweep", 0.0, 2.5, 0.75)
                .owner("Core UI")
                .tone(Tone::Accent)],
        )
        .build(cx),
    )
}

fn view_heatmap(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        ContributionCalendar::new("Commits", [0, 1, 3, 5, 2, 4, 8])
            .key("hm")
            .show_legend(true)
            .build(cx),
    )
}

fn view_gauge(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        Gauge::new("gg", "CPU", 72.0)
            .range(0.0, 100.0)
            .show_bounds(true)
            .build(cx),
    )
}

fn view_chart(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        LineChart::new(
            "lc",
            "Latency",
            [LineSeries::new("p95", [12.0, 18.0, 15.0])],
        )
        .x_labels(["Mon", "Tue", "Wed"])
        .active(Some(1))
        .build(cx),
    )
}

fn view_donut_chart(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        PieChart::new(
            "dc",
            "Memory",
            [
                PieSlice::new("Textures", 60.0, Tone::Accent),
                PieSlice::new("Glyphs", 40.0, Tone::Success),
            ],
        )
        .center("60%", "Used")
        .build(cx),
    )
}

fn view_signature_pad(s: &SigState, cx: &Cx) -> El<SigState> {
    col().w_full().child(
        SignaturePad::new("sp", "Approval", &s.sig, |st: &mut SigState| &mut st.sig).build(cx),
    )
}

fn view_status_bar(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        StatusBar::new()
            .key("sb")
            .leading(StatusBarItem::new("main").icon(Builtin::Check).mono(true))
            .trailing(StatusBarItem::new("UTF-8").dot(Tone::Success))
            .build(cx),
    )
}

fn view_strength(_: &(), cx: &Cx) -> El<()> {
    col()
        .w_full()
        .gap(8.0)
        .child(PasswordStrength::new("Abcdef1!").show_rules(true).build(cx))
        .child(Spoiler::new("sp-secret", "API key", "sk-live-1234", true).build(cx))
}

fn view_prompt_grid(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        PromptGrid::new(
            "pg",
            [PromptCard::new(
                "audit",
                "Audit UI",
                "Verify WCAG 1.4.4 scaling",
                Builtin::Search,
            )],
        )
        .build(cx),
    )
}

fn trip() -> DateRangeModel {
    DateRangeModel::new(DateRange::new(
        DateValue::new(2026, 12, 1),
        DateValue::new(2026, 12, 7),
    ))
}

fn view_date_range(m: &DateRangeModel, cx: &Cx) -> El<DateRangeModel> {
    col()
        .w_full()
        .child(DateRangePicker::new("dr", "Range", m, |m: &mut DateRangeModel| m).build(cx))
}

#[test]
fn all_twelve_final_modules_scale_text_and_stay_idle() {
    assert_scales_text("node_graph", (), view_node_graph, false);
    assert_scales_text("kanban", (), view_kanban, false);
    assert_scales_text("gantt", (), view_gantt, false);
    assert_scales_text("heatmap", (), view_heatmap, false);
    assert_scales_text("gauge", (), view_gauge, true);
    assert_scales_text("chart", (), view_chart, false);
    assert_scales_text("donut_chart", (), view_donut_chart, false);
    assert_scales_text(
        "signature_pad",
        SigState {
            sig: SignatureModel::new(),
        },
        view_signature_pad,
        false,
    );
    assert_scales_text("status_bar", (), view_status_bar, false);
    assert_scales_text("strength", (), view_strength, false);
    assert_scales_text("prompt_grid", (), view_prompt_grid, false);
    assert_scales_text("date_range", trip(), view_date_range, false);
}

#[test]
fn scaled_containers_expand_to_avoid_clipping_at_2x() {
    // StatusBar grows vertically at 2.0x instead of clipping at fixed 28px.
    let mut sb = Runtime::new((), view_status_bar, (800.0, 400.0), 2.0, false);
    sb.frame();
    let sb_h1 = sb.rect_of("sb").expect("status bar rect at 1x").h;
    sb.set_system(SystemSettings {
        text_scale: 2.0,
        ..SystemSettings::default()
    });
    sb.frame();
    sb.advance(1.0);
    sb.frame();
    let sb_h2 = sb.rect_of("sb").expect("status bar rect at 2x").h;
    assert!(
        sb_h2 > sb_h1,
        "status_bar height must grow at 2.0x to avoid clipping (1x={sb_h1:.1}, 2x={sb_h2:.1})"
    );

    // GanttChart task row grows at 2.0x so stacked name + owner lines do not clip.
    let mut gt = Runtime::new((), view_gantt, (900.0, 500.0), 2.0, false);
    gt.frame();
    let gt_h1 = gt.rect_of("gt:task:t1").expect("gantt task rect at 1x").h;
    gt.set_system(SystemSettings {
        text_scale: 2.0,
        ..SystemSettings::default()
    });
    gt.frame();
    gt.advance(1.0);
    gt.frame();
    let gt_h2 = gt.rect_of("gt:task:t1").expect("gantt task rect at 2x").h;
    assert!(
        gt_h2 > gt_h1 * 1.5,
        "gantt task row height must expand at 2.0x (1x={gt_h1:.1}, 2x={gt_h2:.1})"
    );

    // NodeGraph card expands vertically at 2.0x so header + port rows do not clip.
    let mut ng = Runtime::new((), view_node_graph, (900.0, 500.0), 2.0, false);
    ng.frame();
    let ng_h1 = ng.rect_of("ng:node:a").expect("node card rect at 1x").h;
    ng.set_system(SystemSettings {
        text_scale: 2.0,
        ..SystemSettings::default()
    });
    ng.frame();
    ng.advance(1.0);
    ng.frame();
    let ng_h2 = ng.rect_of("ng:node:a").expect("node card rect at 2x").h;
    assert!(
        ng_h2 > ng_h1,
        "node_graph card height must expand at 2.0x (1x={ng_h1:.1}, 2x={ng_h2:.1})"
    );

    // DateRangePicker's segments grow along the line at 2.0x, so their digits do not clip.
    let mut dr = Runtime::new(trip(), view_date_range, (800.0, 900.0), 2.0, false);
    dr.frame();
    let dr_w1 = dr.rect_of("dr:start").expect("date range start at 1x").w;
    dr.set_system(SystemSettings {
        text_scale: 2.0,
        ..SystemSettings::default()
    });
    dr.frame();
    dr.advance(1.0);
    dr.frame();
    let dr_w2 = dr.rect_of("dr:start").expect("date range start at 2x").w;
    assert!(
        dr_w2 > dr_w1,
        "date_range width must expand at 2.0x (1x={dr_w1:.1}, 2x={dr_w2:.1})"
    );
}
