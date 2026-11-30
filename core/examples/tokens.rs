//! A page of the theme's tokens: swatches, type, spacing, radii and shadows. Press the
//! button to switch between light and dark.
//!
//! ```text
//! cargo run -p weft --example tokens
//! cargo run -p weft --example tokens -- --snap out.png --size 900x700 [--dark]
//! ```

use weft::{Align, Args, Color, El, Justify, Role, Scheme, Shadow, Theme, col, el, row, text};

struct Page {
    theme: Theme,
}

fn hex(c: Color) -> String {
    let [r, g, b, a] = c.to_rgba8();
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X} {:.0}%", c.a * 100.0)
    }
}

fn heading(t: &Theme, label: &str) -> El<Page> {
    text(label)
        .role(Role::Heading)
        .font_size(t.text.sm.size)
        .weight(t.text.weight.semibold)
        .color(t.colors.text_muted)
}

fn swatch(t: &Theme, name: &str, color: Color, w: f32) -> El<Page> {
    col()
        .key(format!("swatch-{name}"))
        .w(w)
        .gap(t.spacing.s1)
        .child(
            el().h(40.0)
                .radius(t.radii.medium)
                .fill(color)
                .border(1.0, t.colors.line),
        )
        .child(
            text(name)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(t.colors.text_body),
        )
        .child(
            text(hex(color))
                .font_size(t.text.xs.size)
                .color(t.colors.text_faint),
        )
}

fn swatches(t: &Theme, items: &[(&str, Color)], w: f32) -> El<Page> {
    row()
        .gap(t.spacing.s3)
        .children(items.iter().map(|(n, c)| swatch(t, n, *c, w)))
}

fn section(t: &Theme, label: &str, body: El<Page>) -> El<Page> {
    col().gap(t.spacing.s3).child(heading(t, label)).child(body)
}

fn button(t: &Theme, label: &str) -> El<Page> {
    row()
        .key("scheme")
        .role(Role::Button)
        .label(label)
        .h(36.0)
        .pad_xy(t.spacing.s4, 0.0)
        .radius(t.radii.pill)
        .fill(t.colors.accent)
        .align(Align::Center)
        .on_press(|s: &mut Page| s.theme = Theme::for_scheme(s.theme.scheme.other()))
        .child(
            text(label)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(t.colors.on_accent),
        )
}

fn type_samples(t: &Theme) -> El<Page> {
    let ty = &t.text;
    let sample = |name: &str, s: weft::TextSize, weight: u16| {
        row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(
                text(format!("{name} {}/{}", s.size, s.line))
                    .w(76.0)
                    .shrink(0.0)
                    .font_size(ty.xs.size)
                    .color(t.colors.text_faint),
            )
            .child(
                text("Quick brown fox")
                    .font_size(s.size)
                    .weight(weight)
                    .color(t.colors.text_strong),
            )
    };
    col()
        .gap(t.spacing.s2)
        .child(sample("xs", ty.xs, ty.weight.regular))
        .child(sample("sm", ty.sm, ty.weight.regular))
        .child(sample("md", ty.md, ty.weight.medium))
        .child(sample("lg", ty.lg, ty.weight.semibold))
        .child(sample("xl", ty.xl, ty.weight.bold))
}

fn spacing_ladder(t: &Theme) -> El<Page> {
    let s = &t.spacing;
    let step = |name: &str, v: f32| {
        col()
            .gap(t.spacing.s1)
            .align(Align::Start)
            .justify(Justify::End)
            .child(
                el().size(v, v)
                    .radius(t.radii.small / 2.0)
                    .fill(t.colors.accent),
            )
            .child(
                text(name)
                    .font_size(t.text.xs.size)
                    .color(t.colors.text_faint),
            )
    };
    row().gap(t.spacing.s2).align(Align::End).children([
        step("s1", s.s1),
        step("s2", s.s2),
        step("s3", s.s3),
        step("s4", s.s4),
        step("s5", s.s5),
        step("s6", s.s6),
        step("s7", s.s7),
        step("s8", s.s8),
    ])
}

fn radii(t: &Theme) -> El<Page> {
    let r = &t.radii;
    let tile = |name: &str, radius: f32| {
        col()
            .gap(t.spacing.s1)
            .align(Align::Start)
            .child(
                el().size(64.0, 36.0)
                    .radius(radius)
                    .fill(t.colors.sunken)
                    .border(1.0, t.colors.line_strong),
            )
            .child(
                text(name)
                    .font_size(t.text.xs.size)
                    .color(t.colors.text_muted),
            )
    };
    row().gap(t.spacing.s3).children([
        tile("small", r.small),
        tile("medium", r.medium),
        tile("large", r.large),
        tile("pill", r.pill),
    ])
}

fn shadows(t: &Theme) -> El<Page> {
    let tile = |name: &str, shadow: Shadow| {
        el().key(format!("shadow-{name}"))
            .size(96.0, 56.0)
            .radius(t.radii.medium)
            .fill(t.colors.overlay)
            .shadow(shadow)
            .center()
            .child(
                text(name)
                    .font_size(t.text.xs.size)
                    .color(t.colors.text_muted),
            )
    };
    row().gap(t.spacing.s5).pad(t.spacing.s2).children([
        tile("low", t.shadows.low),
        tile("mid", t.shadows.mid),
        tile("high", t.shadows.high),
    ])
}

fn view(s: &Page) -> El<Page> {
    let t = &s.theme;
    let c = &t.colors;
    let dark = t.scheme.is_dark();

    let colours = col()
        .w(452.0)
        .gap(t.spacing.s4)
        .child(section(
            t,
            "SURFACES",
            swatches(
                t,
                &[
                    ("page", c.page),
                    ("raised", c.raised),
                    ("sunken", c.sunken),
                    ("overlay", c.overlay),
                ],
                100.0,
            ),
        ))
        .child(section(
            t,
            "TEXT AND LINES",
            swatches(
                t,
                &[
                    ("strong", c.text_strong),
                    ("body", c.text_body),
                    ("muted", c.text_muted),
                    ("faint", c.text_faint),
                    ("line", c.line),
                    ("line-strong", c.line_strong),
                ],
                64.0,
            ),
        ))
        .child(section(
            t,
            "ACCENT AND MEANING",
            swatches(
                t,
                &[
                    ("accent", c.accent),
                    ("hover", c.accent_hover),
                    ("danger", c.danger),
                    ("warning", c.warning),
                    ("success", c.success),
                ],
                80.0,
            ),
        ))
        .child(section(
            t,
            "RING AND SELECTION",
            row()
                .gap(t.spacing.s3)
                .align(Align::Center)
                .child(
                    el().size(80.0, 36.0)
                        .radius(t.radii.medium)
                        .fill(c.raised)
                        .border(2.0, c.focus_ring),
                )
                .child(
                    text("Selected words")
                        .font_size(t.text.md.size)
                        .color(c.text_strong)
                        .pad_xy(t.spacing.s1, t.spacing.s1)
                        .fill(c.selection),
                ),
        ))
        .child(section(t, "RADII", radii(t)));

    let samples = col()
        .grow(1.0)
        .gap(t.spacing.s4)
        .child(
            col()
                .gap(t.spacing.s4)
                .pad(t.spacing.s4)
                .fill(c.raised)
                .border(1.0, c.line)
                .radius(t.radii.large)
                .shadow(t.shadows.low)
                .child(section(t, "TYPE", type_samples(t)))
                .child(section(t, "SPACING", spacing_ladder(t))),
        )
        .child(section(t, "SHADOWS", shadows(t)));

    el().fill(c.page)
        .pad(t.spacing.s5)
        .gap(t.spacing.s4)
        .child(
            row()
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .child(
                    col()
                        .child(
                            text("Tokens")
                                .role(Role::Heading)
                                .font_size(t.text.xl.size)
                                .weight(t.text.weight.bold)
                                .color(c.text_strong),
                        )
                        .child(
                            text(if dark {
                                "The dark theme"
                            } else {
                                "The light theme"
                            })
                            .font_size(t.text.md.size)
                            .color(c.text_muted),
                        ),
                )
                .child(button(t, if dark { "Use light" } else { "Use dark" })),
        )
        .child(row().gap(t.spacing.s6).child(colours).child(samples))
}

fn main() -> Result<(), String> {
    let args = Args::from_env()?;
    let page = Page {
        theme: Theme::for_scheme(Scheme::from_dark(args.dark)),
    };
    args.launch("weft tokens", (900.0, 700.0), page, view)
}
