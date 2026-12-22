//! Buttons and their states, a switch and a counter.

use weft::{
    Act, Align, Builtin, Cx, Justify, Reorder, Role, Theme, col, disclosure, disclosure_with, icon,
    move_item, row, text,
};

use super::parts::{Kind, View, button, caption, section, switch, tag};
use crate::App;

fn kinds(cx: &Cx) -> View {
    let t = cx.theme();
    let s = &t.spacing;
    let press = |s: &mut App, _: &mut Act| s.engine.count += 1;
    section(
        t,
        "Buttons",
        col()
            .gap(s.s3)
            .child(
                row()
                    .gap(s.s3)
                    .child(button(
                        cx,
                        "primary",
                        "Primary",
                        Kind::Primary,
                        false,
                        press,
                    ))
                    .child(button(
                        cx,
                        "secondary",
                        "Secondary",
                        Kind::Secondary,
                        false,
                        press,
                    ))
                    .child(button(cx, "quiet", "Quiet", Kind::Quiet, false, press)),
            )
            .child(caption(
                t,
                "Move the pointer over one for its hover fill and hold the button down for \
                 its pressed fill. Each press counts below.",
            )),
    )
}

fn disabled(cx: &Cx) -> View {
    let t = cx.theme();
    let s = &t.spacing;
    let press = |s: &mut App, _: &mut Act| s.engine.count += 1;
    section(
        t,
        "Disabled",
        col()
            .gap(s.s3)
            .child(
                row()
                    .gap(s.s3)
                    .child(button(
                        cx,
                        "primary-off",
                        "Primary",
                        Kind::Primary,
                        true,
                        press,
                    ))
                    .child(button(
                        cx,
                        "secondary-off",
                        "Secondary",
                        Kind::Secondary,
                        true,
                        press,
                    ))
                    .child(button(cx, "quiet-off", "Quiet", Kind::Quiet, true, press)),
            )
            .child(caption(
                t,
                "Dimmed. They take no pointer, no focus and no key, and have no hover fill.",
            )),
    )
}

fn focus(t: &Theme) -> View {
    section(
        t,
        "Focus",
        caption(
            t,
            "Tab moves the focus through what can take it, Shift+Tab back. The ring shows when \
             a key moved the focus, not when the pointer did. Space and Enter press.",
        ),
    )
}

fn switches(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let (on, off) = ("Notifications are on", "Notifications are off");
    section(
        t,
        "Switch",
        row()
            .gap(t.spacing.s3)
            .align(Align::Center)
            .child(switch(
                cx,
                "notify",
                if s.engine.notify { on } else { off },
                s.engine.notify,
                |s: &mut App, _: &mut Act| s.engine.notify = !s.engine.notify,
            ))
            .child(
                text(if s.engine.notify { on } else { off })
                    .key("notify-state")
                    .font_size(t.text.md.size)
                    .color(t.colors.text_body),
            ),
    )
}

fn counter(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    section(
        t,
        "Counter",
        row()
            .gap(t.spacing.s2)
            .align(Align::Center)
            .child(button(
                cx,
                "minus",
                "Less",
                Kind::Secondary,
                s.engine.count <= 0,
                |s: &mut App, _: &mut Act| s.engine.count -= 1,
            ))
            .child(
                row()
                    .w(56.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .child(
                        text(s.engine.count.to_string())
                            .key("count")
                            .role(Role::Text)
                            .font_size(t.text.xl.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    ),
            )
            .child(button(
                cx,
                "plus",
                "More",
                Kind::Primary,
                false,
                |s: &mut App, _: &mut Act| s.engine.count += 1,
            ))
            .child(row().grow(1.0).justify(Justify::End).child(button(
                cx,
                "reset",
                "Reset",
                Kind::Quiet,
                s.engine.count == 0,
                |s: &mut App, _: &mut Act| s.engine.count = 0,
            ))),
    )
}

/// A box that tells how many clicks it was given, and a disclosure.
fn clicks(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    section(
        t,
        "Clicks and disclosure",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .key("tap-area")
                    .role(Role::Button)
                    .label("Click area")
                    .focusable()
                    .h(48.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(text("Click or double-click here").color(c.text_body))
                    .on_press_with(|s: &mut App, a: &mut Act| {
                        s.engine.taps = format!("Click {}", a.clicks());
                    })
                    .on_double_click(|s: &mut App| s.engine.taps = "Double-click".into()),
            )
            .child(text(s.engine.taps.clone()).key("taps").color(c.text_muted))
            .child(disclosure(
                cx,
                "details",
                text("What is a double-click?").color(c.text_strong),
                s.engine.details,
                |s: &mut App, open| s.engine.details = open,
                caption(
                    t,
                    "Two presses close together, in the same place. The second press carries \
                     a click count of two.",
                )
                .key("details-body"),
            ))
            .child(disclosure_with(
                "more",
                // The summary is the app's own row, with its chevron on the right.
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .pad_xy(t.spacing.s3, t.spacing.s3)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(
                        col()
                            .grow(1.0)
                            .child(text("Notifications").color(c.text_strong))
                            .child(text("Their own row, chevron and spacing").color(c.text_muted)),
                    )
                    .child(
                        icon(if s.engine.more {
                            Builtin::ChevronUp
                        } else {
                            Builtin::ChevronDown
                        })
                        .size(16.0)
                        .color(c.text_muted)
                        .el(),
                    ),
                s.engine.more,
                |s: &mut App, open| s.engine.more = open,
                caption(
                    t,
                    "Pressing anywhere on the row, or Enter or Space on it, opens this.",
                )
                .key("more-body")
                .pad_edges(weft::Edges {
                    top: t.spacing.s2,
                    ..weft::Edges::default()
                }),
            )),
    )
}

/// Items that move: by dragging one onto another, or with Alt and the arrows.
fn reorder(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let order = Reorder::new("order", s.engine.order.len(), |s: &mut App, from, to| {
        move_item(&mut s.engine.order, from, to);
    });
    section(
        t,
        "Reorder",
        col()
            .gap(t.spacing.s2)
            .children(s.engine.order.iter().enumerate().map(|(i, name)| {
                order.item(
                    cx,
                    i,
                    name,
                    row()
                        .h(32.0)
                        .align(Align::Center)
                        .pad_xy(t.spacing.s3, 0.0)
                        .radius(t.radii.medium)
                        .fill(c.raised)
                        .border(1.0, c.line)
                        .child(text(name.clone()).color(c.text_body)),
                )
            }))
            .child(caption(
                t,
                "Drag an item onto another, or focus one and press Alt and an arrow.",
            )),
    )
}

pub fn buttons(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let sp = &t.spacing;
    row()
        .gap(sp.s4)
        .align(Align::Start)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(sp.s4)
                .child(kinds(cx))
                .child(disabled(cx))
                .child(focus(t))
                .child(clicks(s, cx))
                .child(reorder(s, cx)),
        )
        .child(
            col()
                .w(360.0)
                .shrink(0.0)
                .gap(sp.s4)
                .child(switches(s, cx))
                .child(counter(s, cx))
                .child(col().child(tag(
                    t,
                    "Presses on the buttons at the left add to the counter.",
                ))),
        )
}
