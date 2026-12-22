//! Business modules: WorkspaceSwitcher, ChangelogFeed, Wizard, Questionnaire, QueryBuilder,
//! CronBuilder, Equalizer, PaymentMethodCard, TeamRoster, FeatureMatrix, PricingTable,
//! NotificationCenter and CommentThread.

use std::rc::Rc;

use weft::{Builtin, Cx, El, wrap_row};
use weft_kit::{
    BillingCycle, Brand, BrandMark, ChangeKind, ChangelogEntry, ChangelogFeed, CommentEntry,
    CommentThread, CommentThreadLabels, CronBuilder, EqBand, Equalizer, FeatureMatrix,
    FeatureMatrixLabels, MarkInk, MatrixCell, MatrixRow, MatrixTier, NotifFilter,
    NotificationCenter, NotificationCenterLabels, NotificationItem, PaymentMethodCard,
    PricingTable, PricingTableLabels, PricingTier, QueryBuilder, QueryCombinator, QueryRule,
    QuestionKind, QuestionStep, Questionnaire, ReactionItem, SavedCard, TeamMember, TeamRole,
    TeamRoster, Tone, Wizard, WizardStep, WorkspaceOption, WorkspaceSwitcher, card_chip,
};

use super::{st, words};
use crate::App;
use crate::doc::{DocPage, Example, readout, stack, stage_w};

/// What the business pages keep.
pub struct BusinessState {
    pub ws_active: String,
    pub ws_open: bool,
    pub ws_note: String,
    pub wiz_step: usize,
    pub wiz_note: String,
    pub quiz_step: usize,
    pub quiz_done: bool,
    pub quiz_answers: Vec<Vec<usize>>,
    pub quiz_note: String,
    pub qb_combinator: QueryCombinator,
    pub qb_rules: Vec<QueryRule>,
    pub qb_empty: Vec<QueryRule>,
    pub qb_note: String,
    pub cron: String,
    pub cron_fast: String,
    pub eq: [f32; 5],
    pub eq_three: [f32; 3],
    pub eq_note: String,
    pub pay_default: String,
    pub pay_adding: bool,
    pub pay_note: String,
    pub roster_filter: Option<TeamRole>,
    pub roster_sel: Option<String>,
    pub roster_note: String,
    pub matrix_tier: usize,
    pub matrix_note: String,
    pub billing: BillingCycle,
    pub plan: String,
    pub pricing_note: String,
    pub notifs: Vec<NotificationItem>,
    pub notif_filter: NotifFilter,
    pub notif_note: String,
    pub comments: Vec<CommentEntry>,
    pub reactions: Vec<ReactionItem>,
    pub resolved: bool,
    pub draft: String,
}

impl Default for BusinessState {
    fn default() -> BusinessState {
        BusinessState {
            ws_active: "weft".into(),
            ws_open: false,
            ws_note: "Workspace: weft".into(),
            wiz_step: 1,
            wiz_note: "Step 2 of 3".into(),
            quiz_step: 0,
            quiz_done: false,
            quiz_answers: vec![vec![0], vec![0, 2]],
            quiz_note: "Question 1 of 2".into(),
            qb_combinator: QueryCombinator::And,
            qb_rules: vec![
                QueryRule::new("region", "=", "us-west-2"),
                QueryRule::new("latency_ms", ">", "4.0"),
            ],
            qb_empty: Vec::new(),
            qb_note: "2 rules, AND".into(),
            cron: "0 9 * * 1-5".into(),
            cron_fast: "*/15 * * * *".into(),
            eq: [3.0, 1.0, -2.0, 4.0, 2.0],
            eq_three: [0.0, 0.0, 0.0],
            eq_note: "Flat curve adjusted by hand".into(),
            pay_default: "pm-visa".into(),
            pay_adding: false,
            pay_note: "Default: pm-visa".into(),
            roster_filter: None,
            roster_sel: Some("m-1".into()),
            roster_note: "Filter: All".into(),
            matrix_tier: 1,
            matrix_note: "Highlighted: Growth".into(),
            billing: BillingCycle::Annual,
            plan: "pro".into(),
            pricing_note: "Plan: pro, billed Annual".into(),
            notifs: sample_notifications(),
            notif_filter: NotifFilter::All,
            notif_note: "2 unread".into(),
            comments: vec![
                CommentEntry::new(
                    "Linh Tran",
                    "14m ago",
                    "The radar and funnel charts match the token spec.",
                    Tone::Accent,
                ),
                CommentEntry::new(
                    "Kai Sato",
                    "6m ago",
                    "Checked the insets on every card: they are even on all four sides.",
                    Tone::Success,
                ),
            ],
            reactions: vec![
                ReactionItem::new("rocket", "Ship", Builtin::Rocket, 5, true),
                ReactionItem::new("zap", "Fast", Builtin::Zap, 3, false),
                ReactionItem::new("check", "LGTM", Builtin::Check, 4, true),
            ],
            resolved: false,
            draft: String::new(),
        }
    }
}

fn bz(s: &mut App) -> &mut BusinessState {
    &mut st(s).business
}

/// The pricing table's words.
fn pricing_words() -> PricingTableLabels {
    PricingTableLabels {
        name: "Pricing plans".into(),
        cycle: "Billing cycle".into(),
        monthly: "Monthly".into(),
        annual: "Annual".into(),
        savings: "Save 20%".into(),
        current: "Current plan".into(),
        select: "Select".into(),
        choose: Rc::new(|tier| format!("Choose {tier}")),
        price: Rc::new(|n| format!("${n}")),
        per_month: "/mo".into(),
        billed: Rc::new(|cycle, n| match cycle {
            BillingCycle::Monthly => "Billed monthly".into(),
            BillingCycle::Annual => format!("${n} billed yearly"),
        }),
    }
}

/// The feature matrix's words.
fn matrix_words() -> FeatureMatrixLabels {
    FeatureMatrixLabels {
        name: "Plan comparison".into(),
        capability: "Capability".into(),
        included: "Included".into(),
        excluded: "Not included".into(),
    }
}

/// The payment brands, each with the name assistive tools read.
const PAYMENT_BRANDS: [(Brand, &str); 8] = [
    (Brand::Visa, "Visa"),
    (Brand::Mastercard, "Mastercard"),
    (Brand::AmericanExpress, "American Express"),
    (Brand::Discover, "Discover"),
    (Brand::ApplePay, "Apple Pay"),
    (Brand::GooglePay, "Google Pay"),
    (Brand::PayPal, "PayPal"),
    (Brand::Stripe, "Stripe"),
];

fn pricing_tiers() -> [PricingTier; 3] {
    [
        PricingTier::new(
            "starter",
            "Starter",
            0,
            0,
            ["1 workspace", "GPU renderer", "MIT license"],
        )
        .description("For one person trying weft"),
        PricingTier::new(
            "pro",
            "Pro",
            29,
            23,
            ["Unlimited workspaces", "Custom tokens", "Priority support"],
        )
        .description("For teams shipping every week")
        .badge("Popular"),
        PricingTier::new(
            "scale",
            "Enterprise",
            99,
            79,
            ["SSO and audit logs", "SLA", "Custom shaders"],
        )
        .description("For companies with a review board"),
    ]
}

/// The notification center's words.
fn inbox_words() -> NotificationCenterLabels {
    NotificationCenterLabels {
        name: "Notifications".into(),
        filter: "Filter notifications".into(),
        all: "All".into(),
        unread_tab: Rc::new(|n| format!("Unread ({n})")),
        unread: "Unread".into(),
        mark_all: "Mark all read".into(),
        empty: "All caught up.".into(),
    }
}

/// The comment thread's words.
fn thread_words() -> CommentThreadLabels {
    CommentThreadLabels {
        name: "Comments".into(),
        count: Rc::new(|n| {
            if n == 1 {
                "1 comment".into()
            } else {
                format!("{n} comments")
            }
        }),
        resolve: "Resolve".into(),
        resolved: "Resolved".into(),
        reply: "Reply".into(),
        placeholder: "Write a reply…".into(),
        send: "Send".into(),
    }
}

fn sample_notifications() -> Vec<NotificationItem> {
    vec![
        NotificationItem::new(
            "n1",
            "PR #188 checks passed",
            "All 23 visual regression scripts are green.",
            "2m",
            Tone::Success,
        ),
        NotificationItem::new(
            "n2",
            "Design review requested",
            "Linh tagged you on the border contrast of the light theme.",
            "18m",
            Tone::Accent,
        ),
        NotificationItem::new(
            "n3",
            "Release v0.2 tagged",
            "The workspace built with zero warnings.",
            "1h",
            Tone::Neutral,
        )
        .unread(false),
    ]
}

fn workspaces() -> [WorkspaceOption; 3] {
    [
        WorkspaceOption::new("weft", "Weft Studio", "Pro", "14 members", Tone::Accent),
        WorkspaceOption::new("core", "Core Systems", "Team", "6 members", Tone::Success),
        WorkspaceOption::new("lab", "Metal Lab", "Free", "2 members", Tone::Warning),
    ]
}

pub fn workspace_switcher(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    DocPage::of("workspace-switcher")
        .example(
            Example::new(
                "workspace-switcher-basic",
                "Switching organization",
                stack(
                    cx,
                    [
                        WorkspaceSwitcher::new("ws-switch", workspaces(), &b.ws_active, b.ws_open)
                            .on_toggle(|s: &mut App, _| {
                                let b = bz(s);
                                b.ws_open = !b.ws_open;
                            })
                            .on_select(|s: &mut App, _, id| {
                                let b = bz(s);
                                b.ws_note = format!("Workspace: {id}");
                                b.ws_active = id;
                                b.ws_open = false;
                            })
                            .on_create(|s: &mut App, _| {
                                let b = bz(s);
                                b.ws_open = false;
                                b.ws_note = "Create a workspace".into();
                            })
                            .build(cx)
                            .w(320.0),
                        readout(cx, "ws-switch-note", b.ws_note.as_str()),
                    ],
                ),
            )
            .description("The trigger shows the current workspace; the list opens under it with each plan and its size.")
            .code(
                r#"WorkspaceSwitcher::new(
    "ws-switch",
    [
        WorkspaceOption::new("weft", "Weft Studio", "Pro", "14 members", Tone::Accent),
        WorkspaceOption::new("core", "Core Systems", "Team", "6 members", Tone::Success),
        WorkspaceOption::new("lab", "Metal Lab", "Free", "2 members", Tone::Warning),
    ],
    &s.active,
    s.open,
)
.on_toggle(|s: &mut App, _| s.open = !s.open)
.on_select(|s: &mut App, _, id| {
    s.active = id;
    s.open = false;
})
.on_create(|s: &mut App, _| s.open = false)
.build(cx)"#,
            )
            .note("The app owns the open flag: close it in on_select and on_create.")
            .note("The tone of each option colours its initials tile."),
        )
        .build(s, cx)
}

pub fn changelog_feed(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("changelog-feed")
        .example(
            Example::new(
                "changelog-feed-releases",
                "Several releases",
                ChangelogFeed::new(
                    "changelog",
                    [
                        ChangelogEntry::new(
                            "v0.3.0",
                            "Dec 2026",
                            "The docs gallery",
                            [
                                (
                                    ChangeKind::New,
                                    "One page per component, with live examples",
                                ),
                                (
                                    ChangeKind::Improved,
                                    "Search matches titles, keywords and types",
                                ),
                            ],
                        ),
                        ChangelogEntry::new(
                            "v0.2.4",
                            "Nov 2026",
                            "Desktop patterns",
                            [
                                (
                                    ChangeKind::New,
                                    "WorkspaceSwitcher, ApiKeyManager and UsageMeter",
                                ),
                                (ChangeKind::Improved, "A lighter hover wash on bar charts"),
                                (ChangeKind::Fixed, "Even insets on every framed shell"),
                            ],
                        ),
                    ],
                )
                .build(cx),
            )
            .description(
                "Newest release first: a version pill, the date, a title and the changes by kind.",
            )
            .code(
                r#"ChangelogFeed::new(
    "changelog",
    [
        ChangelogEntry::new("v0.3.0", "Dec 2026", "The docs gallery", [
            (ChangeKind::New, "One page per component, with live examples"),
            (ChangeKind::Improved, "Search matches titles, keywords and types"),
        ]),
        ChangelogEntry::new("v0.2.4", "Nov 2026", "Desktop patterns", [
            (ChangeKind::New, "WorkspaceSwitcher, ApiKeyManager and UsageMeter"),
            (ChangeKind::Improved, "A lighter hover wash on bar charts"),
            (ChangeKind::Fixed, "Even insets on every framed shell"),
        ]),
    ],
)
.build(cx)"#,
            )
            .note("ChangeKind is New, Improved or Fixed; each has its own tone."),
        )
        .example(
            Example::new(
                "changelog-feed-single",
                "One release",
                ChangelogFeed::new(
                    "changelog-one",
                    [ChangelogEntry::new(
                        "v1.0.0",
                        "Jan 2027",
                        "Stable",
                        [(ChangeKind::Fixed, "The last known layout bug")],
                    )],
                )
                .build(cx),
            )
            .description("A What's New card after an update shows just the release it brought.")
            .code(
                r#"ChangelogFeed::new(
    "changelog-one",
    [ChangelogEntry::new("v1.0.0", "Jan 2027", "Stable", [
        (ChangeKind::Fixed, "The last known layout bug"),
    ])],
)
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn wizard(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    DocPage::of("wizard")
        .example(
            Example::new(
                "wizard-basic",
                "Three steps",
                stack(
                    cx,
                    [
                        Wizard::new(
                            "wizard",
                            [
                                WizardStep::new(
                                    "Workspace",
                                    words(cx, "Name the workspace and choose its region."),
                                ),
                                WizardStep::new(
                                    "Renderer",
                                    words(cx, "The GPU renderer is chosen; the software one is the fallback."),
                                ),
                                WizardStep::new(
                                    "Deploy",
                                    words(cx, "Ready to ship: every crate builds without warnings."),
                                ),
                            ],
                            b.wiz_step,
                        )
                        .on_step(|s: &mut App, _, idx| {
                            let b = bz(s);
                            b.wiz_step = idx;
                            b.wiz_note = format!("Step {} of 3", idx + 1);
                        })
                        .on_finish(|s: &mut App, _| bz(s).wiz_note = "Finished".into())
                        .build(cx),
                        readout(cx, "wizard-note", b.wiz_note.as_str()),
                    ],
                ),
            )
            .description("The strip marks the steps done, the bar the way left, and Back and Next move between them.")
            .code(
                r#"Wizard::new(
    "wizard",
    [
        WizardStep::new("Workspace", Text::new("Name the workspace…").build(cx)),
        WizardStep::new("Renderer", Text::new("The GPU renderer…").build(cx)),
        WizardStep::new("Deploy", Text::new("Ready to ship…").build(cx)),
    ],
    s.step,
)
.on_step(|s: &mut App, _, idx| s.step = idx)
.on_finish(|s: &mut App, _| s.done = true)
.build(cx)"#,
            )
            .note("Each step's body is any element: a form, a summary, a preview.")
            .note("On the last step Next becomes Finish and calls on_finish."),
        )
        .build(s, cx)
}

fn quiz_steps() -> [QuestionStep; 2] {
    [
        QuestionStep::new(
            "Which desktop platform do you target first?",
            "Sets the shader and packaging defaults",
            QuestionKind::Single,
            [
                "macOS (Apple Silicon)",
                "Linux (Wayland / Vulkan)",
                "Windows (DX12)",
            ],
        ),
        QuestionStep::new(
            "Which modules will you turn on?",
            "Pick any combination",
            QuestionKind::Multi,
            [
                "AI and evals",
                "Data visualization",
                "Billing and navigation",
            ],
        ),
    ]
}

pub fn questionnaire(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    DocPage::of("questionnaire")
        .example(
            Example::new(
                "questionnaire-basic",
                "Single and multiple choice",
                stack(
                    cx,
                    [
                        Questionnaire::new(
                            "quiz",
                            quiz_steps(),
                            b.quiz_step,
                            b.quiz_done,
                            b.quiz_answers.clone(),
                        )
                        .on_toggle_option(|s: &mut App, _, (step, opt)| {
                            let b = bz(s);
                            if let Some(slot) = b.quiz_answers.get_mut(step) {
                                if step == 0 {
                                    *slot = vec![opt];
                                } else if let Some(pos) = slot.iter().position(|&v| v == opt) {
                                    slot.remove(pos);
                                } else {
                                    slot.push(opt);
                                }
                            }
                        })
                        .on_step(|s: &mut App, _, next| {
                            let b = bz(s);
                            b.quiz_step = next;
                            b.quiz_note = format!("Question {} of 2", next + 1);
                        })
                        .on_finish(|s: &mut App, _| {
                            let b = bz(s);
                            b.quiz_done = true;
                            b.quiz_note = "Done: summary shown".into();
                        })
                        .on_reset(|s: &mut App, _| {
                            let b = bz(s);
                            b.quiz_step = 0;
                            b.quiz_done = false;
                            b.quiz_note = "Question 1 of 2".into();
                        })
                        .build(cx),
                        readout(cx, "quiz-note", b.quiz_note.as_str()),
                    ],
                ),
            )
            .description("One question at a time over a progress track; the last step shows a summary of the answers.")
            .code(
                r#"Questionnaire::new(
    "quiz",
    [
        QuestionStep::new("Which desktop platform do you target first?", "Sets the defaults",
            QuestionKind::Single, ["macOS", "Linux", "Windows"]),
        QuestionStep::new("Which modules will you turn on?", "Pick any combination",
            QuestionKind::Multi, ["AI and evals", "Data visualization", "Billing"]),
    ],
    s.step,
    s.done,
    s.answers.clone(),
)
.on_toggle_option(|s: &mut App, _, (step, opt)| { /* set or toggle s.answers[step] */ })
.on_step(|s: &mut App, _, next| s.step = next)
.on_finish(|s: &mut App, _| s.done = true)
.on_reset(|s: &mut App, _| { s.step = 0; s.done = false; })
.build(cx)"#,
            )
            .note("The answers are the app's: a single question keeps one index, a multiple one toggles."),
        )
        .example(
            Example::new(
                "questionnaire-summary",
                "Summary",
                Questionnaire::new("quiz-summary", quiz_steps(), 1, true, vec![vec![1], vec![0, 1]])
                    .build(cx),
            )
            .description("With done set, the flow shows every question and the answers picked.")
            .code(
                r#"Questionnaire::new("quiz-summary", steps, 1, true, vec![vec![1], vec![0, 1]]).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn query_builder(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    DocPage::of("query-builder")
        .example(
            Example::new(
                "query-builder-basic",
                "Rules",
                stack(
                    cx,
                    [
                        QueryBuilder::new("qb", b.qb_combinator, b.qb_rules.clone())
                            .on_toggle_combinator(|s: &mut App, _| {
                                let b = bz(s);
                                b.qb_combinator = b.qb_combinator.toggled();
                                b.qb_note = format!(
                                    "{} rules, {}",
                                    b.qb_rules.len(),
                                    b.qb_combinator.as_str()
                                );
                            })
                            .on_cycle_op(|s: &mut App, _, idx| {
                                let b = bz(s);
                                if let Some(r) = b.qb_rules.get_mut(idx) {
                                    r.op = match r.op.as_str() {
                                        "=" => "!=".into(),
                                        "!=" => ">".into(),
                                        ">" => "contains".into(),
                                        _ => "=".into(),
                                    };
                                    b.qb_note = format!("Rule {} uses {}", idx + 1, r.op);
                                }
                            })
                            .on_remove(|s: &mut App, _, idx| {
                                let b = bz(s);
                                if idx < b.qb_rules.len() {
                                    b.qb_rules.remove(idx);
                                }
                                b.qb_note = format!(
                                    "{} rules, {}",
                                    b.qb_rules.len(),
                                    b.qb_combinator.as_str()
                                );
                            })
                            .on_add(|s: &mut App, _| {
                                let b = bz(s);
                                let n = b.qb_rules.len() + 1;
                                b.qb_rules.push(QueryRule::new("env", "=", format!("prod-{n}")));
                                b.qb_note = format!(
                                    "{} rules, {}",
                                    b.qb_rules.len(),
                                    b.qb_combinator.as_str()
                                );
                            })
                            .build(cx),
                        readout(cx, "qb-note", b.qb_note.as_str()),
                    ],
                ),
            )
            .description("Rows of field, operator and value joined by AND or OR, with the expression they make.")
            .code(
                r#"QueryBuilder::new("qb", s.combinator, s.rules.clone())
    .on_toggle_combinator(|s: &mut App, _| s.combinator = s.combinator.toggled())
    .on_cycle_op(|s: &mut App, _, idx| { /* next operator of s.rules[idx] */ })
    .on_remove(|s: &mut App, _, idx| { s.rules.remove(idx); })
    .on_add(|s: &mut App, _| s.rules.push(QueryRule::new("env", "=", "prod")))
    .build(cx)"#,
            )
            .note("Pressing an operator asks the app for the next one; the set of operators is the app's."),
        )
        .example(
            Example::new(
                "query-builder-empty",
                "No rules yet",
                QueryBuilder::new("qb-empty", QueryCombinator::Or, b.qb_empty.clone())
                    .on_add(|s: &mut App, _| {
                        bz(s).qb_empty.push(QueryRule::new("status", "=", "open"));
                    })
                    .on_remove(|s: &mut App, _, idx| {
                        let b = bz(s);
                        if idx < b.qb_empty.len() {
                            b.qb_empty.remove(idx);
                        }
                    })
                    .build(cx),
            )
            .description("An empty builder still offers to add the first rule.")
            .code(
                r#"QueryBuilder::new("qb-empty", QueryCombinator::Or, Vec::new())
    .on_add(|s: &mut App, _| s.rules.push(QueryRule::new("status", "=", "open")))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn cron_builder(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    DocPage::of("cron-builder")
        .example(
            Example::new(
                "cron-builder-basic",
                "Weekday mornings",
                stack(
                    cx,
                    [
                        CronBuilder::new("cron", b.cron.as_str())
                            .on_change(|s: &mut App, _, expr| bz(s).cron = expr)
                            .build(cx),
                        readout(cx, "cron-note", format!("Expression: {}", b.cron)),
                    ],
                ),
            )
            .description("Five field tiles, presets, and the schedule said in words.")
            .code(
                r#"CronBuilder::new("cron", s.cron.as_str())
    .on_change(|s: &mut App, _, expr| s.cron = expr)
    .build(cx)"#,
            )
            .note("The value is the cron expression string; a preset replaces it whole.")
            .note("A field that changes rolls its figures to the new ones, in figures of one width, so the tiles never shift."),
        )
        .example(
            Example::new(
                "cron-builder-interval",
                "Every fifteen minutes",
                CronBuilder::new("cron-fast", b.cron_fast.as_str())
                    .on_change(|s: &mut App, _, expr| bz(s).cron_fast = expr)
                    .build(cx),
            )
            .description("Step values like */15 read back as an interval.")
            .code(
                r#"CronBuilder::new("cron-fast", "*/15 * * * *")
    .on_change(|s: &mut App, _, expr| s.cron = expr)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn equalizer(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    let freqs = ["60Hz", "230Hz", "910Hz", "3.6k", "14k"];
    DocPage::of("equalizer")
        .example(
            Example::new(
                "equalizer-five",
                "Five bands",
                stack(
                    cx,
                    [
                        Equalizer::new(
                            "eq",
                            freqs.iter().zip(b.eq).map(|(f, db)| EqBand::new(*f, db)),
                        )
                        .on_set_band(|s: &mut App, _, (idx, db)| {
                            let b = bz(s);
                            if let Some(slot) = b.eq.get_mut(idx) {
                                *slot = db;
                                b.eq_note = format!("Band {} at {db:+.0} dB", idx + 1);
                            }
                        })
                        .on_preset(|s: &mut App, _, vals| {
                            let b = bz(s);
                            for (dst, src) in b.eq.iter_mut().zip(vals) {
                                *dst = src;
                            }
                            b.eq_note = "Preset applied".into();
                        })
                        .build(cx),
                        readout(cx, "eq-note", b.eq_note.as_str()),
                    ],
                ),
            )
            .description("A vertical fader per band with its dB readout, and curve presets.")
            .code(
                r#"Equalizer::new(
    "eq",
    ["60Hz", "230Hz", "910Hz", "3.6k", "14k"]
        .iter()
        .zip(s.eq)
        .map(|(f, db)| EqBand::new(*f, db)),
)
.on_set_band(|s: &mut App, _, (idx, db)| s.eq[idx] = db)
.on_preset(|s: &mut App, _, vals| s.eq.copy_from_slice(&vals))
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "equalizer-three",
                "Three bands, flat",
                Equalizer::new(
                    "eq-three",
                    ["Low", "Mid", "High"]
                        .iter()
                        .zip(b.eq_three)
                        .map(|(f, db)| EqBand::new(*f, db)),
                )
                .on_set_band(|s: &mut App, _, (idx, db)| {
                    if let Some(slot) = bz(s).eq_three.get_mut(idx) {
                        *slot = db;
                    }
                })
                .build(cx),
            )
            .description("Any number of bands; a tone control needs three.")
            .code(
                r#"Equalizer::new("eq-three", [EqBand::new("Low", 0.0), EqBand::new("Mid", 0.0), EqBand::new("High", 0.0)])
    .on_set_band(|s: &mut App, _, (idx, db)| s.bands[idx] = db)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn payment_method_card(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    let cards = || {
        [
            SavedCard::new("pm-visa", "Visa", "4242", "08/28", "Platform").mark(Brand::Visa),
            SavedCard::new("pm-mc", "Mastercard", "8819", "11/27", "Design")
                .mark(Brand::Mastercard),
            SavedCard::new("pm-amex", "American Express", "1004", "04/29", "Research")
                .mark(Brand::AmericanExpress),
        ]
    };
    DocPage::of("payment-method-card")
        .example(
            Example::new(
                "payment-method-card-basic",
                "Saved cards",
                stack(
                    cx,
                    [
                        PaymentMethodCard::new("pay", cards(), b.pay_default.clone(), b.pay_adding)
                            .on_select(|s: &mut App, _, id| {
                                let b = bz(s);
                                b.pay_note = format!("Default: {id}");
                                b.pay_default = id;
                            })
                            .on_toggle_add(|s: &mut App, _| {
                                let b = bz(s);
                                b.pay_adding = !b.pay_adding;
                                b.pay_note = if b.pay_adding {
                                    "Adding a card".into()
                                } else {
                                    "Add closed".into()
                                };
                            })
                            .build(cx),
                        readout(cx, "pay-note", b.pay_note.as_str()),
                    ],
                ),
            )
            .description("The cards are a radio group: the checked one is the default, and each shows its network's mark. Add opens the new-card form inline.")
            .code(
                r#"PaymentMethodCard::new(
    "pay",
    [
        SavedCard::new("pm-visa", "Visa", "4242", "08/28", "Platform").mark(Brand::Visa),
        SavedCard::new("pm-mc", "Mastercard", "8819", "11/27", "Design").mark(Brand::Mastercard),
        SavedCard::new("pm-amex", "American Express", "1004", "04/29", "Research")
            .mark(Brand::AmericanExpress),
    ],
    s.default.clone(),
    s.adding,
)
.on_select(|s: &mut App, _, id| s.default = id)
.on_toggle_add(|s: &mut App, _| s.adding = !s.adding)
.build(cx)"#,
            )
            .note("Each card is keyed pay-card-<id>; arrows move between them."),
        )
        .example(
            Example::new(
                "payment-method-card-brands",
                "Brand marks",
                stack(
                    cx,
                    [
                        wrap_row().gap(8.0).children(
                            PAYMENT_BRANDS.map(|(brand, _)| card_chip(cx, brand)),
                        ),
                        wrap_row().gap(20.0).children(PAYMENT_BRANDS.map(|(brand, name)| {
                            BrandMark::new(brand, name).height(20.0).build(cx)
                        })),
                        wrap_row().gap(20.0).children(PAYMENT_BRANDS.map(|(brand, name)| {
                            BrandMark::new(brand, name)
                                .height(20.0)
                                .ink(MarkInk::Mono)
                                .build(cx)
                        })),
                    ],
                ),
            )
            .description("The marks are Simple Icons' drawings (CC0), on a card chip, in the brand's colour and in one ink. A brand of many colours (Mastercard, Discover, Google Pay, PayPal) draws in one ink unless asked otherwise.")
            .code(
                r#"card_chip(cx, Brand::Visa)
BrandMark::new(Brand::Visa, "Visa").height(20.0).build(cx)
BrandMark::new(Brand::Visa, "Visa").height(20.0).ink(MarkInk::Mono).build(cx)"#,
            )
            .note("A brand colour that reads under 3:1 on the surface under the mark takes the text colour, so Apple Pay and Visa read on a dark surface; .on(surface) names a fill other than a card's.")
            .note("A wordmark is as wide as its drawing: give the height, not the width."),
        )
        .build(s, cx)
}

fn members() -> [TeamMember; 4] {
    [
        TeamMember::new(
            "m-1",
            "Hana Sato",
            "Principal Graphics Engineer",
            TeamRole::Engineering,
            true,
            "UTC+9",
        ),
        TeamMember::new(
            "m-2",
            "Nadia Lind",
            "Design Systems Lead",
            TeamRole::Design,
            true,
            "UTC+1",
        ),
        TeamMember::new(
            "m-3",
            "Devon Park",
            "Release Reliability",
            TeamRole::Operations,
            false,
            "UTC-8",
        ),
        TeamMember::new(
            "m-4",
            "Tariq Mansour",
            "Core Layout Architect",
            TeamRole::Engineering,
            true,
            "UTC+0",
        ),
    ]
}

pub fn team_roster(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    DocPage::of("team-roster")
        .example(
            Example::new(
                "team-roster-basic",
                "Filter by role",
                stack(
                    cx,
                    [
                        TeamRoster::new("roster", members(), b.roster_filter)
                            .selected(b.roster_sel.clone())
                            .on_filter(|s: &mut App, _, role| {
                                let b = bz(s);
                                b.roster_filter = role;
                                b.roster_note =
                                    format!("Filter: {}", role.map_or("All", |r| r.label()));
                            })
                            .on_select(|s: &mut App, _, id| {
                                let b = bz(s);
                                b.roster_note = format!("Selected {id}");
                                b.roster_sel = Some(id);
                            })
                            .build(cx),
                        readout(cx, "roster-note", b.roster_note.as_str()),
                    ],
                ),
            )
            .description("Role chips over the members, each with initials, a presence dot and a time zone.")
            .code(
                r#"TeamRoster::new(
    "roster",
    [
        TeamMember::new("m-1", "Hana Sato", "Principal Graphics Engineer", TeamRole::Engineering, true, "UTC+9"),
        TeamMember::new("m-2", "Nadia Lind", "Design Systems Lead", TeamRole::Design, true, "UTC+1"),
        // …
    ],
    s.filter,
)
.selected(s.selected.clone())
.on_filter(|s: &mut App, _, role| s.filter = role)
.on_select(|s: &mut App, _, id| s.selected = Some(id))
.build(cx)"#,
            )
            .note("The filter is an Option<TeamRole>: None shows everyone."),
        )
        .example(
            Example::new(
                "team-roster-design",
                "One role",
                TeamRoster::new("roster-design", members(), Some(TeamRole::Design)).build(cx),
            )
            .description("A roster opened on one role, with nobody selected.")
            .code(r#"TeamRoster::new("roster-design", members, Some(TeamRole::Design)).build(cx)"#),
        )
        .build(s, cx)
}

pub fn feature_matrix(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    let names = ["Starter", "Growth", "Enterprise"];
    DocPage::of("feature-matrix")
        .example(
            Example::new(
                "feature-matrix-basic",
                "Three plans",
                stack(
                    cx,
                    [
                        FeatureMatrix::new(
                            "matrix",
                            matrix_words(),
                            [
                                MatrixTier::new("Starter", "$0 / mo", false),
                                MatrixTier::new("Growth", "$49 / mo", true),
                                MatrixTier::new("Enterprise", "Custom", false),
                            ],
                            [
                                MatrixRow::new(
                                    "Visual QA snapshots",
                                    [
                                        MatrixCell::Text("25 / mo".into()),
                                        MatrixCell::Text("Unlimited".into()),
                                        MatrixCell::Text("Unlimited".into()),
                                    ],
                                ),
                                MatrixRow::new(
                                    "GPU shader presets",
                                    [MatrixCell::Included, MatrixCell::Included, MatrixCell::Included],
                                ),
                                MatrixRow::new(
                                    "SAML SSO and audit logs",
                                    [MatrixCell::Excluded, MatrixCell::Included, MatrixCell::Included],
                                ),
                                MatrixRow::new(
                                    "Dedicated runners",
                                    [MatrixCell::Excluded, MatrixCell::Excluded, MatrixCell::Included],
                                ),
                            ],
                            b.matrix_tier,
                        )
                        .on_select_tier(move |s: &mut App, _, idx| {
                            let b = bz(s);
                            b.matrix_tier = idx;
                            b.matrix_note = format!("Highlighted: {}", names[idx.min(2)]);
                        })
                        .build(cx),
                        readout(cx, "matrix-note", b.matrix_note.as_str()),
                    ],
                ),
            )
            .description("Plans as columns and capabilities as rows. The pointer over any cell tints its whole column; the chosen plan wears a mark that slides to the next one, and the recommended plan a sparkle.")
            .code(
                r#"FeatureMatrix::new(
    "matrix",
    FeatureMatrixLabels {
        name: "Plan comparison".into(),
        capability: "Capability".into(),
        included: "Included".into(),
        excluded: "Not included".into(),
    },
    [
        MatrixTier::new("Starter", "$0 / mo", false),
        MatrixTier::new("Growth", "$49 / mo", true),
        MatrixTier::new("Enterprise", "Custom", false),
    ],
    [
        MatrixRow::new("Visual QA snapshots", [
            MatrixCell::Text("25 / mo".into()),
            MatrixCell::Text("Unlimited".into()),
            MatrixCell::Text("Unlimited".into()),
        ]),
        MatrixRow::new("SAML SSO and audit logs",
            [MatrixCell::Excluded, MatrixCell::Included, MatrixCell::Included]),
    ],
    s.tier,
)
.on_select_tier(|s: &mut App, _, idx| s.tier = idx)
.build(cx)"#,
            )
            .note("A cell is Included, Excluded or a short Text; the app names the first two for screen readers, which read the table as a grid.")
            .note("The heights follow the text size, so a feature name can take two lines."),
        )
        .build(s, cx)
}

pub fn pricing_table(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    DocPage::of("pricing-table")
        .example(
            Example::new(
                "pricing-table-basic",
                "Monthly or annual",
                stack(
                    cx,
                    [
                        PricingTable::new(
                            "pricing",
                            pricing_words(),
                            pricing_tiers(),
                            b.billing,
                            &b.plan,
                        )
                        .on_cycle(|s: &mut App, _, cyc| {
                            let b = bz(s);
                            b.billing = cyc;
                            b.pricing_note = format!("Plan: {}, billed {cyc:?}", b.plan);
                        })
                        .on_select(|s: &mut App, _, id| {
                            let b = bz(s);
                            b.pricing_note = format!("Plan: {id}, billed {:?}", b.billing);
                            b.plan = id;
                        })
                        .build(cx),
                        readout(cx, "pricing-note", b.pricing_note.as_str()),
                    ],
                ),
            )
            .description("A Monthly / Annual switch with the saving; the price rolls to the other cycle's figure. The popular plan leads with a tint, the chosen plan wears the accent frame, and each plan lists its features.")
            .code(
                r#"PricingTable::new(
    "pricing",
    PricingTableLabels {
        name: "Pricing plans".into(),
        cycle: "Billing cycle".into(),
        monthly: "Monthly".into(),
        annual: "Annual".into(),
        savings: "Save 20%".into(),
        current: "Current plan".into(),
        select: "Select".into(),
        choose: Rc::new(|tier| format!("Choose {tier}")),
        price: Rc::new(|n| format!("${n}")),
        per_month: "/mo".into(),
        billed: Rc::new(|cycle, n| match cycle {
            BillingCycle::Monthly => "Billed monthly".into(),
            BillingCycle::Annual => format!("${n} billed yearly"),
        }),
    },
    [
        PricingTier::new("starter", "Starter", 0, 0, ["1 workspace", "GPU renderer", "MIT license"])
            .description("For one person trying weft"),
        PricingTier::new("pro", "Pro", 29, 23, ["Unlimited workspaces", "Custom tokens", "Priority support"])
            .description("For teams shipping every week")
            .badge("Popular"),
        PricingTier::new("scale", "Enterprise", 99, 79, ["SSO and audit logs", "SLA", "Custom shaders"])
            .description("For companies with a review board"),
    ],
    s.billing,
    &s.plan,
)
.on_cycle(|s: &mut App, _, cycle| s.billing = cycle)
.on_select(|s: &mut App, _, id| s.plan = id)
.build(cx)"#,
            )
            .note("Each tier takes a monthly and an annual price per month; the switch picks which shows, and each figure rolls to its new value.")
            .note("Below the small breakpoint the plans stack."),
        )
        .build(s, cx)
}

pub fn notification_center(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    let unread = |s: &mut App| {
        let b = bz(s);
        let n = b.notifs.iter().filter(|n| n.unread).count();
        b.notif_note = format!("{n} unread");
    };
    DocPage::of("notification-center")
        .example(
            Example::new(
                "notification-center-basic",
                "Inbox",
                stack(
                    cx,
                    [
                        NotificationCenter::new("notifs", inbox_words(), b.notifs.clone(), b.notif_filter)
                            .on_filter(|s: &mut App, _, f| bz(s).notif_filter = f)
                            .on_mark_read(move |s: &mut App, _, id| {
                                if let Some(n) = bz(s).notifs.iter_mut().find(|n| n.id == id) {
                                    n.unread = !n.unread;
                                }
                                unread(s);
                            })
                            .on_mark_all(move |s: &mut App, _| {
                                for n in &mut bz(s).notifs {
                                    n.unread = false;
                                }
                                unread(s);
                            })
                            .build(cx)
                            .w(stage_w(cx, 420.0)),
                        readout(cx, "notifs-note", b.notif_note.as_str()),
                    ],
                ),
            )
            .description("All and Unread tabs, a dot on each unread item, and Mark all read.")
            .code(
                r#"let words = NotificationCenterLabels {
    name: "Notifications".into(),
    filter: "Filter notifications".into(),
    all: "All".into(),
    unread_tab: Rc::new(|n| format!("Unread ({n})")),
    unread: "Unread".into(),
    mark_all: "Mark all read".into(),
    empty: "All caught up.".into(),
};
NotificationCenter::new("notifs", words, s.items.clone(), s.filter)
    .on_filter(|s: &mut App, _, f| s.filter = f)
    .on_mark_read(|s: &mut App, _, id| {
        if let Some(n) = s.items.iter_mut().find(|n| n.id == id) {
            n.unread = !n.unread;
        }
    })
    .on_mark_all(|s: &mut App, _| s.items.iter_mut().for_each(|n| n.unread = false))
    .build(cx)"#,
            )
            .note("A single click on an item toggles it read."),
        )
        .example(
            Example::new(
                "notification-center-unread",
                "Unread only",
                NotificationCenter::<App>::new(
                    "notifs-unread",
                    inbox_words(),
                    sample_notifications(),
                    NotifFilter::Unread,
                )
                .build(cx)
                .w(420.0),
            )
            .description("The Unread filter hides what has been read.")
            .code(
                r#"NotificationCenter::new("notifs-unread", words, items, NotifFilter::Unread).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn comment_thread(s: &App, cx: &Cx) -> El<App> {
    let b = &s.modules_blocks.modules_b.business;
    DocPage::of("comment-thread")
        .example(
            Example::new(
                "comment-thread-basic",
                "Thread with reactions",
                CommentThread::new("thread", thread_words(), b.comments.clone())
                    .reactions(b.reactions.clone())
                    .resolved(b.resolved)
                    .draft(b.draft.as_str())
                    .on_toggle_resolved(|s: &mut App, _| {
                        let b = bz(s);
                        b.resolved = !b.resolved;
                    })
                    .on_toggle_reaction(|s: &mut App, _, id| {
                        if let Some(rx) = bz(s).reactions.iter_mut().find(|r| r.id == id) {
                            rx.reacted = !rx.reacted;
                            rx.count = if rx.reacted { rx.count + 1 } else { rx.count.saturating_sub(1) };
                        }
                    })
                    .on_draft(|s: &mut App, _, v| bz(s).draft = v)
                    .on_submit(|s: &mut App, _| {
                        let b = bz(s);
                        let body = b.draft.trim().to_string();
                        if !body.is_empty() {
                            b.comments.push(CommentEntry::new("You", "now", body, Tone::Accent));
                            b.draft.clear();
                        }
                    })
                    .build(cx)
                    .w(stage_w(cx, 520.0)),
            )
            .description("Comments with initials avatars, a reaction bar, Resolve, and a reply field.")
            .code(
                r#"let words = CommentThreadLabels {
    name: "Comments".into(),
    count: Rc::new(|n| if n == 1 { "1 comment".into() } else { format!("{n} comments") }),
    resolve: "Resolve".into(),
    resolved: "Resolved".into(),
    reply: "Reply".into(),
    placeholder: "Write a reply…".into(),
    send: "Send".into(),
};
CommentThread::new("thread", words, s.comments.clone())
    .reactions(s.reactions.clone())
    .resolved(s.resolved)
    .draft(s.draft.as_str())
    .on_toggle_resolved(|s: &mut App, _| s.resolved = !s.resolved)
    .on_toggle_reaction(|s: &mut App, _, id| { /* flip reacted, move count */ })
    .on_draft(|s: &mut App, _, v| s.draft = v)
    .on_submit(|s: &mut App, _| { /* push CommentEntry::new("You", "now", draft, Tone::Accent) */ })
    .build(cx)"#,
            )
            .note("Leave out reactions and the bar is not drawn."),
        )
        .example(
            Example::new(
                "comment-thread-resolved",
                "Resolved",
                CommentThread::<App>::new(
                    "thread-resolved",
                    thread_words(),
                    [CommentEntry::new("Ada", "2d ago", "Fixed in #212.", Tone::Success)],
                )
                .resolved(true)
                .build(cx)
                .w(520.0),
            )
            .description("A resolved thread wears its badge; there are no reactions here.")
            .code(
                r#"CommentThread::new("thread-resolved", words, [CommentEntry::new("Ada", "2d ago", "Fixed in #212.", Tone::Success)])
    .resolved(true)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
