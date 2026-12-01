//! Sizes, weights, wrapping and colours from the type tokens.

use weft::{Align, Family, Theme, col, rich, row, span, text};

use crate::kit::{View, caption, section, tag, well};

const SAMPLE: &str = "The quick brown fox jumps";

fn sizes(t: &Theme) -> View {
    let ty = &t.text;
    let line = |name: &str, s: weft::TextSize, weight: u16| {
        row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(
                tag(t, format!("{name}  {}/{}", s.size, s.line))
                    .w(78.0)
                    .shrink(0.0),
            )
            .child(
                text(SAMPLE)
                    .font_size(s.size)
                    .weight(weight)
                    .color(t.colors.text_strong),
            )
    };
    section(
        t,
        "Sizes",
        col()
            .gap(t.spacing.s2)
            .child(line("xs", ty.xs, ty.weight.regular))
            .child(line("sm", ty.sm, ty.weight.regular))
            .child(line("md", ty.md, ty.weight.regular))
            .child(line("lg", ty.lg, ty.weight.semibold))
            .child(line("xl", ty.xl, ty.weight.bold)),
    )
}

fn weights(t: &Theme) -> View {
    let w = &t.text.weight;
    let item = |name: &str, weight: u16| {
        col()
            .gap(2.0)
            .child(
                text("Aa Gg")
                    .font_size(t.text.xl.size)
                    .weight(weight)
                    .color(t.colors.text_strong),
            )
            .child(tag(t, format!("{name} {weight}")))
    };
    section(
        t,
        "Weights",
        row()
            .gap(t.spacing.s5)
            .child(item("regular", w.regular))
            .child(item("medium", w.medium))
            .child(item("semibold", w.semibold))
            .child(item("bold", w.bold)),
    )
}

fn wrapping(t: &Theme) -> View {
    let para = "Text wraps to the width it is given. Layout asks for the height that width needs, \
                so a paragraph never runs past its box and a narrower box only gets taller.";
    let at = |w: f32| {
        col()
            .gap(t.spacing.s1)
            .child(
                well(t).key(format!("wrap-{w}")).w(w).child(
                    text(para)
                        .font_size(t.text.sm.size)
                        .color(t.colors.text_body),
                ),
            )
            .child(tag(t, format!("{w} px wide")))
    };
    section(
        t,
        "Wrapping",
        row()
            .gap(t.spacing.s3)
            .align(Align::Start)
            .child(at(220.0))
            .child(at(150.0)),
    )
}

fn colours(t: &Theme) -> View {
    let c = &t.colors;
    let item = |name: &str, color: weft::Color| {
        row()
            .gap(t.spacing.s3)
            .align(Align::Center)
            .child(tag(t, name).w(78.0).shrink(0.0))
            .child(
                text("Words in this colour")
                    .font_size(t.text.md.size)
                    .color(color),
            )
    };
    section(
        t,
        "Colours",
        col()
            .gap(t.spacing.s2)
            .child(item("strong", c.text_strong))
            .child(item("body", c.text_body))
            .child(item("muted", c.text_muted))
            .child(item("faint", c.text_faint))
            .child(item("accent", c.accent))
            .child(item("danger", c.danger))
            .child(item("warning", c.warning))
            .child(item("success", c.success))
            .child(caption(t, "Muted and faint are for what can be skipped.")),
    )
}

/// Room added after each letter: wide for small capitals, narrow for a large heading.
fn tracking(t: &Theme) -> View {
    let c = &t.colors;
    let label = |key: &str, px: f32| {
        row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(tag(t, format!("{px:+}")).w(34.0).shrink(0.0))
            .child(
                text("SECTION LABEL")
                    .key(key)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .letter_spacing(px)
                    .color(c.text_muted),
            )
    };
    section(
        t,
        "Letter spacing",
        col()
            .gap(t.spacing.s2)
            .child(label("track-0", 0.0))
            .child(label("track-1", 1.0))
            .child(label("track-2", 2.0))
            .child(
                text("Tight heading")
                    .key("track-tight")
                    .font_size(t.text.xl.size)
                    .weight(t.text.weight.bold)
                    .letter_spacing(-0.8)
                    .color(c.text_strong),
            )
            .child(caption(
                t,
                "letter_spacing(px) on a text, or on one run of a rich text.",
            )),
    )
}

/// The theme's serif family, for a text or a run.
fn serif(t: &Theme) -> View {
    let c = &t.colors;
    section(
        t,
        "Serif",
        col()
            .gap(t.spacing.s2)
            .child(
                text("Aa Gg Rr")
                    .key("serif-sample")
                    .family(Family::Serif)
                    .font_size(t.text.xl.size + 8.0)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                rich([
                    span("A run in the "),
                    span("serif family").serif().weight(600),
                    span(" inside a line of the text family."),
                ])
                .font_size(t.text.sm.size)
                .color(c.text_body),
            )
            .child(caption(
                t,
                "Family::Serif is the theme's family_serif: the system's.",
            )),
    )
}

pub fn typography(t: &Theme) -> View {
    row()
        .gap(t.spacing.s4)
        .align(Align::Start)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(t.spacing.s4)
                .child(sizes(t))
                .child(weights(t))
                .child(wrapping(t)),
        )
        .child(
            col()
                .w(300.0)
                .shrink(0.0)
                .gap(t.spacing.s4)
                .child(colours(t))
                .child(tracking(t))
                .child(serif(t)),
        )
}
