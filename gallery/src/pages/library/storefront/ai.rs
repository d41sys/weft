use weft::{Cx, col, row};
use weft_kit::{
    AgentStep, AgentStepLabels, AgentSteps, AnswerActions, AnswerLabels, ApprovalCard,
    ApprovalLabels, Button, ButtonSize, ButtonVariant, DiffFile, DiffSummary, DiffSummaryLabels,
    PromptSuggestions, RunStep, SourceLink, SourceStack, Verdict,
};

use crate::App;
use crate::doc::{Example, note, say, stack};

use super::st;

pub struct State {
    copied: bool,
    rating: Option<bool>,
    sources: bool,
    steps_open: bool,
    fixed: bool,
    verdict: Option<Verdict>,
}

impl Default for State {
    fn default() -> State {
        State {
            copied: false,
            rating: None,
            sources: false,
            steps_open: true,
            fixed: false,
            verdict: None,
        }
    }
}

pub fn examples(id: &str, s: &App, cx: &Cx) -> Option<Vec<Example>> {
    let v = &s.library.storefront.ai;
    let gap = cx.theme().spacing.s3;
    let narrow = || col().w_full().max_w(520.0).gap(gap);
    Some(match id {
        "answer-actions" => vec![
            Example::new(
                "sf-actions",
                "Under an answer",
                narrow()
                    .child(
                        AnswerActions::new(
                            "answer",
                            AnswerLabels {
                                name: "Answer".into(),
                                copy: "Copy".into(),
                                retry: "Try again".into(),
                                good: "Good answer".into(),
                                bad: "Bad answer".into(),
                                thanks: "Thanks for the feedback".into(),
                            },
                            "The yearly plan saves two months.",
                        )
                        .copied(v.copied)
                        .rating(v.rating)
                        .on_copy(|s: &mut App, _| {
                            st(s).ai.copied = true;
                            say(s, "answer-actions", "Copied");
                        })
                        .on_retry(|s: &mut App, _| say(s, "answer-actions", "Trying again"))
                        .on_rate(|s: &mut App, _, rating| {
                            st(s).ai.rating = rating;
                            let words = match rating {
                                Some(true) => "Rated good",
                                Some(false) => "Rated bad",
                                None => "Rating taken back",
                            };
                            say(s, "answer-actions", words);
                        })
                        .build(cx),
                    )
                    .child(note(s, cx, "answer-actions", "No rating")),
            )
            .description("Copy, try again, rate.")
            .code(r#"AnswerActions::new("a", labels, answer).rating(r).on_rate(..).build(cx)"#),
        ],
        "source-stack" => vec![
            Example::new(
                "sf-sources",
                "Sources",
                narrow()
                    .child(
                        SourceStack::new(
                            "sources",
                            "4 sources",
                            [
                                SourceLink::new("a", "Pricing and seats", "docs.example.org"),
                                SourceLink::new("b", "Billing questions", "help.example.org"),
                                SourceLink::new("c", "Change log, version 4", "example.org"),
                                SourceLink::new("d", "Terms of service", "legal.example.org"),
                            ],
                            v.sources,
                        )
                        .on_toggle(|s: &mut App, _, open| st(s).ai.sources = open)
                        .on_open(|s: &mut App, _, id| {
                            st(s).ai.sources = false;
                            say(s, "source-stack", format!("Opened source {id}"));
                        })
                        .build(cx),
                    )
                    .child(note(s, cx, "source-stack", "Closed")),
            )
            .description("A small stack with its count; pressed, it lists them.")
            .code(r#"SourceStack::new("s", "4 sources", sources, open).on_open(..).build(cx)"#),
        ],
        "prompt-suggestions" => vec![
            Example::new(
                "sf-chips",
                "What to ask next",
                narrow()
                    .child(
                        PromptSuggestions::new(
                            "suggest",
                            "Suggestions",
                            [
                                "Summarise this thread",
                                "Draft a reply",
                                "What changed since Monday?",
                                "List the open questions",
                            ],
                        )
                        .on_pick(|s: &mut App, _, words| say(s, "prompt-suggestions", words))
                        .build(cx),
                    )
                    .child(note(s, cx, "prompt-suggestions", "Nothing picked")),
            )
            .description("Chips that wrap and send.")
            .code(r#"PromptSuggestions::new("p", name, prompts).on_pick(..).build(cx)"#),
        ],
        "agent-steps" => {
            let labels = AgentStepLabels {
                waiting: "Waiting".into(),
                running: "Running".into(),
                done: "Done".into(),
                failed: "Failed".into(),
                retry: "Retry".into(),
            };
            let (third, detail, fourth) = if v.fixed {
                (RunStep::Done, "All 42 checks pass", RunStep::Running)
            } else {
                (
                    RunStep::Failed,
                    "Two checks fail in the billing module",
                    RunStep::Waiting,
                )
            };
            vec![
                Example::new(
                    "sf-run",
                    "A run",
                    narrow()
                        .child(
                            AgentSteps::new(
                                "run",
                                labels,
                                "Update the price table",
                                [
                                    AgentStep::new("Read the pricing config", RunStep::Done)
                                        .detail("3 plans, 2 periods")
                                        .time("0.4 s"),
                                    AgentStep::new("Edit the table", RunStep::Done).time("2.1 s"),
                                    AgentStep::new("Run the checks", third)
                                        .detail(detail)
                                        .time("8 s"),
                                    AgentStep::new("Write the summary", fourth),
                                ],
                                v.steps_open,
                            )
                            .on_toggle(|s: &mut App, _, open| st(s).ai.steps_open = open)
                            .on_retry(|s: &mut App, _, _| {
                                st(s).ai.fixed = true;
                                say(s, "agent-steps", "Checks run again");
                            })
                            .build(cx),
                        )
                        .child(note(s, cx, "agent-steps", "One step failed")),
                )
                .description("Steps settle one by one; a failed one can be run again.")
                .code(
                    r#"AgentSteps::new("r", labels, heading, steps, open).on_retry(..).build(cx)"#,
                ),
            ]
        }
        "diff-summary" => vec![
            Example::new(
                "sf-diff",
                "What changed",
                narrow()
                    .child(
                        DiffSummary::new(
                            "diff",
                            DiffSummaryLabels {
                                heading: "3 files changed".into(),
                                added: "added".into(),
                                removed: "removed".into(),
                            },
                            [
                                DiffFile::new("src/billing/price_table.rs", 84, 12),
                                DiffFile::new("src/billing/period.rs", 9, 9),
                                DiffFile::new("tests/billing.rs", 40, 0),
                            ],
                        )
                        .on_open(|s: &mut App, _, i| {
                            say(s, "diff-summary", format!("Opened file {}", i + 1));
                        })
                        .build(cx),
                    )
                    .child(note(s, cx, "diff-summary", "Nothing opened")),
            )
            .description("Counts, proportion squares, and a press to open.")
            .code(r#"DiffSummary::new("d", labels, files).on_open(..).build(cx)"#),
        ],
        "approval-card" => vec![
            Example::new(
                "sf-approval",
                "Before it acts",
                stack(
                    cx,
                    [
                        narrow().child(
                            ApprovalCard::new(
                                "approval",
                                ApprovalLabels {
                                    title: "Run this command?".into(),
                                    once: "Allow once".into(),
                                    always: "Always allow".into(),
                                    deny: "Deny".into(),
                                    allowed: "Allowed".into(),
                                    allowed_always: "Always allowed".into(),
                                    denied: "Denied".into(),
                                },
                                "cargo test -p billing",
                            )
                            .reason("To check the new price table.")
                            .verdict(v.verdict)
                            .on_answer(|s: &mut App, _, verdict| {
                                st(s).ai.verdict = Some(verdict);
                                say(s, "approval-card", format!("{verdict:?}"));
                            })
                            .build(cx),
                        ),
                        row().child(
                            Button::new("ask-again", "Ask again")
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Compact)
                                .on_press(|s: &mut App, _| st(s).ai.verdict = None)
                                .build(cx),
                        ),
                        note(s, cx, "approval-card", "Waiting for an answer"),
                    ],
                ),
            )
            .description("Three answers, then one line that says which.")
            .code(r#"ApprovalCard::new("a", labels, command).verdict(v).on_answer(..).build(cx)"#),
        ],
        _ => return None,
    })
}
