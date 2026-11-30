//! Box tree and layout. A persistent `TaffyTree` mirrors the box tree: every
//! element with a box (display not none/contents) has a Taffy node; inline
//! content becomes anonymous leaf nodes (paragraphs, see `inline.rs`);
//! replaced elements are measured by `replaced.rs`.
//!
//! OWNER: layout agent. `inline.rs` and `replaced.rs` belong to the inline
//! agent; call their functions through the signatures declared there.
//!
//! What this module produces for the other modules (all in `NodeLayout`):
//! - `kind`: `Block` (own box), `Inline` (no box; geometry in `inline_rects`),
//!   `None` (display none / contents / not laid out).
//! - `loc`/`size`/`border`/`padding`: border box relative to the border-box
//!   origin of `parent_box` (see `geom.rs`). Absolutely positioned boxes are
//!   laid out by their containing block (Taffy hoists them to the nearest
//!   positioned ancestor, a transformed/filtered ancestor counts as positioned,
//!   else the root `html`), fixed boxes by the root; `parent_box` names that
//!   box and `fixed` is set for `position: fixed`.
//! - `box_children`: children in paint order of the *box tree* (DOM order,
//!   generated pseudo-element boxes first/last, display:contents flattened,
//!   absolute/fixed descendants appended to their containing block, anonymous
//!   paragraphs as `BoxChild::Para`).
//! - `paras`: the paragraphs owned by a block container.
//! - `scroll_size`: scrollable overflow extent measured from the padding-box
//!   origin (>= the padding box size).
//!
//! Box-tree construction (per container, `sync_children`):
//! - Block containers group maximal runs of inline-level children (text and
//!   `display:inline` elements, through `display:contents`) into one paragraph
//!   each. Out-of-flow children are taken out of the run. Inline-level atoms
//!   (inline-block/flex/grid, replaced inline elements, inline elements holding
//!   an atom) are laid out as flex items of an anonymous wrapping row
//!   (baseline aligned, shrink-to-fit); consecutive atoms separated only by
//!   whitespace share a row. Block-level children are direct Taffy children.
//! - Flex and grid containers blockify every child element; each non-blank
//!   text node is its own anonymous paragraph item. `order` sorts the items.
//!
//! Approximations: Taffy cannot resolve `calc()` with a percentage (including
//! `min()`/`max()`/`clamp()` mixing `%` with other units), so such a length is
//! resolved against the parent's content box from the previous pass and relaid
//! out when that box changes; `position: fixed` inside a transformed ancestor
//! is still relative to the viewport.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

use slotmap::{SecondaryMap, SlotMap};
use smallvec::SmallVec;
use taffy::geometry::{Line as TLine, MinMax, Point as TPoint, Rect as TRect, Size as TSize};
use taffy::style::{self as tf, AvailableSpace};
use taffy::{LayoutInput, LayoutOutput, RunMode, TaffyTree, TraversePartialTree};
use weft_base::{Edges, Point, Rect, Size, TextAlign};
use weft_style as ws;
use weft_style::ComputedStyle;

use crate::dom::NodeData;
use crate::inline::{ParaId, Paragraph, inline_first_baseline, inline_measure};
use crate::replaced::{ReplacedInfo, is_replaced_tag, measure_replaced};
use crate::{NodeId, Ui};

type TNode = taffy::NodeId;

/// Hasher for Taffy node ids (already unique small integers).
#[derive(Default)]
struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }

    fn write_u64(&mut self, v: u64) {
        self.0 = v.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

type IdMap<V> = HashMap<TNode, V, BuildHasherDefault<IdHasher>>;
type IdSet = HashSet<TNode, BuildHasherDefault<IdHasher>>;

/// Style needs converting to Taffy.
const D_STYLE: u8 = 1;
/// The child structure (items, anonymous rows) must be re-derived.
const D_CHILDREN: u8 = 2;
/// Paragraph contents must be rebuilt.
const D_PARAS: u8 = 4;
/// A replaced leaf must refresh its measurement snapshot.
const D_LEAF: u8 = 8;
/// Some descendant has dirty bits.
const D_DESC: u8 = 16;
const D_ALL: u8 = D_STYLE | D_CHILDREN | D_PARAS | D_LEAF;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BoxKind {
    #[default]
    None,
    Block,
    Inline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BoxChild {
    Node(NodeId),
    Para(ParaId),
}

/// How an element takes part in its parent's box generation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Cls {
    /// `display: none` or unstyled.
    #[default]
    None,
    /// `display: contents`: children join the parent.
    Contents,
    /// `display: inline` without atoms: flows inside a paragraph.
    Inline,
    /// Has its own Taffy box.
    Block,
    /// `position: absolute | fixed`.
    Oof,
}

/// Per-element layout results and bookkeeping (field of `Element::layout`).
/// The layout agent may add private fields; the documented ones are the contract.
#[derive(Default)]
pub(crate) struct NodeLayout {
    pub kind: BoxKind,
    pub parent_box: Option<NodeId>,
    /// Positioned relative to the viewport (ignores scrolling of `parent_box`).
    pub fixed: bool,
    pub loc: Point,
    pub size: Size,
    pub border: Edges<f32>,
    pub padding: Edges<f32>,
    pub scroll_size: Size,
    pub box_children: Vec<BoxChild>,
    pub paras: Vec<ParaId>,
    /// Inline elements: one rect per line fragment, in the border-box coordinates of `inline_owner`.
    pub inline_rects: Vec<Rect>,
    pub inline_owner: Option<NodeId>,
    /// Layout agent's own dirty bits.
    pub dirty: u8,
    /// The element's Taffy node.
    tnode: Option<TNode>,
    /// Anonymous atom rows owned by this container (Taffy nodes).
    rows: Vec<TNode>,
    /// `box_children` without the hoisted out-of-flow boxes.
    flow: Vec<BoxChild>,
    /// Element descendants that are Taffy descendants through anonymous nodes only (including out-of-flow ones).
    kids: Vec<NodeId>,
    /// Taffy layout last copied into the public fields.
    last: Option<taffy::Layout>,
    /// Style seen by the last invalidation or style conversion.
    snap: Option<Arc<ComputedStyle>>,
    cls: Cls,
    flexgrid: bool,
    oof: bool,
    /// `position: fixed`.
    pfixed: bool,
    /// Basis used to resolve `calc()` with a percentage in the last style conversion.
    calc_used: Option<(f32, f32)>,
}

/// Taffy leaf context.
enum Ctx {
    Para(ParaId),
    Replaced(ReplacedInfo),
}

/// What a Taffy node stands for.
#[derive(Clone, Copy)]
enum Slot {
    Elem(NodeId),
    Para(ParaId),
    /// Anonymous row of inline-level atoms.
    Row,
}

struct ParaMeta {
    /// The run's top-level items (text nodes and inline elements).
    items: Vec<NodeId>,
    tnode: TNode,
    last: Option<taffy::Layout>,
}

/// Global layout state (field `Ui::layout_st`).
pub(crate) struct LayoutState {
    pub paras: SlotMap<ParaId, Paragraph>,
    tree: TaffyTree<Ctx>,
    slots: IdMap<Slot>,
    para_meta: SecondaryMap<ParaId, ParaMeta>,
    calc_users: Vec<NodeId>,
    dirty_set: IdSet,
    /// Copy every node's result (viewport change).
    full: bool,
}

impl Default for LayoutState {
    fn default() -> Self {
        let mut tree = TaffyTree::new();
        tree.disable_rounding();
        LayoutState {
            paras: SlotMap::with_key(),
            tree,
            slots: IdMap::default(),
            para_meta: SecondaryMap::new(),
            calc_users: Vec::new(),
            dirty_set: IdSet::default(),
            full: true,
        }
    }
}

/// An element or text node of a container after flattening `display:contents` and pseudo boxes.
enum Entry {
    Text(NodeId),
    Elem(NodeId, Cls),
}

/// One child of a Taffy container.
enum Item {
    Elem(NodeId),
    Oof(NodeId),
    Para(Vec<NodeId>),
    Row(Vec<NodeId>),
}

/// Resolves `calc()` with a percentage against the parent's content box.
struct Cx {
    bw: f32,
    bh: f32,
    used: bool,
}

impl Cx {
    fn lp(&mut self, v: ws::LengthPct, w: bool) -> tf::LengthPercentage {
        match v {
            ws::LengthPct::Px(x) => tf::LengthPercentage::length(x),
            ws::LengthPct::Percent(p) => tf::LengthPercentage::percent(p),
            ws::LengthPct::Calc { px, pct } => tf::LengthPercentage::length(self.calc(px, pct, w)),
            ws::LengthPct::Expr(e) => tf::LengthPercentage::length(self.expr(e, w)),
        }
    }

    fn lpa(&mut self, v: ws::LengthPctAuto, w: bool) -> tf::LengthPercentageAuto {
        match v {
            ws::LengthPctAuto::Auto => tf::LengthPercentageAuto::auto(),
            ws::LengthPctAuto::Px(x) => tf::LengthPercentageAuto::length(x),
            ws::LengthPctAuto::Percent(p) => tf::LengthPercentageAuto::percent(p),
            ws::LengthPctAuto::Calc { px, pct } => {
                tf::LengthPercentageAuto::length(self.calc(px, pct, w))
            }
            ws::LengthPctAuto::Expr(e) => tf::LengthPercentageAuto::length(self.expr(e, w)),
        }
    }

    fn dim(&mut self, v: ws::LengthPctAuto, w: bool) -> tf::Dimension {
        match v {
            ws::LengthPctAuto::Auto => tf::Dimension::auto(),
            ws::LengthPctAuto::Px(x) => tf::Dimension::length(x),
            ws::LengthPctAuto::Percent(p) => tf::Dimension::percent(p),
            ws::LengthPctAuto::Calc { px, pct } => tf::Dimension::length(self.calc(px, pct, w)),
            ws::LengthPctAuto::Expr(e) => tf::Dimension::length(self.expr(e, w)),
        }
    }

    fn calc(&mut self, px: f32, pct: f32, w: bool) -> f32 {
        if pct == 0.0 {
            return px;
        }
        self.used = true;
        px + pct * if w { self.bw } else { self.bh }
    }

    fn expr(&mut self, e: ws::CalcId, w: bool) -> f32 {
        self.used = true;
        e.resolve(if w { self.bw } else { self.bh })
    }
}

fn is_flexgrid(s: &ComputedStyle) -> bool {
    matches!(
        s.display,
        ws::Display::Flex | ws::Display::InlineFlex | ws::Display::Grid | ws::Display::InlineGrid
    )
}

fn is_inline_level(s: &ComputedStyle) -> bool {
    matches!(
        s.display,
        ws::Display::Inline
            | ws::Display::InlineBlock
            | ws::Display::InlineFlex
            | ws::Display::InlineGrid
    )
}

/// Whether a text-affecting property differs (the owner's paragraphs must be rebuilt).
fn text_differs(a: &ComputedStyle, b: &ComputedStyle) -> bool {
    a.font_family != b.font_family
        || a.font_size != b.font_size
        || a.font_weight != b.font_weight
        || a.font_italic != b.font_italic
        || a.line_height != b.line_height
        || a.letter_spacing != b.letter_spacing
        || a.text_align != b.text_align
        || a.white_space != b.white_space
        || a.overflow_wrap != b.overflow_wrap
        || a.text_transform != b.text_transform
        || a.tabular_nums != b.tabular_nums
        || a.text_overflow != b.text_overflow
        || a.line_clamp != b.line_clamp
        || a.overflow_x != b.overflow_x
        || a.overflow_y != b.overflow_y
        || a.color != b.color
        || a.text_decoration_line != b.text_decoration_line
        || a.text_decoration_color != b.text_decoration_color
}

/// Whether a property that shapes an inline box (its padding/border/margin) or how it takes part
/// in its parent's flow differs.
fn box_differs(a: &ComputedStyle, b: &ComputedStyle) -> bool {
    a.display != b.display
        || a.position != b.position
        || a.padding != b.padding
        || a.margin != b.margin
        || a.border_width != b.border_width
}

fn ov(o: ws::Overflow) -> tf::Overflow {
    match o {
        ws::Overflow::Visible => tf::Overflow::Visible,
        ws::Overflow::Clip => tf::Overflow::Clip,
        ws::Overflow::Hidden => tf::Overflow::Hidden,
        ws::Overflow::Scroll | ws::Overflow::Auto => tf::Overflow::Scroll,
    }
}

fn align_items(a: ws::AlignItems) -> tf::AlignItems {
    match a {
        ws::AlignItems::Normal => tf::AlignItems::NORMAL,
        ws::AlignItems::Start => tf::AlignItems::START,
        ws::AlignItems::End => tf::AlignItems::END,
        ws::AlignItems::FlexStart => tf::AlignItems::FLEX_START,
        ws::AlignItems::FlexEnd => tf::AlignItems::FLEX_END,
        ws::AlignItems::Center => tf::AlignItems::CENTER,
        ws::AlignItems::Baseline => tf::AlignItems::BASELINE,
        ws::AlignItems::Stretch => tf::AlignItems::STRETCH,
    }
}

fn align_content(a: ws::ContentAlign) -> tf::AlignContent {
    match a {
        ws::ContentAlign::Normal => tf::AlignContent::NORMAL,
        ws::ContentAlign::Start => tf::AlignContent::START,
        ws::ContentAlign::End => tf::AlignContent::END,
        ws::ContentAlign::FlexStart => tf::AlignContent::FLEX_START,
        ws::ContentAlign::FlexEnd => tf::AlignContent::FLEX_END,
        ws::ContentAlign::Center => tf::AlignContent::CENTER,
        ws::ContentAlign::SpaceBetween => tf::AlignContent::SPACE_BETWEEN,
        ws::ContentAlign::SpaceAround => tf::AlignContent::SPACE_AROUND,
        ws::ContentAlign::SpaceEvenly => tf::AlignContent::SPACE_EVENLY,
        ws::ContentAlign::Stretch => tf::AlignContent::STRETCH,
    }
}

fn track_min(b: ws::TrackBreadth) -> tf::MinTrackSizingFunction {
    match b {
        ws::TrackBreadth::Auto | ws::TrackBreadth::Fr(_) => tf::MinTrackSizingFunction::auto(),
        ws::TrackBreadth::Px(v) => tf::MinTrackSizingFunction::length(v),
        ws::TrackBreadth::Percent(p) => tf::MinTrackSizingFunction::percent(p),
        ws::TrackBreadth::MinContent => tf::MinTrackSizingFunction::min_content(),
        ws::TrackBreadth::MaxContent => tf::MinTrackSizingFunction::max_content(),
    }
}

fn track_max(b: ws::TrackBreadth) -> tf::MaxTrackSizingFunction {
    match b {
        ws::TrackBreadth::Auto => tf::MaxTrackSizingFunction::auto(),
        ws::TrackBreadth::Fr(f) => tf::MaxTrackSizingFunction::fr(f),
        ws::TrackBreadth::Px(v) => tf::MaxTrackSizingFunction::length(v),
        ws::TrackBreadth::Percent(p) => tf::MaxTrackSizingFunction::percent(p),
        ws::TrackBreadth::MinContent => tf::MaxTrackSizingFunction::min_content(),
        ws::TrackBreadth::MaxContent => tf::MaxTrackSizingFunction::max_content(),
    }
}

fn track(t: &ws::TrackSize, c: &mut Cx) -> tf::TrackSizingFunction {
    match *t {
        ws::TrackSize::Breadth(b) => MinMax {
            min: track_min(b),
            max: track_max(b),
        },
        ws::TrackSize::MinMax(a, b) => MinMax {
            min: track_min(a),
            max: track_max(b),
        },
        ws::TrackSize::FitContent(l) => {
            let limit = c.lp(l, true);
            MinMax {
                min: tf::MinTrackSizingFunction::auto(),
                max: match limit.expand() {
                    tf::ExpandedLengthPercentage::Length(v) => {
                        tf::MaxTrackSizingFunction::fit_content_px(v)
                    }
                    tf::ExpandedLengthPercentage::Percent(p) => {
                        tf::MaxTrackSizingFunction::fit_content_percent(p)
                    }
                    tf::ExpandedLengthPercentage::Calc(_) => tf::MaxTrackSizingFunction::auto(),
                },
            }
        }
    }
}

fn template(list: &[ws::TrackListItem], c: &mut Cx) -> Vec<tf::GridTemplateComponent<String>> {
    list.iter()
        .map(|item| match item {
            ws::TrackListItem::Single(t) => tf::GridTemplateComponent::Single(track(t, c)),
            ws::TrackListItem::Repeat(count, tracks) => {
                tf::GridTemplateComponent::Repeat(tf::GridTemplateRepetition {
                    count: match *count {
                        ws::RepeatCount::Count(n) => tf::RepetitionCount::Count(n),
                        ws::RepeatCount::AutoFill => tf::RepetitionCount::AutoFill,
                        ws::RepeatCount::AutoFit => tf::RepetitionCount::AutoFit,
                    },
                    tracks: tracks.iter().map(|t| track(t, c)).collect(),
                    line_names: Vec::new(),
                })
            }
        })
        .collect()
}

fn grid_line(l: ws::GridLine) -> tf::GridPlacement {
    match l {
        ws::GridLine::Auto => tf::GridPlacement::Auto,
        ws::GridLine::Line(i) => taffy::style_helpers::line(i),
        ws::GridLine::Span(n) => taffy::style_helpers::span(n),
    }
}

fn placement(p: ws::GridPlacement) -> TLine<tf::GridPlacement> {
    TLine {
        start: grid_line(p.start),
        end: grid_line(p.end),
    }
}

fn border_len(w: f32, style: ws::BorderStyle) -> tf::LengthPercentage {
    if matches!(style, ws::BorderStyle::None | ws::BorderStyle::Hidden) {
        tf::LengthPercentage::length(0.0)
    } else {
        tf::LengthPercentage::length(w)
    }
}

fn tedges(e: Rect4<f32>) -> Edges<f32> {
    Edges {
        top: e.0,
        right: e.1,
        bottom: e.2,
        left: e.3,
    }
}

/// (top, right, bottom, left) of a Taffy rect.
type Rect4<T> = (T, T, T, T);

fn trect(r: &TRect<f32>) -> Rect4<f32> {
    (r.top, r.right, r.bottom, r.left)
}

fn para_style() -> tf::Style {
    tf::Style {
        display: tf::Display::Block,
        ..tf::Style::default()
    }
}

fn same_children(tree: &TaffyTree<Ctx>, t: TNode, new: &[TNode]) -> bool {
    tree.child_count(t) == new.len()
        && new
            .iter()
            .enumerate()
            .all(|(i, &c)| tree.get_child_id(t, i) == c)
}

/// Collects the nodes whose cache is empty (they will be recomputed): the dirty path and its children.
fn collect_dirty(tree: &TaffyTree<Ctx>, t: TNode, out: &mut IdSet) {
    if tree.dirty(t).unwrap_or(true) {
        out.insert(t);
        for c in tree.child_ids(t) {
            collect_dirty(tree, c, out);
        }
    }
}

impl Ui {
    // ---- invalidation entry points (called by dom.rs, style.rs, anim.rs, forms.rs) ----
    // All of them must tolerate detached nodes, set `dirty.layout` and `dirty.paint`.

    fn lay_flag(&mut self) {
        self.dirty.layout = true;
        self.dirty.paint = true;
    }

    /// Marks every ancestor of `node` as having a dirty descendant.
    fn lay_mark_desc(&mut self, node: NodeId) {
        let mut cur = self.dom.parent(node);
        while let Some(c) = cur {
            match self.dom.element_mut(c) {
                Some(el) => el.layout.dirty |= D_DESC,
                None => break,
            }
            cur = self.dom.parent(c);
        }
    }

    fn lay_mark(&mut self, node: NodeId, bits: u8) {
        if let Some(el) = self.dom.element_mut(node) {
            el.layout.dirty |= bits;
        }
        self.lay_mark_desc(node);
        self.lay_flag();
    }

    /// Marks `start` and, while it is inline or `contents`, its ancestors up to the first block container:
    /// those are the elements whose paragraphs contain the changed content.
    fn mark_owner_chain(&mut self, start: Option<NodeId>, bits: u8) {
        let mut cur = start;
        let mut last = None;
        while let Some(c) = cur {
            let through = matches!(
                self.style_of(c).map(|s| s.display),
                Some(ws::Display::Inline | ws::Display::Contents)
            );
            let Some(el) = self.dom.element_mut(c) else {
                break;
            };
            el.layout.dirty |= bits;
            last = Some(c);
            if !through {
                break;
            }
            cur = self.dom.parent(c);
        }
        if let Some(l) = last {
            self.lay_mark_desc(l);
        }
        self.lay_flag();
    }

    /// A layout-relevant part of the computed style (`used`) changed.
    pub(crate) fn layout_style_changed(&mut self, node: NodeId) {
        self.lay_flag();
        let new = self.style_arc(node).cloned();
        let cls = self.box_cls(node);
        let fg = new.as_deref().is_some_and(is_flexgrid);
        let Some(el) = self.dom.element_mut(node) else {
            return;
        };
        let old = std::mem::replace(&mut el.layout.snap, new.clone());
        let old_cls = std::mem::replace(&mut el.layout.cls, cls);
        let old_fg = std::mem::replace(&mut el.layout.flexgrid, fg);
        let (text_diff, box_diff) = match (&old, &new) {
            (Some(a), Some(b)) => (text_differs(a, b), box_differs(a, b)),
            _ => (true, true),
        };
        let mut bits = D_STYLE;
        if text_diff {
            bits |= D_PARAS;
        }
        if fg != old_fg {
            bits |= D_CHILDREN | D_PARAS;
        }
        el.layout.dirty |= bits;
        let inline_like = |c: Cls| matches!(c, Cls::Inline | Cls::Contents);
        let owner_affected = cls != old_cls
            || ((text_diff || box_diff) && (inline_like(cls) || inline_like(old_cls)));
        self.lay_mark_desc(node);
        if owner_affected {
            let parent = self.dom.parent(node);
            self.mark_owner_chain(parent, D_CHILDREN | D_PARAS);
        }
    }

    /// The child list of `parent` changed (insert/remove/display change below it).
    pub(crate) fn layout_children_changed(&mut self, parent: NodeId) {
        self.mark_owner_chain(Some(parent), D_CHILDREN | D_PARAS);
    }

    /// The text of a text node changed (the owning paragraph is rebuilt).
    pub(crate) fn layout_text_changed(&mut self, node: NodeId) {
        let parent = self.dom.parent(node);
        self.mark_owner_chain(parent, D_CHILDREN | D_PARAS);
    }

    /// An attribute changed; only a few matter (`src`, `width`, `height`, `rows`, `cols`, `size`, `type`, `value`...).
    pub(crate) fn layout_attr_changed(&mut self, node: NodeId, name: &str) {
        let Some(tag) = self.dom.tag(node) else {
            return;
        };
        if is_replaced_tag(tag) && !matches!(name, "class" | "style" | "id") {
            self.lay_mark(node, D_LEAF);
        }
    }

    /// The content of a form control (value text) changed size-relevantly.
    pub(crate) fn layout_content_changed(&mut self, node: NodeId) {
        self.lay_mark(node, D_LEAF);
    }

    /// A node is being freed: drop its Taffy node and paragraphs.
    pub(crate) fn layout_node_freed(&mut self, node: NodeId) {
        self.lay_flag();
        let Some(el) = self.dom.element_mut(node) else {
            return;
        };
        let paras = std::mem::take(&mut el.layout.paras);
        let rows = std::mem::take(&mut el.layout.rows);
        let tnode = el.layout.tnode.take();
        el.layout.flow.clear();
        el.layout.kids.clear();
        el.layout.box_children.clear();
        for id in paras {
            self.free_para(id);
        }
        let st = &mut self.layout_st;
        for r in rows {
            let _ = st.tree.remove(r);
            st.slots.remove(&r);
        }
        if let Some(t) = tnode {
            let _ = st.tree.remove(t);
            st.slots.remove(&t);
        }
    }

    /// The viewport changed: relayout from the root.
    pub(crate) fn layout_all_dirty(&mut self) {
        self.layout_st.full = true;
        let root = self.dom.root;
        self.lay_mark(root, D_STYLE);
    }

    // ---- box classification ----

    fn box_cls(&self, n: NodeId) -> Cls {
        let Some(s) = self.style_of(n) else {
            return Cls::None;
        };
        match s.display {
            ws::Display::None => return Cls::None,
            ws::Display::Contents => return Cls::Contents,
            _ => {}
        }
        if matches!(s.position, ws::Position::Absolute | ws::Position::Fixed) {
            return Cls::Oof;
        }
        if self.is_atom(n) {
            return Cls::Block;
        }
        if s.display == ws::Display::Inline {
            return if self.inline_has_atom(n) {
                Cls::Block
            } else {
                Cls::Inline
            };
        }
        Cls::Block
    }

    fn text_is_blank(&self, t: NodeId, white_space: ws::WhiteSpace) -> bool {
        let Some(s) = self.dom.text(t) else {
            return true;
        };
        match white_space {
            ws::WhiteSpace::Pre | ws::WhiteSpace::PreWrap => s.is_empty(),
            ws::WhiteSpace::PreLine => s.chars().all(|c| c.is_ascii_whitespace() && c != '\n'),
            _ => s
                .chars()
                .all(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}')),
        }
    }

    /// An element that has no box: it keeps no geometry.
    fn mark_nobox(&mut self, n: NodeId) {
        if let Some(el) = self.dom.element_mut(n) {
            let l = &mut el.layout;
            l.kind = BoxKind::None;
            l.size = Size::ZERO;
            l.parent_box = None;
            l.last = None;
            l.dirty = 0;
            l.box_children.clear();
            l.inline_rects.clear();
        }
    }

    // ---- sync: DOM -> Taffy tree ----

    fn ensure_tnode(&mut self, n: NodeId) -> Option<TNode> {
        let el = self.dom.element(n)?;
        if let Some(t) = el.layout.tnode {
            return Some(t);
        }
        let t = self.layout_st.tree.new_leaf(tf::Style::default()).ok()?;
        self.layout_st.slots.insert(t, Slot::Elem(n));
        let el = self.dom.element_mut(n)?;
        el.layout.tnode = Some(t);
        el.layout.dirty |= D_ALL;
        Some(t)
    }

    /// Distance basis for `calc()` with percentages: the parent's content box from the last pass.
    fn calc_basis(&self, n: NodeId) -> (f32, f32) {
        let vp = self.cx.viewport;
        let Some(p) = self.dom.parent(n).and_then(|p| self.dom.element(p)) else {
            return (vp.w, vp.h);
        };
        let l = &p.layout;
        if l.kind == BoxKind::Block && l.size.w > 0.0 {
            (
                (l.size.w - l.border.horizontal() - l.padding.horizontal()).max(0.0),
                (l.size.h - l.border.vertical() - l.padding.vertical()).max(0.0),
            )
        } else {
            (vp.w, vp.h)
        }
    }

    fn convert_style(&self, n: NodeId, info: Option<&ReplacedInfo>, c: &mut Cx) -> tf::Style {
        let mut st = tf::Style::default();
        let Some(s) = self.style_of(n) else {
            st.display = tf::Display::Block;
            return st;
        };
        let is_root = n == self.dom.root;
        let oof = matches!(s.position, ws::Position::Absolute | ws::Position::Fixed);
        st.display = match s.display {
            ws::Display::Flex | ws::Display::InlineFlex => tf::Display::Flex,
            ws::Display::Grid | ws::Display::InlineGrid => tf::Display::Grid,
            _ if oof
                || s.overflow_x.clips()
                || s.overflow_y.clips()
                || s.display == ws::Display::InlineBlock =>
            {
                tf::Display::FlowRoot
            }
            _ => tf::Display::Block,
        };
        st.box_sizing = if is_root || s.box_sizing == ws::BoxSizing::BorderBox {
            tf::BoxSizing::BorderBox
        } else {
            tf::BoxSizing::ContentBox
        };
        st.overflow = TPoint {
            x: ov(s.overflow_x),
            y: ov(s.overflow_y),
        };
        st.scrollbar_width = 0.0;

        // A static box with a transform or filter contains absolute descendants like a positioned one.
        let transformed =
            !s.transform.is_empty() || !s.filter.is_empty() || !s.backdrop_filter.is_empty();
        let (position, use_inset) = match s.position {
            ws::Position::Static if transformed => (tf::Position::Relative, false),
            ws::Position::Static => (tf::Position::Static, false),
            ws::Position::Relative => (tf::Position::Relative, true),
            ws::Position::Absolute => (tf::Position::Absolute, true),
            ws::Position::Fixed => (tf::Position::Fixed, true),
            ws::Position::Sticky => (tf::Position::Sticky, false),
        };
        st.position = position;
        if use_inset {
            st.inset = TRect {
                left: c.lpa(s.inset.left, true),
                right: c.lpa(s.inset.right, true),
                top: c.lpa(s.inset.top, false),
                bottom: c.lpa(s.inset.bottom, false),
            };
        }

        st.size = TSize {
            width: c.dim(s.width, true),
            height: c.dim(s.height, false),
        };
        if is_root {
            let vp = self.cx.viewport;
            st.size = TSize {
                width: tf::Dimension::length(vp.w),
                height: tf::Dimension::length(vp.h),
            };
        }
        st.min_size = TSize {
            width: c.lpa(s.min_width, true),
            height: c.lpa(s.min_height, false),
        };
        st.max_size = TSize {
            width: c.lpa(s.max_width, true),
            height: c.lpa(s.max_height, false),
        };
        st.aspect_ratio = s.aspect_ratio;
        if let Some(i) = info {
            st.item_is_replaced = self.dom.tag(n) == Some("img");
            st.item_is_compressible_replaced = true;
            st.aspect_ratio = s.aspect_ratio.or(i.ratio);
        }
        st.margin = TRect {
            left: c.lpa(s.margin.left, true),
            right: c.lpa(s.margin.right, true),
            top: c.lpa(s.margin.top, true),
            bottom: c.lpa(s.margin.bottom, true),
        };
        st.padding = TRect {
            left: c.lp(s.padding.left, true),
            right: c.lp(s.padding.right, true),
            top: c.lp(s.padding.top, true),
            bottom: c.lp(s.padding.bottom, true),
        };
        st.border = TRect {
            left: border_len(s.border_width.left, s.border_style.left),
            right: border_len(s.border_width.right, s.border_style.right),
            top: border_len(s.border_width.top, s.border_style.top),
            bottom: border_len(s.border_width.bottom, s.border_style.bottom),
        };

        st.align_items = align_items(s.align_items);
        st.align_self = s.align_self.map(align_items);
        st.justify_items = align_items(s.justify_items);
        st.justify_self = s.justify_self.map(align_items);
        st.align_content = align_content(s.align_content);
        st.justify_content = align_content(s.justify_content);
        st.gap = TSize {
            width: c.lp(s.column_gap, true),
            height: c.lp(s.row_gap, false),
        };

        st.flex_direction = match s.flex_direction {
            ws::FlexDirection::Row => tf::FlexDirection::Row,
            ws::FlexDirection::RowReverse => tf::FlexDirection::RowReverse,
            ws::FlexDirection::Column => tf::FlexDirection::Column,
            ws::FlexDirection::ColumnReverse => tf::FlexDirection::ColumnReverse,
        };
        st.flex_wrap = match s.flex_wrap {
            ws::FlexWrap::NoWrap => tf::FlexWrap::NoWrap,
            ws::FlexWrap::Wrap => tf::FlexWrap::Wrap,
            ws::FlexWrap::WrapReverse => tf::FlexWrap::WrapReverse,
        };
        st.flex_basis = c.dim(s.flex_basis, true);
        st.flex_grow = s.flex_grow;
        st.flex_shrink = s.flex_shrink;

        if matches!(s.display, ws::Display::Grid | ws::Display::InlineGrid) {
            st.grid_template_columns = template(&s.grid_template_columns, c);
            st.grid_template_rows = template(&s.grid_template_rows, c);
            st.grid_auto_columns = s.grid_auto_columns.iter().map(|t| track(t, c)).collect();
            st.grid_auto_rows = s.grid_auto_rows.iter().map(|t| track(t, c)).collect();
            st.grid_auto_flow = match s.grid_auto_flow {
                ws::GridAutoFlow::Row => tf::GridAutoFlow::Row,
                ws::GridAutoFlow::Column => tf::GridAutoFlow::Column,
                ws::GridAutoFlow::RowDense => tf::GridAutoFlow::RowDense,
                ws::GridAutoFlow::ColumnDense => tf::GridAutoFlow::ColumnDense,
            };
        }
        st.grid_row = placement(s.grid_row);
        st.grid_column = placement(s.grid_column);
        st
    }

    /// Converts the style of `n` and stores it on its Taffy node when it differs.
    fn apply_style(&mut self, n: NodeId, t: TNode, info: Option<&ReplacedInfo>) {
        let (bw, bh) = self.calc_basis(n);
        let mut c = Cx {
            bw,
            bh,
            used: false,
        };
        let st = self.convert_style(n, info, &mut c);
        let tree = &mut self.layout_st.tree;
        if tree.style(t).map_or(true, |old| *old != st) {
            let _ = tree.set_style(t, st);
        }
        let snap = self.style_arc(n).cloned();
        let cls = self.box_cls(n);
        let (oof, fixed, fg) = self.style_of(n).map_or((false, false, false), |s| {
            (
                matches!(s.position, ws::Position::Absolute | ws::Position::Fixed),
                s.position == ws::Position::Fixed,
                is_flexgrid(s),
            )
        });
        let Some(el) = self.dom.element_mut(n) else {
            return;
        };
        let l = &mut el.layout;
        l.snap = snap;
        l.cls = cls;
        l.oof = oof;
        l.pfixed = fixed;
        l.flexgrid = fg;
        if c.used {
            if l.calc_used.is_none() {
                self.layout_st.calc_users.push(n);
            }
            l.calc_used = Some((bw, bh));
        } else {
            l.calc_used = None;
        }
    }

    fn row_style(&self, owner: NodeId) -> tf::Style {
        let justify = match self.style_of(owner).map(|s| s.text_align) {
            Some(TextAlign::Center) => tf::AlignContent::CENTER,
            Some(TextAlign::End | TextAlign::Right) => tf::AlignContent::FLEX_END,
            _ => tf::AlignContent::FLEX_START,
        };
        tf::Style {
            display: tf::Display::Flex,
            flex_wrap: tf::FlexWrap::Wrap,
            align_items: tf::AlignItems::BASELINE,
            justify_content: justify,
            ..tf::Style::default()
        }
    }

    /// Syncs the Taffy node of `n` and, recursively, the dirty part of its subtree.
    fn sync_elem(&mut self, n: NodeId) {
        let Some(el) = self.dom.element(n) else {
            return;
        };
        if el.layout.dirty == 0 {
            return;
        }
        let Some(t) = self.ensure_tnode(n) else {
            return;
        };
        let Some(el) = self.dom.element_mut(n) else {
            return;
        };
        let dirty = el.layout.dirty;
        el.layout.dirty = 0;
        let replaced = n != self.dom.root && self.dom.tag(n).is_some_and(is_replaced_tag);

        if replaced
            && dirty & (D_STYLE | D_LEAF) != 0
            && let Some(info) = self.replaced_info(n)
        {
            self.apply_style(n, t, Some(&info));
            let tree = &mut self.layout_st.tree;
            let _ = tree.set_node_context(t, Some(Ctx::Replaced(info)));
            if tree.child_count(t) > 0 {
                let _ = tree.set_children(t, &[]);
            }
            if let Some(el) = self.dom.element_mut(n) {
                // Forces the result to be copied again (a textarea's scroll size follows its text).
                el.layout.last = None;
                el.layout.kids.clear();
                el.layout.flow.clear();
            }
            return;
        }
        if dirty & D_STYLE != 0 {
            self.apply_style(n, t, None);
        }
        if dirty & (D_CHILDREN | D_PARAS) != 0 {
            self.sync_children(n, t, dirty & D_PARAS != 0);
        }
        let Some(el) = self.dom.element_mut(n) else {
            return;
        };
        let kids = std::mem::take(&mut el.layout.kids);
        for &k in &kids {
            if self.dom.element(k).is_some_and(|e| e.layout.dirty != 0) {
                self.sync_elem(k);
            }
        }
        if let Some(el) = self.dom.element_mut(n) {
            el.layout.kids = kids;
        }
    }

    /// The children of `node` with `display:contents` elements and generated boxes flattened, in order.
    fn flatten(&mut self, node: NodeId, out: &mut Vec<Entry>) {
        let (before, after) = match self.dom.element(node) {
            Some(e) => (e.pseudo[0], e.pseudo[1]),
            None => return,
        };
        if let Some(b) = before {
            self.flatten_entry(b, out);
        }
        let kids = self.dom.children(node).to_vec();
        for c in kids {
            if self.dom.text(c).is_some() {
                out.push(Entry::Text(c));
            } else {
                self.flatten_entry(c, out);
            }
        }
        if let Some(a) = after {
            self.flatten_entry(a, out);
        }
    }

    fn flatten_entry(&mut self, e: NodeId, out: &mut Vec<Entry>) {
        match self.box_cls(e) {
            Cls::None => self.mark_nobox(e),
            Cls::Contents => {
                self.mark_nobox(e);
                self.flatten(e, out);
            }
            cls => out.push(Entry::Elem(e, cls)),
        }
    }

    /// Out-of-flow descendants of the inline element `n` (they are laid out by the paragraph's owner).
    fn collect_oof(&mut self, n: NodeId, items: &mut Vec<Item>) {
        let kids = self.dom.children(n).to_vec();
        for c in kids {
            if self.dom.element(c).is_none() {
                continue;
            }
            match self.box_cls(c) {
                Cls::Oof => items.push(Item::Oof(c)),
                Cls::Inline | Cls::Contents => self.collect_oof(c, items),
                _ => {}
            }
        }
    }

    fn flush_run(
        &mut self,
        white_space: ws::WhiteSpace,
        run: &mut Vec<NodeId>,
        items: &mut Vec<Item>,
    ) {
        if run.is_empty() {
            return;
        }
        let list = std::mem::take(run);
        let blank = list
            .iter()
            .all(|&n| self.dom.text(n).is_some() && self.text_is_blank(n, white_space));
        if blank {
            return;
        }
        let elements: SmallVec<[NodeId; 4]> = list
            .iter()
            .copied()
            .filter(|&n| self.dom.element(n).is_some())
            .collect();
        items.push(Item::Para(list));
        for e in elements {
            self.collect_oof(e, items);
        }
    }

    fn order_of(&self, it: &Item) -> i32 {
        match it {
            Item::Elem(n) | Item::Oof(n) => self.style_of(*n).map_or(0, |s| s.order),
            _ => 0,
        }
    }

    fn build_items(&mut self, owner: NodeId, entries: Vec<Entry>, flexgrid: bool) -> Vec<Item> {
        let white_space = self
            .style_of(owner)
            .map_or(ws::WhiteSpace::Normal, |s| s.white_space);
        let mut items: Vec<Item> = Vec::with_capacity(entries.len());
        if flexgrid {
            for e in entries {
                match e {
                    Entry::Text(t) => {
                        if !self.text_is_blank(t, white_space) {
                            items.push(Item::Para(vec![t]));
                        }
                    }
                    Entry::Elem(n, Cls::Oof) => items.push(Item::Oof(n)),
                    Entry::Elem(n, _) => items.push(Item::Elem(n)),
                }
            }
            items.sort_by_key(|it| self.order_of(it));
            return items;
        }
        let mut run: Vec<NodeId> = Vec::new();
        let mut atoms: Vec<NodeId> = Vec::new();
        for e in entries {
            match e {
                Entry::Text(t) => {
                    if !atoms.is_empty() {
                        if self.text_is_blank(t, white_space) {
                            continue;
                        }
                        items.push(Item::Row(std::mem::take(&mut atoms)));
                    }
                    run.push(t);
                }
                Entry::Elem(n, Cls::Oof) => items.push(Item::Oof(n)),
                Entry::Elem(n, Cls::Inline) => {
                    if !atoms.is_empty() {
                        items.push(Item::Row(std::mem::take(&mut atoms)));
                    }
                    if let Some(el) = self.dom.element_mut(n)
                        && el.layout.kind == BoxKind::Block
                    {
                        el.layout.kind = BoxKind::None;
                    }
                    run.push(n);
                }
                Entry::Elem(n, _) => {
                    self.flush_run(white_space, &mut run, &mut items);
                    if self.style_of(n).is_some_and(is_inline_level) {
                        atoms.push(n);
                    } else {
                        if !atoms.is_empty() {
                            items.push(Item::Row(std::mem::take(&mut atoms)));
                        }
                        items.push(Item::Elem(n));
                    }
                }
            }
        }
        self.flush_run(white_space, &mut run, &mut items);
        if !atoms.is_empty() {
            items.push(Item::Row(atoms));
        }
        items
    }

    fn free_para(&mut self, id: ParaId) {
        let st = &mut self.layout_st;
        if let Some(meta) = st.para_meta.remove(id) {
            let _ = st.tree.remove(meta.tnode);
            st.slots.remove(&meta.tnode);
        }
        if let Some(p) = st.paras.remove(id) {
            for e in p.inline_elements {
                if let Some(el) = self.dom.element_mut(e) {
                    el.layout.kind = BoxKind::None;
                    el.layout.inline_rects.clear();
                    el.layout.inline_owner = None;
                }
            }
        }
    }

    /// A paragraph for `list`: an unchanged old one, or a freshly built one (None when it has no content).
    fn take_para(
        &mut self,
        owner: NodeId,
        list: Vec<NodeId>,
        rebuild: bool,
        old: &mut [Option<ParaId>],
    ) -> Option<(ParaId, TNode)> {
        if !rebuild {
            for slot in old.iter_mut() {
                if let Some(id) = *slot
                    && let Some(meta) = self.layout_st.para_meta.get(id)
                    && meta.items == list
                {
                    let t = meta.tnode;
                    *slot = None;
                    return Some((id, t));
                }
            }
        }
        let p = self.inline_build(owner, &list)?;
        let st = &mut self.layout_st;
        let id = st.paras.insert(p);
        let t = st
            .tree
            .new_leaf_with_context(para_style(), Ctx::Para(id))
            .ok()?;
        st.slots.insert(t, Slot::Para(id));
        st.para_meta.insert(
            id,
            ParaMeta {
                items: list,
                tnode: t,
                last: None,
            },
        );
        Some((id, t))
    }

    /// Re-derives the Taffy children of container `n` (node `t`) from its DOM children.
    fn sync_children(&mut self, n: NodeId, t: TNode, rebuild_paras: bool) {
        let mut entries = Vec::new();
        self.flatten(n, &mut entries);
        let flexgrid = self.style_of(n).is_some_and(is_flexgrid);
        let items = self.build_items(n, entries, flexgrid);

        let Some(el) = self.dom.element_mut(n) else {
            return;
        };
        let old_paras = std::mem::take(&mut el.layout.paras);
        let mut old_rows = std::mem::take(&mut el.layout.rows);
        old_rows.reverse();
        let mut old_paras: Vec<Option<ParaId>> = old_paras.into_iter().map(Some).collect();

        let mut children: Vec<TNode> = Vec::with_capacity(items.len());
        let mut flow: Vec<BoxChild> = Vec::with_capacity(items.len());
        let mut kids: Vec<NodeId> = Vec::new();
        let mut paras: Vec<ParaId> = Vec::new();
        let mut rows: Vec<TNode> = Vec::new();
        for item in items {
            match item {
                Item::Elem(c) => {
                    if let Some(ct) = self.ensure_tnode(c) {
                        children.push(ct);
                        flow.push(BoxChild::Node(c));
                        kids.push(c);
                    }
                }
                Item::Oof(c) => {
                    if let Some(ct) = self.ensure_tnode(c) {
                        children.push(ct);
                        kids.push(c);
                    }
                }
                Item::Para(list) => {
                    if let Some((id, pt)) = self.take_para(n, list, rebuild_paras, &mut old_paras) {
                        children.push(pt);
                        flow.push(BoxChild::Para(id));
                        paras.push(id);
                    }
                }
                Item::Row(atoms) => {
                    let mut at: SmallVec<[TNode; 8]> = SmallVec::new();
                    for &a in &atoms {
                        if let Some(x) = self.ensure_tnode(a) {
                            at.push(x);
                            flow.push(BoxChild::Node(a));
                            kids.push(a);
                        }
                    }
                    if at.is_empty() {
                        continue;
                    }
                    let style = self.row_style(n);
                    let st = &mut self.layout_st;
                    let rt = match old_rows.pop() {
                        Some(r) => r,
                        None => match st.tree.new_leaf(style.clone()) {
                            Ok(r) => {
                                st.slots.insert(r, Slot::Row);
                                r
                            }
                            Err(_) => continue,
                        },
                    };
                    if st.tree.style(rt).map_or(true, |s| *s != style) {
                        let _ = st.tree.set_style(rt, style);
                    }
                    if !same_children(&st.tree, rt, &at) {
                        let _ = st.tree.set_children(rt, &at);
                    }
                    children.push(rt);
                    rows.push(rt);
                }
            }
        }

        let tree = &mut self.layout_st.tree;
        if !same_children(tree, t, &children) {
            let _ = tree.set_children(t, &children);
        }
        for id in old_paras.into_iter().flatten() {
            self.free_para(id);
        }
        let st = &mut self.layout_st;
        for r in old_rows {
            let _ = st.tree.remove(r);
            st.slots.remove(&r);
        }
        if let Some(el) = self.dom.element_mut(n) {
            let l = &mut el.layout;
            l.paras = paras;
            l.rows = rows;
            l.flow = flow;
            l.kids = kids;
        }
    }

    // ---- compute ----

    fn compute(&mut self, root: TNode) {
        let vp = self.cx.viewport;
        let avail = TSize {
            width: AvailableSpace::Definite(vp.w),
            height: AvailableSpace::Definite(vp.h),
        };
        let LayoutState { tree, paras, .. } = &mut self.layout_st;
        let fonts = &mut self.fonts;
        let _ = tree.compute_layout_with_measure(
            root,
            avail,
            |inputs: LayoutInput, _id, ctx, style| -> LayoutOutput {
                match ctx {
                    Some(Ctx::Para(id)) => {
                        let mode = inputs.run_mode;
                        let Some(p) = paras.get(*id) else {
                            return taffy::compute_leaf_layout(
                                inputs,
                                style,
                                |_, _| 0.0,
                                |_, _| TSize::ZERO,
                            );
                        };
                        let mut out = taffy::compute_leaf_layout(
                            inputs,
                            style,
                            |_, _| 0.0,
                            |known, avail| {
                                let s = inline_measure(fonts, p, known.width, avail.width);
                                TSize {
                                    width: s.w,
                                    height: s.h,
                                }
                            },
                        );
                        if mode == RunMode::PerformLayout {
                            out.baselines.first =
                                Some(inline_first_baseline(fonts, p, out.size.width));
                        }
                        out
                    }
                    Some(Ctx::Replaced(info)) => taffy::compute_leaf_layout(
                        inputs,
                        style,
                        |_, _| 0.0,
                        |known, avail| measure_replaced(fonts, info, known, avail),
                    ),
                    None => {
                        taffy::compute_leaf_layout(inputs, style, |_, _| 0.0, |_, _| TSize::ZERO)
                    }
                }
            },
        );
    }

    // ---- copy: Taffy -> NodeLayout ----

    fn walk(
        &mut self,
        t: TNode,
        off: Point,
        pbox: Option<NodeId>,
        hoisted: bool,
        dirty: &IdSet,
        count: &mut u32,
    ) {
        let Some(slot) = self.layout_st.slots.get(&t).copied() else {
            return;
        };
        let lay = *self.layout_st.tree.unrounded_layout(t);
        match slot {
            Slot::Row => {
                let o = Point::new(off.x + lay.location.x, off.y + lay.location.y);
                let kids: SmallVec<[TNode; 8]> = self.layout_st.tree.child_ids(t).collect();
                for c in kids {
                    self.walk(c, o, pbox, false, dirty, count);
                }
            }
            Slot::Para(id) => {
                let Some(meta) = self.layout_st.para_meta.get_mut(id) else {
                    return;
                };
                if meta.last == Some(lay) {
                    return;
                }
                meta.last = Some(lay);
                if let Some(p) = self.layout_st.paras.get_mut(id) {
                    p.loc = Point::new(off.x + lay.location.x, off.y + lay.location.y);
                    p.size = Size::new(lay.size.width, lay.size.height);
                }
                self.inline_finalize(id);
                *count += 1;
            }
            Slot::Elem(n) => self.walk_elem(t, n, lay, off, pbox, hoisted, dirty, count),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_elem(
        &mut self,
        t: TNode,
        n: NodeId,
        lay: taffy::Layout,
        off: Point,
        pbox: Option<NodeId>,
        hoisted: bool,
        dirty: &IdSet,
        count: &mut u32,
    ) {
        let Some(el) = self.dom.element(n) else {
            return;
        };
        // Out-of-flow boxes are reached through their containing block's hoisted list only.
        if el.layout.oof != hoisted {
            return;
        }
        let textarea = el.tag == "textarea";
        let fixed = el.layout.pfixed;
        let loc = Point::new(off.x + lay.location.x, off.y + lay.location.y);
        let nl = &el.layout;
        let changed = nl.last != Some(lay)
            || nl.loc != loc
            || nl.parent_box != pbox
            || nl.kind != BoxKind::Block
            || nl.fixed != fixed;
        if changed {
            let size = Size::new(lay.size.width, lay.size.height);
            let border = tedges(trect(&lay.border));
            let padding = tedges(trect(&lay.padding));
            let pw = (size.w - border.horizontal()).max(0.0);
            let ph = (size.h - border.vertical()).max(0.0);
            let ov = lay.scrollable_overflow_rect;
            let sw = ov.right.max(pw);
            let mut sh = ov.bottom.max(ph);
            if textarea {
                let cw = (pw - padding.horizontal()).max(0.0);
                sh = sh.max(self.form_text_height(n, cw) + padding.vertical());
            }
            if let Some(el) = self.dom.element_mut(n) {
                let l = &mut el.layout;
                l.kind = BoxKind::Block;
                l.parent_box = pbox;
                l.fixed = fixed;
                l.loc = loc;
                l.size = size;
                l.border = border;
                l.padding = padding;
                l.scroll_size = Size::new(sw, sh);
                l.last = Some(lay);
            }
            *count += 1;
        }
        if !(changed || self.layout_st.full || dirty.contains(&t)) {
            return;
        }
        let kids: SmallVec<[TNode; 16]> = self.layout_st.tree.child_ids(t).collect();
        for c in kids {
            self.walk(c, Point::ZERO, Some(n), false, dirty, count);
        }
        let hoist: SmallVec<[TNode; 4]> = self
            .layout_st
            .tree
            .hoisted_children(t)
            .map(|h| h.iter().copied().collect())
            .unwrap_or_default();
        let mut extra: SmallVec<[NodeId; 4]> = SmallVec::new();
        for &h in &hoist {
            self.walk(h, Point::ZERO, Some(n), true, dirty, count);
            if let Some(Slot::Elem(m)) = self.layout_st.slots.get(&h) {
                extra.push(*m);
            }
        }
        if let Some(el) = self.dom.element_mut(n) {
            let l = &mut el.layout;
            if extra.is_empty() {
                if l.box_children != l.flow {
                    l.box_children.clone_from(&l.flow);
                }
            } else {
                let mut v = l.flow.clone();
                v.extend(extra.iter().map(|&m| BoxChild::Node(m)));
                if l.box_children != v {
                    l.box_children = v;
                }
            }
        }
    }

    /// Re-syncs nodes whose `calc()` basis (parent content box) changed; true when another pass is needed.
    fn calc_recheck(&mut self) -> bool {
        let users = std::mem::take(&mut self.layout_st.calc_users);
        let mut keep = Vec::with_capacity(users.len());
        let mut redo = false;
        for n in users {
            let Some(used) = self.dom.element(n).and_then(|e| e.layout.calc_used) else {
                continue;
            };
            let (bw, bh) = self.calc_basis(n);
            if (bw - used.0).abs() > 0.5 || (bh - used.1).abs() > 0.5 {
                self.lay_mark(n, D_STYLE);
                redo = true;
            }
            keep.push(n);
        }
        self.layout_st.calc_users = keep;
        redo
    }

    /// Syncs the box tree with styles/DOM and computes layout for dirty subtrees; fills `NodeLayout` and the
    /// paragraphs' final text layouts and inline rects; updates `UiStats::relaid`. Clears `dirty.layout`, sets
    /// `dirty.paint`.
    pub(crate) fn relayout(&mut self) {
        let root = self.dom.root;
        let Some(rt) = self.ensure_tnode(root) else {
            self.dirty.layout = false;
            self.dirty.paint = true;
            return;
        };
        let mut dirty = std::mem::take(&mut self.layout_st.dirty_set);
        let mut relaid = 0u32;
        for _ in 0..3 {
            self.sync_elem(root);
            dirty.clear();
            collect_dirty(&self.layout_st.tree, rt, &mut dirty);
            self.compute(rt);
            self.walk(rt, Point::ZERO, None, false, &dirty, &mut relaid);
            self.layout_st.full = false;
            if !self.calc_recheck() {
                break;
            }
        }
        self.layout_st.dirty_set = dirty;
        self.stats.relaid = relaid;
        self.stats.nodes = self
            .dom
            .nodes
            .values()
            .filter(|n| matches!(n.data, NodeData::Element(_)))
            .count() as u32;
        self.dirty.layout = false;
        self.dirty.paint = true;
    }
}
