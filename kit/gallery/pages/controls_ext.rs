//! Extended controls & icon catalog page: [`Link`], [`TextInput`], drag-to-scrub [`NumberField`],
//! segmented [`DateField`], [`RadioCards`], [`StatusDot`], [`Meter`], [`ContextMenu`], rich
//! [`Tooltip`], [`SearchBar`], and the full searchable 72-icon built-in vector + [`FileKind`] catalog.

use weft::{Align, Builtin, Cx, El, Family, MenuItem, Role, col, el, icon, row, text, wrap_row};
use weft_kit::{
    Choice, ContextMenu, DateField, DateOrder, FileKind, InputSize, Knob, Link, LinkUnderline,
    LinkVariant, Meter, NumberField, RadioCard, RadioCards, SearchBar, Segmented, StatusDot,
    Switch, SwitchSize, TagInput, TextInput, Timeline, TimelineItem, Tone, Tooltip, fuzzy_match,
};

use super::readout;
use crate::Kit;

/// Extended controls, live status gauges, context menu, and searchable built-in vector icon catalog.
pub fn controls_ext(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, subtitle: &str, body: El<Kit>| {
        col()
            .w(0.0)
            .grow(1.0)
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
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
                    .child(text(subtitle).font_size(t.text.xs.size).color(c.text_muted)),
            )
            .child(body)
    };

    // 1. TextInput showcase (clearable, password reveal, copyable, invalid)
    let text_inputs = panel(
        "TextInput",
        "Leading icons, clear button, password reveal, inline copy, and invalid state.",
        col()
            .w_full()
            .gap(10.0)
            .child(
                TextInput::new("ext-ti-user", "Workspace slug", &s.ext_user)
                    .placeholder("Type workspace name…")
                    .leading_icon(Builtin::Globe)
                    .clearable(true)
                    .on_change(|k: &mut Kit, _, v| k.ext_user = v)
                    .build(cx),
            )
            .child(
                TextInput::new("ext-ti-pass", "Password", &s.ext_secret)
                    .placeholder("Enter secret")
                    .leading_icon(Builtin::KeyRound)
                    .password(true)
                    .revealed(s.ext_secret_shown)
                    .on_change(|k: &mut Kit, _, v| k.ext_secret = v)
                    .on_toggle_reveal(|k: &mut Kit, _| {
                        k.ext_secret_shown = !k.ext_secret_shown;
                    })
                    .build(cx),
            )
            .child(
                TextInput::new("ext-ti-token", "API token", "wft_live_9f4a21c8e0b3")
                    .size(InputSize::Small)
                    .read_only(true)
                    .copyable(true)
                    .copied(s.ext_token_copied)
                    .on_copy(|k: &mut Kit, _| k.ext_token_copied = true)
                    .build(cx),
            )
            .child(
                TextInput::new("ext-ti-invalid", "Webhook URL", "http://invalid-host")
                    .size(InputSize::Small)
                    .invalid(true)
                    .trailing_icon(Builtin::CircleAlert)
                    .build(cx),
            ),
    );

    // 2. NumberField (drag-to-scrub) & DateField (segmented)
    let scrub_and_date = panel(
        "NumberField & DateField",
        "Drag W / Opacity handles horizontally to scrub (Shift = 0.1×, Alt = 10×); arrows step DateField.",
        col()
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(
                        NumberField::new("ext-nf-w", "Width", s.ext_width)
                            .prefix("W")
                            .unit("px")
                            .range(120.0, 1920.0)
                            .step(2.0)
                            .decimals(0)
                            .bind(&s.ext_width_model, |k: &mut Kit| &mut k.ext_width_model)
                            .on_change(|k: &mut Kit, _, v| k.ext_width = v)
                            .build(cx),
                    )
                    .child(
                        NumberField::new("ext-nf-op", "Opacity", s.ext_opacity)
                            .prefix("α")
                            .unit("%")
                            .range(0.0, 100.0)
                            .step(1.0)
                            .decimals(0)
                            .bind(&s.ext_opacity_model, |k: &mut Kit| &mut k.ext_opacity_model)
                            .on_change(|k: &mut Kit, _, v| k.ext_opacity = v)
                            .build(cx),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(10.0)
                    .child(
                        DateField::new("ext-df", "Release date", s.ext_date)
                            .order(DateOrder::Ymd)
                            .on_change(|k: &mut Kit, _, d| k.ext_date = d)
                            .build(cx),
                    )
                    .child(
                        text(format!("ISO {}", s.ext_date.to_iso()))
                            .font_size(t.text.xs.size)
                            .family(Family::Mono)
                            .color(c.text_muted),
                    ),
            )
            .child(readout(
                t,
                "ext-scrub-note",
                format!(
                    "Width {:.0} px · Opacity {:.0}%",
                    s.ext_width, s.ext_opacity
                ),
            )),
    );

    // 3. RadioCards (Selectable Card Radio Group)
    let radio_cards_panel = col()
        .w_full()
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .child(
                    text("RadioCards")
                        .role(Role::Heading)
                        .grow(1.0)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(readout(
                    t,
                    "ext-tier-note",
                    format!(
                        "Active: {}",
                        ["Metal 120 Hz", "Balanced", "Low Power"][s.ext_tier.min(2)]
                    ),
                )),
        )
        .child(
            RadioCards::new(
                "ext-radio-cards",
                "Rendering profile",
                [
                    RadioCard::new("Metal 120 Hz")
                        .icon(Builtin::Zap)
                        .badge("Fast", Tone::Success)
                        .description(
                            "Direct Apple Silicon command queue with spring interpolation.",
                        ),
                    RadioCard::new("Balanced")
                        .icon(Builtin::Compass)
                        .badge("Default", Tone::Neutral)
                        .description("Adaptive frame pacing with zero idle GPU wakeups."),
                    RadioCard::new("Low Power")
                        .icon(Builtin::Leaf)
                        .description("Conserves battery by throttling background loop motion."),
                ],
            )
            .selected(Some(s.ext_tier))
            .on_select(|k: &mut Kit, _, i| k.ext_tier = i)
            .build(cx),
        );

    // 4. Radar, Meter, Links, ContextMenu & Rich Tooltip
    let radar_and_meters = panel(
        "Radar & Meter",
        "Live sonar status pulses and semantic threshold gauges.",
        col()
            .w_full()
            .gap(12.0)
            .child(
                wrap_row()
                    .w_full()
                    .gap(16.0)
                    .child(radar_pill(cx, "Live", Tone::Success, true))
                    .child(radar_pill(cx, "Syncing", Tone::Accent, true))
                    .child(radar_pill(cx, "Alert", Tone::Danger, true))
                    .child(radar_pill(cx, "Idle", Tone::Neutral, false)),
            )
            .child(Meter::new("CPU budget", 0.42).readout("2.39 ms").build(cx))
            .child(
                Meter::new("Memory pressure", 0.78)
                    .segments(12)
                    .readout("56 MiB")
                    .build(cx),
            )
            .child(Meter::new("Cache quota", 0.93).readout("93%").build(cx)),
    );

    let ctx_surface = el()
        .key("ext-ctx-target")
        .w_full()
        .pad(14.0)
        .radius(t.radii.medium)
        .fill(c.sunken)
        .border(1.0, c.line)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .gap(8.0)
                .child(icon(Builtin::Dots).size(15.0).color(c.text_muted).el())
                .child(
                    text("Right-click here (or Shift+F10) for ContextMenu")
                        .grow(1.0)
                        .font_size(t.text.sm.size)
                        .color(c.text_strong),
                ),
        );

    let ctx_items = vec![
        MenuItem::new("Copy path")
            .icon(Builtin::Copy)
            .badge("⌘C")
            .on_press(|k: &mut Kit| {
                k.ext_ctx_note = "Copied path".to_string();
            }),
        MenuItem::new("Rename…")
            .icon(Builtin::Pencil)
            .badge("F2")
            .on_press(|k: &mut Kit| {
                k.ext_ctx_note = "Renamed item".to_string();
            }),
        MenuItem::separator(),
        MenuItem::new("Delete")
            .icon(Builtin::Trash)
            .danger(true)
            .on_press(|k: &mut Kit| {
                k.ext_ctx_note = "Deleted item".to_string();
            }),
    ];

    let links_and_ctx = panel(
        "Link, ContextMenu & Rich Tooltip",
        "Accessible links, right-click context menu, and title + description tooltips.",
        col()
            .w_full()
            .gap(12.0)
            .child(
                wrap_row()
                    .w_full()
                    .gap(14.0)
                    .align(Align::Center)
                    .child(
                        Link::new("ext-link-docs", "Documentation")
                            .icon(Builtin::BookOpen)
                            .external(true)
                            .on_press(|k: &mut Kit, _| k.ext_ctx_note = "Opened docs".to_string())
                            .build(cx),
                    )
                    .child(
                        Link::new("ext-link-always", "Changelog")
                            .variant(LinkVariant::Default)
                            .underline(LinkUnderline::Always)
                            .on_press(|k: &mut Kit, _| {
                                k.ext_ctx_note = "Opened changelog".to_string();
                            })
                            .build(cx),
                    )
                    .child(
                        Link::new("ext-link-muted", "License")
                            .variant(LinkVariant::Muted)
                            .on_press(|k: &mut Kit, _| {
                                k.ext_ctx_note = "Opened license".to_string();
                            })
                            .build(cx),
                    )
                    .child(
                        Link::new("ext-link-danger", "Revoke token")
                            .variant(LinkVariant::Danger)
                            .on_press(|k: &mut Kit, _| {
                                k.ext_ctx_note = "Revoked token".to_string();
                            })
                            .build(cx),
                    ),
            )
            .child(
                row().w_full().align(Align::Center).gap(10.0).child(
                    Tooltip::new(
                        "ext-rich-tip",
                        row()
                            .pad_xy(10.0, 6.0)
                            .radius(t.radii.small)
                            .fill(c.sunken)
                            .border(1.0, c.line)
                            .child(
                                text("Hover for rich tooltip")
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.medium)
                                    .color(c.text_strong),
                            ),
                        "Command Palette",
                    )
                    .description("Jump to any file, symbol, or workspace action instantly.")
                    .shortcut(["⌘", "K"])
                    .bind(&s.ext_tip, |k: &mut Kit| &mut k.ext_tip)
                    .build(cx),
                ),
            )
            .child(
                ContextMenu::new("ext-ctx", ctx_surface)
                    .items(ctx_items)
                    .bind(&s.ext_ctx, |k| &mut k.ext_ctx)
                    .build(cx),
            ),
    );

    // 4b. Studio Knobs, Switch sizes, Rich Segmented, TagInput & Timeline
    let knobs_and_switches = panel(
        "Knobs, Switch Sizes & Rich Segmented",
        "Drag rotary knobs vertically, switch sizes (Small / Medium / Large), and icon segmented pill.",
        col()
            .w_full()
            .gap(14.0)
            .child(
                row()
                    .w_full()
                    .justify(weft::Justify::SpaceAround)
                    .child(
                        Knob::new("ext-knob-gain", "Gain", s.ext_gain)
                            .range(0.0, 100.0)
                            .unit("%")
                            .bind(&s.ext_gain_model, |k: &mut Kit| &mut k.ext_gain_model)
                            .on_change(|k: &mut Kit, _, v| k.ext_gain = v)
                            .build(cx),
                    )
                    .child(
                        Knob::new("ext-knob-cut", "Cutoff", s.ext_cutoff)
                            .range(80.0, 2000.0)
                            .step(20.0)
                            .unit(" Hz")
                            .bind(&s.ext_cutoff_model, |k: &mut Kit| &mut k.ext_cutoff_model)
                            .on_change(|k: &mut Kit, _, v| k.ext_cutoff = v)
                            .build(cx),
                    )
                    .child(
                        Knob::new("ext-knob-mix", "Mix", s.ext_mix)
                            .range(0.0, 100.0)
                            .unit("%")
                            .bind(&s.ext_mix_model, |k: &mut Kit| &mut k.ext_mix_model)
                            .on_change(|k: &mut Kit, _, v| k.ext_mix = v)
                            .build(cx),
                    ),
            )
            .child(
                Segmented::new(
                    "ext-rich-seg",
                    "Canvas view",
                    [
                        Choice::new("Design").icon(Builtin::Blocks),
                        Choice::new("Code").icon(Builtin::CodeXml),
                        Choice::new("Preview").icon(Builtin::Eye),
                    ],
                )
                .selected(Some(s.ext_rich_seg))
                .on_select(|k: &mut Kit, _, i| k.ext_rich_seg = i)
                .build(cx),
            )
            .child(
                wrap_row()
                    .w_full()
                    .align(Align::Center)
                    .gap(16.0)
                    .child(
                        Switch::new("ext-sw-sm", "Small")
                            .size(SwitchSize::Small)
                            .on(s.ext_sw_sizes[0])
                            .on_change(|k: &mut Kit, _, v| k.ext_sw_sizes[0] = v)
                            .build(cx),
                    )
                    .child(
                        Switch::new("ext-sw-md", "Medium")
                            .size(SwitchSize::Medium)
                            .on(s.ext_sw_sizes[1])
                            .on_change(|k: &mut Kit, _, v| k.ext_sw_sizes[1] = v)
                            .build(cx),
                    )
                    .child(
                        Switch::new("ext-sw-lg", "Large")
                            .size(SwitchSize::Large)
                            .on(s.ext_sw_sizes[2])
                            .on_change(|k: &mut Kit, _, v| k.ext_sw_sizes[2] = v)
                            .build(cx),
                    ),
            ),
    );

    let tags_and_timeline = panel(
        "TagInput & Timeline",
        "Type a tag and press Enter/comma (Backspace removes); vertical activity timeline.",
        col()
            .w_full()
            .gap(14.0)
            .child(
                TagInput::new("ext-tags", "Project tags", &s.ext_tags, &s.ext_tag_draft)
                    .placeholder("Add tag…")
                    .on_draft(|k: &mut Kit, _, d| k.ext_tag_draft = d)
                    .on_add(|k: &mut Kit, _, tag| {
                        if !k.ext_tags.contains(&tag) {
                            k.ext_tags.push(tag);
                        }
                    })
                    .on_remove(|k: &mut Kit, _, idx| {
                        if idx < k.ext_tags.len() {
                            k.ext_tags.remove(idx);
                        }
                    })
                    .build(cx),
            )
            .child(
                Timeline::new([
                    TimelineItem::new("Metal 120 Hz pipeline verified")
                        .detail("2.39 ms p99 across 6,000 markdown rows")
                        .time("just now")
                        .tone(Tone::Success)
                        .icon(Builtin::CircleCheck),
                    TimelineItem::new("Extended control kit landed")
                        .detail("Knobs, NumberField, DateField, SearchBar, RadioCards")
                        .time("5m ago")
                        .tone(Tone::Accent)
                        .icon(Builtin::Rocket),
                    TimelineItem::new("Zero-unsafe workspace check")
                        .detail("151 release crates, 0 [patch.crates-io]")
                        .time("1h ago")
                        .tone(Tone::Neutral),
                ])
                .build(cx),
            ),
    );

    // 5. SearchBar + Live Fuzzy-Filtered Built-in Vector Icons (72 icons) + FileKind catalog
    let mut matched_icons: Vec<(i32, Builtin)> = Builtin::ALL
        .iter()
        .filter_map(|&b| {
            fuzzy_match(&s.ext_icon_query, b.name(), s.ext_icon_case).map(|m| (m.score, b))
        })
        .collect();
    if !s.ext_icon_query.trim().is_empty() {
        matched_icons.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name().cmp(b.1.name())));
    }
    let total = matched_icons.len();
    let active_idx = if total == 0 {
        0
    } else {
        s.ext_icon_idx % total
    };

    let mut icon_grid = wrap_row().w_full().gap(6.0);
    for (idx, (_, glyph)) in matched_icons.iter().enumerate() {
        let highlighted = !s.ext_icon_query.trim().is_empty() && idx == active_idx;
        let name = glyph.name();
        let tile = col()
            .key(format!("ext-ico-{name}"))
            .w(92.0)
            .pad_xy(6.0, 8.0)
            .gap(5.0)
            .align(Align::Center)
            .radius(t.radii.small)
            .fill(if highlighted {
                c.accent
                    .with_alpha(if t.scheme.is_dark() { 0.14 } else { 0.08 })
            } else {
                c.sunken
            })
            .border(1.0, if highlighted { c.accent } else { c.line })
            .hover_border(c.line_strong)
            .cursor(weft::Cursor::Pointer)
            .pressed_scale(0.96)
            .on_press_with(move |k: &mut Kit, a| {
                a.copy(name);
                k.ext_ctx_note = format!("Copied icon: {name}");
            })
            .child(
                icon(*glyph)
                    .size(18.0)
                    .color(if highlighted { c.accent } else { c.text_strong })
                    .el(),
            )
            .child(
                text(name)
                    .font_size(11.0)
                    .family(Family::Mono)
                    .color(c.text_muted)
                    .max_lines(1),
            );
        icon_grid = icon_grid.child(tile);
    }

    let file_samples = [
        "main.rs",
        "App.tsx",
        "README.md",
        "Cargo.toml",
        "hero.png",
        "demo.mp4",
        "theme.wav",
        "bundle.zip",
    ];
    let mut file_row = wrap_row().w_full().gap(8.0);
    for sample in file_samples {
        let kind = FileKind::of(sample);
        file_row = file_row.child(
            row()
                .align(Align::Center)
                .gap(6.0)
                .pad_xy(9.0, 5.0)
                .radius(t.radii.small)
                .fill(c.sunken)
                .border(1.0, c.line)
                .child(icon(kind.icon(false)).size(14.0).color(c.text_strong).el())
                .child(
                    text(sample)
                        .font_size(t.text.xs.size)
                        .family(Family::Mono)
                        .color(c.text_strong),
                ),
        );
    }

    let catalog = col()
        .w_full()
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text(format!(
                                "SearchBar & Built-in Vector Icon Catalog ({} icons)",
                                Builtin::ALL.len()
                            ))
                            .role(Role::Heading)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                        )
                        .child(
                            text("Live fuzzy search across all built-in icons. Click any tile to copy its slug.")
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                )
                .child(
                    el().w(340.0).shrink(0.0).child(
                        SearchBar::new("ext-icon-search", "Search icons", &s.ext_icon_query)
                            .placeholder("Filter icons…")
                            .shortcut(["⌘", "F"])
                            .case_sensitive(s.ext_icon_case)
                            .matches(if total == 0 { 0 } else { active_idx + 1 }, total)
                            .on_change(|k: &mut Kit, _, q| {
                                k.ext_icon_query = q;
                                k.ext_icon_idx = 0;
                            })
                            .on_toggle_case(|k: &mut Kit, _| {
                                k.ext_icon_case = !k.ext_icon_case;
                                k.ext_icon_idx = 0;
                            })
                            .on_prev(move |k: &mut Kit, _| {
                                if total > 0 {
                                    k.ext_icon_idx = (k.ext_icon_idx + total - 1) % total;
                                }
                            })
                            .on_next(move |k: &mut Kit, _| {
                                if total > 0 {
                                    k.ext_icon_idx = (k.ext_icon_idx + 1) % total;
                                }
                            })
                            .on_clear(|k: &mut Kit, _| {
                                k.ext_icon_query.clear();
                                k.ext_icon_idx = 0;
                            })
                            .build(cx),
                    ),
                ),
        )
        .child(file_row)
        .child(icon_grid);

    col()
        .w_full()
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(text_inputs)
                .child(scrub_and_date),
        )
        .child(radio_cards_panel)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(radar_and_meters)
                .child(links_and_ctx),
        )
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(knobs_and_switches)
                .child(tags_and_timeline),
        )
        .child(catalog)
        .child(readout(
            t,
            "ext-ctx-note",
            if s.ext_ctx_note.is_empty() {
                "No action yet".to_string()
            } else {
                s.ext_ctx_note.clone()
            },
        ))
}

fn radar_pill(cx: &Cx, label: &str, tone: Tone, active: bool) -> El<Kit> {
    let t = cx.theme();
    row()
        .align(Align::Center)
        .gap(6.0)
        .pad_xy(8.0, 4.0)
        .radius(t.radii.pill)
        .fill(t.colors.sunken)
        .border(1.0, t.colors.line)
        .child(
            StatusDot::tone(tone)
                .label(label)
                .size(10.0)
                .pulse(active)
                .dot_only()
                .build(cx),
        )
        .child(
            text(label)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(t.colors.text_strong),
        )
}
