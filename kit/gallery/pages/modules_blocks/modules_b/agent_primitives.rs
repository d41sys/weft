//! Agent conversation primitives: TraceTimeline, StacktraceView, QuestionWizard,
//! SuggestionChips, PhasedChecklist, and SubagentRow.

use weft::{Builtin, Cx, El};
use weft_kit::{
    ChecklistItem, ChecklistLabels, ChecklistMode, ChecklistPhase, ChecklistState, PhasedChecklist,
    QuestionWizard, QuestionWizardLabels, StackFrame, StacktraceLabels, StacktraceView,
    SubagentLabels, SubagentRow, SubagentStats, SubagentStatus, SuggestionChip, SuggestionChips,
    SuggestionLayout, Tone, TraceFrame, TraceStatus, TraceStep, TraceTimeline, TraceTimelineLabels,
    WizardMode, WizardOption, WizardQuestion,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, readout, stack};

/// Demo state for the six agent conversation primitive pages.
pub struct AgentPrimitivesState {
    pub trace_steps: Vec<TraceStep>,
    pub trace_note: String,
    pub stack_selected: Option<usize>,
    pub stack_copied: Option<usize>,
    pub stack_note: String,
    pub wizard_questions: Vec<WizardQuestion>,
    pub wizard_step: usize,
    pub wizard_note: String,
    pub suggest_note: String,
    pub checklist_phases: Vec<ChecklistPhase>,
    pub checklist_mode: ChecklistMode,
    pub checklist_note: String,
    pub sub_root_open: bool,
    pub sub_child_open: bool,
    pub sub_note: String,
}

impl Default for AgentPrimitivesState {
    fn default() -> AgentPrimitivesState {
        AgentPrimitivesState {
            trace_steps: vec![
                TraceStep::new("s1", "Inspect workspace graph", TraceStatus::Done)
                    .summary("Resolved 12 crate manifests and lockfile hashes")
                    .elapsed("180 ms")
                    .details([
                        "workspace: 12 members, 150 transitive crates",
                        "cache hit: target/weft/debug",
                    ])
                    .sources([(1, "Cargo.toml"), (2, "kit/Cargo.toml")])
                    .expanded(true),
                TraceStep::new("s2", "Run design-system invariants", TraceStatus::Running)
                    .summary("Checking zero-English scan and catalog parity")
                    .elapsed("1.2 s")
                    .details(["kit_source_has_no_new_english: scanning 142 files"]),
                TraceStep::new("s3", "Verify dark-mode contrast", TraceStatus::Pending)
                    .summary("Queued after invariant check"),
                TraceStep::new("s4", "Upload build artifacts", TraceStatus::Skipped)
                    .summary("Skipped in local check mode"),
            ],
            trace_note: "Step s1 expanded".into(),
            stack_selected: Some(0),
            stack_copied: None,
            stack_note: "Frame #0 selected".into(),
            wizard_questions: vec![
                WizardQuestion::new(
                    "scope",
                    "Which target platforms should this release cover?",
                    WizardMode::Single,
                )
                .options([
                    WizardOption::new("desktop", "Desktop only")
                        .description("macOS, Linux, and Windows builds"),
                    WizardOption::new("all", "Desktop + mobile")
                        .description("Include iOS and Android bundles"),
                ])
                .selected(["desktop"]),
                WizardQuestion::new(
                    "checks",
                    "Select additional verification passes to run:",
                    WizardMode::Multi,
                )
                .options([
                    WizardOption::new("a11y", "Accessibility tree diff")
                        .description("Compare roles, names, and focus paths"),
                    WizardOption::new("visual", "Visual PNG snapshots")
                        .description("Capture light and dark frames"),
                ])
                .selected(["a11y"])
                .allow_free_text(true)
                .placeholder("Optional extra gate flag"),
                WizardQuestion::new(
                    "notes",
                    "Any release notes to attach to the summary?",
                    WizardMode::FreeText,
                )
                .placeholder("Write a brief summary…"),
            ],
            wizard_step: 0,
            wizard_note: "Step 1 of 3".into(),
            suggest_note: "Pick a follow-up prompt".into(),
            checklist_phases: vec![
                ChecklistPhase::new(
                    "p1",
                    "Phase 1: Core primitives",
                    [
                        ChecklistItem::new(
                            "c1",
                            "Define neutral types and labels",
                            ChecklistState::Done,
                        )
                        .note("Zero hardcoded English in kit/src"),
                        ChecklistItem::new(
                            "c2",
                            "Wire keyboard navigation and roles",
                            ChecklistState::Done,
                        ),
                    ],
                ),
                ChecklistPhase::new(
                    "p2",
                    "Phase 2: Verification",
                    [
                        ChecklistItem::new(
                            "c3",
                            "Run interactive gallery script",
                            ChecklistState::Active,
                        )
                        .note("Exercises expand, select, and submit flows"),
                        ChecklistItem::new(
                            "c4",
                            "Inspect light and dark captures",
                            ChecklistState::Pending,
                        ),
                    ],
                ),
            ],
            checklist_mode: ChecklistMode::Full,
            checklist_note: "2 of 4 done".into(),
            sub_root_open: true,
            sub_child_open: false,
            sub_note: "Coordinator expanded".into(),
        }
    }
}

fn ap(s: &mut App) -> &mut AgentPrimitivesState {
    &mut st(s).agent_primitives
}

fn trace_labels() -> TraceTimelineLabels {
    TraceTimelineLabels {
        heading: "Execution trace".into(),
        pending: "Pending".into(),
        running: "Running".into(),
        done: "Done".into(),
        failed: "Failed".into(),
        skipped: "Skipped".into(),
        expand: "Expand".into(),
        collapse: "Collapse".into(),
    }
}

fn stack_labels() -> StacktraceLabels {
    StacktraceLabels {
        region: "Stacktrace".into(),
        frames_heading: "Call frames".into(),
        copy_frame: "Copy frame".into(),
        copied: "Copied".into(),
        app_frame: "App".into(),
    }
}

fn wizard_labels() -> QuestionWizardLabels {
    QuestionWizardLabels {
        title: "Clarify release plan".into(),
        step_prefix: "Step".into(),
        back: "Back".into(),
        next: "Next".into(),
        submit: "Submit".into(),
        free_text_label: "Custom response".into(),
        summary_heading: "Answers so far".into(),
    }
}

fn checklist_labels() -> ChecklistLabels {
    ChecklistLabels {
        heading: "Rollout checklist".into(),
        compact: "Compact".into(),
        full: "Full".into(),
        pending: "Pending".into(),
        active: "Active".into(),
        done: "Done".into(),
        blocked: "Blocked".into(),
        skipped: "Skipped".into(),
    }
}

fn subagent_labels() -> SubagentLabels {
    SubagentLabels {
        pending: "Pending".into(),
        running: "Running".into(),
        done: "Done".into(),
        failed: "Failed".into(),
        aborted: "Aborted".into(),
        idle: "Idle".into(),
        parked: "Parked".into(),
        tools_suffix: "tools".into(),
    }
}

pub fn trace_timeline(s: &App, cx: &Cx) -> El<App> {
    let p = &s.modules_blocks.modules_b.agent_primitives;
    DocPage::of("trace-timeline")
        .example(
            Example::new(
                "trace-timeline-live",
                "Collapsible step timeline",
                stack(
                    cx,
                    [
                        TraceTimeline::new("trace-demo", p.trace_steps.clone(), trace_labels())
                            .on_toggle_step(|s: &mut App, _, id| {
                                let p = ap(s);
                                if let Some(step) = p.trace_steps.iter_mut().find(|st| st.id == id)
                                {
                                    step.expanded = !step.expanded;
                                    p.trace_note = format!(
                                        "Step {} {}",
                                        step.id,
                                        if step.expanded {
                                            "expanded"
                                        } else {
                                            "collapsed"
                                        }
                                    );
                                }
                            })
                            .on_open_source(|s: &mut App, _, step_id, idx| {
                                ap(s).trace_note = format!("Opened source [{idx}] from {step_id}");
                            })
                            .build(cx),
                        readout(cx, "trace-readout", p.trace_note.as_str()),
                    ],
                ),
            )
            .description(
                "Click any step header to reveal detail lines and linked source citations.",
            )
            .code(
                r#"TraceTimeline::new("trace", steps, labels)
    .on_toggle_step(|s, _, id| { /* toggle step.expanded */ })
    .on_open_source(|s, _, step_id, idx| { /* open citation */ })
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "trace-timeline-compact",
                "Compact error trace",
                TraceTimeline::new(
                    "trace-err",
                    [
                        TraceStep::new("e1", "Compile shader", TraceStatus::Done).elapsed("42 ms"),
                        TraceStep::new("e2", "Validate bind group", TraceStatus::Failed)
                            .elapsed("9 ms")
                            .details(["binding 2 mismatch: expected StorageBuffer"])
                            .expanded(true),
                    ],
                    trace_labels(),
                )
                .compact(true)
                .build(cx),
            )
            .description("Compact density reduces vertical padding for tight side panels."),
        )
        .build(s, cx)
}

pub fn stacktrace_view(s: &App, cx: &Cx) -> El<App> {
    let p = &s.modules_blocks.modules_b.agent_primitives;
    let frames = vec![
        TraceFrame::new("weft_kit::layout::solve_row", "kit/src/layout.rs")
            .line(214)
            .column(17)
            .language("rust")
            .highlighted(true)
            .source_line("let width = available.max(0.0).min(max_width);"),
        TraceFrame::new("weft_core::runtime::frame", "core/src/runtime.rs")
            .line(488)
            .column(9)
            .language("rust")
            .highlighted(true)
            .source_line("self.layout_tree(viewport)?;"),
        TraceFrame::from(StackFrame::new(
            "std::panicking::begin_panic",
            "library/std/src/panicking.rs:702",
        ))
        .language("rust"),
    ];
    DocPage::of("stacktrace-view")
        .example(
            Example::new(
                "stacktrace-interactive",
                "Selectable stack frames",
                stack(
                    cx,
                    [
                        StacktraceView::new(
                            "stack-demo",
                            "LayoutOverflowError",
                            "Viewport width became non-finite while computing flex wrap bounds.",
                            frames,
                            stack_labels(),
                        )
                        .selected(p.stack_selected)
                        .copied_frame(p.stack_copied)
                        .on_select_frame(|s: &mut App, _, idx| {
                            let p = ap(s);
                            p.stack_selected = Some(idx);
                            p.stack_note = format!("Frame #{idx} selected");
                        })
                        .on_copy_frame(|s: &mut App, _, idx, payload| {
                            let p = ap(s);
                            p.stack_copied = Some(idx);
                            p.stack_note = format!("Copied {payload}");
                        })
                        .build(cx),
                        readout(cx, "stack-readout", p.stack_note.as_str()),
                    ],
                ),
            )
            .description(
                "Select any frame with pointer or arrow keys to inspect its source line, or copy its formatted location.",
            )
            .code(
                r#"StacktraceView::new("stack", "LayoutOverflowError", msg, frames, labels)
    .selected(s.selected)
    .on_select_frame(|s, _, idx| s.selected = Some(idx))
    .on_copy_frame(|s, _, idx, _| s.copied = Some(idx))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn question_wizard(s: &App, cx: &Cx) -> El<App> {
    let p = &s.modules_blocks.modules_b.agent_primitives;
    DocPage::of("question-wizard")
        .example(
            Example::new(
                "question-wizard-live",
                "Multi-step clarification form",
                stack(
                    cx,
                    [
                        QuestionWizard::new(
                            "wiz-demo",
                            p.wizard_questions.clone(),
                            p.wizard_step,
                            wizard_labels(),
                        )
                        .on_select(|s: &mut App, _, qid, oid| {
                            let p = ap(s);
                            if let Some(q) = p.wizard_questions.iter_mut().find(|q| q.id == qid) {
                                match q.mode {
                                    WizardMode::Single => {
                                        q.selected = vec![oid.clone()];
                                    }
                                    WizardMode::Multi => {
                                        if let Some(pos) = q.selected.iter().position(|x| x == &oid)
                                        {
                                            q.selected.remove(pos);
                                        } else {
                                            q.selected.push(oid.clone());
                                        }
                                    }
                                    WizardMode::FreeText => {}
                                }
                                p.wizard_note = format!("Selected {oid} on {qid}");
                            }
                        })
                        .on_text(|s: &mut App, _, qid, val| {
                            let p = ap(s);
                            if let Some(q) = p.wizard_questions.iter_mut().find(|q| q.id == qid) {
                                q.free_text = val;
                            }
                        })
                        .on_step(|s: &mut App, _, step| {
                            let p = ap(s);
                            p.wizard_step = step;
                            p.wizard_note =
                                format!("Step {} of {}", step + 1, p.wizard_questions.len());
                        })
                        .on_submit(|s: &mut App, _| {
                            let p = ap(s);
                            let answered = p
                                .wizard_questions
                                .iter()
                                .filter(|q| q.answer_summary().is_some())
                                .count();
                            p.wizard_note = format!("Submitted {answered} answers");
                        })
                        .build(cx),
                        readout(cx, "wiz-readout", p.wizard_note.as_str()),
                    ],
                ),
            )
            .description(
                "Embeds directly in an agent transcript to gather structured choices and free-text notes.",
            )
            .code(
                r#"QuestionWizard::new("wiz", questions, s.step, labels)
    .on_select(|s, _, qid, oid| { /* record option */ })
    .on_text(|s, _, qid, val| { /* update free_text */ })
    .on_step(|s, _, step| s.step = step)
    .on_submit(|s, _| { /* send answers */ })
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn suggestion_chips(s: &App, cx: &Cx) -> El<App> {
    let p = &s.modules_blocks.modules_b.agent_primitives;
    let chips = vec![
        SuggestionChip::new("tests", "Run full test suite")
            .icon(Builtin::FlaskConical)
            .tone(Tone::Accent),
        SuggestionChip::new("diff", "Explain recent diff")
            .icon(Builtin::CodeXml)
            .tone(Tone::Success),
        SuggestionChip::new("perf", "Profile layout frame")
            .icon(Builtin::Zap)
            .tone(Tone::Warning),
        SuggestionChip::new("docs", "Draft release notes").icon(Builtin::BookOpen),
    ];
    DocPage::of("suggestion-chips")
        .example(
            Example::new(
                "suggestion-chips-wrap",
                "Wrapping follow-up strip",
                stack(
                    cx,
                    [
                        SuggestionChips::new("sug-wrap", "Suggested follow-ups", chips.clone())
                            .layout(SuggestionLayout::Wrap)
                            .on_activate(|s: &mut App, _, id| {
                                ap(s).suggest_note = format!("Activated: {id}");
                            })
                            .build(cx),
                        readout(cx, "sug-readout", p.suggest_note.as_str()),
                    ],
                ),
            )
            .description("Chips wrap across rows and support Left/Right/Home/End keyboard focus.")
            .code(
                r#"SuggestionChips::new("sug", "Suggested follow-ups", chips)
    .layout(SuggestionLayout::Wrap)
    .on_activate(|s, _, id| { /* send prompt */ })
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "suggestion-chips-scroll",
                "Horizontal scroll strip",
                SuggestionChips::new("sug-scroll", "Quick actions", chips)
                    .layout(SuggestionLayout::Scroll)
                    .on_activate(|s: &mut App, _, id| {
                        ap(s).suggest_note = format!("Activated: {id}");
                    })
                    .build(cx),
            )
            .description("Single-row horizontal scroll layout for compact composer footers."),
        )
        .build(s, cx)
}

pub fn phased_checklist(s: &App, cx: &Cx) -> El<App> {
    let p = &s.modules_blocks.modules_b.agent_primitives;
    DocPage::of("phased-checklist")
        .example(
            Example::new(
                "phased-checklist-live",
                "Interactive multi-phase checklist",
                stack(
                    cx,
                    [
                        PhasedChecklist::new(
                            "chk-demo",
                            p.checklist_phases.clone(),
                            checklist_labels(),
                        )
                        .mode(p.checklist_mode)
                        .on_toggle_item(|s: &mut App, _, id| {
                            let p = ap(s);
                            for phase in &mut p.checklist_phases {
                                if let Some(item) = phase.items.iter_mut().find(|it| it.id == id) {
                                    item.state = if item.state == ChecklistState::Done {
                                        ChecklistState::Pending
                                    } else {
                                        ChecklistState::Done
                                    };
                                }
                            }
                            let done: usize = p
                                .checklist_phases
                                .iter()
                                .map(ChecklistPhase::done_count)
                                .sum();
                            let total: usize =
                                p.checklist_phases.iter().map(|ph| ph.items.len()).sum();
                            p.checklist_note = format!("{done} of {total} done");
                        })
                        .on_mode(|s: &mut App, _, mode| {
                            let p = ap(s);
                            p.checklist_mode = mode;
                            p.checklist_note = format!("Mode: {mode:?}");
                        })
                        .build(cx),
                        readout(cx, "chk-readout", p.checklist_note.as_str()),
                    ],
                ),
            )
            .description(
                "Toggle items to update phase progress bars, or switch to Compact mode to fold finished phases.",
            )
            .code(
                r#"PhasedChecklist::new("chk", phases, labels)
    .mode(s.mode)
    .on_toggle_item(|s, _, id| { /* toggle item */ })
    .on_mode(|s, _, mode| s.mode = mode)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn subagent_row(s: &App, cx: &Cx) -> El<App> {
    let p = &s.modules_blocks.modules_b.agent_primitives;
    let lbl = subagent_labels();

    let nested_children = stack(
        cx,
        [
            SubagentRow::new(
                "sub-worker-a",
                "Builder-UI",
                SubagentStatus::Running,
                lbl.clone(),
            )
            .role("worker")
            .depth(1)
            .thinking("Verifying dark-mode contrast and keyboard roving focus…")
            .active_tool("cargo test")
            .stats(
                SubagentStats::new()
                    .elapsed("14.2s")
                    .tokens(18_400)
                    .tool_calls(6),
            )
            .open(p.sub_child_open)
            .child(
                SubagentRow::new(
                    "sub-leaf",
                    "Snapshot-Checker",
                    SubagentStatus::Done,
                    lbl.clone(),
                )
                .depth(2)
                .stats(
                    SubagentStats::new()
                        .elapsed("2.1s")
                        .tokens(3_200)
                        .tool_calls(2),
                )
                .build(cx),
            )
            .on_toggle(|s: &mut App, _| {
                let p = ap(s);
                p.sub_child_open = !p.sub_child_open;
                p.sub_note = if p.sub_child_open {
                    "Builder-UI expanded".into()
                } else {
                    "Builder-UI collapsed".into()
                };
            })
            .build(cx),
            SubagentRow::new(
                "sub-worker-b",
                "Verifier",
                SubagentStatus::Parked,
                lbl.clone(),
            )
            .role("audit")
            .depth(1)
            .retry_in("5s")
            .stats(SubagentStats::new().elapsed("3.0s").tokens(4_100))
            .build(cx),
            SubagentRow::new(
                "sub-worker-c",
                "Linter",
                SubagentStatus::Failed,
                lbl.clone(),
            )
            .depth(1)
            .thinking("Clippy flagged an unused import in module export.")
            .build(cx),
        ],
    );

    DocPage::of("subagent-row")
        .example(
            Example::new(
                "subagent-row-tree",
                "Nested subagent hierarchy",
                stack(
                    cx,
                    [
                        SubagentRow::new(
                            "sub-root",
                            "Coordinator",
                            SubagentStatus::Running,
                            lbl.clone(),
                        )
                        .role("planner")
                        .depth(0)
                        .thinking("Dispatching parallel builders across isolated worktrees…")
                        .stats(SubagentStats::new().elapsed("28.4s").tokens(42_900).tool_calls(11))
                        .open(p.sub_root_open)
                        .child(nested_children)
                        .on_toggle(|s: &mut App, _| {
                            let p = ap(s);
                            p.sub_root_open = !p.sub_root_open;
                            p.sub_note = if p.sub_root_open {
                                "Coordinator expanded".into()
                            } else {
                                "Coordinator collapsed".into()
                            };
                        })
                        .build(cx),
                        readout(cx, "sub-readout", p.sub_note.as_str()),
                    ],
                ),
            )
            .description(
                "Renders depth rails up to level 6, seven lifecycle states, live thinking shimmer, active tool badges, retry countdowns, and collapsible child slots.",
            )
            .code(
                r#"SubagentRow::new("sub-root", "Coordinator", SubagentStatus::Running, labels)
    .role("planner")
    .depth(0)
    .thinking("Dispatching workers…")
    .active_tool("cargo test")
    .stats(SubagentStats::new().elapsed("14.2s").tokens(18_400).tool_calls(6))
    .open(s.open)
    .child(child_rows)
    .on_toggle(|s, _| s.open = !s.open)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "subagent-row-states",
                "Idle, Pending, and Aborted states",
                stack(
                    cx,
                    [
                        SubagentRow::new("sub-st-pending", "Indexer", SubagentStatus::Pending, lbl.clone())
                            .build(cx),
                        SubagentRow::new("sub-st-idle", "Watcher", SubagentStatus::Idle, lbl.clone())
                            .build(cx),
                        SubagentRow::new("sub-st-aborted", "Migration", SubagentStatus::Aborted, lbl)
                            .build(cx),
                    ],
                ),
            )
            .description("Every one of the seven SubagentStatus variants maps to a distinct icon and tone."),
        )
        .build(s, cx)
}
