//! Kinetic & Agents gallery page: signature interactive, motion-first, and agent visualization
//! components inspired by affectUI, React Bits, Magic UI Pro, Aceternity UI, 21st.dev,
//! Motion Primitives, Cult UI, and Animate UI.

use weft::{Align, Builtin, Cx, El, Role, col, row, text};
use weft_kit::{
    AgentFleet, AnimatedBeam, BorderBeamCard, CostStage, CostWaterfall, DynamicIsland, FleetAgent,
    FleetStatus, GuardrailFunnel, GuardrailGate, InteractiveGrid, TabItem, Tabs, Tone,
};

use super::readout;
use crate::Kit;

/// Builds the Kinetic & Agents gallery page.
pub fn kinetic(s: &Kit, cx: &Cx) -> El<Kit> {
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

    let island_panel = panel(
        "DynamicIsland (Cult UI / 21st.dev)",
        "Morphing 3-state spring pill transitioning between Compact, Activity, and Expanded modes.",
        DynamicIsland::new(
            "kin-island",
            s.kin_island,
            "Metal Build · weft-kit",
            "All 129 unit tests passing · 2.39 ms p99",
            "82%",
        )
        .progress(0.82)
        .tone(Tone::Success)
        .on_state(|k: &mut Kit, _, st| {
            k.kin_island = st;
            k.kin_note = format!("Island state: {st:?}");
        })
        .on_action(|k: &mut Kit, _| k.kin_note = "Opened build inspector".into())
        .build(cx),
    );

    let beam_panel = panel(
        "AnimatedBeam (Magic UI Pro)",
        "Curved GPU vector integration beams routing source services through a central hub.",
        AnimatedBeam::new(
            "kin-beam",
            "WEFT",
            [
                (Builtin::GitFork, "GitHub"),
                (Builtin::Database, "Postgres"),
                (Builtin::Brain, "LLM"),
            ],
            [(Builtin::Zap, "Metal"), (Builtin::Globe, "WebGPU")],
        )
        .pulse_phase(0.62)
        .build(cx),
    );

    let fleet_panel = panel(
        "AgentFleet (affectUI Multi-Agent Monitor)",
        "Live parallel agent status rows with semantic pills, progress tracks, and token counts.",
        AgentFleet::new(
            "kin-fleet",
            [
                FleetAgent::new(
                    "res",
                    "Codebase Researcher",
                    "Scanning kit/src/kinetic.rs exports",
                    FleetStatus::Done,
                    1.0,
                    "12.4k tok",
                ),
                FleetAgent::new(
                    "bld",
                    "Metal UI Builder",
                    "Rendering 26 dark/light visual snapshots",
                    FleetStatus::Running,
                    0.74,
                    "28.9k tok",
                ),
                FleetAgent::new(
                    "ver",
                    "WCAG Contrast Auditor",
                    "Queued for post-build verification",
                    FleetStatus::Waiting,
                    0.25,
                    "4.1k tok",
                ),
            ],
            s.kin_agent.clone(),
        )
        .on_select(|k: &mut Kit, _, id| {
            k.kin_agent = Some(id.clone());
            k.kin_note = format!("Focused agent: {id}");
        })
        .build(cx),
    );

    let cost_and_guard = row()
        .w_full()
        .align(Align::Start)
        .gap(t.spacing.s4)
        .child(
            col().w(0.0).grow(1.1).child(panel(
                "CostWaterfall (affectUI)",
                "Cumulative LLM token & USD cost waterfall.",
                CostWaterfall::new(
                    "kin-cost",
                    [
                        CostStage::new("Prompt", 0.0042, Tone::Accent),
                        CostStage::new("Reasoning", 0.0118, Tone::Success),
                        CostStage::new("Tool I/O", 0.0054, Tone::Warning),
                        CostStage::new("Output", 0.0026, Tone::Accent),
                    ],
                )
                .build(cx),
            )),
        )
        .child(
            col().w(0.0).grow(1.0).child(panel(
                "GuardrailFunnel (affectUI)",
                "Sequential AI safety & policy evaluation gates.",
                GuardrailFunnel::new(
                    "kin-guard",
                    [
                        GuardrailGate::new("PII Redaction", 412, 0),
                        GuardrailGate::new("Schema Validator", 410, 2),
                        GuardrailGate::new("Tool Sandbox", 409, 1),
                    ],
                )
                .build(cx),
            )),
        );

    let spotlight_row = panel(
        "BorderBeamCard (Magic UI / React Bits / Aceternity)",
        "Luminous gradient-rim spotlight cards with spring press response and KPI figures.",
        row()
            .w_full()
            .gap(10.0)
            .child(
                col().w(0.0).grow(1.0).child(
                    BorderBeamCard::new(
                        "kin-bb-1",
                        "METAL GPU",
                        "120 Hz Instancing",
                        "Sub-3ms frame pacing across 100k virtualized rows.",
                        "2.39 ms",
                        Builtin::Zap,
                        Tone::Accent,
                    )
                    .on_press(|k: &mut Kit, _| k.kin_note = "Selected Metal GPU card".into())
                    .build(cx),
                ),
            )
            .child(
                col().w(0.0).grow(1.0).child(
                    BorderBeamCard::new(
                        "kin-bb-2",
                        "ZERO UNSAFE",
                        "Memory Safe UI",
                        "Every single core & kit crate forbids unsafe code.",
                        "0 blocks",
                        Builtin::Shield,
                        Tone::Success,
                    )
                    .on_press(|k: &mut Kit, _| k.kin_note = "Selected Zero Unsafe card".into())
                    .build(cx),
                ),
            )
            .child(
                col().w(0.0).grow(1.0).child(
                    BorderBeamCard::new(
                        "kin-bb-3",
                        "MOTION",
                        "Spring Physics",
                        "Interruptible springs respecting reduced motion.",
                        "<150 ms",
                        Builtin::Rocket,
                        Tone::Warning,
                    )
                    .on_press(|k: &mut Kit, _| k.kin_note = "Selected Motion card".into())
                    .build(cx),
                ),
            ),
    );

    const PILL_PANES: [(&str, Builtin, &str, &str); 3] = [
        (
            "Springs",
            Builtin::Zap,
            "Critically damped springs",
            "Zero overshoot on drawers and popovers with interruptible velocity retargeting.",
        ),
        (
            "Shaders",
            Builtin::FlaskConical,
            "Unified SDF Metal pipeline",
            "Rounded rectangles, 1px hairline borders, and subpixel glyphs in one instanced pass.",
        ),
        (
            "A11y",
            Builtin::Shield,
            "Reduced-motion native",
            "Exits run faster than entrances and automatically degrade to instant fades when requested.",
        ),
    ];
    let active_pane = PILL_PANES[s.kin_tab.min(PILL_PANES.len() - 1)];

    let tabs_and_grid = row()
        .w_full()
        .align(Align::Start)
        .gap(t.spacing.s4)
        .child(
            col().w(0.0).grow(1.0).child(panel(
                "MorphingTabs (Motion Primitives / Animate UI)",
                "Spring-sliding pill tabs with instant panel switch.",
                col()
                    .w_full()
                    .align(Align::Start)
                    .gap(10.0)
                    .child(
                        Tabs::new(
                            "kin-tabs",
                            "Motion primitives tabs",
                            PILL_PANES
                                .iter()
                                .map(|(lbl, glyph, _, _)| TabItem::new(*lbl).icon(*glyph)),
                        )
                        .pill()
                        .selected(s.kin_tab)
                        .on_select(|k: &mut Kit, _, idx| {
                            k.kin_tab = idx;
                            k.kin_note = format!("Morph tab {}", idx + 1);
                        })
                        .build(cx),
                    )
                    .child(
                        Tabs::panel(
                            "kin-tabs",
                            active_pane.0,
                            col()
                                .w_full()
                                .pad(12.0)
                                .gap(4.0)
                                .fill(c.sunken)
                                .border(1.0, c.line)
                                .radius(t.radii.medium)
                                .child(
                                    text(active_pane.2)
                                        .font_size(t.text.xs.size)
                                        .weight(t.text.weight.semibold)
                                        .color(c.text_strong),
                                )
                                .child(text(active_pane.3).font_size(11.0).color(c.text_muted)),
                        )
                        .w_full(),
                    ),
            )),
        )
        .child(
            col().w(0.0).grow(1.0).child(panel(
                "InteractiveGrid (React Bits / Aceternity)",
                "Hover or click any cell to radiate a Manhattan-distance accent ripple.",
                InteractiveGrid::new("kin-grid", 4, 10, s.kin_grid_cell)
                    .on_hover(|k: &mut Kit, _, cell| k.kin_grid_cell = cell)
                    .on_click(|k: &mut Kit, _, idx| {
                        k.kin_grid_cell = Some(idx);
                        k.kin_note = format!("Grid cell #{idx}");
                    })
                    .build(cx),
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
                .child(col().w(0.0).grow(1.0).child(island_panel))
                .child(col().w(0.0).grow(1.25).child(beam_panel)),
        )
        .child(fleet_panel)
        .child(cost_and_guard)
        .child(spotlight_row)
        .child(tabs_and_grid)
        .child(readout(
            t,
            "kin-note",
            if s.kin_note.is_empty() {
                "Interact with Dynamic Island, Agent Fleet, Spotlight Cards, or Interactive Grid"
                    .into()
            } else {
                s.kin_note.clone()
            },
        ))
        .child(weft::el().h(16.0).shrink(0.0))
}
