//! Inline formatting: runs of inline-level children (text nodes and
//! `display:inline` elements, recursively) form one paragraph laid out by
//! `FontSystem::layout` with one `TextRun` per styled span.
//!
//! OWNER: inline agent (also owns `replaced.rs`). `layout.rs` (layout agent)
//! decides which children form a run, creates the Taffy leaf and calls these
//! functions. Atoms (see `is_atom`) never appear inside a paragraph: layout
//! lays them out as their own block-level items and treats an inline element
//! that contains an atom as an atom itself (documented approximation).
//!
//! Padding, border and margin of an inline element do not push the text: the
//! element's `inline_rects` are the text fragments grown by padding + border so
//! backgrounds and borders paint around the text, and may overlap neighbours.

use std::cell::RefCell;
use std::ops::Range;
use std::sync::Arc;

use taffy::AvailableSpace;
use weft_base::{Color, Point, Rect, Size, TextWrap};
use weft_style::{
    ComputedStyle, Display, OverflowWrap, Position, TextDecorationLine, TextOverflow,
    TextTransform, WhiteSpace,
};
use weft_text::{FontSystem, LayoutOptions, TextLayout, TextRun, TextStyle};

use crate::dom::NodeData;
use crate::layout::BoxKind;
use crate::replaced::is_replaced_tag;
use crate::{NodeId, Ui};

slotmap::new_key_type! {
    /// An anonymous paragraph (inline formatting context) in `LayoutState::paras`.
    pub(crate) struct ParaId;
}

/// Paint information of one `TextRun` (same index).
#[derive(Clone, Debug)]
pub(crate) struct RunPaint {
    /// The element whose style the run uses (the text node's parent).
    pub node: NodeId,
    pub color: Color,
    pub decoration: TextDecorationLine,
    /// `None` = the run colour.
    pub decoration_color: Option<Color>,
    pub style: TextStyle,
}

/// Run indices (`[run_start, run_end)`) of one inline element of a paragraph.
struct ElemSpan {
    node: NodeId,
    run_start: usize,
    run_end: usize,
}

/// One paragraph. Fields marked "layout" are written by `layout.rs`, the rest by `inline.rs`.
pub(crate) struct Paragraph {
    /// The block container that owns the paragraph.
    pub owner: NodeId,
    /// Layout: top-left relative to the owner's border-box origin.
    pub loc: Point,
    /// Layout: box size from Taffy.
    pub size: Size,
    /// Final layout at width `size.w` (set by `inline_finalize`); its top-left is at `loc`.
    pub layout: Option<Arc<TextLayout>>,
    pub runs: Vec<RunPaint>,
    /// Per-run colours for `Cmd::Text`.
    pub colors: Arc<[Color]>,
    /// Inline elements in the paragraph, outer before inner (tree order); they get `BoxKind::Inline`,
    /// `inline_owner = owner` and `inline_rects` from `inline_finalize`.
    pub inline_elements: Vec<NodeId>,
    /// Text nodes in the paragraph with the byte range of the paragraph text each one produced
    /// (after white-space collapsing and `text-transform`).
    #[allow(dead_code)]
    pub text_nodes: Vec<(NodeId, Range<usize>)>,
    /// Paragraph text after collapsing and transforms.
    text: String,
    /// One run per `runs` entry (same index).
    text_runs: Vec<TextRun>,
    /// Layout options without `max_width` (set per measure).
    opts: LayoutOptions,
    /// Run ranges of `inline_elements` (same index).
    elems: Vec<ElemSpan>,
    /// `overflow-wrap: anywhere`: min-content breaks between any two clusters.
    min_anywhere: bool,
    /// Measure results by constraint key, so Taffy's repeated calls are lookups.
    measured: RefCell<Vec<(u32, Size)>>,
}

/// Most distinct constraints remembered per paragraph (window resizes probe many widths).
const MEASURE_CACHE: usize = 24;

/// The font a run of text with computed style `s` asks for.
pub(crate) fn text_style_of(s: &ComputedStyle) -> TextStyle {
    TextStyle {
        families: s.font_family.clone(),
        size: s.font_size,
        weight: s.font_weight,
        italic: s.font_italic,
        letter_spacing: s.letter_spacing,
        line_height: Some(s.line_height.resolve(s.font_size)),
        tabular_nums: s.tabular_nums,
    }
}

/// Text decoration accumulated down the inline tree.
#[derive(Clone, Copy)]
struct Deco {
    line: TextDecorationLine,
    color: Option<Color>,
}

fn has_line(l: TextDecorationLine) -> bool {
    l.underline || l.overline || l.line_through
}

fn or_lines(a: TextDecorationLine, b: TextDecorationLine) -> TextDecorationLine {
    TextDecorationLine {
        underline: a.underline || b.underline,
        overline: a.overline || b.overline,
        line_through: a.line_through || b.line_through,
    }
}

fn out_of_flow(s: &ComputedStyle) -> bool {
    matches!(s.position, Position::Absolute | Position::Fixed)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '\u{2019}' || c == '_'
}

/// A space still waiting to be emitted: collapsible spaces are only kept when text follows.
struct Pending {
    paint: RunPaint,
    /// Index of the text node entry that owns the space.
    entry: usize,
}

/// State of one `inline_build`.
struct Collector {
    text: String,
    runs: Vec<TextRun>,
    paints: Vec<RunPaint>,
    elements: Vec<NodeId>,
    elems: Vec<ElemSpan>,
    text_nodes: Vec<(NodeId, Range<usize>)>,
    /// At the start of a line: collapsible spaces are dropped.
    at_line_start: bool,
    pending: Option<Pending>,
    /// Characters since the last newline (tab stops).
    col: usize,
    /// The previous character belongs to a word (`text-transform: capitalize`).
    prev_word: bool,
    had_newline: bool,
    /// The next emission starts a new run (element boundaries).
    split: bool,
}

impl Collector {
    fn new() -> Collector {
        Collector {
            text: String::new(),
            runs: Vec::new(),
            paints: Vec::new(),
            elements: Vec::new(),
            elems: Vec::new(),
            text_nodes: Vec::new(),
            at_line_start: true,
            pending: None,
            col: 0,
            prev_word: false,
            had_newline: false,
            split: true,
        }
    }

    /// Appends `s` to the text under `paint`, extending the last run when it has the same owner.
    fn emit(&mut self, paint: &RunPaint, s: &str) {
        if s.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(s);
        let end = self.text.len();
        match (self.paints.last(), self.runs.last_mut()) {
            (Some(p), Some(r)) if !self.split && p.node == paint.node => r.range.end = end,
            _ => {
                self.runs.push(TextRun {
                    range: start..end,
                    style: paint.style.clone(),
                });
                self.paints.push(paint.clone());
                self.split = false;
            }
        }
    }

    fn ensure_entry(&mut self, tnode: NodeId, entry: &mut Option<usize>) -> usize {
        *entry.get_or_insert_with(|| {
            let at = self.text.len();
            self.text_nodes.push((tnode, at..at));
            self.text_nodes.len() - 1
        })
    }

    /// Emits text produced by the text node `tnode`.
    fn own(&mut self, tnode: NodeId, paint: &RunPaint, s: &str, entry: &mut Option<usize>) {
        if s.is_empty() {
            return;
        }
        let idx = self.ensure_entry(tnode, entry);
        self.emit(paint, s);
        self.text_nodes[idx].1.end = self.text.len();
    }

    fn flush_pending(&mut self) {
        if let Some(p) = self.pending.take() {
            self.emit(&p.paint, " ");
            self.text_nodes[p.entry].1.end = self.text.len();
        }
    }

    /// One text node under the white-space and text-transform of its parent.
    fn text(
        &mut self,
        tnode: NodeId,
        s: &str,
        paint: &RunPaint,
        ws: WhiteSpace,
        tt: TextTransform,
    ) {
        let collapse = !matches!(ws, WhiteSpace::Pre | WhiteSpace::PreWrap);
        let keep_nl = !matches!(ws, WhiteSpace::Normal | WhiteSpace::NoWrap);
        let mut entry: Option<usize> = None;
        let mut buf = String::new();
        for c in s.chars() {
            if c == '\r' {
                continue;
            }
            if c == '\n' && keep_nl {
                self.own(tnode, paint, &buf, &mut entry);
                buf.clear();
                if collapse {
                    self.pending = None;
                } else {
                    self.flush_pending();
                }
                self.own(tnode, paint, "\n", &mut entry);
                self.at_line_start = true;
                self.col = 0;
                self.prev_word = false;
                self.had_newline = true;
                continue;
            }
            let space = matches!(c, ' ' | '\t' | '\x0c') || c == '\n';
            if space && collapse {
                self.own(tnode, paint, &buf, &mut entry);
                buf.clear();
                if !self.at_line_start && self.pending.is_none() {
                    let idx = self.ensure_entry(tnode, &mut entry);
                    self.pending = Some(Pending {
                        paint: paint.clone(),
                        entry: idx,
                    });
                }
                self.prev_word = false;
                continue;
            }
            if buf.is_empty() {
                self.flush_pending();
            }
            self.at_line_start = false;
            match c {
                '\t' => {
                    let n = 8 - self.col % 8;
                    buf.extend(std::iter::repeat_n(' ', n));
                    self.col += n;
                    self.prev_word = false;
                }
                ' ' | '\n' | '\x0c' => {
                    buf.push(' ');
                    self.col += 1;
                    self.prev_word = false;
                }
                _ => {
                    let word = is_word_char(c);
                    match tt {
                        TextTransform::Uppercase => buf.extend(c.to_uppercase()),
                        TextTransform::Lowercase => buf.extend(c.to_lowercase()),
                        TextTransform::Capitalize if !self.prev_word && word => {
                            buf.extend(c.to_uppercase())
                        }
                        _ => buf.push(c),
                    }
                    self.col += 1;
                    self.prev_word = word;
                }
            }
        }
        self.own(tnode, paint, &buf, &mut entry);
    }

    /// `<br>`: a forced line break; spaces before it are dropped, spaces after it too.
    fn line_break(&mut self, paint: &RunPaint) {
        self.pending = None;
        self.emit(paint, "\n");
        self.at_line_start = true;
        self.col = 0;
        self.prev_word = false;
        self.had_newline = true;
    }
}

impl Ui {
    /// Children of `node` in flow order: `::before`, DOM children, `::after`.
    fn flow_children(&self, node: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let Some(el) = self.dom.element(node) else {
            return out;
        };
        if let Some(b) = el.pseudo[0] {
            out.push(b);
        }
        out.extend_from_slice(self.dom.children(node));
        if let Some(a) = el.pseudo[1] {
            out.push(a);
        }
        out
    }

    /// Whether `node` is laid out as an atomic inline/block item instead of flowing in a paragraph:
    /// replaced elements (`img`, `input`, `textarea`, `select`, `progress`), `inline-block`/`inline-flex`/
    /// `inline-grid` and any block-level display. Out-of-flow (absolute/fixed) elements are NOT atoms here.
    pub(crate) fn is_atom(&self, node: NodeId) -> bool {
        let Some(el) = self.dom.element(node) else {
            return false;
        };
        let Some(s) = self.style_of(node) else {
            return false;
        };
        if out_of_flow(s) {
            return false;
        }
        match s.display {
            Display::None | Display::Contents => false,
            Display::Inline => is_replaced_tag(&el.tag),
            _ => true,
        }
    }

    /// Whether an inline element has an atom among its descendants (it is then treated as an atom).
    pub(crate) fn inline_has_atom(&self, node: NodeId) -> bool {
        for k in self.flow_children(node) {
            if self.dom.element(k).is_none() {
                continue;
            }
            if self.is_atom(k) {
                return true;
            }
            let Some(s) = self.style_of(k) else { continue };
            if !out_of_flow(s)
                && matches!(s.display, Display::Inline | Display::Contents)
                && self.inline_has_atom(k)
            {
                return true;
            }
        }
        false
    }

    /// Decoration propagated from `owner` and its ancestors (block-level decorations draw on every
    /// descendant text; they stop at atomic inline boxes and out-of-flow boxes).
    fn initial_deco(&self, owner: NodeId) -> Deco {
        let mut deco = Deco {
            line: TextDecorationLine::default(),
            color: None,
        };
        let mut cur = Some(owner);
        while let Some(n) = cur {
            let Some(s) = self.style_of(n) else { break };
            if has_line(s.text_decoration_line) {
                deco.line = or_lines(deco.line, s.text_decoration_line);
                if deco.color.is_none() {
                    deco.color = Some(s.text_decoration_color.unwrap_or(s.color));
                }
            }
            if out_of_flow(s)
                || matches!(
                    s.display,
                    Display::InlineBlock | Display::InlineFlex | Display::InlineGrid
                )
            {
                break;
            }
            cur = self.dom.parent(n);
        }
        deco
    }

    fn run_paint(&self, node: NodeId, deco: Deco) -> RunPaint {
        let fallback;
        let s = match self.style_of(node) {
            Some(s) => s,
            None => {
                fallback = ComputedStyle::default();
                &fallback
            }
        };
        let lines = has_line(deco.line);
        RunPaint {
            node,
            color: s.color,
            decoration: deco.line,
            decoration_color: if lines { deco.color } else { None },
            style: text_style_of(s),
        }
    }

    /// Appends the content of `node` (text or inline element, recursively) to `c`.
    fn collect(&self, node: NodeId, deco: Deco, c: &mut Collector) {
        let Some(n) = self.dom.nodes.get(node) else {
            return;
        };
        match &n.data {
            NodeData::Text(t) => {
                let Some(parent) = n.parent else { return };
                let paint = self.run_paint(parent, deco);
                let (ws, tt) = self
                    .style_of(parent)
                    .map_or((WhiteSpace::Normal, TextTransform::None), |s| {
                        (s.white_space, s.text_transform)
                    });
                c.text(node, t, &paint, ws, tt);
            }
            NodeData::Element(el) => {
                let Some(s) = self.style_of(node) else { return };
                if out_of_flow(s) {
                    return;
                }
                match s.display {
                    Display::Contents => {
                        for k in self.flow_children(node) {
                            self.collect(k, deco, c);
                        }
                    }
                    Display::Inline => {
                        if is_replaced_tag(&el.tag) {
                            return;
                        }
                        let mut d = deco;
                        if has_line(s.text_decoration_line) {
                            d = Deco {
                                line: or_lines(deco.line, s.text_decoration_line),
                                color: Some(s.text_decoration_color.unwrap_or(s.color)),
                            };
                        }
                        let run_start = c.runs.len();
                        c.split = true;
                        c.elements.push(node);
                        let idx = c.elems.len();
                        c.elems.push(ElemSpan {
                            node,
                            run_start,
                            run_end: run_start,
                        });
                        if el.tag == "br" {
                            let paint = self.run_paint(node, d);
                            c.line_break(&paint);
                        } else {
                            for k in self.flow_children(node) {
                                self.collect(k, d, c);
                            }
                        }
                        c.elems[idx].run_end = c.runs.len();
                        c.split = true;
                    }
                    _ => {}
                }
            }
        }
    }

    /// Builds the paragraph for `items`: consecutive text nodes and inline elements (no atoms) under
    /// `owner`. Applies white-space collapsing per the owner/element styles, `text-transform`,
    /// `<br>`, `text-align`, `overflow-wrap`, `white-space`, `text-overflow: ellipsis`, `line-clamp`
    /// (when `overflow` hides), out-of-flow children skipped. Returns `None` when the run has no
    /// visible content (only collapsible whitespace, or nothing).
    ///
    /// A trailing line break does not start another line (`a<br>` is one line).
    pub(crate) fn inline_build(&mut self, owner: NodeId, items: &[NodeId]) -> Option<Paragraph> {
        let mut c = Collector::new();
        let deco = self.initial_deco(owner);
        for &item in items {
            self.collect(item, deco, &mut c);
        }
        if c.text.ends_with('\n') {
            c.text.pop();
            let len = c.text.len();
            for r in &mut c.runs {
                r.range.start = r.range.start.min(len);
                r.range.end = r.range.end.min(len);
            }
            for (_, r) in &mut c.text_nodes {
                r.start = r.start.min(len);
                r.end = r.end.min(len);
            }
        }
        if c.text.is_empty() && !c.had_newline {
            return None;
        }
        c.text_nodes.retain(|(_, r)| !r.is_empty());

        let mut opts = LayoutOptions::default();
        let mut min_anywhere = false;
        if let Some(os) = self.style_of(owner) {
            opts.wrap = match os.white_space {
                WhiteSpace::NoWrap | WhiteSpace::Pre => TextWrap::None,
                _ => TextWrap::Word,
            };
            opts.align = os.text_align;
            opts.max_lines = os.line_clamp;
            opts.ellipsis = (os.text_overflow == TextOverflow::Ellipsis && os.overflow_x.clips())
                || os.line_clamp.is_some();
            min_anywhere = os.overflow_wrap == OverflowWrap::Anywhere;
        }

        let colors: Arc<[Color]> = c.paints.iter().map(|p| p.color).collect();
        Some(Paragraph {
            owner,
            loc: Point::ZERO,
            size: Size::ZERO,
            layout: None,
            runs: c.paints,
            colors,
            inline_elements: c.elements,
            text_nodes: c.text_nodes,
            text: c.text,
            text_runs: c.runs,
            opts,
            elems: c.elems,
            min_anywhere,
            measured: RefCell::new(Vec::new()),
        })
    }

    /// After Taffy set `para.loc/size`: lays the paragraph out at `size.w`, stores `para.layout`, and fills
    /// `inline_rects`/`inline_owner`/`kind` of its inline elements (`TextLayout::run_rects`, merged per line,
    /// including padding/border extents of the inline box).
    pub(crate) fn inline_finalize(&mut self, para: ParaId) {
        let Some(p) = self.layout_st.paras.get(para) else {
            return;
        };
        let mut opts = p.opts.clone();
        opts.max_width = Some(p.size.w.max(0.0));
        let layout = self.fonts.layout(&p.text, &p.text_runs, &opts);
        let owner = p.owner;
        let frags = self.inline_fragments(p, &layout);
        if let Some(p) = self.layout_st.paras.get_mut(para) {
            p.layout = Some(layout);
        }
        for (node, rects) in frags {
            if let Some(el) = self.dom.element_mut(node) {
                el.layout.kind = BoxKind::Inline;
                el.layout.inline_owner = Some(owner);
                el.layout.inline_rects = rects;
            }
        }
    }

    /// Per inline element: its fragments (one per line) in the owner's border-box coordinates.
    fn inline_fragments(&self, p: &Paragraph, layout: &TextLayout) -> Vec<(NodeId, Vec<Rect>)> {
        if p.elems.is_empty() {
            return Vec::new();
        }
        let nruns = p.text_runs.len();
        let mut run_lines: Vec<Vec<usize>> = vec![Vec::new(); nruns];
        for (li, line) in layout.lines.iter().enumerate() {
            for g in &layout.glyphs[line.glyphs.clone()] {
                if let Some(v) = run_lines.get_mut(g.run as usize)
                    && v.last() != Some(&li)
                {
                    v.push(li);
                }
            }
        }
        let mut memo: Vec<Option<Vec<(usize, Rect)>>> = vec![None; nruns];
        let basis = p.size.w;
        let mut out = Vec::with_capacity(p.elems.len());
        for e in &p.elems {
            let mut frags: Vec<(usize, Rect)> = Vec::new();
            for r in e.run_start..e.run_end.min(nruns) {
                for &(li, rc) in run_frags(layout, &run_lines, &mut memo, r) {
                    match frags.iter_mut().find(|f| f.0 == li) {
                        Some(f) => f.1 = union(f.1, rc),
                        None => frags.push((li, rc)),
                    }
                }
            }
            frags.sort_by_key(|f| f.0);

            let (pl, pr, pt, pb) = match self.style_of(e.node) {
                Some(s) => (
                    s.padding.left.resolve(basis) + s.border_width.left,
                    s.padding.right.resolve(basis) + s.border_width.right,
                    s.padding.top.resolve(basis) + s.border_width.top,
                    s.padding.bottom.resolve(basis) + s.border_width.bottom,
                ),
                None => (0.0, 0.0, 0.0, 0.0),
            };

            let mut rects: Vec<Rect> = Vec::with_capacity(frags.len().max(1));
            if frags.is_empty() {
                // No glyphs: a zero-width box where the next text starts (else where the previous ended).
                let mut anchor = None;
                for r in e.run_end.min(nruns)..nruns {
                    if let Some(&(_, rc)) = run_frags(layout, &run_lines, &mut memo, r).first() {
                        anchor = Some(Rect::new(rc.x, rc.y, 0.0, rc.h));
                        break;
                    }
                }
                if anchor.is_none() {
                    for r in (0..e.run_start.min(nruns)).rev() {
                        if let Some(&(_, rc)) = run_frags(layout, &run_lines, &mut memo, r).last() {
                            anchor = Some(Rect::new(rc.right(), rc.y, 0.0, rc.h));
                            break;
                        }
                    }
                }
                let a = anchor.unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
                rects.push(Rect::new(a.x, a.y - pt, pl + pr, a.h + pt + pb));
            } else {
                let last = frags.len() - 1;
                for (i, (_, rc)) in frags.iter().enumerate() {
                    let (mut x, mut w) = (rc.x, rc.w);
                    if i == 0 {
                        x -= pl;
                        w += pl;
                    }
                    if i == last {
                        w += pr;
                    }
                    rects.push(Rect::new(x, rc.y - pt, w, rc.h + pt + pb));
                }
            }
            for r in &mut rects {
                r.x += p.loc.x;
                r.y += p.loc.y;
            }
            out.push((e.node, rects));
        }
        out
    }
}

/// Fragments `(line index, rect)` of run `r`, computed once.
fn run_frags<'a>(
    layout: &TextLayout,
    lines: &[Vec<usize>],
    memo: &'a mut [Option<Vec<(usize, Rect)>>],
    r: usize,
) -> &'a [(usize, Rect)] {
    memo[r].get_or_insert_with(|| {
        lines[r]
            .iter()
            .copied()
            .zip(layout.run_rects(r as u16))
            .collect()
    })
}

fn union(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect::new(
        x,
        y,
        a.right().max(b.right()) - x,
        a.bottom().max(b.bottom()) - y,
    )
}

/// What a measure call asks for.
#[derive(Clone, Copy)]
enum Fit {
    Width(f32),
    Min,
    Max,
}

impl Fit {
    fn key(self) -> u32 {
        match self {
            Fit::Width(w) => w.to_bits(),
            Fit::Min => u32::MAX - 1,
            Fit::Max => u32::MAX,
        }
    }
}

/// Rounds up to 1/64 px so a width read back from a measure never wraps again.
fn ceil64(v: f32) -> f32 {
    (v * 64.0).ceil() / 64.0
}

fn layout_for(fonts: &mut FontSystem, p: &Paragraph, fit: Fit) -> Arc<TextLayout> {
    match fit {
        Fit::Width(w) => {
            let mut o = p.opts.clone();
            o.max_width = Some(w.max(0.0));
            fonts.layout(&p.text, &p.text_runs, &o)
        }
        Fit::Max => {
            let mut o = p.opts.clone();
            o.max_width = None;
            fonts.layout(&p.text, &p.text_runs, &o)
        }
        Fit::Min => {
            if p.opts.wrap == TextWrap::None {
                return layout_for(fonts, p, Fit::Max);
            }
            let mut o = p.opts.clone();
            o.max_lines = None;
            o.ellipsis = false;
            if p.min_anywhere {
                o.max_width = Some(0.0);
                o.wrap = TextWrap::Anywhere;
                return fonts.layout(&p.text, &p.text_runs, &o);
            }
            // Every word on its own line: the widest line is the longest word. A space and a newline
            // are both one byte, so the runs stay valid.
            o.max_width = None;
            o.wrap = TextWrap::None;
            o.align = weft_base::TextAlign::Start;
            let broken = p.text.replace(' ', "\n");
            fonts.layout(&broken, &p.text_runs, &o)
        }
    }
}

/// Taffy measure function body for a paragraph: the size of the text for the given constraints
/// (`known_width`, else the available space: definite = wrap there, min-content = longest word,
/// max-content = unwrapped). Pure so it can run inside Taffy's measure closure.
pub(crate) fn inline_measure(
    fonts: &mut FontSystem,
    para: &Paragraph,
    known_width: Option<f32>,
    avail_width: AvailableSpace,
) -> Size {
    let fit = match (known_width, avail_width) {
        (Some(w), _) | (None, AvailableSpace::Definite(w)) => Fit::Width(w),
        (None, AvailableSpace::MinContent) => Fit::Min,
        (None, AvailableSpace::MaxContent) => Fit::Max,
    };
    let key = fit.key();
    if let Some(&(_, s)) = para.measured.borrow().iter().find(|(k, _)| *k == key) {
        return s;
    }
    let layout = layout_for(fonts, para, fit);
    let size = Size::new(
        known_width.unwrap_or_else(|| ceil64(layout.size.w)),
        ceil64(layout.size.h),
    );
    let mut cache = para.measured.borrow_mut();
    if cache.len() >= MEASURE_CACHE {
        cache.remove(0);
    }
    cache.push((key, size));
    size
}

/// Baseline of the paragraph's first line measured from its top at width `w` (for `align-items: baseline`).
pub(crate) fn inline_first_baseline(fonts: &mut FontSystem, para: &Paragraph, w: f32) -> f32 {
    layout_for(fonts, para, Fit::Width(w)).first_baseline()
}
