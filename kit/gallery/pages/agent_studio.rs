//! Agent Review & GenUI gallery page: PlanAnnotator (plannotator.ai), OpenUiRenderer
//! (openui.com), CoworkerQueue (github.com/andrewyng/openworker), and PrototypePinStage
//! (plannotator / recent.design).

use weft::{Align, Cx, El, Role, col, row, text};
use weft_kit::{CoworkerQueue, OpenUiRenderer, PlanAnnotator, PrototypePinStage, ReviewPin};

use super::readout;
use crate::Kit;

/// Sample OpenUI-style compact streaming DSL payloads.
pub fn openui_preset_dsl(idx: usize) -> &'static str {
    match idx {
        1 => {
            "metric|Active Incidents|0|SLO 99.99%\ncallout|success|All 29 gallery snapshot scripts verified green.\nkv|Region|us-west-2 (Metal)\nactions|Acknowledge|View Logs"
        }
        2 => {
            "metric|Scroll p99|2.39 ms|-18% vs Web\ncallout|accent|100k virtual rows rendered at 120.0 FPS.\nkv|Unsafe blocks|0 (#![forbid(unsafe_code)])\nactions|Run Bench|Copy CSV"
        }
        _ => {
            "metric|Release v0.2|Ready|190+ parts\ncallout|success|Zero Clippy & rustdoc warnings across workspace.\nkv|Target|macOS Metal · Linux wgpu\nactions|Ship Release|Export Notes"
        }
    }
}

/// Builds the Agent Review & GenUI gallery page.
pub fn agent_studio(s: &Kit, cx: &Cx) -> El<Kit> {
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

    let plan_panel = panel(
        "PlanAnnotator (plannotator.ai Visual Plan Review)",
        "Review and mark each coding-agent plan step (Approve / Note / Remove) before unblocking execution.",
        PlanAnnotator::new(
            "as-plan",
            "Refactor Metal Shader Pipeline",
            "rev 2 · +2 -1",
            s.as_plan_lines.clone(),
        )
        .on_cycle_mark(|k: &mut Kit, _, id| {
            if let Some(line) = k.as_plan_lines.iter_mut().find(|l| l.id == id) {
                line.mark = line.mark.next();
                k.as_note = format!("Line {}: {:?}", line.id, line.mark);
            }
        })
        .on_decision(|k: &mut Kit, _, dec| {
            k.as_note = format!("Plan decision: {dec}");
        })
        .build(cx),
    );

    let openui_panel = panel(
        "OpenUiRenderer (openui.com Streaming Generative UI)",
        "Token-efficient OpenUI Lang stream parsed in pure Rust and rendered live into native GPU widgets.",
        OpenUiRenderer::new(
            "as-genui",
            openui_preset_dsl(s.as_genui_preset),
            s.as_genui_preset,
        )
        .on_preset(|k: &mut Kit, _, idx| {
            k.as_genui_preset = idx;
            k.as_note = format!("GenUI preset: {}", idx + 1);
        })
        .on_action(|k: &mut Kit, _, lbl| {
            k.as_note = format!("Generated action: {lbl}");
        })
        .build(cx),
    );

    let coworker_panel = panel(
        "CoworkerQueue (OpenWorker Local Agent)",
        "Local desktop AI tasks with explicit filesystem/network sandbox permission badges.",
        CoworkerQueue::new("as-cowork", s.as_cowork_tasks.clone())
            .on_toggle(|k: &mut Kit, _, id| {
                if let Some(task) = k.as_cowork_tasks.iter_mut().find(|t| t.id == id) {
                    task.approved = !task.approved;
                    k.as_note = format!(
                        "{}: {}",
                        task.title,
                        if task.approved { "Running" } else { "Paused" }
                    );
                }
            })
            .build(cx),
    );

    let proto_panel = panel(
        "PrototypePinStage (Interactive Prototype Review)",
        "Toggle Desktop / Mobile preview and inspect numbered review pins directly on the canvas.",
        PrototypePinStage::new(
            "as-proto",
            s.as_proto_mobile,
            [
                ReviewPin::new(1, 0.22, 0.24, "Linh", "Tighten nav logo spacing to 8px."),
                ReviewPin::new(
                    2,
                    0.54,
                    0.50,
                    "Kai",
                    "Hero headline contrast passes WCAG AAA.",
                ),
                ReviewPin::new(
                    3,
                    0.78,
                    0.78,
                    "Ada",
                    "Card radius matches Zinc large token.",
                ),
            ],
            s.as_proto_pin,
        )
        .on_toggle_viewport(|k: &mut Kit, _| {
            k.as_proto_mobile = !k.as_proto_mobile;
            k.as_note = if k.as_proto_mobile {
                "Viewport: Mobile".into()
            } else {
                "Viewport: Desktop".into()
            };
        })
        .on_select_pin(|k: &mut Kit, _, num| {
            k.as_proto_pin = num;
            k.as_note = format!("Inspecting pin #{num}");
        })
        .build(cx),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(plan_panel)
        .child(openui_panel)
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(coworker_panel))
                .child(col().w(0.0).grow(1.15).child(proto_panel)),
        )
        .child(readout(
            t,
            "as-note",
            if s.as_note.is_empty() {
                "Annotate plan steps, switch OpenUI streams, or inspect prototype pins".into()
            } else {
                s.as_note.clone()
            },
        ))
        .child(weft::el().h(16.0).shrink(0.0))
}
