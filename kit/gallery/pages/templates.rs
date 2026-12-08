//! Pages & heroes page: complete composed 21st-century desktop & SaaS templates combining
//! atomic weft-kit widgets into HeroSection, AuthCard, DashboardBlock, SettingsPageBlock,
//! AiWorkspaceBlock, and OnboardingBlock.

use weft::{Align, Builtin, Cx, El, Role, col, row, text};
use weft_kit::{
    AiWorkspaceBlock, AuthCard, DashboardBlock, DashboardKpi, DonutSlice, HeroSection, HeroStat,
    LineSeries, OnboardingBlock, OnboardingRole, SettingsPageBlock, Tone, UsageQuota,
};

use super::readout;
use crate::Kit;

/// Builds the Pages & heroes composed templates gallery page.
pub fn templates(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let section_hdr = |title: &str, blurb: &str| {
        col()
            .gap(2.0)
            .child(
                text(title)
                    .role(Role::Heading)
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(text(blurb).font_size(t.text.xs.size).color(c.text_muted))
    };

    let hero = col()
        .w_full()
        .gap(8.0)
        .child(section_hdr(
            "HeroSection (Product Launch Hero + CLI command)",
            "Combines announcement pill, display copy, dual CTAs, copyable CLI command, and 4-up metric strip.",
        ))
        .child(
            HeroSection::new(
                "tpl-hero",
                "v0.2 Release · Native Metal 120 Hz",
                "Build 21st-century desktop apps in pure Rust.",
                "One design-token system, 160+ accessible components, GPU charts, and spring motion with zero unsafe code.",
                "Start building",
            )
            .secondary_cta("Explore docs")
            .command("cargo add weft weft-kit", "Copy command", s.tpl_hero_copied)
            .stats([
                HeroStat::new("120 Hz", "Metal frame pacing"),
                HeroStat::new("160+", "Kit components"),
                HeroStat::new("0", "Unsafe blocks"),
                HeroStat::new("WCAG AA", "Verified contrast"),
            ])
            .on_primary(|k: &mut Kit, _| k.tpl_note = "Hero CTA: Start building".into())
            .on_secondary(|k: &mut Kit, _| k.tpl_note = "Hero CTA: Explore docs".into())
            .on_copy_command(|k: &mut Kit, _| {
                k.tpl_hero_copied = true;
                k.tpl_note = "Copied cargo add weft weft-kit".into();
            })
            .build(cx),
        );

    let (line_a, line_b) = match s.tpl_dash_range {
        0 => (
            vec![62.0, 70.0, 68.0, 79.0, 86.0, 92.0, 96.0],
            vec![32.0, 35.0, 38.0, 41.0, 44.0, 49.0, 52.0],
        ),
        1 => (
            vec![48.0, 56.0, 64.0, 71.0, 82.0, 94.0, 98.0],
            vec![22.0, 29.0, 31.0, 36.0, 40.0, 46.0, 51.0],
        ),
        _ => (
            vec![35.0, 49.0, 58.0, 66.0, 77.0, 96.0, 99.0],
            vec![18.0, 24.0, 28.0, 33.0, 39.0, 45.0, 50.0],
        ),
    };

    let dashboard = col()
        .w_full()
        .gap(8.0)
        .child(section_hdr(
            "DashboardBlock (Full SaaS Analytics Shell)",
            "Composes live StatusIndicator, timeframe Segmented control, 4 KPI cards, smooth LineChart, and GPU DonutChart.",
        ))
        .child(
            DashboardBlock::new(
                "tpl-dash",
                "Weft Cloud Telemetry",
                s.tpl_dash_range,
                [
                    DashboardKpi::new("Active seats", "14,280", "+18.4%", Tone::Success),
                    DashboardKpi::new("Frame p99", "2.39 ms", "-11.2%", Tone::Success),
                    DashboardKpi::new("Builds / day", "4,912", "+6.1%", Tone::Accent),
                    DashboardKpi::new("Crash rate", "0.01%", "Within SLO", Tone::Neutral),
                ],
                [
                    LineSeries::new("Requests (k)", line_a)
                        .color(c.accent)
                        .area(true),
                    LineSeries::new("GPU hits (k)", line_b)
                        .color(c.success)
                        .area(true),
                ],
                ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
                [
                    DonutSlice::new("macOS Metal", 58.0, Tone::Accent),
                    DonutSlice::new("Linux Vulkan", 27.0, Tone::Success),
                    DonutSlice::new("Windows DX12", 15.0, Tone::Warning),
                ],
            )
            .on_range(|k: &mut Kit, _, idx| {
                k.tpl_dash_range = idx;
                k.tpl_note = format!("Dashboard range: {}", ["7d", "30d", "90d"][idx]);
            })
            .build(cx),
        );

    let auth_and_onboard = row()
        .w_full()
        .align(Align::Start)
        .gap(t.spacing.s4)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(8.0)
                .child(section_hdr(
                    "AuthCard (Sign In / Sign Up Block)",
                    "OAuth providers, email/password fields, reveal toggle, and mode switcher.",
                ))
                .child(
                    AuthCard::new(
                        "tpl-auth",
                        s.tpl_auth_mode,
                        &s.tpl_auth_email,
                        &s.tpl_auth_pass,
                    )
                    .show_password(s.tpl_auth_show_pass)
                    .on_mode(|k: &mut Kit, _, m| {
                        k.tpl_auth_mode = m;
                        k.tpl_note = format!("Auth mode: {m:?}");
                    })
                    .on_email(|k: &mut Kit, _, v| k.tpl_auth_email = v)
                    .on_password(|k: &mut Kit, _, v| k.tpl_auth_pass = v)
                    .on_toggle_password(|k: &mut Kit, _| {
                        k.tpl_auth_show_pass = !k.tpl_auth_show_pass;
                    })
                    .on_oauth(|k: &mut Kit, _, p| k.tpl_note = format!("OAuth: {p}"))
                    .on_submit(|k: &mut Kit, _| {
                        k.tpl_note = format!("Submitted {:?}", k.tpl_auth_mode);
                    })
                    .build(cx),
                ),
        )
        .child(
            col()
                .w(0.0)
                .grow(1.15)
                .gap(8.0)
                .child(section_hdr(
                    "OnboardingBlock (Workspace Setup Flow)",
                    "Role selection cards, workspace name input, and launch CTA.",
                ))
                .child(
                    OnboardingBlock::new(
                        "tpl-onb",
                        &s.tpl_onb_ws,
                        [
                            OnboardingRole::new(
                                "eng",
                                "Product Eng",
                                "Fast native apps & shortcuts",
                                Builtin::CodeXml,
                            ),
                            OnboardingRole::new(
                                "design",
                                "Design Sys",
                                "Tokens, motion & themes",
                                Builtin::Blocks,
                            ),
                            OnboardingRole::new(
                                "ai",
                                "AI Agents",
                                "CoT, tools & streaming UI",
                                Builtin::Brain,
                            ),
                        ],
                        &s.tpl_onb_role,
                    )
                    .on_workspace(|k: &mut Kit, _, v| k.tpl_onb_ws = v)
                    .on_role(|k: &mut Kit, _, id| {
                        k.tpl_onb_role = id.clone();
                        k.tpl_note = format!("Onboarding role: {id}");
                    })
                    .on_launch(|k: &mut Kit, _| {
                        k.tpl_note = format!("Launched {}", k.tpl_onb_ws);
                    })
                    .build(cx),
                ),
        );

    let ai_ws = col()
        .w_full()
        .gap(8.0)
        .child(section_hdr(
            "AiWorkspaceBlock (AI Desktop Shell)",
            "Combines ActivityBar, thread list, ReasoningCard CoT, ToolCallCard, model badge, and prompt composer.",
        ))
        .child(
            AiWorkspaceBlock::new(
                "tpl-ai",
                &s.tpl_ai_rail,
                s.tpl_ai_thread,
                s.tpl_ai_reason_open,
                &s.tpl_ai_draft,
            )
            .on_rail(|k: &mut Kit, _, id| {
                k.tpl_ai_rail = id.clone();
                k.tpl_note = format!("AI rail: {id}");
            })
            .on_thread(|k: &mut Kit, _, idx| {
                k.tpl_ai_thread = idx;
                k.tpl_note = format!("Selected thread {}", idx + 1);
            })
            .on_toggle_reasoning(|k: &mut Kit, _| {
                k.tpl_ai_reason_open = !k.tpl_ai_reason_open;
            })
            .on_draft(|k: &mut Kit, _, v| k.tpl_ai_draft = v)
            .on_send(|k: &mut Kit, _| {
                k.tpl_note = format!("Sent prompt: {}", k.tpl_ai_draft);
                k.tpl_ai_draft.clear();
            })
            .build(cx),
        );

    let settings_page = col()
        .w_full()
        .gap(8.0)
        .child(section_hdr(
            "SettingsPageBlock (Desktop Preferences Shell)",
            "Category sidebar switching between General Switches, embedded ApiKeyManager, and UsageMeter.",
        ))
        .child(
            SettingsPageBlock::new(
                "tpl-set",
                s.tpl_set_tab,
                s.tpl_set_flags[0],
                s.tpl_set_flags[1],
                s.tpl_set_flags[2],
                s.dp_keys.clone(),
                [
                    UsageQuota::new("AI Tokens", 4.2, 10.0, "M"),
                    UsageQuota::new("Cloud Sync", 18.5, 25.0, "GB"),
                ],
            )
            .on_tab(|k: &mut Kit, _, tb| {
                k.tpl_set_tab = tb;
                k.tpl_note = format!("Settings tab: {tb:?}");
            })
            .on_toggle_setting(|k: &mut Kit, _, slug| {
                match slug {
                    "gpu" => k.tpl_set_flags[0] = !k.tpl_set_flags[0],
                    "update" => k.tpl_set_flags[1] = !k.tpl_set_flags[1],
                    "telemetry" => k.tpl_set_flags[2] = !k.tpl_set_flags[2],
                    _ => {}
                }
                k.tpl_note = format!("Toggled setting: {slug}");
            })
            .build(cx),
        );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(hero)
        .child(dashboard)
        .child(auth_and_onboard)
        .child(ai_ws)
        .child(settings_page)
        .child(readout(
            t,
            "tpl-note",
            if s.tpl_note.is_empty() {
                "Interact with any composed template above".into()
            } else {
                s.tpl_note.clone()
            },
        ))
        .child(weft::el().h(16.0).shrink(0.0))
}
