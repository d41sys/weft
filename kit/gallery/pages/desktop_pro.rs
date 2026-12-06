//! Desktop Pro page: 21st-century native desktop components inspired by Linear, Raycast,
//! Cursor, Notion, VS Code, Figma, Vercel, shadcn/ui, Origin UI, Kibo UI, and Prompt-Kit.

use weft::{Align, Builtin, Cx, El, Role, col, row, text};
use weft_kit::{
    AiModelSpec, ApiKeyEntry, ApiKeyManager, BentoCell, BentoGrid, ChangeKind, ChangelogEntry,
    ChangelogFeed, ModelSelector, NavigationRail, RailItem, Tone, Toolbar, ToolbarItem, UsageMeter,
    UsageQuota, WorkspaceOption, WorkspaceSwitcher,
};

use super::readout;
use crate::Kit;

/// Builds the Desktop Pro gallery page.
pub fn desktop_pro(s: &Kit, cx: &Cx) -> El<Kit> {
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

    let ws_panel = panel(
        "WorkspaceSwitcher (Multi-Tenant Org Selector)",
        "Linear / Slack / Notion workspace trigger with initials tile, plan pill, and animated switcher.",
        WorkspaceSwitcher::new(
            "dp-ws",
            [
                WorkspaceOption::new("weft", "Weft Studio", "Pro", "14 members", Tone::Accent),
                WorkspaceOption::new("core", "Core Systems", "Team", "6 members", Tone::Success),
                WorkspaceOption::new("lab", "Metal Lab", "Free", "2 members", Tone::Warning),
            ],
            &s.dp_ws_active,
            s.dp_ws_open,
        )
        .on_toggle(|k: &mut Kit, _| k.dp_ws_open = !k.dp_ws_open)
        .on_select(|k: &mut Kit, _, id| {
            k.dp_ws_active = id.clone();
            k.dp_ws_open = false;
            k.dp_note = format!("Workspace: {id}");
        })
        .on_create(|k: &mut Kit, _| {
            k.dp_ws_open = false;
            k.dp_note = "Create new workspace requested".into();
        })
        .build(cx),
    );

    let model_panel = panel(
        "ModelSelector (AI Model Picker)",
        "Cursor / Claude / ChatGPT desktop model picker with context spec column and capability pills.",
        ModelSelector::new(
            "dp-model",
            [
                AiModelSpec::new(
                    "gemini-pro",
                    "Gemini 2.5 Pro",
                    "Google",
                    "1M ctx · fast",
                    ["Reasoning", "Vision", "Tools"],
                    Tone::Accent,
                ),
                AiModelSpec::new(
                    "claude-sonnet",
                    "Claude Sonnet",
                    "Anthropic",
                    "200k · balanced",
                    ["Code", "Tools"],
                    Tone::Success,
                ),
                AiModelSpec::new(
                    "local-mlx",
                    "Qwen 32B MLX",
                    "On-device",
                    "64k · private",
                    ["Offline", "Zero cost"],
                    Tone::Warning,
                ),
            ],
            &s.dp_model,
        )
        .on_select(|k: &mut Kit, _, id| {
            k.dp_model = id.clone();
            k.dp_note = format!("Model: {id}");
        })
        .build(cx),
    );

    let apikey_panel = panel(
        "ApiKeyManager (BYOK & Developer Vault)",
        "Secret masking, one-click reveal eye toggle, copy confirmation, scopes, and key revocation.",
        ApiKeyManager::new("dp-keys", s.dp_keys.clone())
            .copied_id(s.dp_copied_key.clone())
            .on_toggle_reveal(|k: &mut Kit, _, id| {
                if let Some(entry) = k.dp_keys.iter_mut().find(|e| e.id == id) {
                    entry.revealed = !entry.revealed;
                    k.dp_note = format!(
                        "{} {}",
                        if entry.revealed { "Revealed" } else { "Masked" },
                        entry.name
                    );
                }
            })
            .on_copy(|k: &mut Kit, a, id| {
                if let Some(entry) = k.dp_keys.iter().find(|e| e.id == id) {
                    a.copy(entry.secret.clone());
                    k.dp_copied_key = Some(id);
                    k.dp_note = format!("Copied {}", entry.name);
                }
            })
            .on_revoke(|k: &mut Kit, _, id| {
                k.dp_keys.retain(|e| e.id != id);
                k.dp_note = format!("Revoked key {id}");
            })
            .on_create(|k: &mut Kit, _| {
                let n = k.dp_keys.len() + 1;
                k.dp_keys.push(ApiKeyEntry::new(
                    format!("k{n}"),
                    format!("Local Dev #{n}"),
                    format!("wft_dev_77c1009e4f{n:02}"),
                    "read-only",
                    "Just now",
                ));
                k.dp_note = format!("Generated Local Dev #{n}");
            })
            .build(cx),
    );

    let usage_panel = panel(
        "UsageMeter (Billing & AI Quota)",
        "Threshold-colored resource consumption bars (accent -> warning -> danger), reset countdown, and upgrade CTA.",
        UsageMeter::new(
            "dp-usage",
            "Pro Workspace",
            "Resets in 11 days",
            [
                UsageQuota::new("AI Tokens", 6.4, 10.0, "M"),
                UsageQuota::new("GPU Build Minutes", 840.0, 1000.0, "min"),
                UsageQuota::new("Artifact Storage", 48.2, 50.0, "GB"),
            ],
        )
        .on_upgrade(|k: &mut Kit, _| k.dp_note = "Upgrade flow opened".into())
        .build(cx),
    );

    let chrome_panel = panel(
        "ActivityBar & FloatingToolbar",
        "VS Code / Cursor leftmost 44px icon rail paired with a Notion / Figma contextual selection toolbar.",
        row()
            .w_full()
            .align(Align::Center)
            .gap(16.0)
            .child(
                NavigationRail::new(
                    "dp-ab",
                    [
                        RailItem::new("files", "Explorer", Builtin::Folder),
                        RailItem::new("git", "Source control", Builtin::GitFork).badge(4),
                        RailItem::new("search", "Search", Builtin::Search),
                        RailItem::new("run", "Run & debug", Builtin::Play),
                    ],
                    &s.dp_activity,
                )
                .compact(true)
                .bottom_items([RailItem::new("prefs", "Settings", Builtin::Settings)])
                .on_select(|k: &mut Kit, _, id| {
                    k.dp_activity = id.clone();
                    k.dp_note = format!("Activity view: {id}");
                })
                .build(cx),
            )
            .child(
                col()
                    .grow(1.0)
                    .align(Align::Start)
                    .gap(12.0)
                    .child(
                        Toolbar::new(
                            "dp-ft",
                            "Selection toolbar",
                            [
                                ToolbarItem::toggle(
                                    "dp-ft:t:edit",
                                    "Edit",
                                    Builtin::Pencil,
                                    s.dp_ft_flags[0],
                                )
                                .on_press(|k: &mut Kit, _| {
                                    k.dp_ft_flags[0] = !k.dp_ft_flags[0];
                                    k.dp_note = "Toolbar action: edit".into();
                                }),
                                ToolbarItem::toggle(
                                    "dp-ft:t:code",
                                    "Code",
                                    Builtin::CodeXml,
                                    s.dp_ft_flags[1],
                                )
                                .on_press(|k: &mut Kit, _| {
                                    k.dp_ft_flags[1] = !k.dp_ft_flags[1];
                                    k.dp_note = "Toolbar action: code".into();
                                }),
                                ToolbarItem::toggle(
                                    "dp-ft:t:pin",
                                    "Pin",
                                    Builtin::Pin,
                                    s.dp_ft_flags[2],
                                )
                                .on_press(|k: &mut Kit, _| {
                                    k.dp_ft_flags[2] = !k.dp_ft_flags[2];
                                    k.dp_note = "Toolbar action: pin".into();
                                }),
                                ToolbarItem::button("dp-ft:t:copy", "Duplicate")
                                    .icon(Builtin::Copy)
                                    .show_label(false)
                                    .on_press(|k: &mut Kit, _| {
                                        k.dp_note = "Toolbar action: copy".into();
                                    }),
                                ToolbarItem::separator(),
                                ToolbarItem::primary("dp-ft:primary", "Ask AI")
                                    .icon(Builtin::Zap)
                                    .on_press(|k: &mut Kit, _| {
                                        k.dp_note = "Opened inline AI assistant".into();
                                    }),
                            ],
                        )
                        .bordered(true)
                        .build(cx),
                    )
                    .child(
                        ChangelogFeed::new(
                            "dp-chg",
                            [ChangelogEntry::new(
                                "v0.2.4",
                                "Dec 2026",
                                "Desktop Pro & Composed Templates",
                                [
                                    (ChangeKind::New, "WorkspaceSwitcher, ApiKeyManager, UsageMeter, and ModelSelector"),
                                    (ChangeKind::Improved, "Translucent light-gray BarChart column hover wash"),
                                    (ChangeKind::Fixed, "Exact 4-way inset symmetry across all framed shells"),
                                ],
                            )],
                        )
                        .build(cx),
                    ),
            ),
    );

    let bento_panel = panel(
        "BentoGrid (Asymmetric Feature & KPI Grid)",
        "Apple / Linear / shadcnblocks weighted multi-column Bento showcase with semantic icon badges and live KPIs.",
        BentoGrid::new("dp-bento")
            .row([
                BentoCell::new(
                    "RENDERER",
                    "120 Hz Metal Instancing",
                    "Zero-copy GPU SDF rectangles, smooth cubic curves, and subpixel text shaping.",
                    Builtin::Zap,
                    Tone::Accent,
                )
                .metric("2.39 ms p99")
                .span(2.0),
                BentoCell::new(
                    "SAFETY",
                    "Zero Unsafe Rust",
                    "Every single crate compiles with #![forbid(unsafe_code)].",
                    Builtin::Shield,
                    Tone::Success,
                )
                .metric("0 unsafe"),
            ])
            .row([
                BentoCell::new(
                    "A11Y",
                    "Full Screen Reader Tree",
                    "WCAG AA contrast verified and native roving keyboard focus.",
                    Builtin::CircleCheck,
                    Tone::Success,
                ),
                BentoCell::new(
                    "ECOSYSTEM",
                    "160+ Composable Parts",
                    "Tokens, charts, DevTools, AI UI, creative studio, and full-page templates.",
                    Builtin::Blocks,
                    Tone::Warning,
                )
                .span(2.0),
            ])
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
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(ws_panel))
                .child(col().w(0.0).grow(1.25).child(model_panel)),
        )
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.3).child(apikey_panel))
                .child(col().w(0.0).grow(1.0).child(usage_panel)),
        )
        .child(chrome_panel)
        .child(bento_panel)
        .child(readout(
            t,
            "dp-note",
            if s.dp_note.is_empty() {
                "Interact with any Desktop Pro component above".into()
            } else {
                s.dp_note.clone()
            },
        ))
        .child(weft::el().h(16.0).shrink(0.0))
}
