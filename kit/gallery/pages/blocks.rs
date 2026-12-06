//! Modern shadcn/ui v4 blocks & patterns: Command, AlertDialog, Drawer, InputOtp, InputGroup,
//! Textarea, CopyButton, Toggle, ToggleGroup, ButtonGroup, Pagination, Carousel, AspectRatio,
//! AvatarGroup, Steps, StatCard, and Rating.

use weft::{Align, Builtin, Cx, El, col, icon, row, text};
use weft_kit::{
    AlertDialog, AspectRatio, AvatarGroup, Banner, Button, ButtonGroup, ButtonVariant, Carousel,
    Command, CommandGroup, CommandItem, CommandPalette, CopyButton, Edge, InputOtp, Pagination,
    Rating, SettingsCard, SettingsRow, Sheet, StatCard, StepItem, StepState, Steps, Switch,
    TextInput, Textarea, Toggle, ToggleGroup, ToggleGroupItem, ToggleVariant, Tone,
};

use crate::Kit;
use crate::pages::{readout, specimen};

fn sample_command(s: &Kit) -> Command<Kit> {
    Command::new("blk-cmd", &s.cmd, |k: &mut Kit| &mut k.cmd)
        .placeholder("Search commands…")
        .group(CommandGroup::new(
            "Suggestions",
            [
                CommandItem::new("cal", "Calendar")
                    .icon(Builtin::Calendar)
                    .shortcut(["⌘", "1"]),
                CommandItem::new("search", "Search files")
                    .icon(Builtin::Search)
                    .keywords(["find", "open"])
                    .shortcut(["⌘", "P"]),
            ],
        ))
        .group(CommandGroup::new(
            "Actions",
            [
                CommandItem::new("share", "Share preview")
                    .icon(Builtin::Send)
                    .shortcut(["⌘", "⇧", "S"]),
                CommandItem::new("trash", "Delete draft")
                    .icon(Builtin::Trash)
                    .disabled(true),
            ],
        ))
        .max_height(224.0)
        .on_select(|k: &mut Kit, _, id| {
            k.cmd_last = format!("Ran: {id}");
            k.cmd.close();
        })
}

pub fn blocks(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    // 1. Dashboard KPI StatCards with vector sparklines
    let stats_row = row()
        .w_full()
        .gap(t.spacing.s3)
        .child(
            col().grow(1.0).child(
                StatCard::new("Frame p99 (Metal)", "2.39 ms")
                    .delta("-46%", Tone::Success)
                    .caption("120 Hz budget: 8.33 ms")
                    .sparkline([4.4, 3.8, 3.1, 2.7, 2.5, 2.39], Tone::Success)
                    .build(cx),
            ),
        )
        .child(
            col().grow(1.0).child(
                StatCard::new("Release crates", "151")
                    .delta("0 patches", Tone::Accent)
                    .caption("Strict #![forbid(unsafe_code)]")
                    .sparkline([168.0, 162.0, 158.0, 154.0, 151.0], Tone::Accent)
                    .build(cx),
            ),
        )
        .child(
            col().grow(1.0).child(
                StatCard::new("Components", "80+")
                    .delta("shadcn + Rune", Tone::Neutral)
                    .caption("Zinc tokens · Solar Linear")
                    .sparkline([38.0, 48.0, 62.0, 70.0, 82.0], Tone::Warning)
                    .build(cx),
            ),
        );

    // 2. Command box + modal trigger
    let command_card = specimen(
        t,
        "Command & ⌘K palette",
        col()
            .gap(t.spacing.s3)
            .child(sample_command(s).build(cx))
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        Button::new("blk-open-cmd", "Open ⌘K palette")
                            .variant(ButtonVariant::Outline)
                            .icon(Builtin::Search)
                            .on_press(|k: &mut Kit, _| k.cmd.open())
                            .build(cx),
                    )
                    .child(readout(t, "blk-cmd-out", s.cmd_last.clone())),
            ),
    )
    .w_full();

    // 3. InputOtp + InputGroup + CopyButton + Textarea
    let inputs_card = specimen(
        t,
        "OTP, input group & textarea",
        col()
            .gap(t.spacing.s3)
            .child(
                col()
                    .gap(4.0)
                    .child(
                        text("Verification code")
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    )
                    .child(
                        InputOtp::new("blk-otp", "Verification code", &s.otp, |k: &mut Kit| {
                            &mut k.otp
                        })
                        .build(cx),
                    ),
            )
            .child(
                TextInput::new("blk-url", "Domain", &s.domain)
                    .prefix("https://")
                    .suffix(".dev")
                    .trailing(
                        CopyButton::new(
                            "blk-copy",
                            "Copy URL",
                            format!("https://{}.dev", s.domain),
                            s.url_copied,
                        )
                        .on_copy(|k: &mut Kit, _| k.url_copied = true)
                        .build(cx),
                    )
                    .on_change(|k: &mut Kit, _, v| {
                        k.domain = v;
                        k.url_copied = false;
                    })
                    .build(cx),
            )
            .child(
                Textarea::new("blk-bio", "Release notes", &s.bio)
                    .placeholder("Write concise notes…")
                    .min_height(64.0)
                    .max_chars(160)
                    .on_change(|k: &mut Kit, _, v| k.bio = v)
                    .build(cx),
            ),
    )
    .w_full();

    // 4. Toggle, ToggleGroup, ButtonGroup & Overlays (AlertDialog + Drawer)
    let toggles_card = specimen(
        t,
        "Toggles, button group & overlays",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        Toggle::new("blk-tgl", "Pin", s.pinned)
                            .variant(ToggleVariant::Outline)
                            .icon(Builtin::Zap)
                            .on_change(|k: &mut Kit, _, on| k.pinned = on)
                            .build(cx),
                    )
                    .child(
                        ToggleGroup::new("blk-tgrp", "View modes", s.toggles.iter().cloned())
                            .item(ToggleGroupItem::new("grid", "Grid"))
                            .item(ToggleGroupItem::new("list", "List"))
                            .item(ToggleGroupItem::new("code", "Code"))
                            .on_toggle(|k: &mut Kit, _, id| {
                                if let Some(pos) = k.toggles.iter().position(|x| x == &id) {
                                    k.toggles.remove(pos);
                                } else {
                                    k.toggles.push(id);
                                }
                            })
                            .build(cx),
                    ),
            )
            .child(
                row().child(
                    ButtonGroup::new("blk-bgrp", "Quick actions")
                        .button(
                            cx,
                            "blk-bg-copy",
                            "Copy",
                            Some(Builtin::Copy),
                            |k: &mut Kit, _| {
                                k.overlay_note = "Copied".into();
                            },
                        )
                        .button(
                            cx,
                            "blk-bg-edit",
                            "Edit",
                            Some(Builtin::Pencil),
                            |k: &mut Kit, _| {
                                k.overlay_note = "Editing".into();
                            },
                        )
                        .button(
                            cx,
                            "blk-bg-send",
                            "Share",
                            Some(Builtin::Send),
                            |k: &mut Kit, _| {
                                k.overlay_note = "Shared".into();
                            },
                        )
                        .build(cx),
                ),
            )
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        Button::new("blk-alert", "Alert dialog")
                            .variant(ButtonVariant::Outline)
                            .on_press(|k: &mut Kit, _| k.alert_open = true)
                            .build(cx),
                    )
                    .child(
                        Button::new("blk-drawer", "Bottom drawer")
                            .variant(ButtonVariant::Outline)
                            .on_press(|k: &mut Kit, _| k.drawer_open = true)
                            .build(cx),
                    ),
            )
            .child(readout(t, "blk-ov-out", s.overlay_note.clone())),
    )
    .w_full();

    // 5. Pagination, Steps, AvatarGroup, Rating, Carousel & AspectRatio
    let slides = [
        (
            "Metal Renderer",
            "128 B f16-packed primitives",
            Builtin::Zap,
        ),
        (
            "Solar Linear Icons",
            "72 rounded 1.5px vector icons",
            Builtin::Sun,
        ),
        (
            "shadcn Zinc Tokens",
            "Crisp borders & zoom-95 overlays",
            Builtin::Check,
        ),
    ]
    .into_iter()
    .map(|(title, sub, glyph)| {
        col()
            .align(Align::Center)
            .gap(4.0)
            .child(icon(glyph).size(20.0).color(c.text_strong).el())
            .child(
                text(title)
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(text(sub).font_size(t.text.xs.size).color(c.text_muted))
    })
    .collect();

    let patterns_card = specimen(
        t,
        "Pagination, steps, carousel & rating",
        col()
            .gap(t.spacing.s3)
            .child(
                Steps::new(
                    "blk-steps",
                    [
                        StepItem::new("Tokens", StepState::Done),
                        StepItem::new("Polish", StepState::Current),
                        StepItem::new("Ship", StepState::Upcoming),
                    ],
                )
                .build(cx),
            )
            .child(
                Pagination::new("blk-pages", s.page_num, 12)
                    .on_change(|k: &mut Kit, _, p| k.page_num = p)
                    .build(cx),
            )
            .child(
                Carousel::new("blk-car", "Highlights", slides, s.slide_idx)
                    .height(84.0)
                    .on_change(|k: &mut Kit, _, i| k.slide_idx = i)
                    .build(cx),
            )
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s4)
                    .child(
                        AvatarGroup::new([
                            ("Ada Lovelace", "AL"),
                            ("Grace Hopper", "GH"),
                            ("Margaret Hamilton", "MH"),
                            ("Linus", "LT"),
                            ("Ken", "KT"),
                        ])
                        .size(28.0)
                        .max_visible(3)
                        .build(cx),
                    )
                    .child(
                        Rating::new("blk-rating", "Design quality", s.rating)
                            .on_change(|k: &mut Kit, _, v| k.rating = v)
                            .build(cx),
                    )
                    .child(
                        AspectRatio::new(
                            64.0,
                            16.0 / 9.0,
                            text("16:9")
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_muted),
                        )
                        .build(cx),
                    ),
            ),
    )
    .w_full();

    let mut out = col()
        .w_full()
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(stats_row)
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(
                    col()
                        .grow(1.0)
                        .gap(t.spacing.s4)
                        .child(command_card)
                        .child(toggles_card),
                )
                .child(
                    col()
                        .grow(1.0)
                        .gap(t.spacing.s4)
                        .child(inputs_card)
                        .child(patterns_card),
                ),
        );

    if s.callout_open {
        out = out.child(
            Banner::callout(
                "blk-callout",
                Tone::Accent,
                "Try Design -> Penta in the sidebar to switch between Dark Glass, warm Kami Light, live accent swatches, and Sharp / Soft / Round corners.",
            )
            .title("Penta-inspired settings & callout surface")
            .dismiss("Dismiss", |k: &mut Kit, _| k.callout_open = false)
            .build(cx),
        );
    }

    out.child(
        SettingsCard::new()
            .key("blk-settings")
            .title("Workspace preferences")
            .description("Grouped hairline-divided rows modelled after Penta's SettingsCard.")
            .row(
                SettingsRow::new(
                    "Live preview",
                    Switch::new("blk-set-live", "Live preview")
                        .on(s.pinned)
                        .on_change(|k: &mut Kit, _, on| k.pinned = on)
                        .build(cx),
                )
                .hint("Apply theme, accent swatch, and corner presets immediately."),
            )
            .row(
                SettingsRow::new(
                    "Notifications",
                    Switch::new("blk-set-notify", "Notifications")
                        .on(s.notify)
                        .on_change(|k: &mut Kit, _, on| k.notify = on)
                        .build(cx),
                )
                .hint("Show inline status notices and toast feedback."),
            )
            .footer(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text("All tokens resolve live from cx.theme()")
                            .grow(1.0)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(
                        Button::new("blk-set-reset", "Restore notice")
                            .variant(ButtonVariant::Ghost)
                            .on_press(|k: &mut Kit, _| k.callout_open = true)
                            .build(cx),
                    ),
            )
            .build(cx),
    )
}

pub fn blocks_overlays(mut root: El<Kit>, s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    if s.cmd.is_open() {
        let [dim, panel] = CommandPalette::new("blk-palette", sample_command(s))
            .on_dismiss(|k: &mut Kit, _| k.cmd.close())
            .build(cx);
        root = root.child(dim).child(panel);
    }
    if s.alert_open {
        let [dim, panel] = AlertDialog::new(
            "blk-alert-dlg",
            "Delete deployment?",
            "This permanently removes the preview build and cannot be undone.",
        )
        .labels("Cancel", "Delete")
        .destructive(true)
        .on_cancel(|k: &mut Kit, _| {
            k.alert_open = false;
            k.overlay_note = "Cancelled alert".into();
        })
        .on_confirm(|k: &mut Kit, _| {
            k.alert_open = false;
            k.overlay_note = "Confirmed delete".into();
        })
        .build(cx);
        root = root.child(dim).child(panel);
    }
    if s.drawer_open {
        let [dim, panel] = Sheet::new("blk-drawer-ov", "Workspace quick drawer", Edge::Bottom)
            .description("Swipe-style bottom drawer with grab handle pill.")
            .size(260.0)
            .grab_handle(true)
            .scroll_body(true)
            .child(
                text(
                    "Everything here scrolls inside a rounded top-edge drawer over a dimmed scrim.",
                )
                .font_size(t.text.sm.size)
                .color(t.colors.text_body),
            )
            .footer(
                row().w_full().child(weft::el().grow(1.0)).child(
                    Button::new("blk-drawer-done", "Done")
                        .on_press(|k: &mut Kit, _| {
                            k.drawer_open = false;
                            k.overlay_note = "Closed drawer".into();
                        })
                        .build(cx),
                ),
            )
            .on_dismiss(|k: &mut Kit, _| k.drawer_open = false)
            .build(cx);
        root = root.child(dim).child(panel);
    }
    root
}
