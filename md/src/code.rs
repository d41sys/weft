//! Blocks of code: a strip with the language and a copy button over the text, in the theme's
//! monospace family, coloured by kind.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Cap, Color, Cursor, El, Join, Justify, Path, Point, Rect, Role, Span,
    Theme, col, icon, path, rich, row, span, text,
};

use crate::block::CodeBlock;
use crate::highlight::Kind;
use crate::style::CodeHeader;
use crate::view::Ctx;

/// How long a copy button shows its check before the copy picture comes back, in seconds.
const COPIED_FOR: f32 = 1.5;

/// The picture of a code block's copy button: the copy glyph, which crosses over to a check
/// drawn in once it has copied, and back.
fn copy_mark<S>(t: &Theme, key: &str, done: bool) -> El<S> {
    let side = 13.0;
    let ink = t.colors.text_muted;
    let away = Transition::fade(Motion::ease(t.motion.fast))
        .scale(0.6)
        .blur(2.0);
    if done {
        let mut check = Path::new();
        check
            .move_to(Point::new(5.0, 13.0))
            .line_to(Point::new(9.0, 17.0))
            .line_to(Point::new(19.0, 7.0));
        path(check)
            .key(format!("{key}:done"))
            .view_box(Rect::new(0.0, 0.0, 24.0, 24.0))
            .size(side, side)
            .path_stroke(ink, 1.5)
            .stroke_cap(Cap::Round)
            .stroke_join(Join::Round)
            .enter(Transition::fade(Motion::ease(t.motion.normal)).draw(0.0))
            .exit(away)
    } else {
        icon(Builtin::Copy)
            .size(side)
            .color(ink)
            .el()
            .key(format!("{key}:glyph"))
            .enter(away)
            .exit(away)
    }
}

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
    let mut out = Vec::with_capacity(c.runs.len() * 2 + 1);
    let mut at = 0;
    for (kind, r) in &c.runs {
        if r.start > at {
            out.push(make(&c.text[at..r.start], Kind::Plain));
        }
        if r.end > r.start && r.end <= c.text.len() {
            out.push(make(&c.text[r.start..r.end], *kind));
        }
        at = at.max(r.end);
    }
    if at < c.text.len() {
        out.push(make(&c.text[at..], Kind::Plain));
    }
    if out.is_empty() {
        out.push(make(" ", Kind::Plain));
    }
    out
}

/// How high the copy button of a code block is, the strip across the top that holds it, and the
/// small strip over the corner, in px.
const COPY_H: f32 = 24.0;
const STRIP_H: f32 = 32.0;
const CORNER_H: f32 = 28.0;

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
    let copy_key = format!("{key}/copy");
    let copied = Rc::clone(&cx.opts.copied);
    let done = *copied.borrow() == copy_key;
    let pressed = copy_key.clone();
    let copy = row()
        .key(copy_key.clone())
        .role(Role::Button)
        .label(cx.w.copy_code.as_str())
        .h(COPY_H)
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
        .on_press_with(move |_: &mut S, a: &mut Act| {
            a.copy(source.clone());
            copied.borrow_mut().clone_from(&pressed);
            let (copied, mine) = (Rc::clone(&copied), pressed.clone());
            a.after(pressed.clone(), COPIED_FOR, move |_: &mut S, _| {
                if *copied.borrow() == mine {
                    copied.borrow_mut().clear();
                }
            });
        })
        .child(copy_mark(t, &copy_key, done))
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
                .h(STRIP_H)
                .shrink(0.0)
                .pad_xy(p.code_pad_x, 0.0)
                // The button is as far from the end as from the top and the bottom.
                .pad_end((STRIP_H - COPY_H) * 0.5)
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
                .h(CORNER_H)
                .gap(t.spacing.s3)
                .pad_xy(t.spacing.s2, 0.0)
                .pad_end((CORNER_H - COPY_H) * 0.5)
                .fill(k.strip)
                .radius(if t.radii.small > 0.0 {
                    t.radii.small + (CORNER_H - COPY_H) * 0.5
                } else {
                    0.0
                })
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
