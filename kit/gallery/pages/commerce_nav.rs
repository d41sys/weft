//! Navigation & Billing gallery page: NavigationMenu, Questionnaire, FeatureMatrix,
//! PaymentMethodCard, TeamRoster, and MarqueeStrip.

use weft::{Builtin, Cx, El, Role, col, row, text};
use weft_kit::{
    FeatureMatrix, MarqueeItem, MarqueeStrip, MatrixCell, MatrixRow, MatrixTier, NavMenuLink,
    NavMenuSection, NavigationMenu, PaymentMethodCard, QuestionKind, QuestionStep, Questionnaire,
    SavedCard, TeamMember, TeamRole, TeamRoster,
};

use super::readout;
use crate::Kit;

/// Builds the Navigation & Billing gallery page with single-layer section framing.
pub fn commerce_nav(s: &Kit, cx: &Cx) -> El<Kit> {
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

    let nav_sec = section(
        "NavigationMenu",
        "Horizontal top-level navigation bar with spring-animated rich dropdown panels.",
        NavigationMenu::new(
            "cn-nav",
            [
                NavMenuSection::new(
                    "Platform",
                    "Weft Desktop Engine",
                    "Native Metal and wgpu rendering with declarative Rust layout and zero unsafe code.",
                    [
                        NavMenuLink::new(
                            "kit",
                            "Component Kit",
                            "160+ themed controls, charts, and agent views",
                            Builtin::Blocks,
                        ),
                        NavMenuLink::new(
                            "shaders",
                            "Shader Studio",
                            "Hardware backdrop blur and procedural gradients",
                            Builtin::Sun,
                        ),
                        NavMenuLink::new(
                            "scripts",
                            "Visual QA Runner",
                            "Deterministic headless snapshots and tree checks",
                            Builtin::FlaskConical,
                        ),
                    ],
                ),
                NavMenuSection::new(
                    "Developers",
                    "Typed Rust SDK",
                    "Strict clippy, rustdoc, and zero-dependency token ergonomics.",
                    [
                        NavMenuLink::new(
                            "docs",
                            "API Reference",
                            "Builder signatures and spring animations",
                            Builtin::BookOpen,
                        ),
                        NavMenuLink::new(
                            "cli",
                            "Gallery CLI",
                            "Run interactive scripts and export PNG baselines",
                            Builtin::SquareTerminal,
                        ),
                    ],
                ),
                NavMenuSection::new(
                    "Company",
                    "Built for craft",
                    "Deterministic desktop software engineered for speed and clarity.",
                    [
                        NavMenuLink::new(
                            "changelog",
                            "Release Notes",
                            "Weekly component additions and polish logs",
                            Builtin::Rocket,
                        ),
                        NavMenuLink::new(
                            "security",
                            "Security Model",
                            "Memory-safe layout and sandboxed agent tools",
                            Builtin::Shield,
                        ),
                    ],
                ),
            ],
            s.cn_nav_open,
        )
        .on_open(|k: &mut Kit, _, idx| {
            k.cn_nav_open = idx;
            k.cn_note = match idx {
                Some(i) => format!("Opened navigation section #{i}"),
                None => "Closed navigation menu".into(),
            };
        })
        .on_select(|k: &mut Kit, _, id| {
            k.cn_note = format!("Navigated to {id}");
        })
        .build(cx),
    );

    let survey_sec = section(
        "Questionnaire",
        "Multi-step interactive survey flow with progress bar, choice toggles, and recorded summary.",
        Questionnaire::new(
            "cn-quiz",
            [
                QuestionStep::new(
                    "Which desktop platform is your primary target?",
                    "Used to prioritize shader and packaging defaults",
                    QuestionKind::Single,
                    [
                        "macOS (Apple Silicon)",
                        "Linux (Wayland / Vulkan)",
                        "Windows (DX12)",
                    ],
                ),
                QuestionStep::new(
                    "Which toolkit modules will you enable?",
                    "Pick any combination for your workspace template",
                    QuestionKind::Multi,
                    [
                        "AI Ops & Eval",
                        "Data Visualization",
                        "Billing & Navigation",
                    ],
                ),
            ],
            s.cn_quiz_step,
            s.cn_quiz_done,
            s.cn_quiz_answers.clone(),
        )
        .on_toggle_option(|k: &mut Kit, _, (step, opt)| {
            if let Some(slot) = k.cn_quiz_answers.get_mut(step) {
                if step == 0 {
                    *slot = vec![opt];
                } else if let Some(pos) = slot.iter().position(|&v| v == opt) {
                    slot.remove(pos);
                } else {
                    slot.push(opt);
                }
            }
            k.cn_note = format!("Selected step {step} option {opt}");
        })
        .on_step(|k: &mut Kit, _, next| {
            k.cn_quiz_step = next;
            k.cn_note = format!("Moved to survey step {}", next + 1);
        })
        .on_finish(|k: &mut Kit, _| {
            k.cn_quiz_done = true;
            k.cn_note = "Completed workspace questionnaire".into();
        })
        .on_reset(|k: &mut Kit, _| {
            k.cn_quiz_step = 0;
            k.cn_quiz_done = false;
            k.cn_note = "Restarted questionnaire".into();
        })
        .build(cx),
    );

    let pay_sec = section(
        "PaymentMethodCard",
        "Saved corporate payment cards with default selection and inline vault drawer.",
        PaymentMethodCard::new(
            "cn-pay",
            [
                SavedCard::new("pm-visa", "Visa", "4242", "08/28", "Platform Infra"),
                SavedCard::new("pm-mc", "Mastercard", "8819", "11/27", "Design Ops"),
                SavedCard::new("pm-amex", "Amex", "1004", "04/29", "Research Lab"),
            ],
            s.cn_pay_default.clone(),
            s.cn_pay_adding,
        )
        .on_select(|k: &mut Kit, _, id| {
            k.cn_pay_default = id.clone();
            k.cn_note = format!("Default payment method: {id}");
        })
        .on_toggle_add(|k: &mut Kit, _| {
            k.cn_pay_adding = !k.cn_pay_adding;
            k.cn_note = if k.cn_pay_adding {
                "Opened add-card vault panel".into()
            } else {
                "Closed add-card vault panel".into()
            };
        })
        .build(cx),
    );

    let matrix_sec = section(
        "FeatureMatrix",
        "Grouped multi-tier capability comparison table with interactive tier highlight.",
        FeatureMatrix::new(
            "cn-matrix",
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
                    [
                        MatrixCell::Included,
                        MatrixCell::Included,
                        MatrixCell::Included,
                    ],
                ),
                MatrixRow::new(
                    "SAML SSO and audit logs",
                    [
                        MatrixCell::Excluded,
                        MatrixCell::Included,
                        MatrixCell::Included,
                    ],
                ),
                MatrixRow::new(
                    "Dedicated Metal runners",
                    [
                        MatrixCell::Excluded,
                        MatrixCell::Excluded,
                        MatrixCell::Included,
                    ],
                ),
            ],
            s.cn_matrix_tier,
        )
        .on_select_tier(|k: &mut Kit, _, idx| {
            k.cn_matrix_tier = idx;
            let names = ["Starter", "Growth", "Enterprise"];
            k.cn_note = format!("Highlighted plan: {}", names[idx.min(2)]);
        })
        .build(cx),
    );

    let roster_sec = section(
        "TeamRoster",
        "Role-filterable workspace directory with initials avatars, live presence dots, and selection.",
        TeamRoster::new(
            "cn-roster",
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
            ],
            s.cn_roster_filter,
        )
        .selected(s.cn_roster_sel.clone())
        .on_filter(|k: &mut Kit, _, role| {
            k.cn_roster_filter = role;
            k.cn_note = match role {
                Some(r) => format!("Roster filter: {}", r.label()),
                None => "Roster filter: All".into(),
            };
        })
        .on_select(|k: &mut Kit, _, id| {
            k.cn_roster_sel = Some(id.clone());
            k.cn_note = format!("Selected team member {id}");
        })
        .build(cx),
    );

    let marquee_sec = section(
        "MarqueeStrip",
        "Interactive showcase card strip with smooth spring step controls at 0 Hz idle CPU.",
        MarqueeStrip::new(
            "cn-marquee",
            [
                MarqueeItem::new("Frame time", "p99 render pass", "1.8 ms", Builtin::Zap),
                MarqueeItem::new("Memory", "Idle resident set", "24 MB", Builtin::Database),
                MarqueeItem::new("Safety", "Unsafe blocks", "0 total", Builtin::Shield),
                MarqueeItem::new(
                    "Coverage",
                    "Snapshot suites",
                    "35 green",
                    Builtin::FlaskConical,
                ),
                MarqueeItem::new(
                    "Icons",
                    "Built-in vector set",
                    "72 built-in",
                    Builtin::Compass,
                ),
            ],
            s.cn_marquee_offset,
        )
        .on_shift(|k: &mut Kit, _, next| {
            k.cn_marquee_offset = next;
            k.cn_note = format!("Shifted marquee window to #{next}");
        })
        .on_select(|k: &mut Kit, _, idx| {
            k.cn_marquee_offset = idx;
            k.cn_note = format!("Focused showcase card #{idx}");
        })
        .build(cx),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s5)
        .child(nav_sec)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(survey_sec))
                .child(col().w(0.0).grow(1.0).child(pay_sec)),
        )
        .child(matrix_sec)
        .child(roster_sec)
        .child(marquee_sec)
        .child(readout(
            t,
            "cn-note",
            if s.cn_note.is_empty() {
                "Open navigation panels, step through the questionnaire, compare tiers, or filter the team roster."
                    .into()
            } else {
                s.cn_note.clone()
            },
        ))
}
