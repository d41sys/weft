//! Wrapping, letter spacing, the serif family, font features and the lines under and through.

use weft::{Align, Cx, Family, Line, Theme, col, rich, row, span, text};

use super::parts::{View, caption, columns, samples, section, tag, well};

fn wrapping(cx: &Cx) -> View {
    let t = cx.theme();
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
        samples(cx)
            .gap(t.spacing.s3)
            .align(Align::Start)
            .child(at(220.0))
            .child(at(150.0)),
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

/// OpenType features: figures that line up, ligatures, small capitals and a stylistic set. A
/// font that has not a feature draws as it did.
fn features(cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let size = t.text.md.size;
    let numbers = |key: &str, tabular: bool| {
        let mut e = col().key(key).gap(t.spacing.s1).align(Align::End);
        for n in ["1,111.11", "9,090.90", "100.00"] {
            let line = text(n).font_size(size).color(c.text_body).shrink(0.0);
            e = e.child(if tabular { line.tabular_nums() } else { line });
        }
        e
    };
    let column = |name: &str, e: View| {
        col()
            .gap(t.spacing.s1)
            .align(Align::Start)
            .child(e)
            .child(tag(t, name))
    };
    let serif = |key: &str, e: weft::El<crate::App>| {
        e.key(key)
            .family(Family::Serif)
            .font_size(size + 2.0)
            .color(c.text_strong)
            .shrink(0.0)
    };
    section(
        t,
        "Font features",
        col()
            .gap(t.spacing.s3)
            .child(
                samples(cx)
                    .gap(t.spacing.s6)
                    .line_gap(t.spacing.s3)
                    .child(column("proportional", numbers("feat-prop", false)))
                    .child(column("tabular_nums", numbers("feat-tab", true))),
            )
            .child(
                samples(cx)
                    .gap(t.spacing.s6)
                    .line_gap(t.spacing.s3)
                    .child(column(
                        "small_caps",
                        serif("feat-small", text("Small Capitals").small_caps()),
                    ))
                    .child(column(
                        "stylistic_set(1)",
                        text("6 9 4 0 1")
                            .key("feat-set")
                            .font_size(size + 2.0)
                            .color(c.text_strong)
                            .stylistic_set(1)
                            .shrink(0.0),
                    ))
                    .child(column(
                        "in one run of a rich text",
                        rich([
                            span("Total "),
                            span("1,111.11").tabular_nums().weight(600),
                            span(" of "),
                            span("fifty").no_ligatures().serif(),
                        ])
                        .key("feat-run")
                        .font_size(size)
                        .color(c.text_body),
                    )),
            )
            .child(caption(
                t,
                "tabular_nums, small_caps, no_ligatures, discretionary_ligatures and stylistic_set(n) on a \
                 text, or on one run: both text engines ask the font for them, and a face without \
                 the feature draws what it always did.",
            )),
    )
}

/// The styles of underline and strikethrough, with a colour and a thickness of their own.
fn lines(cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let sample = |key: &str, line: Line, name: &str| {
        rich([span(name).underline_with(line)])
            .key(key)
            .font_size(t.text.md.size)
            .color(c.text_strong)
            .shrink(0.0)
    };
    section(
        t,
        "Lines under and through",
        col()
            .gap(t.spacing.s2)
            .child(
                samples(cx)
                    .gap(t.spacing.s4)
                    .line_gap(t.spacing.s1)
                    .child(sample("line-solid", Line::solid(), "solid"))
                    .child(sample("line-double", Line::double(), "double"))
                    .child(sample("line-dotted", Line::dotted(), "dotted"))
                    .child(sample("line-dashed", Line::dashed(), "dashed"))
                    .child(sample("line-wavy", Line::wavy(), "wavy")),
            )
            .child(
                rich([
                    span("A wavy red "),
                    span("mistake").underline_with(Line::wavy().color(c.danger)),
                    span(", a thick "),
                    span("dotted").underline_with(Line::dotted().color(c.accent).thickness(3.0)),
                    span(" one, a "),
                    span("dashed").strikethrough_with(Line::dashed()),
                    span(" strike and a "),
                    span("double").strikethrough_with(Line::double().color(c.warning)),
                    span(" one."),
                ])
                .key("line-mixed")
                .font_size(t.text.sm.size)
                .color(c.text_body),
            )
            .child(caption(
                t,
                "underline_with(Line) and strikethrough_with(Line): a style (solid, double, \
                 dotted, dashed, wavy), a colour and a thickness. A wavy line is a stroked path.",
            )),
    )
}

pub fn typography(cx: &Cx) -> View {
    let t = cx.theme();
    columns(
        cx,
        col()
            .w(0.0)
            .grow(1.0)
            .gap(t.spacing.s4)
            .child(wrapping(cx))
            .child(features(cx)),
        col()
            .w(300.0)
            .shrink(0.0)
            .gap(t.spacing.s4)
            .child(tracking(t))
            .child(serif(t))
            .child(lines(cx)),
    )
}
