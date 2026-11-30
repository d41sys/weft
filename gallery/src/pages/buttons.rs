//! Buttons and their states, a switch and a counter.

use weft::{Act, Align, Justify, Role, Theme, col, row, text};

use crate::Gallery;
use crate::kit::{Kind, View, button, caption, section, switch, tag};

fn kinds(t: &Theme) -> View {
    let s = &t.spacing;
    let press = |s: &mut Gallery, _: &mut Act| s.count += 1;
    section(
        t,
        "Buttons",
        col()
            .gap(s.s3)
            .child(
                row()
                    .gap(s.s3)
                    .child(button(t, "primary", "Primary", Kind::Primary, false, press))
                    .child(button(
                        t,
                        "secondary",
                        "Secondary",
                        Kind::Secondary,
                        false,
                        press,
                    ))
                    .child(button(t, "quiet", "Quiet", Kind::Quiet, false, press)),
            )
            .child(caption(
                t,
                "Move the pointer over one for its hover fill and hold the button down for \
                 its pressed fill. Each press counts below.",
            )),
    )
}

fn disabled(t: &Theme) -> View {
    let s = &t.spacing;
    let press = |s: &mut Gallery, _: &mut Act| s.count += 1;
    section(
        t,
        "Disabled",
        col()
            .gap(s.s3)
            .child(
                row()
                    .gap(s.s3)
                    .child(button(
                        t,
                        "primary-off",
                        "Primary",
                        Kind::Primary,
                        true,
                        press,
                    ))
                    .child(button(
                        t,
                        "secondary-off",
                        "Secondary",
                        Kind::Secondary,
                        true,
                        press,
                    ))
                    .child(button(t, "quiet-off", "Quiet", Kind::Quiet, true, press)),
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

fn switches(s: &Gallery, t: &Theme) -> View {
    let (on, off) = ("Notifications are on", "Notifications are off");
    section(
        t,
        "Switch",
        row()
            .gap(t.spacing.s3)
            .align(Align::Center)
            .child(switch(
                t,
                "notify",
                if s.notify { on } else { off },
                s.notify,
                |s: &mut Gallery, _: &mut Act| s.notify = !s.notify,
            ))
            .child(
                text(if s.notify { on } else { off })
                    .key("notify-state")
                    .font_size(t.text.md.size)
                    .color(t.colors.text_body),
            ),
    )
}

fn counter(s: &Gallery, t: &Theme) -> View {
    let c = &t.colors;
    section(
        t,
        "Counter",
        row()
            .gap(t.spacing.s2)
            .align(Align::Center)
            .child(button(
                t,
                "minus",
                "Less",
                Kind::Secondary,
                s.count <= 0,
                |s: &mut Gallery, _: &mut Act| s.count -= 1,
            ))
            .child(
                row()
                    .w(56.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .child(
                        text(s.count.to_string())
                            .key("count")
                            .role(Role::Text)
                            .font_size(t.text.xl.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    ),
            )
            .child(button(
                t,
                "plus",
                "More",
                Kind::Primary,
                false,
                |s: &mut Gallery, _: &mut Act| s.count += 1,
            ))
            .child(row().grow(1.0).justify(Justify::End).child(button(
                t,
                "reset",
                "Reset",
                Kind::Quiet,
                s.count == 0,
                |s: &mut Gallery, _: &mut Act| s.count = 0,
            ))),
    )
}

pub fn buttons(s: &Gallery, t: &Theme) -> View {
    let sp = &t.spacing;
    row()
        .gap(sp.s4)
        .align(Align::Start)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(sp.s4)
                .child(kinds(t))
                .child(disabled(t))
                .child(focus(t)),
        )
        .child(
            col()
                .w(360.0)
                .shrink(0.0)
                .gap(sp.s4)
                .child(switches(s, t))
                .child(counter(s, t))
                .child(col().child(tag(
                    t,
                    "Presses on the buttons at the left add to the counter.",
                ))),
        )
}
