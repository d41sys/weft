//! Blocks to elements. Every look comes from the theme: the spacing between blocks, the size of
//! a heading, the bar of a quote, the marks of a list, the surface of code.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, CopySep, El, Role, Span, TextAlign, Theme, col, el, icon, rich, row, span,
    text,
};

use crate::block::{BOLD, Block, CODE, IMAGE, ITALIC, Item, Run, STRIKE};
use crate::style::{MdStyle, Quote};
use crate::{code, table};

/// What a message's options say, shared by every block of it.
pub(crate) struct Opts<S> {
    /// The key the message's elements are named after.
    pub key: String,
    pub on_link: Option<Rc<dyn Fn(&mut S, &mut Act, &str)>>,
    pub wrap_code: bool,
    pub code_max_height: Option<f32>,
    pub style: MdStyle,
}

impl<S> Clone for Opts<S> {
    fn clone(&self) -> Self {
        Opts {
            key: self.key.clone(),
            on_link: self.on_link.clone(),
            wrap_code: self.wrap_code,
            code_max_height: self.code_max_height,
            style: self.style,
        }
    }
}

/// What is needed to make elements from a block.
pub(crate) struct Ctx<'a, S> {
    pub t: &'a Theme,
    pub opts: &'a Opts<S>,
    /// The colour of running text here: the body's, or a quote's.
    pub ink: weft::Color,
    /// Containers around this block.
    pub depth: usize,
}

impl<'a, S> Ctx<'a, S> {
    pub fn new(t: &'a Theme, opts: &'a Opts<S>) -> Ctx<'a, S> {
        Ctx {
            t,
            opts,
            ink: t.colors.text_body,
            depth: 0,
        }
    }

    fn nested(&self, ink: weft::Color) -> Ctx<'a, S> {
        Ctx {
            t: self.t,
            opts: self.opts,
            ink,
            depth: self.depth + 1,
        }
    }
}

/// The spans of some runs at a text size.
pub(crate) fn spans<S>(runs: &[Run], size: f32, cx: &Ctx<S>) -> Vec<Span> {
    let t = cx.t;
    runs.iter()
        .map(|r| {
            let mut s = span(r.text.as_str());
            if r.flags & BOLD != 0 {
                s = s.weight(t.text.weight.bold);
            }
            if r.flags & ITALIC != 0 {
                s = s.italic();
            }
            if r.flags & STRIKE != 0 {
                s = s.strikethrough();
            }
            if r.flags & CODE != 0 {
                s = s
                    .mono()
                    .size(size - 1.0)
                    .color(t.code.plain)
                    .background(t.code.surface);
            }
            if r.flags & IMAGE != 0 {
                s = s.color(t.colors.text_muted).background(t.colors.sunken);
            }
            if let Some(url) = &r.link {
                s = s.color(t.colors.accent).underline().link(url.as_ref());
            }
            s
        })
        .collect()
}

fn has_link(runs: &[Run]) -> bool {
    runs.iter().any(|r| r.link.is_some())
}

/// A paragraph of runs. A link in it is followed through the message's `on_link`.
pub(crate) fn runs_el<S: 'static>(
    runs: &[Run],
    size: f32,
    line: f32,
    cx: &Ctx<S>,
    key: String,
) -> El<S> {
    let mut e = rich(spans(runs, size, cx))
        .key(key)
        .font_size(size)
        .line_height(line)
        .color(cx.ink);
    if has_link(runs)
        && let Some(h) = &cx.opts.on_link
    {
        let h = Rc::clone(h);
        e = e.on_link(move |s: &mut S, a: &mut Act, url: &str| h(s, a, url));
    }
    e
}

/// The text of a table's cell or a code block's label in the theme's small type.
pub(crate) fn align_of(a: crate::block::Align) -> TextAlign {
    match a {
        crate::block::Align::Start => TextAlign::Start,
        crate::block::Align::Center => TextAlign::Center,
        crate::block::Align::End => TextAlign::End,
    }
}

/// The element a block is, named `key`.
pub(crate) fn block<S: 'static>(b: &Block, key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let p = &t.prose;
    match b {
        Block::Para(runs) => runs_el(runs, t.text.md.size, t.text.md.line, cx, key),
        Block::Heading(level, runs) => {
            let h = match level {
                1 => p.h1,
                2 => p.h2,
                3 => p.h3,
                4 => p.h4,
                5 => p.h5,
                _ => p.h6,
            };
            let ink = if *level >= 6 {
                t.colors.text_muted
            } else {
                t.colors.text_strong
            };
            let c = Ctx { ink, ..*cx };
            runs_el(runs, h.size, h.line, &c, key)
                .role(Role::Heading)
                .weight(p.heading_weight)
        }
        Block::Quote(blocks) => match cx.opts.style.quote {
            Quote::Bar => {
                let inner = cx.nested(t.colors.text_muted);
                row()
                    .key(key.clone())
                    .gap(p.quote_pad)
                    .child(
                        el().key(format!("{key}/bar"))
                            .w(p.quote_bar)
                            .shrink(0.0)
                            .radius(p.quote_bar / 2.0)
                            .fill(t.colors.line_strong),
                    )
                    .child(
                        stack(blocks, &key, &inner, p.gap, None)
                            .key(format!("{key}/body"))
                            .w(0.0)
                            .grow(1.0),
                    )
            }
            Quote::Soft => {
                // A panel with the text in its own colour: the tint is what sets it apart.
                let inner = cx.nested(cx.ink);
                row()
                    .key(key.clone())
                    .fill(t.colors.sunken)
                    .radius(t.radii.medium)
                    .pad(p.quote_pad)
                    .child(
                        stack(blocks, &key, &inner, p.gap, None)
                            .key(format!("{key}/body"))
                            .w(0.0)
                            .grow(1.0),
                    )
            }
        },
        Block::List {
            start,
            tight,
            items,
        } => list(*start, *tight, items, key, cx),
        Block::Code(c) => code::code_block(c, key, cx),
        Block::Table(tb) => table::table(tb, key, cx),
        Block::Rule => el().key(key).h(1.0).shrink(0.0).fill(t.colors.line),
        Block::Html(h) => rich([span(h.as_str()).mono()])
            .key(key)
            .font_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .color(t.colors.text_muted),
    }
}

/// Blocks one under the other, named `<key>/<n>`. With `after`, a copy puts that between them.
fn stack<S: 'static>(
    blocks: &[Block],
    key: &str,
    cx: &Ctx<S>,
    gap: f32,
    after: Option<CopySep>,
) -> El<S> {
    col()
        .gap(gap)
        .children(blocks.iter().enumerate().map(|(i, b)| {
            let e = block(b, format!("{key}/{i}"), cx);
            match after {
                Some(sep) => e.copy_after(sep),
                None => e,
            }
        }))
}

fn list<S: 'static>(
    start: Option<u64>,
    tight: bool,
    items: &[Item],
    key: String,
    cx: &Ctx<S>,
) -> El<S> {
    let t = cx.t;
    let p = &t.prose;
    let gap = if tight { p.gap_tight } else { p.gap };
    let last = start.unwrap_or(1) + items.len().saturating_sub(1) as u64;
    let digits = last.to_string().len() as f32;
    let width = if start.is_some() {
        p.marker_w + 8.0 * (digits - 1.0).max(0.0)
    } else {
        p.marker_w
    };
    let inner = cx.nested(cx.ink);
    let rows = items.iter().enumerate().map(|(i, item)| {
        let ik = format!("{key}/i{i}");
        let mark = match (item.task, start) {
            (Some(done), _) => task_box(done, format!("{ik}/m"), cx),
            (None, Some(n)) => text(format!("{}.", n + i as u64))
                .key(format!("{ik}/m"))
                .font_size(t.text.md.size)
                .line_height(t.text.md.line)
                .color(t.colors.text_muted)
                .text_align(TextAlign::End)
                .unselectable(),
            (None, None) => text(["•", "◦", "▪"][cx.depth.min(2)])
                .key(format!("{ik}/m"))
                .font_size(t.text.md.size)
                .line_height(t.text.md.line)
                .color(t.colors.text_muted)
                .text_align(TextAlign::Center)
                .unselectable(),
        };
        // What a copy says for the mark: `- `, `1. `, `- [x] `, further in for a list in a list.
        let said = match (item.task, start) {
            (Some(done), _) => format!("- [{}] ", if done { 'x' } else { ' ' }),
            (None, Some(n)) => format!("{}. ", n + i as u64),
            (None, None) => "- ".to_string(),
        };
        let mut r = row()
            .key(ik.clone())
            .role(Role::ListItem)
            .gap(t.spacing.s2)
            .copy_prefix(format!("{}{said}", "  ".repeat(cx.depth)))
            .copy_after(CopySep::Line)
            .child(col().w(width).shrink(0.0).align(Align::Stretch).child(mark))
            .child(
                stack(&item.blocks, &ik, &inner, gap, Some(CopySep::Line))
                    .key(format!("{ik}/body"))
                    .w(0.0)
                    .grow(1.0),
            );
        if item.task == Some(true) {
            r = r.label("done");
        }
        r
    });
    row()
        .key(key.clone())
        .role(Role::List)
        .copy_after(CopySep::Blank)
        .child(el().w(p.indent).shrink(0.0))
        .child(
            col()
                .key(format!("{key}/items"))
                .w(0.0)
                .grow(1.0)
                .gap(gap)
                .children(rows),
        )
}

/// The box of a task list item, ticked or not.
fn task_box<S: 'static>(done: bool, key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let c = &t.colors;
    let side = 16.0;
    let b = el()
        .key(key)
        .role(Role::Checkbox)
        .label(if done { "done" } else { "to do" })
        .checked(done)
        .size(side, side)
        .shrink(0.0)
        .radius(4.0)
        .center();
    // Level with the first line of text.
    let pad = ((t.text.md.line - side) / 2.0).max(0.0);
    let b = if done {
        b.fill(c.accent)
            .child(icon(Builtin::Check).size(12.0).color(c.on_accent).el::<S>())
    } else {
        b.border(1.5, c.line_strong)
    };
    // In the middle of the marker column, where the bullet of the other items is.
    col()
        .h(t.text.md.line)
        .pad_xy(0.0, pad)
        .align(Align::Center)
        .child(b)
}
