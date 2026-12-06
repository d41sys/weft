//! AI Ops & Eval gallery page: ContextMeter, CheckpointBar, AutonomyDial, AgentHandoffCard,
//! TestResultsPanel, and InlineCitationCard.

use weft::{Cx, El, Role, col, row, text};
use weft_kit::{
    AgentHandoffCard, AutonomyDial, CheckpointBar, CheckpointEntry, CitationSource, ContextMeter,
    ContextSegment, InlineCitationCard, TestResultsPanel, Tone,
};

use super::readout;
use crate::Kit;

/// Builds the AI Ops & Eval gallery page with single-layer Hallmark section framing.
pub fn ai_ops(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let section = |title: &str, blurb: &str, body: El<Kit>| {
        col()
            .w_full()
            .gap(8.0)
            .child(
                col()
                    .gap(2.0)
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

    let ctx_sec = section(
        "ContextMeter",
        "Stacked LLM context-window budget meter with per-category allocation and removable context files.",
        ContextMeter::new(
            "ao-ctx",
            "Claude 4.5 Sonnet",
            128_000,
            [
                ContextSegment::new("System", 12_400, Tone::Accent),
                ContextSegment::new("Tools", 18_200, Tone::Success),
                ContextSegment::new("History", 41_600, Tone::Warning),
                ContextSegment::new("Cache", 9_800, Tone::Neutral),
            ],
        )
        .attachments(s.ao_attachments.clone())
        .on_remove(|k: &mut Kit, _, id| {
            k.ao_attachments.retain(|a| a.id != id);
            k.ao_note = format!("Removed context attachment {id}");
        })
        .on_compact(|k: &mut Kit, _| {
            k.ao_attachments.truncate(1);
            k.ao_note = "Compacted conversation context".into();
        })
        .build(cx),
    );

    let cp_sec = section(
        "CheckpointBar",
        "Interactive agent checkpoint rail with diff summary and spring-animated rewind action.",
        CheckpointBar::new(
            "ao-cp",
            [
                CheckpointEntry::new("cp-1", "r1", "Scaffold ai_ops tokens", "12m ago", 2, 84, 0),
                CheckpointEntry::new(
                    "cp-2",
                    "r2",
                    "Add spring context meter",
                    "7m ago",
                    3,
                    142,
                    18,
                ),
                CheckpointEntry::new(
                    "cp-3",
                    "r3",
                    "Wire gallery state and scripts",
                    "2m ago",
                    4,
                    96,
                    11,
                ),
            ],
            s.ao_checkpoint.clone(),
        )
        .on_select(|k: &mut Kit, _, id| {
            k.ao_checkpoint = id.clone();
            k.ao_note = format!("Selected checkpoint {id}");
        })
        .on_restore(|k: &mut Kit, _, id| {
            k.ao_checkpoint = id.clone();
            k.ao_note = format!("Restored workspace to {id}");
        })
        .build(cx),
    );

    let autonomy_sec = section(
        "AutonomyDial",
        "Four-tier agent autonomy posture control with live capability permission indicators.",
        AutonomyDial::new("ao-auto", s.ao_autonomy)
            .on_change(|k: &mut Kit, _, lvl| {
                k.ao_autonomy = lvl;
                k.ao_note = format!("Autonomy level: {}", lvl.label());
            })
            .build(cx),
    );

    let handoff_sec = section(
        "AgentHandoffCard",
        "Escalation handoff card with route summary, confidence score, and decision actions.",
        AgentHandoffCard::new(
            "ao-handoff",
            "Release Agent",
            "Security Reviewer",
            "Production migration touches billing schema",
            "Detected 2 destructive column alterations in migrations/042_billing.sql. Requesting human sign-off before running apply.",
            91,
            s.ao_handoff,
        )
        .on_decision(|k: &mut Kit, _, status| {
            k.ao_handoff = status;
            k.ao_note = format!("Handoff status: {}", status.label());
        })
        .build(cx),
    );

    let tests_sec = section(
        "TestResultsPanel",
        "Structured suite runner with status filters and expandable failure stack traces.",
        TestResultsPanel::new(
            "ao-tests",
            "weft-kit integration suite",
            s.ao_tests.clone(),
            s.ao_test_filter,
        )
        .expanded(s.ao_test_expanded.clone())
        .on_filter(|k: &mut Kit, _, flt| {
            k.ao_test_filter = flt;
            k.ao_note = match flt {
                Some(st) => format!("Test filter: {}", st.label()),
                None => "Test filter: All".into(),
            };
        })
        .on_toggle(|k: &mut Kit, _, id| {
            if k.ao_test_expanded.as_deref() == Some(id.as_str()) {
                k.ao_test_expanded = None;
                k.ao_note = format!("Collapsed test {id}");
            } else {
                k.ao_test_expanded = Some(id.clone());
                k.ao_note = format!("Expanded stack trace for {id}");
            }
        })
        .on_rerun(|k: &mut Kit, _| {
            k.ao_note = "Reran integration suite".into();
        })
        .build(cx),
    );

    let cite_sec = section(
        "InlineCitationCard",
        "Numbered inline source pills paired with a paginated quote preview card.",
        InlineCitationCard::new(
            "ao-cite",
            "Weft compiles declarative UI trees into retained GPU draw lists with zero unsafe Rust and 0 Hz idle frame wakeups.",
            [
                CitationSource::new(
                    "Weft Architecture Overview",
                    "docs.weft.dev",
                    "Retained layout and damage-tracked GPU submission keep idle CPU usage at 0 Hz between interactions.",
                    "2026",
                ),
                CitationSource::new(
                    "WCAG 2.2 Contrast Specification",
                    "w3.org",
                    "Normal text maintains at least a 4.5:1 luminance contrast ratio; graphical boundaries require 3:1.",
                    "2025",
                ),
                CitationSource::new(
                    "Metal Pipeline State Caching",
                    "developer.apple.com",
                    "Pre-compiled pipeline state objects eliminate frame hitches during interactive spring transitions.",
                    "2026",
                ),
            ],
            s.ao_cite_idx,
        )
        .on_select(|k: &mut Kit, _, idx| {
            k.ao_cite_idx = idx;
            k.ao_note = format!("Inspecting citation #{}", idx + 1);
        })
        .on_open(|k: &mut Kit, _, title| {
            k.ao_note = format!("Opened source: {title}");
        })
        .build(cx),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s5)
        .child(ctx_sec)
        .child(cp_sec)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(autonomy_sec))
                .child(col().w(0.0).grow(1.0).child(handoff_sec)),
        )
        .child(tests_sec)
        .child(cite_sec)
        .child(readout(
            t,
            "ao-note",
            if s.ao_note.is_empty() {
                "Inspect context files, rewind checkpoints, dial autonomy, or expand a stack trace."
                    .into()
            } else {
                s.ao_note.clone()
            },
        ))
}
