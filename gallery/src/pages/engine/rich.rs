//! Runs of weight, slant, colour, code and links in one paragraph; clamping, alignment and
//! mixed scripts.

use weft::{
    Align, ColorExt, Cx, TextAlign, Theme, col, inline_box, inline_image, rich, row, span, text,
    text_field, wrap_row,
};

use super::parts::{View, caption, columns, hover, input, section, section_w, tag, well};
use crate::App;

const DOCS: &str = "https://example.org/docs";
const LOG: &str = "https://example.org/changelog";

/// A paragraph at the body size in the body colour.
fn body(t: &Theme, runs: impl IntoIterator<Item = weft::Span>) -> View {
    rich(runs)
        .font_size(t.text.md.size)
        .line_height(t.text.md.line)
        .color(t.colors.text_body)
}

fn runs(t: &Theme) -> View {
    let c = &t.colors;
    let code = hover(t);
    let mark = c.warning.mix(c.raised, 0.65);
    section(
        t,
        "Runs",
        body(
            t,
            [
                span("One paragraph keeps its runs together: "),
                span("bold").weight(700).color(c.text_strong),
                span(", "),
                span("italic").italic(),
                span(", "),
                span("code")
                    .mono()
                    .size(t.text.md.size - 1.0)
                    .background(code),
                span(", "),
                span("struck").strikethrough().color(c.text_muted),
                span(", "),
                span("underlined").underline(),
                span(", "),
                span("highlighted").background(mark).color(c.text_strong),
                span(", "),
                span("larger").size(t.text.lg.size).weight(600),
                span(" and "),
                span("coloured").color(c.danger),
                span(". They wrap as one text, so a highlight that reaches the end of a line "),
                span("continues on the next line as a second box")
                    .background(code)
                    .color(c.text_strong),
                span("."),
            ],
        )
        .key("runs"),
    )
}

fn links(s: &App, t: &Theme) -> View {
    let c = &t.colors;
    let link = |label: &str, url: &str| span(label).color(c.accent).link(url);
    let pressed = match &s.engine.link {
        Some(url) => format!("Last link pressed: {url}"),
        None => "No link pressed yet.".to_string(),
    };
    section(
        t,
        "Links",
        col()
            .gap(t.spacing.s2)
            .child(
                body(
                    t,
                    [
                        span("A link is hit where its letters are, even across a line break: read the "),
                        link("long documentation page about links", DOCS),
                        span(" or the "),
                        link("changelog", LOG),
                        span(". Tab reaches each in turn; Enter follows it."),
                    ],
                )
                .key("links")
                .focus_ring(c.focus_ring)
                .on_link(|s: &mut App, _, url| s.engine.link = Some(url.to_string())),
            )
            .child(caption(t, pressed).key("link-log")),
    )
}

fn clamp(cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    // Three beside each other leave too little of the text in a narrow window.
    let narrow = crate::narrow(cx);
    let head = "Text can be cut to ";
    let tail = " and end in an ellipsis; the tree still holds all of it, so nothing is lost to a \
                tool that reads it.";
    let long = format!("{head}a number of lines{tail}");
    let at = |name: &str, el: View| {
        let part = col().gap(t.spacing.s1);
        if narrow {
            part.w_full()
        } else {
            part.grow(1.0).w(0.0)
        }
        .child(well(t).w_full().max_w(160.0).child(el))
        .child(tag(t, name))
    };
    section(
        t,
        "Clamp and wrap",
        if narrow { col() } else { row() }
            .gap(t.spacing.s2)
            .align(Align::Start)
            .child(at(
                "max_lines(2), rich",
                rich([
                    span(head),
                    span("a number of lines").weight(700),
                    span(tail),
                ])
                .key("clamp-rich")
                .font_size(t.text.sm.size)
                .color(c.text_body)
                .max_lines(2),
            ))
            .child(at(
                "max_lines(2), plain",
                text(long.clone())
                    .key("clamp-plain")
                    .font_size(t.text.sm.size)
                    .color(c.text_body)
                    .max_lines(2),
            ))
            .child(at(
                "no wrap, 1 line",
                text(long)
                    .key("nowrap")
                    .font_size(t.text.sm.size)
                    .color(c.text_body)
                    .wrap(false)
                    .max_lines(1),
            )),
    )
}

fn alignment(t: &Theme) -> View {
    let c = &t.colors;
    let at = |name: &str, align: TextAlign| {
        col().gap(t.spacing.s1).child(
            well(t).child(
                rich([
                    span("Lines sit at the "),
                    span(name).weight(700),
                    span(" of the width they are given."),
                ])
                .key(format!("align-{name}"))
                .font_size(t.text.sm.size)
                .line_height(22.0)
                .color(c.text_body)
                .text_align(align),
            ),
        )
    };
    section(
        t,
        "Alignment and line height",
        col()
            .gap(t.spacing.s2)
            .child(at("start", TextAlign::Start))
            .child(at("center", TextAlign::Center))
            .child(at("end", TextAlign::End)),
    )
}

fn mixed(t: &Theme) -> View {
    let c = &t.colors;
    let line = |key: &str, runs: Vec<weft::Span>| body(t, runs).key(key.to_string());
    section(
        t,
        "Mixed scripts",
        col()
            .gap(t.spacing.s2)
            .child(line(
                "mixed-latin",
                vec![
                    span("Latin, "),
                    span("tiếng Việt").italic().color(c.accent),
                    span(" and "),
                    span("tie\u{302}\u{301}ng Vie\u{323}\u{302}t")
                        .italic()
                        .color(c.accent),
                    span(" (the same, with marks apart)"),
                ],
            ))
            .child(line(
                "mixed-cjk",
                vec![
                    span("日本語の文章").weight(700),
                    span(", 中文, "),
                    span("한국어").color(c.success),
                    span(", and العربية"),
                ],
            ))
            .child(line(
                "mixed-emoji",
                vec![
                    span("Emoji stay in colour: "),
                    span("😀 🚀 👍🏽 🇻🇳"),
                    span(" next to "),
                    span("monospace 🦀").mono().background(hover(t)),
                ],
            )),
    )
}

/// Lines of the scripts whose letters carry marks above and below: each is one paragraph, and the
/// same text in either engine is the same clusters (the marks of a letter are drawn on it, never
/// beside it, and never cut off by the line).
const DIACRITICS: [(&str, &str, &str); 6] = [
    (
        "diac-vi",
        "Vietnamese, marks together",
        "Tiếng Việt: Ẳ Ế Ể Ễ Ệ Ặ Ậ Ỗ Ử Ự Ỹ, Đ đ",
    ),
    (
        "diac-vi-apart",
        "Vietnamese, marks apart (the same letters)",
        "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t: A\u{323}\u{306} E\u{302}\u{301} E\u{302}\u{309} O\u{302}\u{303} U\u{31b}\u{323}",
    ),
    ("diac-th", "Thai", "ก้ำ ผู้ ปี่ ภาษาไทย ที่นี่ เก๋ไก๋"),
    ("diac-hi", "Devanagari", "हिन्दी कर्मा क्षत्रिय श्रीमान् दुर्गा"),
    (
        "diac-ar",
        "Arabic with its vowel marks",
        "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ",
    ),
    ("diac-he", "Hebrew with points", "שָׁלוֹם עוֹלָם בְּרֵאשִׁית"),
];

/// Letters with marks stacked over them: on one line, in a box exactly a line high that cuts
/// what is outside it, and in a field whose caret moves a letter and its marks at a time.
fn diacritics(s: &App, t: &Theme) -> View {
    let c = &t.colors;
    let line = |(key, label, sample): &(&str, &str, &str)| {
        col()
            .gap(2.0)
            .child(tag(t, *label))
            .child(body(t, [span(*sample)]).key(key.to_string()))
    };
    section(
        t,
        "Diacritics",
        col()
            .gap(t.spacing.s2)
            .child(caption(
                t,
                "Marks stacked on a letter keep to it: Vietnamese with its marks together or apart is the same picture, a caret or a delete takes a letter with all its marks, and at the theme's line height the marks of a capital stay inside a box that clips to one line.",
            ))
            .children(DIACRITICS.iter().map(line))
            .child(tag(t, "In a box one line high that clips"))
            .child(
                col()
                    .key("diac-clip")
                    .h(t.text.md.line)
                    .clip()
                    .fill(c.raised)
                    .child(body(t, [span("ẾỂỄỆẶẬ Ếng Ệ Ỹ")])),
            )
            .child(tag(t, "text_field"))
            .child(input(
                t,
                text_field("diac-field")
                    .value(&s.engine.marks_field)
                    .on_change(|s: &mut App, _, v| s.engine.marks_field = v.to_string()),
            )),
    )
}

/// The time of a message, as a chat shows it at the end of the last line.
fn stamp(t: &Theme, time: &str) -> View {
    text(time)
        .font_size(t.text.xs.size)
        .color(t.colors.text_faint)
        .margin_start(t.spacing.s2)
}

/// An element at the end of a paragraph, and boxes and pictures in a line.
fn ends(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let message = "Sent it this morning, so it should be there by now.";
    let at = |name: &str, w: f32, el: View| {
        col()
            .gap(t.spacing.s1)
            .child(well(t).w(w).child(el))
            .child(tag(t, name))
    };
    let said = |key: &str, w: f32, time: &str| {
        let w = section_w(cx, w);
        at(
            &format!("trailing, {w:.0} px"),
            w,
            text(message)
                .key(key)
                .font_size(t.text.md.size)
                .color(c.text_body)
                .trailing(stamp(t, time)),
        )
    };
    section(
        t,
        "At the end of a paragraph",
        col()
            .gap(t.spacing.s3)
            .child(
                wrap_row()
                    .gap(t.spacing.s2)
                    .line_gap(t.spacing.s2)
                    .align(Align::Start)
                    .child(said("end-fits", 440.0, "9:41"))
                    .child(said("end-wraps", 380.0, "9:41"))
                    .child(at(
                        "max_lines(2)",
                        180.0,
                        text(format!("{message} {message}"))
                            .key("end-clamped")
                            .font_size(t.text.md.size)
                            .color(c.text_body)
                            .max_lines(2)
                            .trailing(stamp(t, "9:41")),
                    )),
            )
            .child(at(
                "inline box, picture and a run kept on one line",
                section_w(cx, 480.0),
                body(
                    t,
                    [
                        span("Assigned to "),
                        inline_box(52.0, 18.0)
                            .background(c.accent.with_alpha(0.25))
                            .color(c.accent),
                        span(" with the "),
                        inline_image(&s.engine.swatch, 16.0, 16.0),
                        span(" colour, due "),
                        span("Friday 14 March, 17:30").nowrap().weight(600),
                        span(", and a long sentence after it so that the line breaks somewhere."),
                    ],
                )
                .key("end-inline"),
            )),
    )
}

pub fn rich_text(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    columns(
        cx,
        col()
            .w(0.0)
            .grow(1.0)
            .gap(t.spacing.s4)
            .child(runs(t))
            .child(links(s, t))
            .child(clamp(cx))
            .child(ends(s, cx))
            .child(diacritics(s, t)),
        col()
            .w(300.0)
            .shrink(0.0)
            .gap(t.spacing.s4)
            .child(alignment(t))
            .child(mixed(t)),
    )
}
