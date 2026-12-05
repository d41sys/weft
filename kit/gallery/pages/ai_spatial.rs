//! AI, Audio & Spatial showcase (inspired by Vercel AI Elements, Ant Design X, assistant-ui,
//! Ableton/Wavesurfer, Photoshop, Linear Roadmaps & Blender/React Flow): [`ReasoningCard`],
//! [`ToolCallCard`], [`SourceCitation`], [`PromptGrid`], [`CompareSlider`], [`Waveform`],
//! [`GanttChart`], and [`NodeGraph`].

use weft::{Align, Builtin, Color, Cx, El, Role, col, el, row, text};
use weft_kit::{
    CompareSlider, GanttChart, GanttTask, GraphEdge, GraphNode, NodeGraph, PromptCard, PromptGrid,
    ReasoningCard, ReasoningStep, SourceCitation, Tone, ToolCallCard, ToolStatus, Waveform,
};

use super::readout;
use crate::Kit;

const WAVE_PEAKS: [f32; 42] = [
    0.18, 0.34, 0.56, 0.42, 0.78, 0.92, 0.65, 0.48, 0.30, 0.62, 0.86, 0.98, 0.74, 0.52, 0.38, 0.45,
    0.72, 0.88, 0.64, 0.40, 0.25, 0.50, 0.82, 0.95, 0.76, 0.60, 0.44, 0.68, 0.90, 0.78, 0.54, 0.36,
    0.48, 0.70, 0.84, 0.62, 0.42, 0.32, 0.55, 0.40, 0.26, 0.16,
];

pub fn ai_spatial(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, sub: &str, body: El<Kit>| -> El<Kit> {
        col()
            .w(0.0)
            .grow(1.0)
            .min_w(320.0)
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

    // 1. Agent UI: ReasoningCard, ToolCallCard & SourceCitation
    let agent_panel = panel(
        "Agent UI (Reasoning, ToolCall & Citations)",
        "Collapsible chain-of-thought, human-in-the-loop tool approval, and source pills.",
        col()
            .w_full()
            .gap(10.0)
            .child(
                ReasoningCard::new(
                    "ai-reason",
                    "Thought for 1.8s · 3 steps",
                    "Audited layout, verified GPU paths, and confirmed 120 Hz pacing.",
                )
                .steps([
                    ReasoningStep::done("Audited spacing & borders across 19 pages")
                        .duration("0.5s"),
                    ReasoningStep::done("Verified zero-unsafe GPU path rendering").duration("0.7s"),
                    ReasoningStep::done("Confirmed 120 Hz Metal pacing under 2.4 ms")
                        .duration("0.6s"),
                ])
                .open(s.ai_reason_open)
                .on_toggle(|k: &mut Kit, _| k.ai_reason_open = !k.ai_reason_open)
                .build(cx),
            )
            .child(
                ToolCallCard::new("ai-tool", "deploy_release", s.ai_tool_status)
                    .latency("42 ms")
                    .args("target = \"macos-arm64\", strip = true")
                    .result(match s.ai_tool_status {
                        ToolStatus::Done => "Signed & verified 151 native crates.",
                        ToolStatus::Error => "Deployment denied by reviewer.",
                        _ => "Ready to publish signed desktop bundle.",
                    })
                    .on_decision(
                        |k: &mut Kit, _| {
                            k.ai_tool_status = ToolStatus::Done;
                            k.ai_note = "Approved deploy_release".into();
                        },
                        |k: &mut Kit, _| {
                            k.ai_tool_status = ToolStatus::Error;
                            k.ai_note = "Denied deploy_release".into();
                        },
                    )
                    .build(cx),
            )
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .align(Align::Center)
                    .child(
                        SourceCitation::new("ai-src-1", 1, "weft-core")
                            .on_press(|k: &mut Kit, _| k.ai_note = "Opened citation [1]".into())
                            .build(cx),
                    )
                    .child(
                        SourceCitation::new("ai-src-2", 2, "Metal Spec")
                            .on_press(|k: &mut Kit, _| k.ai_note = "Opened citation [2]".into())
                            .build(cx),
                    ),
            )
            .child(readout(
                t,
                "ai-note",
                if s.ai_note.is_empty() {
                    "Approve a tool call, pick a prompt, scrub audio, or click a node".into()
                } else {
                    s.ai_note.clone()
                },
            )),
    );

    // 2. PromptGrid + Waveform
    let prompts_audio_panel = panel(
        "PromptGrid & Audio Waveform",
        "Ant Design X starter prompt tiles paired with a mirrored audio waveform scrubber.",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                PromptGrid::new(
                    "ai-prompts",
                    [
                        PromptCard::new(
                            "audit",
                            "Audit UI",
                            "Inspect spacing, borders & contrast",
                            Builtin::Search,
                        ),
                        PromptCard::new(
                            "bench",
                            "Profile GPU",
                            "Capture 120 Hz Metal frame trace",
                            Builtin::Zap,
                        ),
                    ],
                )
                .card_width(172.0)
                .on_select(|k: &mut Kit, _, id| k.ai_note = format!("Selected prompt `{id}`"))
                .build(cx),
            )
            .child(
                Waveform::new("ai-wave", "Voice memo", WAVE_PEAKS, s.ai_wave_pos)
                    .height(54.0)
                    .duration_secs(142.0)
                    .playing(s.ai_wave_playing)
                    .on_toggle_play(|k: &mut Kit, _| {
                        k.ai_wave_playing = !k.ai_wave_playing;
                        k.ai_note = if k.ai_wave_playing {
                            "Playing audio".into()
                        } else {
                            "Paused audio".into()
                        };
                    })
                    .on_seek(|k: &mut Kit, _, p| {
                        k.ai_wave_pos = p;
                        k.ai_note = format!("Seek {:.0}%", p * 100.0);
                    })
                    .build(cx),
            ),
    );

    // 3. CompareSlider (Before / After) + GanttChart (Roadmap)
    let before_art = el()
        .w_full()
        .h_full()
        .linear_gradient(
            135.0,
            [
                (0.0, Color::rgba8(39, 39, 42, 255)),
                (1.0, Color::rgba8(82, 82, 91, 255)),
            ],
        )
        .child(
            el().absolute().left(12.0).bottom(12.0).child(
                text("Unshaded · 0.4 ms")
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(Color::WHITE.with_alpha(0.75)),
            ),
        );
    let after_art = el()
        .w_full()
        .h_full()
        .linear_gradient(
            135.0,
            [
                (0.0, Color::rgba8(37, 99, 235, 255)),
                (0.55, Color::rgba8(16, 185, 129, 255)),
                (1.0, Color::rgba8(139, 92, 246, 255)),
            ],
        )
        .child(
            el().absolute().right(12.0).bottom(12.0).child(
                text("Metal PBR · 120 Hz")
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(Color::WHITE.with_alpha(0.92)),
            ),
        );
    let compare_panel = panel(
        "CompareSlider (Before / After)",
        "Draggable split comparator for visual regression, shaders, and media grading.",
        CompareSlider::new(
            "ai-compare",
            "Shader comparison",
            s.ai_compare,
            before_art,
            after_art,
        )
        .size(360.0, 152.0)
        .labels("Wireframe", "Metal PBR")
        .on_change(|k: &mut Kit, _, r| {
            k.ai_compare = r;
            k.ai_note = format!("Compare split {:.0}%", r * 100.0);
        })
        .build(cx),
    );

    let gantt_panel = panel(
        "GanttChart (Roadmap)",
        "Schedule timeline with completion fill bars and vertical today marker.",
        GanttChart::new(
            "ai-gantt",
            ["W1", "W2", "W3", "W4"],
            [
                GanttTask::new("g-core", "Core & Layout", 0.0, 1.8, 1.0)
                    .owner("Engine")
                    .tone(Tone::Success),
                GanttTask::new("g-kit", "weft-kit 100+ parts", 1.1, 3.2, 0.82)
                    .owner("Design")
                    .tone(Tone::Accent),
                GanttTask::new("g-audit", "Visual QA & Bench", 2.4, 3.9, 0.45)
                    .owner("Perf")
                    .tone(Tone::Warning),
                GanttTask::milestone("g-ship", "v1.0 Release", 3.85)
                    .owner("Release")
                    .tone(Tone::Danger),
            ],
        )
        .today(2.65)
        .selected(s.ai_gantt_sel.clone())
        .on_select(|k: &mut Kit, _, id| {
            k.ai_gantt_sel = Some(id.clone());
            k.ai_note = format!("Selected milestone `{id}`");
        })
        .build(cx),
    );

    // 4. NodeGraph (Blender / React Flow pipeline)
    let node_panel = col()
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
                    text("NodeGraph (Visual Pipeline Canvas)")
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text("Positioned shader/workflow nodes with typed ports and GPU cubic-Bézier wires.")
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
        )
        .child(
            NodeGraph::new(
                "ai-graph",
                [
                    GraphNode::new("src", "Scene Tree", 24.0, 24.0)
                        .tone(Tone::Accent)
                        .outputs(["nodes", "theme"])
                        .subtitle("100+ kit widgets"),
                    GraphNode::new("lay", "Taffy Layout", 268.0, 18.0)
                        .tone(Tone::Warning)
                        .inputs(["nodes"])
                        .outputs(["rects"])
                        .subtitle("0.46 ms compute"),
                    GraphNode::new("txt", "CoreText Atlas", 268.0, 118.0)
                        .tone(Tone::Success)
                        .inputs(["theme"])
                        .outputs(["glyphs"])
                        .subtitle("2x Retina cache"),
                    GraphNode::new("mtl", "Metal Encoder", 524.0, 62.0)
                        .tone(Tone::Danger)
                        .inputs(["rects", "glyphs"])
                        .outputs(["frame"])
                        .subtitle("120 Hz unified"),
                ],
                [
                    GraphEdge::new("src", 0, "lay", 0),
                    GraphEdge::new("src", 1, "txt", 0),
                    GraphEdge::new("lay", 0, "mtl", 0),
                    GraphEdge::new("txt", 0, "mtl", 1),
                ],
            )
            .size(720.0, 214.0)
            .selected(s.ai_node_sel.clone())
            .on_select(|k: &mut Kit, _, id| {
                k.ai_node_sel = Some(id.clone());
                k.ai_note = format!("Selected graph node `{id}`");
            })
            .build(cx),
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
                .align(Align::Stretch)
                .gap(t.spacing.s4)
                .child(agent_panel)
                .child(prompts_audio_panel),
        )
        .child(
            row()
                .w_full()
                .align(Align::Stretch)
                .gap(t.spacing.s4)
                .child(compare_panel)
                .child(gantt_panel),
        )
        .child(node_panel)
}
