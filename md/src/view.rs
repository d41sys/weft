//! Blocks to elements. Every look comes from the theme: the spacing between blocks, the size of
//! a heading, the bar of a quote, the marks of a list, the surface of code.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, CopySep, Cursor, Edges, El, ImageFit, LinkHover, Margin, Picture,
    PictureState, Role, Span, TextAlign, Theme, col, el, icon, image, inline_image, rich, row,
    span, text,
};

use crate::block::{
    BOLD, Block, CODE, Callout, FADE, FADE_SHIFT, FOOTNOTE, IMAGE, ITALIC, ImageBlock, Item, MATH,
    Run, STRIKE,
};
use crate::style::{MdStyle, Quote};
use crate::{callout, code, table};

/// How wide and high the small picture before a link is, in px.
const FAVICON: f32 = 14.0;

/// The small pictures that are shown before links, by the address of the link.
pub(crate) type Favicons = HashMap<Rc<str>, Picture>;

/// What a link does when it is clicked.
pub(crate) enum LinkHandler<S> {
    /// `Act::open_link`.
    Open,
    App(Rc<AppLink<S>>),
}

pub(crate) type AppLink<S> = dyn Fn(&mut S, &mut Act, &str);

impl<S> Clone for LinkHandler<S> {
    fn clone(&self) -> Self {
        match self {
            LinkHandler::Open => LinkHandler::Open,
            LinkHandler::App(h) => LinkHandler::App(Rc::clone(h)),
        }
    }
}

/// Handler invoked when the pointer enters or leaves a link.
pub(crate) type LinkHoverHandler<S> = Rc<dyn Fn(&mut S, &mut Act, Option<&LinkHover>)>;
/// Handler invoked when a task checkbox is toggled.
pub(crate) type TaskHandler<S> = Rc<dyn Fn(&mut S, &mut Act, TaskToggle)>;
/// Resolver mapping a URL or path to a picture.
pub(crate) type PictureResolver = Rc<dyn Fn(&str) -> Option<Picture>>;

/// What a message's options say, shared by every block of it.
pub(crate) struct Opts<S> {
    /// The key the message's elements are named after.
    pub key: String,
    pub on_link: Option<LinkHandler<S>>,
    pub on_link_hover: Option<LinkHoverHandler<S>>,
    pub on_task: Option<TaskHandler<S>>,
    /// Turns the address of a picture into the picture to show, or says no.
    pub on_image: Option<PictureResolver>,
    /// Turns the address of a link into the small picture shown before its text, or says no.
    pub on_favicon: Option<PictureResolver>,
    pub image_max_height: Option<f32>,
    pub wrap_code: bool,
    pub code_max_height: Option<f32>,
    /// Prose at the top of the message is no wider than this.
    pub readable_width: Option<f32>,
    /// A word too long for its line is broken to fit.
    pub break_words: bool,
    pub style: MdStyle,
    /// The key of the copy button of code that was last pressed, while it still says it
    /// copied.
    pub copied: Rc<RefCell<String>>,
}

/// What pressing the box of a task list item asks for: where its mark is in the message's text,
/// and what the mark becomes. Give it to [`Markdown::toggle_task`](crate::Markdown::toggle_task)
/// to change the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskToggle {
    /// The bytes of the `[ ]` or `[x]` in the text of the message (`Markdown::source`).
    pub range: Range<usize>,
    /// What the item is after the press: done, or not.
    pub done: bool,
}

impl<S> Clone for Opts<S> {
    fn clone(&self) -> Self {
        Opts {
            key: self.key.clone(),
            on_link: self.on_link.clone(),
            on_link_hover: self.on_link_hover.clone(),
            on_task: self.on_task.clone(),
            on_image: self.on_image.clone(),
            on_favicon: self.on_favicon.clone(),
            image_max_height: self.image_max_height,
            wrap_code: self.wrap_code,
            code_max_height: self.code_max_height,
            readable_width: self.readable_width,
            break_words: self.break_words,
            style: self.style,
            copied: Rc::clone(&self.copied),
        }
    }
}

/// The words the blocks say for themselves, as the window's table has them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Words {
    pub copy: String,
    pub copy_code: String,
    pub code: String,
    pub image: String,
    pub image_alt: String,
    pub callouts: [String; 5],
    pub task_done: String,
    pub task_todo: String,
    /// The headings of diagrams that have no title, in the order of `diagram_extra::Kind`.
    pub diagrams: [String; 6],
    /// How the numbers of an ordered list are written.
    pub formats: weft::Formats,
}

impl Words {
    pub fn of(cx: &weft::Cx) -> Words {
        Words::new(cx.strings(), cx.formats().clone())
    }

    pub fn new(strings: &weft::Strings, formats: weft::Formats) -> Words {
        use weft::strings::key;
        Words {
            formats,
            copy: strings.get(key::CODE_COPY).to_string(),
            copy_code: strings.get(key::CODE_COPY_NAME).to_string(),
            code: strings.get(key::CODE).to_string(),
            image: strings.get(key::IMAGE).to_string(),
            image_alt: strings.get(key::IMAGE_ALT).to_string(),
            callouts: [
                key::CALLOUT_NOTE,
                key::CALLOUT_TIP,
                key::CALLOUT_IMPORTANT,
                key::CALLOUT_WARNING,
                key::CALLOUT_CAUTION,
            ]
            .map(|k| strings.get(k).to_string()),
            task_done: strings.get(key::TASK_DONE).to_string(),
            task_todo: strings.get(key::TASK_TODO).to_string(),
            diagrams: [
                key::DIAGRAM_STATE,
                key::DIAGRAM_CLASS,
                key::DIAGRAM_ENTITY,
                key::DIAGRAM_PIE,
                key::DIAGRAM_GANTT,
                key::DIAGRAM_TIMELINE,
            ]
            .map(|k| strings.get(k).to_string()),
        }
    }

    /// What a picture is called: its description, with the table's words around it.
    pub fn picture(&self, alt: &str) -> String {
        let alt = alt.trim();
        if alt.is_empty() {
            self.image.clone()
        } else {
            self.image_alt.replace("{alt}", alt)
        }
    }

    /// What a kind of callout is named, as the table has it.
    pub fn callout(&self, kind: Callout) -> &str {
        &self.callouts[kind as usize]
    }

    /// What a diagram with no title is headed, as the table has it.
    pub fn diagram(&self, kind: crate::diagram_extra::Kind) -> &str {
        &self.diagrams[kind as usize]
    }
}

/// The pictures the app shows among the ones in a block (by the address as written), and how
/// far each has got, as the window said when the block was asked for.
pub(crate) type Pictures = HashMap<Rc<str>, (Picture, PictureState)>;

/// What is needed to make elements from a block.
pub(crate) struct Ctx<'a, S> {
    pub t: &'a Theme,
    pub w: &'a Words,
    pub opts: &'a Opts<S>,
    /// The colour of running text here: the body's, or a quote's.
    pub ink: weft::Color,
    /// Containers around this block.
    pub depth: usize,
    /// Where the block starts in the message's text.
    pub base: usize,
    pub pics: &'a Pictures,
    /// The small pictures the app shows before links, by the address of the link, for the
    /// links of the block whose picture is not known to have failed.
    pub favicons: &'a Favicons,
}

impl<'a, S> Ctx<'a, S> {
    pub fn new(
        t: &'a Theme,
        w: &'a Words,
        opts: &'a Opts<S>,
        base: usize,
        pics: &'a Pictures,
        favicons: &'a Favicons,
    ) -> Ctx<'a, S> {
        Ctx {
            t,
            w,
            opts,
            ink: t.colors.text_body,
            depth: 0,
            base,
            pics,
            favicons,
        }
    }

    pub(crate) fn nested(&self, ink: weft::Color) -> Ctx<'a, S> {
        Ctx {
            t: self.t,
            w: self.w,
            opts: self.opts,
            ink,
            depth: self.depth + 1,
            base: self.base,
            pics: self.pics,
            favicons: self.favicons,
        }
    }
}

/// The spans of some runs at a text size.
pub(crate) fn spans<S>(runs: &[Run], size: f32, cx: &Ctx<S>) -> Vec<Span> {
    let t = cx.t;
    let mut out = Vec::with_capacity(runs.len());
    let mut last: Option<&Rc<str>> = None;
    for r in runs {
        // The small picture of the site, before the first run of a link.
        if let Some(url) = &r.link
            && r.flags & IMAGE == 0
            && last != Some(url)
            && let Some(pic) = cx.favicons.get(url)
        {
            out.push(inline_image(pic, FAVICON, FAVICON).link(url.as_ref()));
            out.push(span("\u{2009}").link(url.as_ref()));
        }
        last = r.link.as_ref();
        let fade = (r.flags & FADE) >> FADE_SHIFT;
        let part = |c: weft::Color| {
            if fade == 0 {
                c
            } else {
                c.with_alpha(c.a * f32::from(fade) / 4.0)
            }
        };
        let mut s = span(r.text.as_str());
        if fade != 0 {
            s = s.color(part(cx.ink));
        }
        if r.flags & BOLD != 0 {
            s = s.weight(t.text.weight.bold);
        }
        if r.flags & ITALIC != 0 {
            s = s.italic();
        }
        if r.flags & STRIKE != 0 {
            s = s.strikethrough();
        }
        if r.flags & MATH != 0 {
            s = s.serif();
        }
        if r.flags & FOOTNOTE != 0 {
            s = s.color(part(t.colors.accent));
        }
        if r.flags & CODE != 0 {
            s = s
                .mono()
                .size((size - 1.0).max(1.0))
                .color(part(t.code.plain))
                .background(part(t.code.surface));
        }
        if r.flags & IMAGE != 0 {
            // The run holds the description; what stands for the picture is the table's.
            s = span(cx.w.picture(&r.text))
                .color(part(t.colors.text_muted))
                .background(part(t.colors.sunken));
        }
        if let Some(url) = &r.link {
            s = s
                .color(part(t.colors.accent))
                .underline()
                .link(url.as_ref());
        }
        out.push(s);
    }
    out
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
    if !cx.opts.break_words {
        e = e.break_words(false);
    }
    if has_link(runs) {
        e = match cx.opts.on_link.clone() {
            Some(LinkHandler::App(h)) => {
                e.on_link(move |s: &mut S, a: &mut Act, url: &str| h(s, a, url))
            }
            Some(LinkHandler::Open) => e.open_links(),
            None => e,
        };
        if let Some(h) = &cx.opts.on_link_hover {
            let h = Rc::clone(h);
            e = e.on_link_hover(move |s: &mut S, a: &mut Act, l: Option<&LinkHover>| h(s, a, l));
        }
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

/// The element a block at the top of the message is: the block, with prose held to the
/// readable width when the message has one.
pub(crate) fn top<S: 'static>(b: &Block, key: String, cx: &Ctx<S>) -> El<S> {
    let e = block(b, key, cx);
    match (cx.opts.readable_width, b) {
        (
            Some(w),
            Block::Para(_)
            | Block::Heading(..)
            | Block::Quote(_)
            | Block::Callout(..)
            | Block::List { .. },
        ) => e.max_w(w),
        _ => e,
    }
}

/// The element a block is, named `key`.
///
/// Blocks hold blocks, to a depth the parser caps, and in a debug build every element a function
/// makes has a place in its frame, kilobytes each: so what recurses (this, `stack`, and the
/// functions that make a box of the blocks in it) only passes the work on, and each look is made
/// by a function that has returned before the blocks in it are begun.
pub(crate) fn block<S: 'static>(b: &Block, key: String, cx: &Ctx<S>) -> El<S> {
    match b {
        Block::Para(runs) => {
            let t = cx.t;
            runs_el(runs, t.text.md.size, t.text.md.line, cx, key)
        }
        Block::Heading(level, runs) => heading(*level, runs, key, cx),
        Block::Quote(blocks) => quote(blocks, key, cx),
        Block::Callout(kind, blocks) => callout::callout(*kind, blocks, key, cx),
        Block::Footnote(label, blocks) => callout::footnote(label, blocks, key, cx),
        Block::List {
            start,
            tight,
            items,
        } => list(*start, *tight, items, key, cx),
        Block::Code(c) => code::code_block(c, key, cx),
        Block::Table(tb) => table::table(tb, key, cx),
        Block::Rule => rule(key, cx),
        Block::Image(i) => picture_block(i, key, cx),
        Block::Math(tex) => crate::math::display(tex, key, cx),
        Block::Diagram(d) => crate::diagram::view(&d.diagram, &d.source, key, cx),
        Block::Html(h) => {
            let t = cx.t;
            rich([span(h.as_str()).mono()])
                .key(key)
                .font_size(t.text.sm.size)
                .line_height(t.text.sm.line)
                .color(t.colors.text_muted)
        }
    }
}

/// How many lines of text tall the stand-in of a picture that is being read is.
const STAND_IN_LINES: f32 = 6.0;

/// A picture of a paragraph of its own: the one the app's `on_image` makes of its address,
/// described to assistive tools by what the text says it shows. Where the app has none, or no
/// hook, the paragraph of the stand-in.
fn picture_block<S: 'static>(i: &ImageBlock, key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    // A picture the app does not show, or that could not be read, is the paragraph of its
    // description.
    let Some((picture, state)) = cx.pics.get(&i.src) else {
        return runs_el(&i.fallback, t.text.md.size, t.text.md.line, cx, key);
    };
    if matches!(state, PictureState::Failed(_)) {
        return runs_el(&i.fallback, t.text.md.size, t.text.md.line, cx, key);
    }
    let alt = i.alt.trim();
    let label = if alt.is_empty() {
        cx.w.image.as_str()
    } else {
        alt
    };
    let mut pic = image::<S>(picture)
        .key(key.clone())
        .fit(ImageFit::Contain)
        .radius(t.radii.medium)
        .label(label);
    // While it is read the picture has a height of a few lines, as wide as the message: the
    // quiet fill an image shows until it has its pixels is drawn there, so the text under it
    // does not jump up and down when it arrives. When its size is known the box is its own.
    let max_h = cx
        .opts
        .image_max_height
        .filter(|h| h.is_finite() && *h > 0.0);
    if matches!(state, PictureState::Loading) {
        let h = (t.text.md.line * STAND_IN_LINES).min(max_h.unwrap_or(f32::MAX));
        pic = pic.h(h);
    }
    if let Some(max) = max_h {
        pic = pic.max_h(max);
    }
    match (&i.link, &cx.opts.on_link) {
        (Some(url), Some(h)) => {
            let (url, h) = (Rc::clone(url), h.clone());
            pic.cursor(Cursor::Pointer)
                .focusable()
                .focus_ring(t.colors.focus_ring)
                .on_press_with(move |s: &mut S, a: &mut Act| match &h {
                    LinkHandler::App(h) => h(s, a, url.as_ref()),
                    LinkHandler::Open => a.open_link(url.as_ref()),
                })
        }
        _ => pic,
    }
}

/// A thematic break: a line, with its margin above and below when the theme gives it any.
fn rule<S: 'static>(key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let m = t.prose.rule_margin;
    let line = el().h(1.0).shrink(0.0).fill(t.colors.line);
    if m == Margin::default() {
        return line.key(key);
    }
    col()
        .key(key.clone())
        .pad_edges(Edges {
            top: m.above,
            bottom: m.below,
            ..Edges::default()
        })
        .child(line.key(format!("{key}/line")))
}

fn heading<S: 'static>(level: u8, runs: &[Run], key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let p = &t.prose;
    let h = match level {
        1 => p.h1,
        2 => p.h2,
        3 => p.h3,
        4 => p.h4,
        5 => p.h5,
        _ => p.h6,
    };
    let ink = if level >= 6 {
        t.colors.text_muted
    } else {
        t.colors.text_strong
    };
    let c = Ctx { ink, ..*cx };
    let at = usize::from(level.clamp(1, 6) - 1);
    let m = p.heading_margin[at];
    runs_el(runs, h.size, h.line, &c, key)
        .heading_level(level)
        .letter_spacing(p.heading_tracking[at])
        .weight(p.heading_weight)
        .pad_edges(Edges {
            top: m.above,
            bottom: m.below,
            ..Edges::default()
        })
}

/// A quote: its blocks first, then the box with a bar or a panel round them.
fn quote<S: 'static>(blocks: &[Block], key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let soft = cx.opts.style.quote == Quote::Soft;
    // The soft panel has the text in its own colour: the tint is what sets it apart.
    let ink = t
        .prose
        .quote_text
        .unwrap_or(if soft { cx.ink } else { t.colors.text_muted });
    let inner = cx.nested(ink);
    let mut body = as_body(stack(blocks, &key, &inner, t.prose.gap, None), &key);
    if !soft {
        body = body.pad_xy(0.0, t.prose.quote_bar_pad_y);
    }
    quote_box(body, key, soft, cx)
}

fn quote_box<S: 'static>(body: El<S>, key: String, soft: bool, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let p = &t.prose;
    if soft {
        return row()
            .key(key)
            .fill(t.colors.sunken)
            .radius(t.radii.medium)
            .pad_xy(p.quote_pad_x, p.quote_pad_y)
            .child(body);
    }
    row()
        .key(key.clone())
        .gap(p.quote_pad_x)
        .child(
            el().key(format!("{key}/bar"))
                .w(p.quote_bar)
                .shrink(0.0)
                .radius(p.quote_bar / 2.0)
                .fill(t.colors.line_strong),
        )
        .child(body)
}

/// Blocks one under the other, named `<key>/<n>`. With `after`, a copy puts that between them.
pub(crate) fn stack<S: 'static>(
    blocks: &[Block],
    key: &str,
    cx: &Ctx<S>,
    gap: f32,
    after: Option<CopySep>,
) -> El<S> {
    let kids: Vec<El<S>> = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let e = block(b, format!("{key}/{i}"), cx);
            match after {
                Some(sep) => e.copy_after(sep),
                None => e,
            }
        })
        .collect();
    col().gap(gap).children(kids)
}

/// A list. The items are made before the box round them: they hold the recursion into what is
/// in them, and a frame that holds only them is a small one (see `block`).
fn list<S: 'static>(
    start: Option<u64>,
    tight: bool,
    items: &[Item],
    key: String,
    cx: &Ctx<S>,
) -> El<S> {
    let p = &cx.t.prose;
    let gap = if tight { p.gap_tight } else { p.gap };
    let last = start.unwrap_or(1) + items.len().saturating_sub(1) as u64;
    let width = if start.is_some() {
        let digits = cx.w.formats.number(last as f64, 0).chars().count() as f32;
        // As wide as the longest number with its dot is in the size of the text.
        let number = cx.t.text.md.size * (0.66 * digits + 0.34);
        number.max(p.marker_w + 8.0 * (digits - 1.0))
    } else {
        p.marker_w
    };
    let inner = cx.nested(cx.ink);
    let rows: Vec<El<S>> = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let ik = format!("{key}/i{i}");
            let body = as_body(
                stack(&item.blocks, &ik, &inner, gap, Some(CopySep::Line)),
                &ik,
            );
            list_item(item, start, i, ik, width, body, cx)
        })
        .collect();
    list_box(rows, key, gap, cx)
}

/// The room a block's blocks take in a box that has them as its body: all that is left.
pub(crate) fn as_body<S: 'static>(e: El<S>, key: &str) -> El<S> {
    e.key(format!("{key}/body")).w(0.0).grow(1.0)
}

/// What a copy says for the mark of item `i` of a list with `depth` containers around it: `- `,
/// `1. `, `- [x] `, further in for a list in a list.
pub(crate) fn item_mark(item: &Item, start: Option<u64>, i: usize, depth: usize) -> String {
    let inset = "  ".repeat(depth);
    match (item.task, start) {
        (Some(done), _) => format!("{inset}- [{}] ", if done { 'x' } else { ' ' }),
        (None, Some(n)) => format!("{inset}{}. ", n + i as u64),
        (None, None) => format!("{inset}- "),
    }
}

/// One item: its mark and its blocks, `body`.
fn list_item<S: 'static>(
    item: &Item,
    start: Option<u64>,
    i: usize,
    ik: String,
    width: f32,
    body: El<S>,
    cx: &Ctx<S>,
) -> El<S> {
    let t = cx.t;
    let mark = match (item.task, start) {
        (Some(done), _) => task_box(done, item.task_at.as_ref(), format!("{ik}/m"), cx),
        (None, Some(n)) => text(format!(
            "{}.",
            cx.w.formats.number((n + i as u64) as f64, 0)
        ))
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
    let mut r = row()
        .key(ik)
        .role(Role::ListItem)
        .gap(t.spacing.s2)
        .copy_prefix(item_mark(item, start, i, cx.depth))
        .copy_after(CopySep::Line)
        .child(col().w(width).shrink(0.0).align(Align::Stretch).child(mark))
        .child(body);
    if item.task == Some(true) {
        r = r.label(&cx.w.task_done);
    }
    r
}

fn list_box<S: 'static>(rows: Vec<El<S>>, key: String, gap: f32, cx: &Ctx<S>) -> El<S> {
    row()
        .key(key.clone())
        .role(Role::List)
        .copy_after(CopySep::Blank)
        .child(el().w(cx.t.prose.indent).shrink(0.0))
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
///
/// With the app's `on_task` it is a control: pressed, it says where its mark is and that it is
/// to be the other.
fn task_box<S: 'static>(done: bool, at: Option<&Range<usize>>, key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let c = &t.colors;
    let side = 16.0;
    let b = el()
        .key(key)
        .role(Role::Checkbox)
        .label(if done {
            &cx.w.task_done
        } else {
            &cx.w.task_todo
        })
        .checked(done)
        .size(side, side)
        .shrink(0.0)
        .radius(4.0)
        .center();
    let b = match (&cx.opts.on_task, at) {
        (Some(h), Some(at)) => {
            let h = Rc::clone(h);
            let range = cx.base + at.start..cx.base + at.end;
            b.cursor(Cursor::Pointer)
                .focusable()
                .focus_ring(c.focus_ring)
                .on_press_with(move |s: &mut S, a: &mut Act| {
                    h(
                        s,
                        a,
                        TaskToggle {
                            range: range.clone(),
                            done: !done,
                        },
                    )
                })
        }
        _ => b,
    };
    // Level with the first line of text.
    let pad = ((t.text.md.line - side) / 2.0).max(0.0);
    let b = if done {
        b.fill(c.accent)
            .child(icon(Builtin::Check).size(12.0).color(c.on_accent).el::<S>())
    } else {
        // The line is all there is to see of an empty box: 3:1 from the page.
        b.border(1.5, c.text_faint)
    };
    // In the middle of the marker column, where the bullet of the other items is.
    col()
        .h(t.text.md.line)
        .pad_xy(0.0, pad)
        .align(Align::Center)
        .child(b)
}
