//! Display, feedback & disclosure: ProgressCircle, Loader, Skeleton, RollingText, Divider,
//! Keybind, Tooltip, Collapsible, Accordion, List, WindowTitlebar, and ScrollBar.

use weft::{Align, Builtin, Cx, El, Point, ScrollState, Size, col, row, text, wrap_row};
use weft_kit::{
    Accordion, AccordionItem, Button, ButtonSize, ButtonVariant, Collapsible, Divider, Grip,
    IconButton, Keybind, KeybindVariant, List, ListItem, ProgressCircle, RollingText, ScrollBar,
    Skeleton, Spinner, Tone, Tooltip, WindowTitlebar,
};

use crate::Kit;
use crate::pages::specimen;

pub fn display(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let rings = specimen(
        t,
        "Progress rings & loaders",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(
                        ProgressCircle::new("ds-pc-accent", "Sync")
                            .value(Some(s.progress))
                            .size(44.0)
                            .show_value(true)
                            .build(cx),
                    )
                    .child(
                        ProgressCircle::new("ds-pc-ok", "Complete")
                            .value(Some(0.92))
                            .tone(Tone::Success)
                            .size(44.0)
                            .show_value(true)
                            .build(cx),
                    )
                    .child(
                        ProgressCircle::new("ds-pc-busy", "Loading")
                            .value(None)
                            .size(36.0)
                            .build(cx),
                    ),
            )
            .child(Divider::horizontal().build(cx))
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s4)
                    .child(Spinner::dots("ds-loader-a", "Thinking").build(cx))
                    .child(
                        Spinner::dots("ds-loader-b", "Streaming")
                            .tone(Tone::Success)
                            .size(7.0)
                            .build(cx),
                    ),
            ),
    );

    let skeletons = specimen(
        t,
        "Skeleton placeholders",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(Skeleton::circle(36.0).build(cx))
                    .child(Skeleton::text(2).build(cx)),
            )
            .child(Skeleton::rect(48.0).build(cx)),
    );

    let rolling = specimen(
        t,
        "Rolling text",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                row().align(Align::Center).gap(t.spacing.s2).child(
                    RollingText::new("ds-roll", format!("${}.00", s.roll_count))
                        .font_size(24.0)
                        .bold()
                        .tone(Tone::Accent)
                        .build(cx),
                ),
            )
            .child(
                row()
                    .gap(t.spacing.s2)
                    .child(
                        Button::new("ds-roll-1", "+1")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_press(|k: &mut Kit, _| k.roll_count += 1)
                            .build(cx),
                    )
                    .child(
                        Button::new("ds-roll-17", "+17")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_press(|k: &mut Kit, _| k.roll_count += 17)
                            .build(cx),
                    )
                    .child(
                        Button::new("ds-roll-0", "Reset")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .on_press(|k: &mut Kit, _| k.roll_count = 128)
                            .build(cx),
                    ),
            ),
    );

    let keybinds_card = specimen(
        t,
        "Keybinds, dividers & tooltip",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(
                        Keybind::new(["⌘", "K"])
                            .variant(KeybindVariant::Boxed)
                            .build(cx),
                    )
                    .child(
                        Keybind::new(["⇧", "⌘", "P"])
                            .variant(KeybindVariant::Subtle)
                            .build(cx),
                    )
                    .child(
                        Keybind::new(["Esc"])
                            .variant(KeybindVariant::Boxed)
                            .build(cx),
                    ),
            )
            .child(Divider::horizontal().label("or").build(cx))
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(
                        Tooltip::new(
                            "ds-tip",
                            Button::new("ds-tip-btn", "Hover for tip")
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .build(cx),
                            "Quick command palette",
                        )
                        .shortcut(["⌘", "K"])
                        .bind(&s.tip_model, |k: &mut Kit| &mut k.tip_model)
                        .build(cx),
                    )
                    .child(Grip::vertical().build(cx))
                    .child(
                        ScrollBar::horizontal(
                            "ds-sb-demo",
                            ScrollState {
                                offset: Point::new(40.0, 0.0),
                                content: Size::new(240.0, 20.0),
                                viewport: Size::new(90.0, 20.0),
                                at_end: false,
                            },
                        )
                        .build(cx),
                    ),
            ),
    )
    .w(310.0);

    let disclosure_card = specimen(
        t,
        "Collapsible & accordion",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                Collapsible::new("ds-col", "Release notes", s.col_open)
                    .subtitle("v0.1.0 · Solar Icons + Metal")
                    .badge("New", Tone::Accent)
                    .body(
                        text("Unified Solar Icons (Linear) set and Apple Silicon native Metal backend.")
                            .font_size(t.text.sm.size)
                            .color(c.text_body),
                    )
                    .on_toggle(|k: &mut Kit, _, on| k.col_open = on)
                    .build(cx),
            )
            .child(
                Accordion::new("ds-acc", s.acc_open.iter().cloned())
                    .item(
                        AccordionItem::new(
                            "sec",
                            "Zero-unsafe non-host crates",
                            text("All 10 non-host crates enforce #![forbid(unsafe_code)].")
                                .font_size(t.text.sm.size)
                                .color(c.text_body),
                        )
                        .badge("Verified", Tone::Success),
                    )
                    .item(AccordionItem::new(
                        "perf",
                        "120 Hz Metal scroll",
                        text("1.06 ms p50 GPU-active scroll on 6,000 Markdown messages.")
                            .font_size(t.text.sm.size)
                            .color(c.text_body),
                    ))
                    .on_toggle(|k: &mut Kit, _, id| {
                        if let Some(pos) = k.acc_open.iter().position(|x| x == &id) {
                            k.acc_open.remove(pos);
                        } else {
                            k.acc_open.push(id);
                        }
                    })
                    .build(cx),
            ),
    )
    .w(380.0);

    let mut list = List::new("ds-list", "Quick actions");
    let entries = [
        (
            Builtin::Bot,
            "Assistant",
            "Claude & Gemini models",
            Some(("Active", Tone::Success)),
            Some(vec!["⌘", "1"]),
        ),
        (
            Builtin::SquareTerminal,
            "Terminal",
            "Zero-latency PTY host",
            None,
            Some(vec!["⌘", "2"]),
        ),
        (
            Builtin::GitFork,
            "Branches",
            "phase-6-design-system",
            Some(("Clean", Tone::Accent)),
            None,
        ),
    ];
    for (idx, (glyph, title, sub, badge, sc)) in entries.into_iter().enumerate() {
        let mut item = ListItem::new(format!("i{idx}"), title)
            .icon(glyph)
            .subtitle(sub)
            .selected(s.list_sel == idx)
            .chevron()
            .on_press(move |k: &mut Kit, _| k.list_sel = idx);
        if let Some((b, tone)) = badge {
            item = item.badge(b, tone);
        }
        if let Some(sc) = sc {
            item = item.shortcut(sc);
        }
        list = list.item(item);
    }

    let list_card = specimen(t, "Styled list", list.build(cx)).w(380.0);

    let titlebar_card = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(
            text("Window titlebar")
                .font_size(t.text.md.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        )
        .child(
            col()
                .w_full()
                .border(1.0, c.line)
                .radius(t.radii.medium)
                .clip()
                .child(
                    WindowTitlebar::new("ds-titlebar", "Weft Workspace")
                        .subtitle("main · 0 warnings")
                        .centered(true)
                        .divider(false)
                        .leading(
                            IconButton::new("ds-tb-side", "Toggle sidebar", Builtin::Sidebar)
                                .size(ButtonSize::Small)
                                .build(cx),
                        )
                        .trailing(
                            IconButton::new("ds-tb-search", "Search", Builtin::Search)
                                .size(ButtonSize::Small)
                                .build(cx),
                        )
                        .trailing(
                            IconButton::new("ds-tb-gear", "Settings", Builtin::Settings)
                                .size(ButtonSize::Small)
                                .build(cx),
                        )
                        .build(cx),
                ),
        );

    col()
        .w_full()
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(titlebar_card)
        .child(
            wrap_row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(rings)
                .child(skeletons)
                .child(rolling)
                .child(keybinds_card)
                .child(disclosure_card)
                .child(list_card),
        )
}
