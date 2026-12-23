//! What the person set in the system: the accent, more contrast, less transparency, larger
//! text and a screen that shows more colour. Each section shows what the view reads of the
//! setting and what the toolkit did with it; `accent`, `contrast`, `transparency`, `text-scale`
//! and `wide-color` in a script (or the system's own settings, in a window) change them.

use weft::{Align, Color, ColorExt, Cx, Role, Theme, col, el, row, text};

use super::parts::{Kind, View, button, caption, section, tag};

fn hex(c: Color) -> String {
    let [r, g, b, _] = c.to_rgba8();
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn state(t: &Theme, key: &str, line: String) -> View {
    text(line)
        .key(key)
        .font_size(t.text.sm.size)
        .weight(t.text.weight.medium)
        .color(t.colors.text_strong)
}

fn accent(cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    section(
        t,
        "Accent",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(
                        el().key("accent-swatch")
                            .size(56.0, 32.0)
                            .radius(t.radii.small)
                            .fill(cx.accent())
                            .border(1.0, c.line_strong),
                    )
                    .child(button(cx,
                        "accent-button",
                        "Primary",
                        Kind::Primary,
                        false,
                        |_, _| {},
                    ))
                    .child(button(cx,
                        "accent-quiet",
                        "Quiet",
                        Kind::Quiet,
                        false,
                        |_, _| {},
                    )),
            )
            .child(state(
                t,
                "accent-state",
                format!("Accent {}", hex(cx.accent())),
            ))
            .child(caption(
                t,
                "The colour chosen in the system. The theme's accent follows it, with the text on it, \
                 the hover colour and the ring, until the app sets colours of its own.",
            )),
    )
}

fn contrast(cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let line = |key: &str, name: &str, ink: Color| {
        row()
            .gap(t.spacing.s3)
            .align(Align::Center)
            .child(
                text(format!("{name}, a line of text"))
                    .key(key)
                    .font_size(t.text.md.size)
                    .color(ink)
                    .w(260.0),
            )
            .child(tag(t, format!("{:.1} : 1", ink.contrast(c.raised))))
    };
    section(
        t,
        "Contrast",
        col()
            .gap(t.spacing.s2)
            .child(line("contrast-body", "Body", c.text_body))
            .child(line("contrast-muted", "Muted", c.text_muted))
            .child(line("contrast-faint", "Faint", c.text_faint))
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(
                        el().key("contrast-line")
                            .w(260.0)
                            .h(2.0)
                            .fill(c.line_strong),
                    )
                    .child(tag(t, format!("{:.1} : 1", c.line_strong.contrast(c.raised)))),
            )
            .child(state(
                t,
                "contrast-state",
                format!(
                    "Increased contrast is {}",
                    if cx.increased_contrast() { "on" } else { "off" }
                ),
            ))
            .child(caption(
                t,
                "On, text is raised to 7 : 1 against its surface, and lines to 4.5. A colour that is \
                 above that is left alone.",
            )),
    )
}

fn transparency(cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let band = |color: Color| el().w(36.0).h(96.0).fill(color);
    section(
        t,
        "Transparency",
        col()
            .gap(t.spacing.s3)
            .child(
                el().key("backdrop")
                    .size(300.0, 96.0)
                    .radius(t.radii.medium)
                    .clip()
                    .child(
                        row().size(300.0, 96.0).children(
                            [
                                c.accent,
                                c.danger,
                                c.warning,
                                c.success,
                                c.accent,
                                c.danger,
                                c.warning,
                                c.success,
                            ]
                            .map(band),
                        ),
                    )
                    .child(
                        col()
                            .key("glass")
                            .absolute()
                            .left(40.0)
                            .top(22.0)
                            .size(220.0, 52.0)
                            .radius(t.radii.medium)
                            .fill(c.raised.with_alpha(0.55))
                            .backdrop_blur(14.0)
                            .border(1.0, c.line)
                            .center()
                            .child(
                                text("Frosted glass")
                                    .font_size(t.text.md.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong),
                            ),
                    ),
            )
            .child(state(
                t,
                "transparency-state",
                format!(
                    "Reduced transparency is {}",
                    if cx.reduce_transparency() { "on" } else { "off" }
                ),
            ))
            .child(caption(
                t,
                "Reduced, a box with a material or a blur behind it takes an opaque fill. A view with \
                 a translucent fill of its own reads `Cx::reduce_transparency`.",
            )),
    )
}

fn text_size(cx: &Cx) -> View {
    let t = cx.theme();
    let line = |name: &str, s: weft::TextSize| {
        row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(
                tag(t, format!("{name}  {:.1}/{:.1}", s.size, s.line))
                    .w(120.0)
                    .shrink(0.0),
            )
            .child(
                text("Quick brown fox")
                    .font_size(s.size)
                    .color(t.colors.text_strong),
            )
    };
    section(
        t,
        "Text size",
        col()
            .gap(t.spacing.s3)
            .child(
                col()
                    .gap(t.spacing.s1)
                    .child(line("sm", t.text.sm))
                    .child(line("md", t.text.md))
                    .child(line("lg", t.text.lg)),
            )
            .child(state(
                t,
                "scale-state",
                format!(
                    "Text is {}% of the usual size",
                    (cx.text_scale() * 100.0).round()
                ),
            ))
            .child(caption(
                t,
                "Sizes of text and the height of its lines are the theme's times the scale; other \
                 lengths keep theirs.",
            )),
    )
}

/// Three colours that sRGB cannot show, each beside the nearest it can: the same on a screen of
/// sRGB, and a more vivid one on a screen of Display P3.
fn wide_colour(cx: &Cx) -> View {
    let t = cx.theme();
    let pair = |name: &str, wide: Color| {
        col()
            .gap(t.spacing.s1)
            .child(
                row()
                    .gap(t.spacing.s1)
                    .child(
                        el().key(format!("wide-{name}-srgb"))
                            .size(52.0, 44.0)
                            .radius(t.radii.small)
                            .fill(wide.clamped()),
                    )
                    .child(
                        el().key(format!("wide-{name}-p3"))
                            .size(52.0, 44.0)
                            .radius(t.radii.small)
                            .fill(wide),
                    ),
            )
            .child(tag(t, name.to_string()))
    };
    section(
        t,
        "Wide colour",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s4)
                    .child(pair("green", Color::display_p3(0.0, 0.95, 0.3, 1.0)))
                    .child(pair("red", Color::display_p3(1.0, 0.1, 0.05, 1.0)))
                    .child(pair("blue", Color::display_p3(0.1, 0.25, 1.0, 1.0))),
            )
            .child(state(
                t,
                "wide-state",
                format!(
                    "Wide colour is {}",
                    if cx.wide_color() { "on" } else { "off" }
                ),
            ))
            .child(caption(
                t,
                "Each pair is a Display P3 colour (`Color::display_p3`): the nearest sRGB has, then the \
                 colour itself, more vivid on a screen of Display P3, where the window is drawn in it.",
            )),
    )
}

pub fn settings(cx: &Cx) -> View {
    let t = cx.theme();
    row()
        .role(Role::Group)
        .gap(t.spacing.s4)
        .align(Align::Start)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(t.spacing.s4)
                .child(accent(cx))
                .child(contrast(cx))
                .child(wide_colour(cx)),
        )
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(t.spacing.s4)
                .child(transparency(cx))
                .child(text_size(cx)),
        )
}
