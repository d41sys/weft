//! Paint: walks the box tree (`NodeLayout::box_children`) in CSS painting
//! order (stacking contexts, z-index, positioned layers) and produces the
//! `DisplayList` plus the hit-test list.
//!
//! OWNER: paint agent. Form controls, carets, selections and scrollbars are
//! drawn by `controls.rs` (controls agent) through the functions declared
//! there; call them at the points documented on each.
//!
//! Painting order. A stacking context (root, opacity/transform/filter/backdrop/blend,
//! fixed/sticky, z-index on a positioned box or a flex/grid item) paints: its own box,
//! negative-z contexts, in-flow block backgrounds (pass 1), inline content and atomic
//! boxes (pass 2), z:0 contexts and positioned boxes in tree order, positive-z contexts,
//! scrollbars, outline. Contexts and positioned boxes anywhere below (not inside another
//! context) are hoisted into the nearest context's lists together with the clip chain
//! they sit under, so a `z-index` inside a `position: relative` wrapper competes in the
//! outer context, as in CSS. Inline-blocks, replaced elements and flex/grid items paint
//! atomically in pass 2.
//!
//! Approximations: `double` borders paint solid; text underline position treats the
//! font's underline offset as the stroke centre; the canvas background propagated from
//! `html`/`body` fills the viewport; inline box fragments are sliced (no border/radius on
//! the cut edges); a fully transparent `opacity: 0` layer still records hits.

use std::sync::Arc;
use std::time::Instant;

use slotmap::Key;
use weft_base::{BlendMode, Color, Edges, Point, Radii, Rect, Size, Transform};
use weft_gfx::{BorderKind, Cmd, DisplayList, GradientStop, Layer, Paint};
use weft_style::{
    BgImage, BgSize, BorderStyle, ColorStop, ComputedStyle, Display, PointerEvents, Position,
    RadialShape, TextDecorationLine, Visibility,
};
use weft_text::{FontMetrics, TextLayout};

use crate::geom::resolve_radii;
use crate::inline::ParaId;
use crate::layout::{BoxChild, BoxKind};
use crate::replaced::is_replaced_tag;
use crate::{NodeId, Ui};

/// One hit-test entry, recorded in paint order (later = on top).
#[derive(Clone, Debug)]
pub(crate) struct HitEntry {
    /// The element a hit resolves to.
    pub node: NodeId,
    /// Hit area in the node's local space (border box, or an inline fragment rect in the owner's space).
    pub rect: Rect,
    /// Window → that local space (identity when no transform is involved).
    pub inverse: Transform,
    /// Window-space clip (bounding box of all enclosing clips).
    pub clip: Rect,
}

/// Global paint state (field `Ui::paint_st`).
#[derive(Default)]
pub(crate) struct PaintState {
    pub list: DisplayList,
    pub hits: Vec<HitEntry>,
    pub layers: Vec<(NodeId, Rect, &'static str)>,
    pub highlight: Option<NodeId>,
    /// `form_caret_phase` at the last paint; a change forces a repaint.
    pub caret_phase: u64,
    /// Scratch clip chain, kept to reuse its allocation between paints.
    chain: Vec<ClipRec>,
}

/// Larger than any window; the initial window-space clip.
const HUGE: f32 = 1.0e7;

#[derive(Clone, Copy)]
struct ClipRec {
    rect: Rect,
    radii: Radii,
}

/// A box hoisted into a stacking context's z-ordered lists.
struct Item {
    node: NodeId,
    origin: Point,
    z: i32,
    /// A full stacking context (own layer and lists) versus a positioned `z-index: auto` box.
    ctx: bool,
    /// Clips between the context root and the item, replayed when it paints.
    clips: Vec<ClipRec>,
}

#[derive(Default)]
struct Lists {
    neg: Vec<Item>,
    zero: Vec<Item>,
    pos: Vec<Item>,
}

impl Lists {
    fn add(&mut self, it: Item) {
        match it.z.cmp(&0) {
            std::cmp::Ordering::Less => self.neg.push(it),
            std::cmp::Ordering::Equal => self.zero.push(it),
            std::cmp::Ordering::Greater => self.pos.push(it),
        }
    }
}

#[derive(Clone, Copy)]
enum Class {
    /// Creates a stacking context with this z-index.
    Context(i32),
    /// Positioned, `z-index: auto`.
    PosAuto,
    /// Painted atomically as inline content.
    Atomic,
    /// In-flow block.
    Normal,
}

/// Copy of the layout numbers a paint step needs (so no borrow of the DOM is held).
#[derive(Clone, Copy)]
struct Geo {
    kind: BoxKind,
    size: Size,
    border: Edges<f32>,
    padding: Edges<f32>,
    loc: Point,
    fixed: bool,
    scroll_size: Size,
    scroll: Point,
    kids: bool,
}

/// Where a box's children live: `origin` is its border-box origin in the emission space,
/// `content` the same shifted by its scroll offset.
struct Walk {
    origin: Point,
    content: Point,
    flexish: bool,
    clip: Option<ClipRec>,
}

/// Mutable state of one paint pass.
struct Cx {
    cmds: Vec<Cmd>,
    hits: Vec<HitEntry>,
    layers: Vec<(NodeId, Rect, &'static str)>,
    /// Emission space → window.
    to_window: Transform,
    /// Window → emission space (`None` when singular).
    from_window: Option<Transform>,
    /// Window-space bounding box of the open clips.
    clip_win: Rect,
    /// Open clips in emission space (monotonic across layers).
    chain: Vec<ClipRec>,
    viewport: Rect,
    now: Instant,
    /// `html` or `body` when its background paints the whole canvas.
    canvas_src: Option<NodeId>,
}

impl Cx {
    /// Whether `r` (emission space) can show inside the viewport and the open clips.
    fn visible(&self, r: &Rect) -> bool {
        if self.clip_win.is_empty() {
            return false;
        }
        let w = if self.to_window.is_identity() {
            *r
        } else {
            self.to_window.map_rect(r)
        };
        let cull = self.clip_win.intersect(&self.viewport);
        !cull.is_empty() && w.intersects(&cull)
    }

    /// Opens a clip; `emit` also writes the command (false while only collecting). Returns the previous window clip.
    fn push_clip(&mut self, rec: ClipRec, emit: bool) -> Rect {
        if emit {
            self.cmds.push(Cmd::PushClip {
                rect: rec.rect,
                radii: rec.radii,
            });
        }
        self.chain.push(rec);
        let prev = self.clip_win;
        let w = if self.to_window.is_identity() {
            rec.rect
        } else {
            self.to_window.map_rect(&rec.rect)
        };
        self.clip_win = prev.intersect(&w);
        prev
    }

    fn pop_clip(&mut self, prev: Rect, emit: bool) {
        self.chain.pop();
        self.clip_win = prev;
        if emit {
            self.cmds.push(Cmd::PopClip);
        }
    }

    /// Records a hit area `rect` given in the local space whose origin sits at `space` in emission space.
    fn hit(&mut self, node: NodeId, rect: Rect, space: Point) {
        let Some(f) = self.from_window else { return };
        if self.clip_win.is_empty() {
            return;
        }
        self.hits.push(HitEntry {
            node,
            rect,
            inverse: f.then(&Transform::translate(-space.x, -space.y)),
            clip: self.clip_win,
        });
    }
}

fn is_flexish(d: Display) -> bool {
    matches!(
        d,
        Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
    )
}

/// Border box plus outer shadows and outline: everything the box itself can draw.
fn visual_bounds(style: &ComputedStyle, rect: &Rect) -> Rect {
    let mut r = *rect;
    for s in &style.box_shadow {
        if !s.inset {
            r = r.union(
                &rect
                    .translate(Point::new(s.x, s.y))
                    .outset(s.spread.max(0.0) + s.blur.max(0.0) * 1.5 + 1.0),
            );
        }
    }
    if side_kind(style.outline_style).is_some() && style.outline_width > 0.0 {
        r = r.union(&rect.outset(style.outline_offset.max(0.0) + style.outline_width));
    }
    r
}

fn side_kind(s: BorderStyle) -> Option<BorderKind> {
    match s {
        BorderStyle::None | BorderStyle::Hidden => None,
        BorderStyle::Solid | BorderStyle::Double => Some(BorderKind::Solid),
        BorderStyle::Dashed => Some(BorderKind::Dashed),
        BorderStyle::Dotted => Some(BorderKind::Dotted),
    }
}

fn grow_radii(r: &Radii, d: f32) -> Radii {
    let g = |v: f32| if v > 0.0 { (v + d).max(0.0) } else { 0.0 };
    Radii {
        tl: g(r.tl),
        tr: g(r.tr),
        br: g(r.br),
        bl: g(r.bl),
    }
}

/// First reason a style needs a compositing layer or stacking context, for `Ui::layers`.
fn layer_reason(style: &ComputedStyle) -> Option<&'static str> {
    if !style.transform.is_empty() {
        Some("transform")
    } else if style.opacity < 1.0 {
        Some("opacity")
    } else if !style.filter.is_empty() {
        Some("filter")
    } else if !style.backdrop_filter.is_empty() {
        Some("backdrop-filter")
    } else if style.mix_blend_mode != BlendMode::Normal {
        Some("blend")
    } else if style.z_index.is_some() {
        Some("z-index")
    } else {
        None
    }
}

/// Whether the style needs an offscreen compositing layer (as opposed to ordering only).
fn compositing(style: &ComputedStyle) -> bool {
    style.opacity < 1.0
        || !style.transform.is_empty()
        || !style.filter.is_empty()
        || !style.backdrop_filter.is_empty()
        || style.mix_blend_mode != BlendMode::Normal
}

/// CSS colour-stop fix-up: positions resolve against the gradient line length `len` (px),
/// first/last default to 0/1, positions never decrease, unset runs spread evenly.
fn gradient_stops(stops: &[ColorStop], len: f32) -> Arc<[GradientStop]> {
    let n = stops.len();
    if n == 0 {
        return Arc::from(Vec::new());
    }
    let len = len.max(1e-3);
    let mut pos: Vec<f32> = stops
        .iter()
        .map(|s| s.pos.map_or(f32::NAN, |l| l.resolve(len) / len))
        .collect();
    if pos[0].is_nan() {
        pos[0] = 0.0;
    }
    if pos[n - 1].is_nan() {
        pos[n - 1] = 1.0;
    }
    let mut max = f32::NEG_INFINITY;
    for p in pos.iter_mut() {
        if !p.is_nan() {
            if *p < max {
                *p = max;
            } else {
                max = *p;
            }
        }
    }
    let mut i = 1;
    while i < n {
        if pos[i].is_nan() {
            let mut j = i;
            while pos[j].is_nan() {
                j += 1;
            }
            let (a, b) = (pos[i - 1], pos[j]);
            let cnt = (j - i + 1) as f32;
            for k in i..j {
                pos[k] = a + (b - a) * ((k - i + 1) as f32) / cnt;
            }
            i = j;
        }
        i += 1;
    }
    stops
        .iter()
        .zip(pos)
        .map(|(s, p)| GradientStop {
            offset: p,
            color: s.color,
        })
        .collect()
}

/// CSS gradient line of a linear gradient over `r` (angle 0 = up, clockwise): through the centre,
/// long enough that the corners take the 0 % and 100 % colours.
fn linear_line(angle: f32, r: &Rect) -> (Point, Point) {
    let (s, c) = angle.sin_cos();
    let len = (r.w * s).abs() + (r.h * c).abs();
    let ctr = r.center();
    let (dx, dy) = (s * len * 0.5, -c * len * 0.5);
    (
        Point::new(ctr.x - dx, ctr.y - dy),
        Point::new(ctr.x + dx, ctr.y + dy),
    )
}

/// Baseline (layout coordinates) of the line a run rect sits on.
fn line_baseline(layout: &TextLayout, r: &Rect) -> f32 {
    let cy = r.y + r.h * 0.5;
    let mut best: Option<(f32, f32)> = None;
    for l in &layout.lines {
        let d = if cy < l.y {
            l.y - cy
        } else if cy > l.y + l.height {
            cy - (l.y + l.height)
        } else {
            0.0
        };
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, l.baseline));
        }
    }
    best.map_or(r.bottom(), |b| b.1)
}

type Deco = (u16, TextDecorationLine, Color, FontMetrics);

/// Underline/overline (`after == false`, under the glyphs) or line-through (`after == true`) rects.
fn push_decos(out: &mut Vec<Cmd>, layout: &TextLayout, origin: Point, decos: &[Deco], after: bool) {
    for (run, d, color, m) in decos {
        if color.a <= 0.0 || (after && !d.line_through) || (!after && !(d.underline || d.overline))
        {
            continue;
        }
        let t = m.underline_thickness.max(0.75);
        let off = if m.underline_offset > 0.0 {
            m.underline_offset
        } else {
            m.descent * 0.5
        };
        for r in layout.run_rects(*run) {
            if r.w <= 0.0 {
                continue;
            }
            let base = line_baseline(layout, &r);
            let mut line = |centre: f32| {
                out.push(Cmd::Rect {
                    rect: Rect::new(origin.x + r.x, origin.y + centre - t * 0.5, r.w, t),
                    radii: Radii::ZERO,
                    paint: Paint::Solid(*color),
                });
            };
            if after {
                line(base - m.x_height * 0.5);
            } else {
                if d.underline {
                    line(base + off);
                }
                if d.overline {
                    line(base - m.ascent);
                }
            }
        }
    }
}

impl Ui {
    /// Rebuilds `paint_st.list`, `hits`, `layers` from the current layout and scroll state
    /// (clear colour, size and scale from the Ui). Clears `dirty.paint`. Called by the frame loop only
    /// when `dirty.paint` is set or the caret phase changed.
    pub(crate) fn paint(&mut self, now: Instant) {
        self.dirty.paint = false;
        let vp = self.cx.viewport;
        let mut cx = Cx {
            cmds: std::mem::take(&mut self.paint_st.list.cmds),
            hits: std::mem::take(&mut self.paint_st.hits),
            layers: std::mem::take(&mut self.paint_st.layers),
            to_window: Transform::IDENTITY,
            from_window: Some(Transform::IDENTITY),
            clip_win: Rect::new(-HUGE, -HUGE, 2.0 * HUGE, 2.0 * HUGE),
            chain: std::mem::take(&mut self.paint_st.chain),
            viewport: Rect::new(0.0, 0.0, vp.w, vp.h),
            now,
            canvas_src: None,
        };
        cx.cmds.clear();
        cx.hits.clear();
        cx.layers.clear();
        cx.chain.clear();

        cx.canvas_src = self.canvas_source();
        if let Some(src) = cx.canvas_src
            && let Some(style) = self.style_arc(src).cloned()
        {
            let view = cx.viewport;
            self.paint_background(&mut cx, &style, view, Radii::ZERO, Edges::all(0.0));
        }
        let root = self.dom.root;
        self.paint_context(&mut cx, root, Point::ZERO);
        if let Some(h) = self.paint_st.highlight {
            self.paint_highlight(&mut cx.cmds, h);
        }

        self.paint_st.list.cmds = cx.cmds;
        self.paint_st.list.clear = self.clear;
        self.paint_st.list.size = vp;
        self.paint_st.list.scale = self.scale;
        self.paint_st.hits = cx.hits;
        self.paint_st.layers = cx.layers;
        self.paint_st.chain = cx.chain;
    }

    // ---- public API owned by this module ----

    /// Deepest element at `pos` that takes pointer events.
    pub fn hit_test(&self, pos: Point) -> Option<NodeId> {
        for h in self.paint_st.hits.iter().rev() {
            if !h.clip.contains(pos) || !h.rect.contains(h.inverse.apply(pos)) {
                continue;
            }
            if self.dom.element(h.node).is_some() {
                return Some(h.node);
            }
        }
        None
    }

    /// Draws an inspector highlight (content/padding/border/margin boxes) over `node`.
    pub fn set_highlight(&mut self, node: Option<NodeId>) {
        self.paint_st.highlight = node;
        self.dirty.paint = true;
    }

    /// Compositing layers of the last paint: (node, bounds in window space, reason).
    pub fn layers(&self) -> Vec<(NodeId, Rect, &'static str)> {
        self.paint_st.layers.clone()
    }

    // ---- geometry helpers ----

    fn geo(&self, node: NodeId) -> Option<Geo> {
        let el = self.dom.element(node)?;
        let l = &el.layout;
        Some(Geo {
            kind: l.kind,
            size: l.size,
            border: l.border,
            padding: l.padding,
            loc: l.loc,
            fixed: l.fixed,
            scroll_size: l.scroll_size,
            scroll: el.scroll.offset,
            kids: !l.box_children.is_empty(),
        })
    }

    fn child_count(&self, node: NodeId) -> usize {
        self.dom
            .element(node)
            .map_or(0, |e| e.layout.box_children.len())
    }

    fn child_at(&self, node: NodeId, i: usize) -> Option<BoxChild> {
        self.dom.element(node)?.layout.box_children.get(i).copied()
    }

    fn node_hidden(&self, node: NodeId) -> bool {
        self.style_of(node)
            .is_some_and(|s| s.visibility == Visibility::Hidden)
    }

    /// Border-box origin of child `c` in the emission space (fixed boxes ignore the parent's scroll).
    fn child_origin(&self, wi: &Walk, c: NodeId, g: &Geo) -> Point {
        let base = if g.fixed { wi.origin } else { wi.content };
        base + g.loc + self.sticky_offset(c)
    }

    /// Whether the box clips its content. The root never does (the window clips it); `body` does not when its
    /// overflow propagates to the viewport.
    fn clips_content(&self, node: NodeId, style: &ComputedStyle) -> bool {
        if !(style.overflow_x.clips() || style.overflow_y.clips()) || node == self.dom.root {
            return false;
        }
        if node == self.dom.body
            && self
                .style_of(self.dom.root)
                .is_some_and(|s| !s.overflow_x.clips() && !s.overflow_y.clips())
        {
            return false;
        }
        true
    }

    fn walk_info(&self, node: NodeId, style: &ComputedStyle, g: &Geo, origin: Point) -> Walk {
        let clip = if self.clips_content(node, style) {
            let b = g.border;
            let mut rect = Rect::new(
                origin.x + b.left,
                origin.y + b.top,
                (g.size.w - b.horizontal()).max(0.0),
                (g.size.h - b.vertical()).max(0.0),
            );
            if !style.overflow_x.clips() {
                rect.x = -HUGE;
                rect.w = 2.0 * HUGE;
            }
            if !style.overflow_y.clips() {
                rect.y = -HUGE;
                rect.h = 2.0 * HUGE;
            }
            Some(ClipRec {
                rect,
                radii: resolve_radii(&style.border_radius, g.size).shrink(b),
            })
        } else {
            None
        };
        Walk {
            origin,
            content: origin - g.scroll,
            flexish: is_flexish(style.display),
            clip,
        }
    }

    fn classify(&self, node: NodeId, style: &ComputedStyle, parent_flexish: bool) -> Class {
        let positioned = style.position != Position::Static;
        let ctx = compositing(style)
            || matches!(style.position, Position::Fixed | Position::Sticky)
            || (style.z_index.is_some() && (positioned || parent_flexish));
        if ctx {
            return Class::Context(style.z_index.unwrap_or(0));
        }
        if positioned {
            return Class::PosAuto;
        }
        let atom = matches!(
            style.display,
            Display::Inline | Display::InlineBlock | Display::InlineFlex | Display::InlineGrid
        ) || parent_flexish
            || self
                .dom
                .element(node)
                .is_some_and(|e| is_replaced_tag(&e.tag));
        if atom { Class::Atomic } else { Class::Normal }
    }

    /// Whether anything of the subtree can be visible; true when layout gave no overflow extent.
    fn subtree_visible(
        &self,
        cx: &Cx,
        node: NodeId,
        style: &ComputedStyle,
        g: &Geo,
        origin: Point,
    ) -> bool {
        let rect = Rect::from_origin_size(origin, g.size);
        let mut b = visual_bounds(style, &rect);
        if g.kids && !self.clips_content(node, style) {
            if g.scroll_size.w <= 0.0 && g.scroll_size.h <= 0.0 {
                return true;
            }
            b = b.union(&Rect::new(
                origin.x + g.border.left,
                origin.y + g.border.top,
                g.scroll_size.w,
                g.scroll_size.h,
            ));
        }
        cx.visible(&b)
    }

    /// `html`'s background, else `body`'s, paints the whole canvas.
    fn canvas_source(&self) -> Option<NodeId> {
        let has_bg = |n: NodeId| {
            self.style_of(n).is_some_and(|s| {
                s.display != Display::None
                    && (s.background_color.a > 0.0 || !s.background_image.is_empty())
            })
        };
        let (root, body) = (self.dom.root, self.dom.body);
        if has_bg(root) {
            Some(root)
        } else if has_bg(body) {
            Some(body)
        } else {
            None
        }
    }

    // ---- stacking contexts ----

    /// Paints one stacking context rooted at `node` (border-box origin `origin` in the emission space).
    fn paint_context(&mut self, cx: &mut Cx, node: NodeId, origin: Point) {
        let Some(style) = self.style_arc(node).cloned() else {
            return;
        };
        let Some(g) = self.geo(node) else { return };
        if g.kind != BoxKind::Block {
            return;
        }
        let rect = Rect::from_origin_size(origin, g.size);
        let wi = self.walk_info(node, &style, &g, origin);
        let radii = resolve_radii(&style.border_radius, g.size);

        let saved = (cx.to_window, cx.from_window);
        let mut layer_open = false;
        let mut outer_done = false;
        if let Some(reason) = layer_reason(&style) {
            let own = self.own_transform(node);
            let t = if own.is_identity() {
                Transform::IDENTITY
            } else {
                Transform::translate(-origin.x, -origin.y)
                    .then(&own)
                    .then(&Transform::translate(origin.x, origin.y))
            };
            let backdrop = !style.backdrop_filter.is_empty();
            outer_done =
                backdrop && t.is_identity() && style.opacity >= 1.0 && style.filter.is_empty();
            let mut bounds = if outer_done {
                rect
            } else {
                visual_bounds(&style, &rect)
            };
            if !outer_done
                && g.kids
                && !self.clips_content(node, &style)
                && (g.scroll_size.w > 0.0 || g.scroll_size.h > 0.0)
            {
                bounds = bounds.union(&Rect::new(
                    origin.x + g.border.left,
                    origin.y + g.border.top,
                    g.scroll_size.w,
                    g.scroll_size.h,
                ));
            }
            if compositing(&style) {
                cx.to_window = t.then(&saved.0);
                cx.from_window = match (saved.1, t.invert()) {
                    (Some(f), Some(ti)) => Some(f.then(&ti)),
                    _ => None,
                };
                if style.filter.is_empty() && !cx.visible(&bounds) {
                    cx.to_window = saved.0;
                    cx.from_window = saved.1;
                    return;
                }
                layer_open = true;
            }
            cx.layers
                .push((node, saved.0.map_rect(&t.map_rect(&bounds)), reason));
            if outer_done {
                self.paint_shadows(cx, &style, rect, radii, false);
            }
            if layer_open {
                cx.cmds.push(Cmd::PushLayer(Layer {
                    id: node.data().as_ffi(),
                    bounds,
                    radii,
                    opacity: style.opacity.clamp(0.0, 1.0),
                    transform: t,
                    blend: style.mix_blend_mode,
                    filters: style.filter.clone(),
                    backdrop: style.backdrop_filter.clone(),
                }));
            }
        }

        self.paint_decor(cx, node, &style, &g, origin, outer_done);

        let base = cx.chain.len();
        let mut lists = Lists::default();
        let prev = wi.clip.map(|rec| cx.push_clip(rec, false));
        self.collect_hoisted(cx, node, &wi, base, &mut lists);
        if let Some(prev) = prev {
            cx.pop_clip(prev, false);
        }
        lists.neg.sort_by_key(|i| i.z);
        lists.pos.sort_by_key(|i| i.z);

        for it in &lists.neg {
            self.paint_item(cx, it);
        }
        let prev = wi.clip.map(|rec| cx.push_clip(rec, true));
        self.pass_blocks(cx, node, &wi);
        self.pass_inline(cx, node, &wi);
        if let Some(prev) = prev {
            cx.pop_clip(prev, true);
        }
        for it in &lists.zero {
            self.paint_item(cx, it);
        }
        for it in &lists.pos {
            self.paint_item(cx, it);
        }
        self.paint_finish(cx, node, &style, &g, origin);

        if layer_open {
            cx.cmds.push(Cmd::PopLayer);
        }
        cx.to_window = saved.0;
        cx.from_window = saved.1;
    }

    /// Paints a hoisted item under the clips it was collected beneath.
    fn paint_item(&mut self, cx: &mut Cx, it: &Item) {
        let mut prevs: Vec<Rect> = Vec::with_capacity(it.clips.len());
        for rec in &it.clips {
            prevs.push(cx.push_clip(*rec, true));
        }
        if it.ctx {
            self.paint_context(cx, it.node, it.origin);
        } else {
            self.paint_atomic(cx, it.node, it.origin);
        }
        for prev in prevs.into_iter().rev() {
            cx.pop_clip(prev, true);
        }
    }

    /// Paints a box as an atomic unit: its own box, then its in-flow content.
    fn paint_atomic(&mut self, cx: &mut Cx, node: NodeId, origin: Point) {
        let Some(style) = self.style_arc(node).cloned() else {
            return;
        };
        let Some(g) = self.geo(node) else { return };
        if g.kind != BoxKind::Block || !self.subtree_visible(cx, node, &style, &g, origin) {
            return;
        }
        self.paint_decor(cx, node, &style, &g, origin, false);
        if g.kids {
            let wi = self.walk_info(node, &style, &g, origin);
            let prev = wi.clip.map(|rec| cx.push_clip(rec, true));
            self.pass_blocks(cx, node, &wi);
            self.pass_inline(cx, node, &wi);
            if let Some(prev) = prev {
                cx.pop_clip(prev, true);
            }
        }
        self.paint_finish(cx, node, &style, &g, origin);
    }

    /// Scrollbars (outside the content clip) and outline, after the content.
    fn paint_finish(
        &mut self,
        cx: &mut Cx,
        node: NodeId,
        style: &ComputedStyle,
        g: &Geo,
        origin: Point,
    ) {
        if style.overflow_x.scrolls() || style.overflow_y.scrolls() {
            let rect = if node == self.dom.root {
                cx.viewport
            } else {
                Rect::from_origin_size(origin, g.size)
            };
            self.paint_scrollbars(node, rect, cx.now, &mut cx.cmds);
        }
        if style.outline_width > 0.0 {
            let rect = Rect::from_origin_size(origin, g.size);
            let radii = resolve_radii(&style.border_radius, g.size);
            self.paint_outline(cx, style, rect, radii);
        }
    }

    /// Collects the contexts and positioned boxes below `node` (not inside another context) into `lists`.
    fn collect_hoisted(
        &mut self,
        cx: &mut Cx,
        node: NodeId,
        wi: &Walk,
        base: usize,
        lists: &mut Lists,
    ) {
        let n = self.child_count(node);
        for i in 0..n {
            let Some(BoxChild::Node(c)) = self.child_at(node, i) else {
                continue;
            };
            let Some(g) = self.geo(c) else { continue };
            if g.kind != BoxKind::Block {
                continue;
            }
            let Some(style) = self.style_arc(c).cloned() else {
                continue;
            };
            let origin = self.child_origin(wi, c, &g);
            let class = self.classify(c, &style, wi.flexish);
            if let Class::Context(z) = class {
                lists.add(Item {
                    node: c,
                    origin,
                    z,
                    ctx: true,
                    clips: cx.chain[base..].to_vec(),
                });
                continue;
            }
            if !self.subtree_visible(cx, c, &style, &g, origin) {
                continue;
            }
            if matches!(class, Class::PosAuto) {
                lists.add(Item {
                    node: c,
                    origin,
                    z: 0,
                    ctx: false,
                    clips: cx.chain[base..].to_vec(),
                });
            }
            if !g.kids {
                continue;
            }
            let cwi = self.walk_info(c, &style, &g, origin);
            let prev = cwi.clip.map(|rec| cx.push_clip(rec, false));
            self.collect_hoisted(cx, c, &cwi, base, lists);
            if let Some(prev) = prev {
                cx.pop_clip(prev, false);
            }
        }
    }

    /// Pass 1: boxes (shadow, background, border, replaced content) of in-flow blocks in tree order.
    fn pass_blocks(&mut self, cx: &mut Cx, node: NodeId, wi: &Walk) {
        let n = self.child_count(node);
        for i in 0..n {
            let Some(BoxChild::Node(c)) = self.child_at(node, i) else {
                continue;
            };
            let Some(g) = self.geo(c) else { continue };
            if g.kind != BoxKind::Block {
                continue;
            }
            let Some(style) = self.style_arc(c).cloned() else {
                continue;
            };
            if !matches!(self.classify(c, &style, wi.flexish), Class::Normal) {
                continue;
            }
            let origin = self.child_origin(wi, c, &g);
            if !self.subtree_visible(cx, c, &style, &g, origin) {
                continue;
            }
            self.paint_decor(cx, c, &style, &g, origin, false);
            if !g.kids {
                continue;
            }
            let cwi = self.walk_info(c, &style, &g, origin);
            let prev = cwi.clip.map(|rec| cx.push_clip(rec, true));
            self.pass_blocks(cx, c, &cwi);
            if let Some(prev) = prev {
                cx.pop_clip(prev, true);
            }
        }
    }

    /// Pass 2: paragraphs and atomic boxes in tree order, descending into in-flow blocks.
    fn pass_inline(&mut self, cx: &mut Cx, node: NodeId, wi: &Walk) {
        let n = self.child_count(node);
        for i in 0..n {
            match self.child_at(node, i) {
                Some(BoxChild::Para(p)) => self.paint_para(cx, p, wi.content),
                Some(BoxChild::Node(c)) => {
                    let Some(g) = self.geo(c) else { continue };
                    if g.kind != BoxKind::Block {
                        continue;
                    }
                    let Some(style) = self.style_arc(c).cloned() else {
                        continue;
                    };
                    let origin = self.child_origin(wi, c, &g);
                    match self.classify(c, &style, wi.flexish) {
                        Class::Atomic => self.paint_atomic(cx, c, origin),
                        Class::Normal => {
                            if !self.subtree_visible(cx, c, &style, &g, origin) {
                                continue;
                            }
                            if g.kids {
                                let cwi = self.walk_info(c, &style, &g, origin);
                                let prev = cwi.clip.map(|rec| cx.push_clip(rec, true));
                                self.pass_inline(cx, c, &cwi);
                                if let Some(prev) = prev {
                                    cx.pop_clip(prev, true);
                                }
                            }
                            self.paint_finish(cx, c, &style, &g, origin);
                        }
                        Class::Context(_) | Class::PosAuto => {}
                    }
                }
                None => break,
            }
        }
    }

    // ---- boxes ----

    /// One element box: shadows, background, border, replaced content, control content, hit entry.
    fn paint_decor(
        &mut self,
        cx: &mut Cx,
        node: NodeId,
        style: &ComputedStyle,
        g: &Geo,
        origin: Point,
        skip_outer: bool,
    ) {
        let rect = Rect::from_origin_size(origin, g.size);
        if !cx.visible(&visual_bounds(style, &rect)) || style.visibility == Visibility::Hidden {
            return;
        }
        self.paint_box(cx, node, style, rect, g.border, (false, false), skip_outer);
        let (is_img, is_control) = match self.dom.element(node) {
            Some(e) => (e.tag == "img", e.tag != "img" && is_replaced_tag(&e.tag)),
            None => (false, false),
        };
        if is_img {
            self.paint_img(cx, node, style, g, rect);
        }
        if is_control {
            self.paint_control(node, rect, cx.now, &mut cx.cmds);
        }
        if style.pointer_events != PointerEvents::None {
            let mut hit = Rect::new(0.0, 0.0, g.size.w, g.size.h);
            if node == self.dom.root {
                hit.w = hit.w.max(cx.viewport.w);
                hit.h = hit.h.max(cx.viewport.h);
            }
            cx.hit(node, hit, origin);
        }
    }

    /// Outer shadows, background, inset shadows and border of a box (or an inline fragment: `cut` drops the
    /// left/right edge of a fragment that continues on another line).
    #[allow(clippy::too_many_arguments)]
    fn paint_box(
        &mut self,
        cx: &mut Cx,
        node: NodeId,
        style: &ComputedStyle,
        rect: Rect,
        border: Edges<f32>,
        cut: (bool, bool),
        skip_outer: bool,
    ) {
        let mask = |w: f32, s: BorderStyle| {
            if side_kind(s).is_some() {
                w.max(0.0)
            } else {
                0.0
            }
        };
        let bs = style.border_style;
        let mut bw = Edges::new(
            mask(border.top, bs.top),
            mask(border.right, bs.right),
            mask(border.bottom, bs.bottom),
            mask(border.left, bs.left),
        );
        let mut radii = resolve_radii(&style.border_radius, rect.size());
        if cut.0 {
            radii.tl = 0.0;
            radii.bl = 0.0;
            bw.left = 0.0;
        }
        if cut.1 {
            radii.tr = 0.0;
            radii.br = 0.0;
            bw.right = 0.0;
        }
        if !skip_outer {
            self.paint_shadows(cx, style, rect, radii, false);
        }
        if cx.canvas_src != Some(node) {
            self.paint_background(cx, style, rect, radii, bw);
        }
        if style.box_shadow.iter().any(|s| s.inset) {
            self.paint_shadows(cx, style, rect.inset(bw), radii.shrink(bw), true);
        }
        self.paint_border(cx, style, rect, radii, bw);
    }

    fn paint_shadows(
        &mut self,
        cx: &mut Cx,
        style: &ComputedStyle,
        rect: Rect,
        radii: Radii,
        inset: bool,
    ) {
        // The first shadow is the topmost, so paint in reverse.
        for s in style.box_shadow.iter().rev() {
            if s.inset == inset && s.color.a > 0.0 {
                cx.cmds.push(Cmd::Shadow {
                    rect,
                    radii,
                    offset: Point::new(s.x, s.y),
                    blur: s.blur,
                    spread: s.spread,
                    color: s.color,
                    inset,
                });
            }
        }
    }

    /// Background colour then image layers (last layer first) over `rect`; gradients and images are sized to
    /// the padding box.
    fn paint_background(
        &mut self,
        cx: &mut Cx,
        style: &ComputedStyle,
        rect: Rect,
        radii: Radii,
        bw: Edges<f32>,
    ) {
        if rect.is_empty() {
            return;
        }
        if style.background_color.a > 0.0 {
            cx.cmds.push(Cmd::Rect {
                rect,
                radii,
                paint: Paint::Solid(style.background_color),
            });
        }
        let pad = rect.inset(bw);
        for img in style.background_image.iter().rev() {
            match img {
                BgImage::Linear {
                    angle,
                    stops,
                    repeating,
                } => {
                    if stops.is_empty() || pad.is_empty() {
                        continue;
                    }
                    let (start, end) = linear_line(*angle, &pad);
                    let line_len = (end.x - start.x).hypot(end.y - start.y);
                    let paint = Paint::Linear {
                        start,
                        end,
                        stops: gradient_stops(stops, line_len),
                        repeat: *repeating,
                    };
                    cx.cmds.push(Cmd::Rect { rect, radii, paint });
                }
                BgImage::Radial {
                    shape,
                    at,
                    stops,
                    repeating,
                } => {
                    if stops.is_empty() || pad.is_empty() {
                        continue;
                    }
                    let c = Point::new(pad.x + at.0.resolve(pad.w), pad.y + at.1.resolve(pad.h));
                    let fx = (c.x - pad.x).max(pad.right() - c.x).max(0.0);
                    let fy = (c.y - pad.y).max(pad.bottom() - c.y).max(0.0);
                    let radius = match shape {
                        RadialShape::Circle => {
                            let r = fx.hypot(fy);
                            Size::new(r, r)
                        }
                        RadialShape::Ellipse => {
                            Size::new(fx * std::f32::consts::SQRT_2, fy * std::f32::consts::SQRT_2)
                        }
                    };
                    let paint = Paint::Radial {
                        center: c,
                        radius,
                        stops: gradient_stops(stops, radius.w),
                        repeat: *repeating,
                    };
                    cx.cmds.push(Cmd::Rect { rect, radii, paint });
                }
                BgImage::Url(name) => self.paint_bg_url(cx, style, name, rect, pad, radii),
            }
        }
    }

    /// A `url()` background image placed centred in the padding box, clipped to the border box.
    fn paint_bg_url(
        &mut self,
        cx: &mut Cx,
        style: &ComputedStyle,
        name: &str,
        rect: Rect,
        pad: Rect,
        radii: Radii,
    ) {
        let Some(nat) = self.images.intrinsic(name) else {
            return;
        };
        if nat.w <= 0.0 || nat.h <= 0.0 || pad.is_empty() {
            return;
        }
        let (w, h) = match style.background_size {
            BgSize::Auto => (nat.w, nat.h),
            BgSize::Cover => {
                let s = (pad.w / nat.w).max(pad.h / nat.h);
                (nat.w * s, nat.h * s)
            }
            BgSize::Contain => {
                let s = (pad.w / nat.w).min(pad.h / nat.h);
                (nat.w * s, nat.h * s)
            }
        };
        let placed = Rect::new(pad.x + (pad.w - w) * 0.5, pad.y + (pad.h - h) * 0.5, w, h);
        let pw = (w * self.scale).round().max(1.0) as u32;
        let ph = (h * self.scale).round().max(1.0) as u32;
        let Some(image) = self.images.get(name, pw, ph) else {
            return;
        };
        const EPS: f32 = 0.01;
        let inside = placed.x >= rect.x - EPS
            && placed.y >= rect.y - EPS
            && placed.right() <= rect.right() + EPS
            && placed.bottom() <= rect.bottom() + EPS;
        let clip = !inside || !radii.is_zero();
        if clip {
            cx.cmds.push(Cmd::PushClip { rect, radii });
        }
        cx.cmds.push(Cmd::Image {
            rect: placed,
            radii: Radii::ZERO,
            image,
            opacity: 1.0,
        });
        if clip {
            cx.cmds.push(Cmd::PopClip);
        }
    }

    /// `<img>`: the registered image filling the content box.
    fn paint_img(&mut self, cx: &mut Cx, node: NodeId, style: &ComputedStyle, g: &Geo, rect: Rect) {
        let Some(src) = self
            .dom
            .element(node)
            .and_then(|e| e.attr("src"))
            .map(str::to_string)
        else {
            return;
        };
        let (b, p) = (g.border, g.padding);
        let inner = Edges::new(
            b.top + p.top,
            b.right + p.right,
            b.bottom + p.bottom,
            b.left + p.left,
        );
        let content = rect.inset(inner);
        if content.is_empty() {
            return;
        }
        let pw = (content.w * self.scale).round().max(1.0) as u32;
        let ph = (content.h * self.scale).round().max(1.0) as u32;
        let Some(image) = self.images.get(&src, pw, ph) else {
            return;
        };
        let radii = resolve_radii(&style.border_radius, rect.size()).shrink(inner);
        cx.cmds.push(Cmd::Image {
            rect: content,
            radii,
            image,
            opacity: 1.0,
        });
    }

    /// Borders, one command per line style present (a command carries one style).
    fn paint_border(
        &mut self,
        cx: &mut Cx,
        style: &ComputedStyle,
        rect: Rect,
        radii: Radii,
        bw: Edges<f32>,
    ) {
        if bw.top <= 0.0 && bw.right <= 0.0 && bw.bottom <= 0.0 && bw.left <= 0.0 {
            return;
        }
        let bs = style.border_style;
        for kind in [BorderKind::Solid, BorderKind::Dashed, BorderKind::Dotted] {
            let pick = |w: f32, s: BorderStyle| {
                if w > 0.0 && side_kind(s) == Some(kind) {
                    w
                } else {
                    0.0
                }
            };
            let widths = Edges::new(
                pick(bw.top, bs.top),
                pick(bw.right, bs.right),
                pick(bw.bottom, bs.bottom),
                pick(bw.left, bs.left),
            );
            if widths.top > 0.0 || widths.right > 0.0 || widths.bottom > 0.0 || widths.left > 0.0 {
                cx.cmds.push(Cmd::Border {
                    rect,
                    radii,
                    widths,
                    colors: style.border_color,
                    kind,
                });
            }
        }
    }

    /// Outline outside the border edge, `outline-offset` away.
    fn paint_outline(&mut self, cx: &mut Cx, style: &ComputedStyle, rect: Rect, radii: Radii) {
        let Some(kind) = side_kind(style.outline_style) else {
            return;
        };
        let w = style.outline_width;
        if w <= 0.0 || style.outline_color.a <= 0.0 || style.visibility == Visibility::Hidden {
            return;
        }
        let grow = style.outline_offset + w;
        let outer = rect.outset(grow);
        if outer.is_empty() {
            return;
        }
        cx.cmds.push(Cmd::Border {
            rect: outer,
            radii: grow_radii(&radii, grow),
            widths: Edges::all(w),
            colors: Edges::all(style.outline_color),
            kind,
        });
    }

    // ---- inline content ----

    /// One paragraph: inline element boxes (outer before inner), text, decorations.
    /// `content` is the owner's border-box origin shifted by its scroll offset.
    fn paint_para(&mut self, cx: &mut Cx, pid: ParaId, content: Point) {
        let n = match self.layout_st.paras.get(pid) {
            Some(p) => p.inline_elements.len(),
            None => return,
        };
        for i in 0..n {
            let Some(e) = self
                .layout_st
                .paras
                .get(pid)
                .and_then(|p| p.inline_elements.get(i).copied())
            else {
                break;
            };
            self.paint_inline_element(cx, e, content);
        }

        let Some(p) = self.layout_st.paras.get(pid) else {
            return;
        };
        let Some(layout) = p.layout.clone() else {
            return;
        };
        if layout.glyphs.is_empty() {
            return;
        }
        let origin = content + p.loc;
        if !cx.visible(&Rect::from_origin_size(origin, layout.size).outset(2.0)) {
            return;
        }
        let nruns = p.runs.len();
        let hidden = p.runs.iter().filter(|r| self.node_hidden(r.node)).count();
        if nruns > 0 && hidden == nruns {
            return;
        }
        // Colours come from the runs' current styles: a colour-only change (theme,
        // hover, a colour transition) restyles without rebuilding the paragraph.
        let run_color = |i: usize, r: &crate::inline::RunPaint| -> Color {
            if self.node_hidden(r.node) {
                Color::TRANSPARENT
            } else {
                self.style_of(r.node)
                    .map(|s| s.color)
                    .unwrap_or_else(|| p.colors.get(i).copied().unwrap_or(r.color))
            }
        };
        let same = p
            .runs
            .iter()
            .enumerate()
            .all(|(i, r)| p.colors.get(i) == Some(&run_color(i, r)));
        let colors: Arc<[Color]> = if same {
            p.colors.clone()
        } else {
            p.runs
                .iter()
                .enumerate()
                .map(|(i, r)| run_color(i, r))
                .collect()
        };
        let mut decos: Vec<Deco> = Vec::new();
        for (i, r) in p.runs.iter().enumerate() {
            let d = r.decoration;
            if !(d.underline || d.overline || d.line_through) || self.node_hidden(r.node) {
                continue;
            }
            let style = self.style_of(r.node);
            let color = style
                .map(|s| s.text_decoration_color.unwrap_or(s.color))
                .unwrap_or_else(|| r.decoration_color.unwrap_or(r.color));
            decos.push((i as u16, d, color, self.fonts.metrics(&r.style)));
        }

        push_decos(&mut cx.cmds, &layout, origin, &decos, false);
        cx.cmds.push(Cmd::Text {
            origin,
            layout: layout.clone(),
            colors,
        });
        push_decos(&mut cx.cmds, &layout, origin, &decos, true);
    }

    /// Background, border and hit entries of an inline element, one per line fragment.
    fn paint_inline_element(&mut self, cx: &mut Cx, e: NodeId, content: Point) {
        let Some(style) = self.style_arc(e).cloned() else {
            return;
        };
        if style.visibility == Visibility::Hidden {
            return;
        }
        let events = style.pointer_events != PointerEvents::None;
        let n = match self.dom.element(e) {
            Some(el) => el.layout.inline_rects.len(),
            None => return,
        };
        for i in 0..n {
            let Some(r) = self
                .dom
                .element(e)
                .and_then(|el| el.layout.inline_rects.get(i).copied())
            else {
                break;
            };
            let rect = r.translate(content);
            if !cx.visible(&visual_bounds(&style, &rect)) {
                continue;
            }
            self.paint_box(
                cx,
                e,
                &style,
                rect,
                style.border_width,
                (i > 0, i + 1 < n),
                false,
            );
            if events {
                cx.hit(e, r, content);
            }
        }
    }

    // ---- inspector highlight ----

    fn paint_highlight(&self, out: &mut Vec<Cmd>, node: NodeId) {
        fn fill(out: &mut Vec<Cmd>, r: Rect, c: Color) {
            if r.w > 0.0 && r.h > 0.0 {
                out.push(Cmd::Rect {
                    rect: r,
                    radii: Radii::ZERO,
                    paint: Paint::Solid(c),
                });
            }
        }
        /// The area between two nested rects as four strips.
        fn ring(out: &mut Vec<Cmd>, outer: Rect, inner: Rect, c: Color) {
            fill(
                out,
                Rect::new(outer.x, outer.y, outer.w, inner.y - outer.y),
                c,
            );
            fill(
                out,
                Rect::new(
                    outer.x,
                    inner.bottom(),
                    outer.w,
                    outer.bottom() - inner.bottom(),
                ),
                c,
            );
            fill(
                out,
                Rect::new(outer.x, inner.y, inner.x - outer.x, inner.h),
                c,
            );
            fill(
                out,
                Rect::new(
                    inner.right(),
                    inner.y,
                    outer.right() - inner.right(),
                    inner.h,
                ),
                c,
            );
        }

        let target = if self.dom.text(node).is_some() {
            match self.dom.parent(node) {
                Some(p) => p,
                None => return,
            }
        } else {
            node
        };
        let Some(el) = self.dom.element(target) else {
            return;
        };
        let rect = self.rect(target);
        if rect.is_empty() {
            return;
        }
        let content = Color::rgba8(111, 168, 220, 89);
        let padding = Color::rgba8(147, 196, 125, 89);
        let border = Color::rgba8(255, 229, 153, 89);
        let margin = Color::rgba8(246, 178, 107, 89);
        let l = &el.layout;
        if l.kind != BoxKind::Block {
            fill(out, rect, content);
            return;
        }
        let basis = l
            .parent_box
            .and_then(|p| self.dom.element(p))
            .map_or(self.cx.viewport.w, |p| p.layout.size.w);
        let m = self.style_of(target).map_or(Edges::all(0.0), |s| {
            let r = |v: weft_style::LengthPctAuto| v.resolve(basis).unwrap_or(0.0);
            Edges::new(
                r(s.margin.top),
                r(s.margin.right),
                r(s.margin.bottom),
                r(s.margin.left),
            )
        });
        let margin_box = Rect::new(
            rect.x - m.left,
            rect.y - m.top,
            rect.w + m.horizontal(),
            rect.h + m.vertical(),
        );
        let padding_box = rect.inset(l.border);
        let content_box = padding_box.inset(l.padding);
        ring(out, margin_box, rect, margin);
        ring(out, rect, padding_box, border);
        ring(out, padding_box, content_box, padding);
        fill(out, content_box, content);
    }
}
