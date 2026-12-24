//! Agent modules: CoworkerQueue, ReasoningCard, ToolCallCard, SourceCitation,
//! InlineCitationCard, AgentHandoffCard, AgentFleet, AutonomyDial, CheckpointBar,
//! TestResultsPanel, PromptGrid and McpCatalogCard.

use weft::{Builtin, Cx, El};
use weft_kit::{
    AgentFleet, AgentHandoffCard, AutonomyDial, AutonomyLevel, Button, ButtonSize, ButtonVariant,
    CheckpointBar, CheckpointEntry, CitationSource, CoworkerQueue, CoworkerTask, FleetAgent,
    FleetStatus, HandoffStatus, HoverModel, InlineCitationCard, McpCatalogCard, McpToolSpec,
    PromptCard, PromptGrid, ReasoningCard, ReasoningStep, SourceCitation, StackFrame,
    TestCaseEntry, TestCaseStatus, TestResultsPanel, ToolCallCard, ToolCallWords, ToolStatus,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, demos, readout, stack};

/// What the agent pages keep.
pub struct AgentsState {
    pub tasks: Vec<CoworkerTask>,
    pub cowork_note: String,
    pub reason_open: bool,
    pub tool: ToolStatus,
    pub cite_active: usize,
    pub cite_note: String,
    pub cite_hover: [HoverModel; 3],
    /// How many steps of the live reasoning example are done.
    pub reason_step: usize,
    /// Whether the live reasoning example shows its steps.
    pub reason_live_open: bool,
    pub inline_cite: usize,
    pub inline_note: String,
    pub handoff: HandoffStatus,
    pub fleet_sel: Option<String>,
    pub fleet_note: String,
    pub autonomy: AutonomyLevel,
    pub checkpoint: String,
    pub checkpoint_note: String,
    pub tests: Vec<TestCaseEntry>,
    pub test_filter: Option<TestCaseStatus>,
    pub test_open: Option<String>,
    pub test_note: String,
    pub prompt_note: String,
    pub mcp_idx: usize,
    pub mcp_verified: bool,
}

impl Default for AgentsState {
    fn default() -> AgentsState {
        AgentsState {
            tasks: vec![
                CoworkerTask::new(
                    "cw1",
                    "Summarize the Q4 architecture notes",
                    ["Read: ~/docs", "Net: off"],
                    true,
                ),
                CoworkerTask::new(
                    "cw2",
                    "Write a frame-time CSV report",
                    ["Shell: sandbox", "Write: ./reports"],
                    false,
                ),
            ],
            cowork_note: "1 of 2 running".into(),
            reason_open: false,
            tool: ToolStatus::Pending,
            cite_active: 1,
            cite_note: "Source [1]".into(),
            cite_hover: [HoverModel::new(); 3],
            reason_step: 1,
            reason_live_open: true,
            inline_cite: 0,
            inline_note: "Source 1 of 3".into(),
            handoff: HandoffStatus::Pending,
            fleet_sel: Some("bld".into()),
            fleet_note: "Watching bld".into(),
            autonomy: AutonomyLevel::SafeEdits,
            checkpoint: "cp-3".into(),
            checkpoint_note: "At cp-3".into(),
            tests: vec![
                TestCaseEntry::new(
                    "tc-1",
                    "layout::flex_wrap_clamps_width",
                    TestCaseStatus::Passed,
                    11,
                ),
                TestCaseEntry::new(
                    "tc-2",
                    "shaders::backdrop_blur_contrast",
                    TestCaseStatus::Failed,
                    29,
                )
                .with_failure(
                    "assertion `left >= right` failed: contrast 3.82 < 4.50",
                    [
                        StackFrame::new(
                            "weft_kit::shaders::verify_contrast",
                            "kit/src/shaders.rs:418",
                        ),
                        StackFrame::new("scripts::shaders_dark", "gallery/tests/scripts.rs:62"),
                    ],
                ),
                TestCaseEntry::new("tc-3", "motion::spring_settles", TestCaseStatus::Passed, 14),
                TestCaseEntry::new(
                    "tc-4",
                    "gpu::dx12_swapchain_resize",
                    TestCaseStatus::Skipped,
                    0,
                ),
            ],
            test_filter: None,
            test_open: Some("tc-2".into()),
            test_note: "Filter: All".into(),
            prompt_note: "Pick a prompt".into(),
            mcp_idx: 0,
            mcp_verified: false,
        }
    }
}

fn ag(s: &mut App) -> &mut AgentsState {
    &mut st(s).agents
}

pub fn coworker_queue(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    DocPage::of("coworker-queue")
        .example(
            Example::new(
                "coworker-queue-basic",
                "Sandboxed tasks",
                stack(
                    cx,
                    [
                        CoworkerQueue::new("cowork", a.tasks.clone())
                            .on_toggle(|s: &mut App, _, id| {
                                let a = ag(s);
                                if let Some(t) = a.tasks.iter_mut().find(|t| t.id == id) {
                                    t.approved = !t.approved;
                                }
                                let n = a.tasks.iter().filter(|t| t.approved).count();
                                a.cowork_note = format!("{n} of {} running", a.tasks.len());
                            })
                            .build(cx),
                        readout(cx, "cowork-note", a.cowork_note.as_str()),
                    ],
                ),
            )
            .description("Each task shows what its sandbox may touch; Grant lets it run and Pause stops it.")
            .code(
                r#"CoworkerQueue::new(
    "cowork",
    vec![
        CoworkerTask::new("cw1", "Summarize the Q4 architecture notes", ["Read: ~/docs", "Net: off"], true),
        CoworkerTask::new("cw2", "Write a frame-time CSV report", ["Shell: sandbox", "Write: ./reports"], false),
    ],
)
.on_toggle(|s: &mut App, _, id| { /* flip that task's approved */ })
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn reasoning_steps() -> [ReasoningStep; 3] {
    [
        ReasoningStep::done("Audited spacing and borders on every page").duration("0.5s"),
        ReasoningStep::done("Checked the GPU path for unsafe code").duration("0.7s"),
        ReasoningStep::done("Measured frame pacing under 2.4 ms").duration("0.6s"),
    ]
}

pub fn reasoning_card(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    DocPage::of("reasoning-card")
        .example(
            Example::new(
                "reasoning-card-basic",
                "Collapsible reasoning",
                ReasoningCard::new(
                    "reason",
                    "Thought for 1.8s",
                    "Audited the layout, checked the GPU paths and measured the pacing.",
                )
                .steps(reasoning_steps())
                .open(a.reason_open)
                .on_toggle(|s: &mut App, _| {
                    let a = ag(s);
                    a.reason_open = !a.reason_open;
                })
                .build(cx),
            )
            .description("Closed it is one line and a summary; open it lists the steps on one rail, with their times. It opens and closes with the kit's expand motion.")
            .code(
                r#"ReasoningCard::new("reason", "Thought for 1.8s", "Audited the layout, …")
    .steps([
        ReasoningStep::done("Audited spacing and borders on every page").duration("0.5s"),
        ReasoningStep::done("Checked the GPU path for unsafe code").duration("0.7s"),
        ReasoningStep::done("Measured frame pacing under 2.4 ms").duration("0.6s"),
    ])
    .open(s.open)
    .on_toggle(|s: &mut App, _| s.open = !s.open)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "reasoning-card-thinking",
                "Still thinking",
                stack(
                    cx,
                    [
                        {
                            let thinking = a.reason_step < LIVE_STEPS.len();
                            let card = ReasoningCard::<App>::new(
                                "reason-live",
                                if thinking { "Thinking" } else { "Thought for 9s" },
                                "Reading the layout module.",
                            )
                            .steps(live_steps(a.reason_step))
                            .open(a.reason_live_open)
                            .on_toggle(|s: &mut App, _| {
                                let a = ag(s);
                                a.reason_live_open = !a.reason_live_open;
                            });
                            if thinking {
                                card.thinking("Thinking")
                                    .elapsed(format!("{}s", 2 + a.reason_step * 3))
                            } else {
                                card
                            }
                            .build(cx)
                        },
                        demos(cx).children([
                            Button::new(
                                "reason-next",
                                if a.reason_step >= LIVE_STEPS.len() { "Think again" } else { "Next step" },
                            )
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Small)
                            .on_press(|s: &mut App, _| {
                                let a = ag(s);
                                a.reason_step = if a.reason_step >= LIVE_STEPS.len() {
                                    0
                                } else {
                                    a.reason_step + 1
                                };
                            })
                            .build(cx),
                            readout(
                                cx,
                                "reason-readout",
                                format!("{} of {} done", a.reason_step.min(LIVE_STEPS.len()), LIVE_STEPS.len()),
                            ),
                        ]),
                    ],
                ),
            )
            .description("While the model works the header is one calm line: a soft sheen crosses the title, the step under way follows it while the steps are closed, and the time so far and a small live dot end it. The steps open and close with the expand motion; a step that finishes pops its check and tints the rail. Done, the header is the one-line summary.")
            .code(
                r#"ReasoningCard::new("reason-live", "Thinking", "Reading the layout module.")
    .steps([
        ReasoningStep::done("Listed the pages").duration("0.2s"),
        ReasoningStep::active("Read the layout module"),
        ReasoningStep::pending("Wrote the fix"),
    ])
    .thinking("Thinking")
    .elapsed("5s")
    .open(s.open)
    .on_toggle(|s: &mut App, _| s.open = !s.open)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// The live example's steps, with what each took once done.
const LIVE_STEPS: [(&str, &str); 3] = [
    ("Listed the pages", "0.2s"),
    ("Read the layout module", "1.1s"),
    ("Wrote the fix", "0.8s"),
];

/// The live steps with `done` of them done, the next one active and the rest to come.
fn live_steps(done: usize) -> Vec<ReasoningStep> {
    LIVE_STEPS
        .iter()
        .enumerate()
        .map(|(i, (label, took))| match i.cmp(&done) {
            std::cmp::Ordering::Less => ReasoningStep::done(*label).duration(*took),
            std::cmp::Ordering::Equal => ReasoningStep::active(*label),
            std::cmp::Ordering::Greater => ReasoningStep::pending(*label),
        })
        .collect()
}

/// What the three citation chips preview.
fn citation_sources() -> [CitationSource; 3] {
    [
        CitationSource::new(
            "weft-core layout engine",
            "docs.rs",
            "Layout runs once per change; between changes the tree is retained and nothing is measured again.",
            "2026",
        ),
        CitationSource::new(
            "Metal Shading Language Specification",
            "developer.apple.com",
            "Precompiled pipeline states remove hitches during transitions.",
            "2025",
        ),
        CitationSource::new(
            "WCAG 2.2 contrast",
            "w3.org",
            "Normal text needs a 4.5:1 contrast ratio; graphical boundaries need 3:1.",
            "2023",
        ),
    ]
}

/// Every word a tool call card says.
fn tool_words() -> ToolCallWords {
    ToolCallWords {
        waiting: "Approval needed".into(),
        running: "Running".into(),
        done: "Done".into(),
        failed: "Failed".into(),
        cancelled: "Cancelled".into(),
        args: "Args".into(),
        output: "Out".into(),
        ask: "Allow this tool call?".into(),
        approve: "Approve".into(),
        deny: "Deny".into(),
        ..ToolCallWords::default()
    }
}

pub fn tool_call_card(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    let words = tool_words();
    let card = |key: &str, status: ToolStatus| {
        ToolCallCard::<App>::new(key, "deploy_release", status, &words)
            .latency("42 ms")
            .args("target = \"macos-arm64\", strip = true")
            .result(match status {
                ToolStatus::Done => "Signed and verified the bundle.",
                ToolStatus::Error => "Denied by the reviewer.",
                ToolStatus::Running => "Uploading the signed bundle…",
                ToolStatus::Pending => "Ready to publish the signed bundle.",
                ToolStatus::Cancelled => "Stopped before it ran.",
            })
    };
    let mut live = stack(
        cx,
        [
            card("tool", a.tool)
                .on_decision(
                    |s: &mut App, _| ag(s).tool = ToolStatus::Running,
                    |s: &mut App, _| ag(s).tool = ToolStatus::Error,
                )
                .build(cx),
            demos(cx).children([
                Button::new("tool-reset", "Run again")
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Small)
                    .disabled(matches!(a.tool, ToolStatus::Pending | ToolStatus::Running))
                    .on_press(|s: &mut App, _| ag(s).tool = ToolStatus::Pending)
                    .build(cx),
                readout(cx, "tool-readout", format!("Status: {:?}", a.tool)),
            ]),
        ],
    );
    if a.tool == ToolStatus::Running {
        // The call "finishes" 1.6 s after it was approved; the timer exists only while it runs.
        live = live.child(
            weft::el()
                .key("tool-clock")
                .on_interval(1.6, |s: &mut App| ag(s).tool = ToolStatus::Done),
        );
    }
    DocPage::of("tool-call-card")
        .example(
            Example::new("tool-call-card-approval", "Waiting for approval", live)
                .description("A pending call shows Approve and Deny. Approve runs it: a spinner, the output shimmering, then a check that pops. Deny fails it with a shake.")
                .code(
                    r#"// The app gives every word the card says, once.
let words = ToolCallWords {
    waiting: "Approval needed".into(),
    running: "Running".into(),
    done: "Done".into(),
    failed: "Failed".into(),
    cancelled: "Cancelled".into(),
    args: "Args".into(),
    output: "Out".into(),
    ask: "Allow this tool call?".into(),
    approve: "Approve".into(),
    deny: "Deny".into(),
    ..ToolCallWords::default()
};
ToolCallCard::new("tool", "deploy_release", s.status, &words)
    .latency("42 ms")
    .args("target = \"macos-arm64\", strip = true")
    .result("Ready to publish the signed bundle.")
    .on_decision(
        |s: &mut App, _| s.status = ToolStatus::Running,
        |s: &mut App, _| s.status = ToolStatus::Error,
    )
    .build(cx)"#,
                )
                .note("The decision buttons only show while the status is Pending.")
                .note("The edge of the card takes the status's tone; the card eases to its new height."),
        )
        .example(
            Example::new(
                "tool-call-card-states",
                "Every status",
                stack(
                    cx,
                    [
                        card("tool-pending", ToolStatus::Pending).build(cx),
                        card("tool-running", ToolStatus::Running).build(cx),
                        card("tool-done", ToolStatus::Done).build(cx),
                        card("tool-error", ToolStatus::Error).build(cx),
                    ],
                ),
            )
            .description("Pending, Running, Done and Error, each with its mark and its tone.")
            .code(r#"ToolCallCard::new("tool-done", "deploy_release", ToolStatus::Done, &words).result("…").build(cx)"#),
        )
        .build(s, cx)
}

pub fn source_citation(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    let hovers: [fn(&mut App) -> &mut HoverModel; 3] = [
        |s| &mut ag(s).cite_hover[0],
        |s| &mut ag(s).cite_hover[1],
        |s| &mut ag(s).cite_hover[2],
    ];
    let pill = |idx: usize, title: &str| {
        SourceCitation::new(format!("cite-{idx}"), idx, title)
            .active(a.cite_active == idx)
            .preview(
                citation_sources()[idx - 1].clone(),
                &a.cite_hover[idx - 1],
                hovers[idx - 1],
            )
            .on_press(move |s: &mut App, _| {
                let a = ag(s);
                a.cite_active = idx;
                a.cite_note = format!("Source [{idx}]");
            })
            .build(cx)
    };
    DocPage::of("source-citation")
        .example(
            Example::new(
                "source-citation-basic",
                "Numbered sources",
                stack(
                    cx,
                    [
                        demos(cx).children([pill(1, "weft-core"), pill(2, "Metal spec"), pill(3, "WCAG 2.2")]),
                        readout(cx, "cite-note", a.cite_note.as_str()),
                    ],
                ),
            )
            .description("A small pill with the source's number and name, to put after a sentence it grounds. Rest the pointer on one, or reach it with Tab, to preview the source.")
            .code(
                r#"SourceCitation::new("cite-1", 1, "weft-core")
    .active(s.active == 1)
    .preview(
        CitationSource::new("weft-core layout engine", "docs.rs", "Layout runs once…", "2026"),
        &s.hover,
        |s: &mut App| &mut s.hover,
    )
    .on_press(|s: &mut App, _| s.active = 1)
    .build(cx)"#,
            )
            .note("active marks the source the reader chose, the last one pressed.")
            .note("The preview card is a HoverCard: the state keeps one HoverModel per chip."),
        )
        .build(s, cx)
}

pub fn inline_citation_card(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    DocPage::of("inline-citation-card")
        .example(
            Example::new(
                "inline-citation-card-basic",
                "Answer with sources",
                stack(
                    cx,
                    [
                        InlineCitationCard::new(
                            "inline-cite",
                            "Weft compiles declarative UI trees into retained GPU draw lists and stays idle between interactions.",
                            [
                                CitationSource::new(
                                    "Weft architecture overview",
                                    "docs.weft.dev",
                                    "Retained layout and damage tracking keep the CPU idle between interactions.",
                                    "2026",
                                ),
                                CitationSource::new(
                                    "WCAG 2.2 contrast",
                                    "w3.org",
                                    "Normal text needs a 4.5:1 contrast ratio; graphical boundaries need 3:1.",
                                    "2025",
                                ),
                                CitationSource::new(
                                    "Pipeline state caching",
                                    "developer.apple.com",
                                    "Precompiled pipeline states remove hitches during transitions.",
                                    "2026",
                                ),
                            ],
                            a.inline_cite,
                        )
                        .on_select(|s: &mut App, _, idx| {
                            let a = ag(s);
                            a.inline_cite = idx;
                            a.inline_note = format!("Source {} of 3", idx + 1);
                        })
                        .on_open(|s: &mut App, _, title| ag(s).inline_note = format!("Opened {title}"))
                        .build(cx),
                        readout(cx, "inline-cite-note", a.inline_note.as_str()),
                    ],
                ),
            )
            .description("Numbered chips under the answer and a preview of the chosen source, paged with arrows.")
            .code(
                r#"InlineCitationCard::new(
    "inline-cite",
    "Weft compiles declarative UI trees into retained GPU draw lists…",
    [
        CitationSource::new("Weft architecture overview", "docs.weft.dev", "Retained layout…", "2026"),
        CitationSource::new("WCAG 2.2 contrast", "w3.org", "Normal text needs 4.5:1…", "2025"),
        CitationSource::new("Pipeline state caching", "developer.apple.com", "Precompiled…", "2026"),
    ],
    s.index,
)
.on_select(|s: &mut App, _, idx| s.index = idx)
.on_open(|s: &mut App, a, title| { /* open the source */ })
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn agent_handoff_card(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    DocPage::of("agent-handoff-card")
        .example(
            Example::new(
                "agent-handoff-card-basic",
                "Escalation",
                stack(cx, [AgentHandoffCard::new(
                    "handoff",
                    "Release agent",
                    "Security reviewer",
                    "The migration touches the billing schema",
                    "Two destructive column changes in migrations/042_billing.sql. Asking for sign-off before apply.",
                    91,
                    a.handoff,
                )
                .on_decision(|s: &mut App, _, status| ag(s).handoff = status)
                .build(cx),
                demos(cx).children([
                    Button::new("handoff-reset", "Ask again")
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Small)
                        .disabled(a.handoff == HandoffStatus::Pending)
                        .on_press(|s: &mut App, _| ag(s).handoff = HandoffStatus::Pending)
                        .build(cx),
                    readout(cx, "handoff-readout", format!("Decision: {:?}", a.handoff)),
                ])]),
            )
            .description("Who hands off to whom, why, the agent's confidence, and Accept, Redirect or Take over.")
            .code(
                r#"AgentHandoffCard::new(
    "handoff",
    "Release agent",
    "Security reviewer",
    "The migration touches the billing schema",
    "Two destructive column changes… Asking for sign-off before apply.",
    91,
    s.status,
)
.on_decision(|s: &mut App, _, status| s.status = status)
.build(cx)"#,
            )
            .note("Once decided the card shows the decision in place of the actions."),
        )
        .example(
            Example::new(
                "agent-handoff-card-accepted",
                "Accepted",
                AgentHandoffCard::<App>::new(
                    "handoff-done",
                    "Support agent",
                    "Billing team",
                    "Refund over the automatic limit",
                    "The refund is 3x the limit; a person must approve it.",
                    64,
                    HandoffStatus::Accepted,
                )
                .build(cx),
            )
            .description("A lower confidence, after the handoff was accepted.")
            .code(r#"AgentHandoffCard::new("handoff-done", "Support agent", "Billing team", "…", "…", 64, HandoffStatus::Accepted).build(cx)"#),
        )
        .build(s, cx)
}

pub fn agent_fleet(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    DocPage::of("agent-fleet")
        .example(
            Example::new(
                "agent-fleet-basic",
                "Three workers",
                stack(
                    cx,
                    [
                        AgentFleet::new(
                            "fleet",
                            [
                                FleetAgent::new("res", "Codebase researcher", "Read the kinetic module's exports", FleetStatus::Done, 1.0, "12.4k tok"),
                                FleetAgent::new("bld", "UI builder", "Rendering 26 snapshots", FleetStatus::Running, 0.74, "28.9k tok"),
                                FleetAgent::new("ver", "Contrast auditor", "Waiting for the build", FleetStatus::Waiting, 0.25, "4.1k tok"),
                            ],
                            a.fleet_sel.clone(),
                        )
                        .on_select(|s: &mut App, _, id| {
                            let a = ag(s);
                            a.fleet_note = format!("Watching {id}");
                            a.fleet_sel = Some(id);
                        })
                        .build(cx),
                        readout(cx, "fleet-note", a.fleet_note.as_str()),
                    ],
                ),
            )
            .description("One row per worker: role, current task, a state pill, progress and tokens used.")
            .code(
                r#"AgentFleet::new(
    "fleet",
    [
        FleetAgent::new("res", "Codebase researcher", "Read the exports", FleetStatus::Done, 1.0, "12.4k tok"),
        FleetAgent::new("bld", "UI builder", "Rendering 26 snapshots", FleetStatus::Running, 0.74, "28.9k tok"),
        FleetAgent::new("ver", "Contrast auditor", "Waiting for the build", FleetStatus::Waiting, 0.25, "4.1k tok"),
    ],
    s.selected.clone(),
)
.on_select(|s: &mut App, _, id| s.selected = Some(id))
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn autonomy_dial(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    DocPage::of("autonomy-dial")
        .example(
            Example::new(
                "autonomy-dial-basic",
                "Four levels",
                stack(
                    cx,
                    [
                        AutonomyDial::new("autonomy", a.autonomy)
                            .on_change(|s: &mut App, _, lvl| ag(s).autonomy = lvl)
                            .build(cx),
                        readout(cx, "autonomy-note", format!("Level: {}", a.autonomy.label())),
                    ],
                ),
            )
            .description("A sliding pill over four levels, and a matrix of what the agent may do at the chosen one.")
            .code(
                r#"AutonomyDial::new("autonomy", s.level)
    .on_change(|s: &mut App, _, level| s.level = level)
    .build(cx)"#,
            )
            .note("AutonomyLevel::grants tells the app whether an action needs to ask."),
        )
        .build(s, cx)
}

pub fn checkpoint_bar(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    DocPage::of("checkpoint-bar")
        .example(
            Example::new(
                "checkpoint-bar-basic",
                "Rewind",
                stack(
                    cx,
                    [
                        CheckpointBar::new(
                            "checkpoints",
                            [
                                CheckpointEntry::new("cp-1", "r1", "Scaffold the tokens", "12m ago", 2, 84, 0),
                                CheckpointEntry::new("cp-2", "r2", "Add the context meter", "7m ago", 3, 142, 18),
                                CheckpointEntry::new("cp-3", "r3", "Wire the state and scripts", "2m ago", 4, 96, 11),
                            ],
                            a.checkpoint.clone(),
                        )
                        .on_select(|s: &mut App, _, id| {
                            let a = ag(s);
                            a.checkpoint_note = format!("Looking at {id}");
                            a.checkpoint = id;
                        })
                        .on_restore(|s: &mut App, _, id| {
                            let a = ag(s);
                            a.checkpoint_note = format!("Restored {id}");
                            a.checkpoint = id;
                        })
                        .build(cx),
                        readout(cx, "checkpoints-note", a.checkpoint_note.as_str()),
                    ],
                ),
            )
            .description("Revision pills with the files and lines each changed; Restore rewinds the workspace to one.")
            .code(
                r#"CheckpointBar::new(
    "checkpoints",
    [
        CheckpointEntry::new("cp-1", "r1", "Scaffold the tokens", "12m ago", 2, 84, 0),
        CheckpointEntry::new("cp-2", "r2", "Add the context meter", "7m ago", 3, 142, 18),
        CheckpointEntry::new("cp-3", "r3", "Wire the state and scripts", "2m ago", 4, 96, 11),
    ],
    s.current.clone(),
)
.on_select(|s: &mut App, _, id| s.current = id)
.on_restore(|s: &mut App, _, id| { /* rewind to id */ })
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn test_results_panel(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    DocPage::of("test-results-panel")
        .example(
            Example::new(
                "test-results-panel-basic",
                "A suite run",
                stack(
                    cx,
                    [
                        TestResultsPanel::new("tests", "weft-kit integration suite", a.tests.clone(), a.test_filter)
                            .expanded(a.test_open.clone())
                            .on_filter(|s: &mut App, _, f| {
                                let a = ag(s);
                                a.test_filter = f;
                                a.test_note = format!("Filter: {}", f.map_or("All", |f| f.label()));
                            })
                            .on_toggle(|s: &mut App, _, id| {
                                let a = ag(s);
                                a.test_open = if a.test_open.as_deref() == Some(id.as_str()) {
                                    None
                                } else {
                                    Some(id)
                                };
                            })
                            .on_rerun(|s: &mut App, _| ag(s).test_note = "Rerun requested".into())
                            .build(cx),
                        readout(cx, "tests-note", a.test_note.as_str()),
                    ],
                ),
            )
            .description("Totals by status, filters, and a failed test that opens to its assertion and stack.")
            .code(
                r#"TestResultsPanel::new("tests", "weft-kit integration suite", s.tests.clone(), s.filter)
    .expanded(s.open.clone())
    .on_filter(|s: &mut App, _, f| s.filter = f)
    .on_toggle(|s: &mut App, _, id| s.open = (s.open.as_ref() != Some(&id)).then_some(id))
    .on_rerun(|s: &mut App, _| { /* run again */ })
    .build(cx)"#,
            )
            .note("TestCaseEntry::with_failure adds the message and the frames shown when it opens."),
        )
        .build(s, cx)
}

pub fn prompt_grid(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    DocPage::of("prompt-grid")
        .example(
            Example::new(
                "prompt-grid-basic",
                "Starter prompts",
                stack(
                    cx,
                    [
                        PromptGrid::new(
                            "prompts",
                            [
                                PromptCard::new(
                                    "audit",
                                    "Audit the UI",
                                    "Spacing, borders and contrast",
                                    Builtin::Search,
                                ),
                                PromptCard::new(
                                    "bench",
                                    "Profile the GPU",
                                    "Capture a frame trace",
                                    Builtin::Zap,
                                ),
                                PromptCard::new(
                                    "docs",
                                    "Write the docs",
                                    "A page per component",
                                    Builtin::BookOpen,
                                ),
                                PromptCard::new(
                                    "ship",
                                    "Prepare a release",
                                    "Changelog and tags",
                                    Builtin::Rocket,
                                ),
                            ],
                        )
                        .columns(2)
                        .on_select(|s: &mut App, _, id| ag(s).prompt_note = format!("Prompt: {id}"))
                        .build(cx),
                        readout(cx, "prompts-note", a.prompt_note.as_str()),
                    ],
                ),
            )
            .description(
                "Tiles an empty chat offers to start from: two equal columns, one on a phone.",
            )
            .code(
                r#"PromptGrid::new(
    "prompts",
    [
        PromptCard::new("audit", "Audit the UI", "Spacing, borders and contrast", Builtin::Search),
        PromptCard::new("bench", "Profile the GPU", "Capture a frame trace", Builtin::Zap),
        PromptCard::new("docs", "Write the docs", "A page per component", Builtin::BookOpen),
        PromptCard::new("ship", "Prepare a release", "Changelog and tags", Builtin::Rocket),
    ],
)
.columns(2)
.on_select(|s: &mut App, _, id| s.prompt = id)
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn mcp_catalog_card(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agents;
    DocPage::of("mcp-catalog-card")
        .example(
            Example::new(
                "mcp-catalog-card-basic",
                "Tool registry",
                stack(cx, [McpCatalogCard::new(
                    "mcp",
                    [
                        McpToolSpec::new(
                            "get_design_tokens",
                            "Returns the light and dark values of the chosen token system.",
                            "mcp.call(\"weft/get_design_tokens\", { system: \"ledger\" })",
                            "QA passed: token parity and AA contrast.",
                        ),
                        McpToolSpec::new(
                            "scaffold_screen",
                            "Generates a typed Rust screen from a template.",
                            "mcp.call(\"weft/scaffold_screen\", { template: \"ledger\" })",
                            "QA passed: no nested cards, no clippy warnings.",
                        ),
                        McpToolSpec::new(
                            "verify_visual_qa",
                            "Compares dark and light snapshot trees for overlap and clipping.",
                            "mcp.call(\"weft/verify_visual_qa\", { page: \"tokens\" })",
                            "QA passed: no overlaps, no overflow.",
                        ),
                    ],
                    a.mcp_idx,
                    a.mcp_verified,
                )
                .on_select(|s: &mut App, _, idx| {
                    let a = ag(s);
                    a.mcp_idx = idx;
                    a.mcp_verified = false;
                })
                .on_verify(|s: &mut App, _| ag(s).mcp_verified = true)
                .build(cx),
                readout(
                    cx,
                    "mcp-readout",
                    format!(
                        "Tool {}, {}",
                        a.mcp_idx + 1,
                        if a.mcp_verified { "verified" } else { "not verified" }
                    ),
                )]),
            )
            .description("The tools an agent may call: pick one to see its call, and verify it to show its QA result.")
            .code(
                r#"McpCatalogCard::new(
    "mcp",
    [
        McpToolSpec::new("get_design_tokens", "Returns the light and dark values…",
            "mcp.call(\"weft/get_design_tokens\", { system: \"ledger\" })", "QA passed: …"),
        // …
    ],
    s.index,
    s.verified,
)
.on_select(|s: &mut App, _, idx| { s.index = idx; s.verified = false; })
.on_verify(|s: &mut App, _| s.verified = true)
.build(cx)"#,
            ),
        )
        .build(s, cx)
}
