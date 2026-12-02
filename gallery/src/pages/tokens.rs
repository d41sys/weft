//! The theme's colours, type, spacing, radii and shadows as swatches.

use weft::{Act, Align, Color, Cx, Role, Scheme, SchemeChoice, Theme, col, el, row, text};

use crate::Gallery;
use crate::kit::{Kind, View, button, caption, section, tag};

pub(super) fn hex(c: Color) -> String {
    let [r, g, b, a] = c.to_rgba8();
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X} {:.0}%", c.a * 100.0)
    }
}

fn swatch(t: &Theme, name: &str, color: Color, w: f32) -> View {
    col()
        .key(format!("swatch-{name}"))
        .w(w)
        .gap(2.0)
        .child(
            el().h(32.0)
                .radius(t.radii.small)
                .fill(color)
                .border(1.0, t.colors.line_strong),
        )
        .child(
            text(name)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(t.colors.text_body),
        )
        .child(tag(t, hex(color)))
}

fn swatches(t: &Theme, title: &str, items: &[(&str, Color)], w: f32) -> View {
    section(
        t,
        title,
        row()
            .gap(t.spacing.s3)
            .children(items.iter().map(|(n, c)| swatch(t, n, *c, w))),
    )
}

fn type_scale(t: &Theme) -> View {
    let ty = &t.text;
    let line = |name: &str, s: weft::TextSize| {
        row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(
                tag(t, format!("{name}  {}/{}", s.size, s.line))
                    .w(72.0)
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
        "Type",
        col()
            .gap(t.spacing.s1)
            .child(line("xs", ty.xs))
            .child(line("sm", ty.sm))
            .child(line("md", ty.md))
            .child(line("lg", ty.lg))
            .child(line("xl", ty.xl)),
    )
}

fn spacing(t: &Theme) -> View {
    let s = &t.spacing;
    let step = |name: &str, v: f32| {
        col()
            .gap(2.0)
            .align(Align::Start)
            .child(el().size(v, v).radius(2.0).fill(t.colors.accent))
            .child(tag(t, name))
    };
    section(
        t,
        "Spacing",
        row().gap(t.spacing.s3).align(Align::End).children([
            step("s1", s.s1),
            step("s2", s.s2),
            step("s3", s.s3),
            step("s4", s.s4),
            step("s5", s.s5),
            step("s6", s.s6),
            step("s7", s.s7),
        ]),
    )
}

fn radii_and_shadows(t: &Theme) -> View {
    let c = &t.colors;
    let r = &t.radii;
    let radius = |name: &str, radius: f32| {
        col()
            .gap(2.0)
            .child(
                el().size(52.0, 32.0)
                    .radius(radius)
                    .fill(c.sunken)
                    .border(1.0, c.line_strong),
            )
            .child(tag(t, name))
    };
    let shadow = |name: &str, shadow: weft::Shadow| {
        col()
            .gap(2.0)
            .child(
                el().size(52.0, 32.0)
                    .radius(t.radii.small)
                    .fill(c.raised)
                    .shadow(shadow),
            )
            .child(tag(t, name))
    };
    section(
        t,
        "Radii and shadows",
        col()
            .gap(t.spacing.s4)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(radius("small", r.small))
                    .child(radius("medium", r.medium))
                    .child(radius("large", r.large))
                    .child(radius("pill", r.pill)),
            )
            .child(
                row()
                    .gap(t.spacing.s5)
                    .pad(t.spacing.s3)
                    .fill(c.page)
                    .radius(t.radii.medium)
                    .child(shadow("low", t.shadows.low))
                    .child(shadow("mid", t.shadows.mid))
                    .child(shadow("high", t.shadows.high)),
            ),
    )
}

/// A button that asks for the other scheme, and one that goes back to the system's. The
/// app's choice holds when the system's appearance changes, until the second is pressed.
fn scheme_switch(cx: &Cx) -> View {
    let t = cx.theme();
    let (to, name) = match t.scheme {
        Scheme::Light => (Scheme::Dark, "Switch to dark"),
        Scheme::Dark => (Scheme::Light, "Switch to light"),
    };
    let c = &t.colors;
    row()
        .align(Align::Center)
        .gap(t.spacing.s4)
        .pad_xy(t.spacing.s4, t.spacing.s3)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .shadow(t.shadows.low)
        .child(
            text("Scheme")
                .role(Role::Heading)
                .font_size(t.text.md.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        )
        .child(button(
            cx,
            "scheme",
            name,
            Kind::Primary,
            false,
            move |_: &mut Gallery, a: &mut Act| a.set_scheme(to),
        ))
        .child(button(
            cx,
            "scheme-system",
            "Follow the system",
            Kind::Secondary,
            false,
            |_: &mut Gallery, a: &mut Act| a.set_scheme(SchemeChoice::System),
        ))
        .child(
            caption(
                t,
                if t.scheme.is_dark() {
                    "The theme is dark."
                } else {
                    "The theme is light."
                },
            )
            .key("scheme-state"),
        )
}

pub fn tokens(cx: &Cx) -> View {
    let t = cx.theme();
    col()
        .gap(t.spacing.s4)
        .child(scheme_switch(cx))
        .child(palette(t))
}

fn palette(t: &Theme) -> View {
    let c = &t.colors;
    row()
        .gap(t.spacing.s4)
        .align(Align::Start)
        .child(
            col()
                .gap(t.spacing.s4)
                .child(swatches(
                    t,
                    "Surfaces",
                    &[
                        ("page", c.page),
                        ("raised", c.raised),
                        ("sunken", c.sunken),
                        ("overlay", c.overlay),
                    ],
                    80.0,
                ))
                .child(swatches(
                    t,
                    "Text and lines",
                    &[
                        ("strong", c.text_strong),
                        ("body", c.text_body),
                        ("muted", c.text_muted),
                        ("faint", c.text_faint),
                        ("line", c.line),
                    ],
                    80.0,
                ))
                .child(swatches(
                    t,
                    "Accent and meaning",
                    &[
                        ("accent", c.accent),
                        ("hover", c.accent_hover),
                        ("danger", c.danger),
                        ("warning", c.warning),
                        ("success", c.success),
                    ],
                    80.0,
                )),
        )
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(t.spacing.s4)
                .role(Role::Group)
                .child(type_scale(t))
                .child(spacing(t))
                .child(radii_and_shadows(t)),
        )
}
