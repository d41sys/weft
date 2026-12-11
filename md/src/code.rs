//! Blocks of code: a strip with the language and a copy button over the text, in the theme's
//! monospace family, coloured by kind.

use weft::motion::Motion;
use weft::{
    Act, Align, Builtin, Color, Cursor, El, Justify, Role, Span, col, icon, rich, row, span, text,
};

use crate::block::CodeBlock;
use crate::highlight::Kind;
use crate::style::CodeHeader;
use crate::view::Ctx;

/// The spans of a block's text: each coloured run, and the plain text between.
fn spans(c: &CodeBlock, t: &weft::Theme) -> Vec<Span> {
    let k = &t.code;
    let colour = |kind: Kind| -> Color { kind.color(t) };
    let make = |text: &str, kind: Kind| -> Span {
        let mut s = span(text).mono().color(colour(kind));
        match kind {
            Kind::Added => s = s.background(k.added.with_alpha(0.14)),
            Kind::Removed => s = s.background(k.removed.with_alpha(0.14)),
            _ => {}
        }
        s
    };
    let len = c.text.len();
    let mut out = Vec::with_capacity(c.runs.len() * 2 + 1);
    let mut at = 0;
    for (kind, r) in &c.runs {
        let start = r.start.max(at).min(len);
        let end = r.end.min(len);
        if start >= end
            || !c.text.is_char_boundary(at)
            || !c.text.is_char_boundary(start)
            || !c.text.is_char_boundary(end)
        {
            continue;
        }
        if start > at {
            out.push(make(&c.text[at..start], Kind::Plain));
        }
        out.push(make(&c.text[start..end], *kind));
        at = end;
    }
    if at < len && c.text.is_char_boundary(at) {
        out.push(make(&c.text[at..], Kind::Plain));
    }
    if out.is_empty() {
        out.push(make(" ", Kind::Plain));
    }
    out
}

pub(crate) fn code_block<S: 'static>(c: &CodeBlock, key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let k = &t.code;
    let p = &t.prose;
    let line = t.text.sm.line + 2.0;
    let label = if c.label.is_empty() {
        cx.w.code.as_str()
    } else {
        c.label.as_str()
    };
    let source = c.text.clone();
    let copy = row()
        .key(format!("{key}/copy"))
        .role(Role::Button)
        .label(cx.w.copy_code.as_str())
        .h(24.0)
        .shrink(0.0)
        .gap(t.spacing.s1)
        .pad_xy(t.spacing.s2, 0.0)
        .radius(t.radii.small)
        .hover_fill(t.colors.line)
        .pressed_fill(t.colors.line_strong)
        .animate(Motion::ease(t.motion.fast))
        .cursor(Cursor::Pointer)
        .align(Align::Center)
        .focusable()
        .focus_ring(t.colors.focus_ring)
        .on_press_with(move |_: &mut S, a: &mut Act| a.copy(source.clone()))
        .child(
            icon(Builtin::Copy)
                .size(13.0)
                .color(t.colors.text_muted)
                .el::<S>(),
        )
        .child(
            text(cx.w.copy.as_str())
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(t.colors.text_muted),
        );
    let label = text(label)
        .key(format!("{key}/label"))
        .font_size(t.text.xs.size)
        .weight(t.text.weight.medium)
        .color(t.colors.text_muted);
    let strip = match cx.opts.style.code_header {
        CodeHeader::Never => None,
        CodeHeader::Always => Some(
            row()
                .key(format!("{key}/strip"))
                .unselectable()
                .h(32.0)
                .shrink(0.0)
                .pad_xy(p.code_pad_x, 0.0)
                .fill(k.strip)
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .child(label)
                .child(copy),
        ),
        // A small strip over the corner, there while the block is being looked at.
        CodeHeader::Hover => Some(
            row()
                .key(format!("{key}/strip"))
                .unselectable()
                .absolute()
                .top(t.spacing.s2)
                .end(t.spacing.s2)
                .h(28.0)
                .gap(t.spacing.s3)
                .pad_xy(t.spacing.s2, 0.0)
                .fill(k.strip)
                .radius(t.radii.small)
                .align(Align::Center)
                .show_on_hover()
                .animate(Motion::ease(t.motion.fast))
                .child(label)
                .child(copy),
        ),
    };
    let mut body = rich(spans(c, t))
        .key(format!("{key}/code"))
        .font_size(t.text.sm.size)
        .line_height(line)
        .color(k.plain);
    if !cx.opts.wrap_code {
        // A line that is not wrapped is as wide as it is, not as wide as the block: the
        // block scrolls to the rest of it.
        body = body.wrap(false);
    }
    // The block scrolls along x when its lines do not wrap, and along y when it is taller than
    // the height it was given.
    let mut body = col()
        .key(format!("{key}/body"))
        .pad_xy(p.code_pad_x, p.code_pad_y)
        .child(body);
    if let Some(max) = cx
        .opts
        .code_max_height
        .filter(|m| m.is_finite() && *m > 0.0)
    {
        let lines = c.text.split('\n').count().max(1) as f32;
        if lines * line + 2.0 * p.code_pad_y > max {
            body = body.h(max).scroll_y();
        }
    }
    if !cx.opts.wrap_code {
        // Lines that are not wrapped take the width they have, so that there is something to
        // scroll to: with the lines stretched to the block, the end of a long one would be cut.
        body = body.scroll_x().align(Align::Start);
    }
    let mut block = col().key(key).fill(k.surface).radius(t.radii.medium).clip();
    if cx.opts.style.code_border {
        block = block.border(1.0, t.colors.line);
    }
    match (strip, cx.opts.style.code_header) {
        (Some(strip), CodeHeader::Always) => block.child(strip).child(body),
        // Over the corner: after the code, so that it is drawn on top.
        (Some(strip), _) => block.child(body).child(strip),
        (None, _) => block.child(body),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str, t: &weft::Theme) -> Span {
        span(text).mono().color(Kind::Plain.color(t))
    }

    fn coloured(text: &str, kind: Kind, t: &weft::Theme) -> Span {
        span(text).mono().color(kind.color(t))
    }

    #[test]
    fn spans_handles_out_of_bounds_overlapping_reversed_and_mid_utf8_runs() {
        let t = weft::Theme::light();

        // Out-of-bounds runs must not panic and must preserve full text.
        let oob = CodeBlock {
            label: String::new(),
            lang: None,
            text: "let x = 1;".to_string(),
            runs: vec![(Kind::Keyword, 100..200), (Kind::Number, 4..500)],
        };
        assert_eq!(
            spans(&oob, &t),
            vec![plain("let ", &t), coloured("x = 1;", Kind::Number, &t)]
        );

        // Overlapping and subsumed runs must not duplicate text.
        let overlap = CodeBlock {
            label: String::new(),
            lang: None,
            text: "abcdef".to_string(),
            runs: vec![
                (Kind::Keyword, 0..4),
                (Kind::Number, 1..3),
                (Kind::String, 2..6),
            ],
        };
        assert_eq!(
            spans(&overlap, &t),
            vec![
                coloured("abcd", Kind::Keyword, &t),
                coloured("ef", Kind::String, &t),
            ]
        );

        // Reversed range must not duplicate text.
        let reversed = CodeBlock {
            label: String::new(),
            lang: None,
            text: "abcdef".to_string(),
            runs: vec![(Kind::Keyword, std::ops::Range { start: 5, end: 2 })],
        };
        assert_eq!(spans(&reversed, &t), vec![plain("abcdef", &t)]);

        // Mid-UTF-8 byte offsets ("é" occupies bytes 0..2) must not panic.
        let utf8 = CodeBlock {
            label: String::new(),
            lang: None,
            text: "é = 1".to_string(),
            runs: vec![(Kind::Keyword, 1..5), (Kind::Number, 0..1)],
        };
        assert_eq!(spans(&utf8, &t), vec![plain("é = 1", &t)]);
    }
}
