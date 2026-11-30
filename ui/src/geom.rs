//! Geometry shared by paint, events and accessibility: the transform of a
//! node's own box, sticky offsets, and the chain of box-tree parents that maps
//! node-local coordinates to the window.
//!
//! Conventions (every module relies on them):
//! - "Local" coordinates of an element have their origin at the top-left of
//!   its border box, before the element's own CSS transform.
//! - `NodeLayout::loc` is relative to the border-box origin of `parent_box`
//!   (the DOM parent, or the containing block for absolute and fixed boxes).
//! - A child is drawn at `loc + sticky_offset - parent scroll offset`; fixed
//!   boxes ignore the scroll offset of their parent.
//! - Display-list commands are emitted in the space of the enclosing layer
//!   (layers carry the transform), so painting never accumulates transforms;
//!   only hit testing and `rect()` do, through `node_to_window`.

use weft_base::{Point, Rect, Transform};
use weft_style::{LengthPct, LengthPctAuto, Position, TransformOp};

use crate::layout::BoxKind;
use crate::{NodeId, Ui};

impl Ui {
    /// The element's CSS `transform` around its `transform-origin`, in local coordinates.
    pub(crate) fn own_transform(&self, node: NodeId) -> Transform {
        let (Some(el), Some(style)) = (self.dom.element(node), self.style_of(node)) else {
            return Transform::IDENTITY;
        };
        if style.transform.is_empty() {
            return Transform::IDENTITY;
        }
        let size = el.layout.size;
        let origin = Point::new(
            style.transform_origin.0.resolve(size.w),
            style.transform_origin.1.resolve(size.h),
        );
        let mut acc = Transform::IDENTITY;
        for op in style.transform.iter().rev() {
            let t = match *op {
                TransformOp::Translate(x, y) => {
                    Transform::translate(x.resolve(size.w), y.resolve(size.h))
                }
                TransformOp::Scale(x, y) => Transform::scale(x, y),
                TransformOp::Rotate(r) => Transform::rotate(r),
                TransformOp::Skew(x, y) => Transform::skew(x, y),
                TransformOp::Matrix(m) => Transform { m },
            };
            acc = acc.then(&t);
        }
        Transform::translate(-origin.x, -origin.y)
            .then(&acc)
            .then(&Transform::translate(origin.x, origin.y))
    }

    /// Extra paint-time offset of a `position: sticky` box inside its scrollport.
    pub(crate) fn sticky_offset(&self, node: NodeId) -> Point {
        let Some(style) = self.style_of(node) else {
            return Point::ZERO;
        };
        if style.position != Position::Sticky {
            return Point::ZERO;
        }
        let Some(el) = self.dom.element(node) else {
            return Point::ZERO;
        };
        let l = &el.layout;
        // Position inside the nearest clipping ancestor's border box, unscrolled.
        let mut pos = l.loc;
        let mut cur = l.parent_box;
        let mut scroller: Option<NodeId> = None;
        while let Some(c) = cur {
            let Some(ce) = self.dom.element(c) else { break };
            let clips = self
                .style_of(c)
                .is_some_and(|s| s.overflow_x.clips() || s.overflow_y.clips());
            if clips {
                scroller = Some(c);
                break;
            }
            pos = pos + ce.layout.loc;
            cur = ce.layout.parent_box;
        }
        let (port, scroll) = match scroller.and_then(|s| self.dom.element(s)) {
            Some(se) => {
                let b = se.layout.border;
                (
                    Rect::new(
                        b.left,
                        b.top,
                        (se.layout.size.w - b.horizontal()).max(0.0),
                        (se.layout.size.h - b.vertical()).max(0.0),
                    ),
                    se.scroll.offset,
                )
            }
            None => (
                Rect::new(0.0, 0.0, self.cx.viewport.w, self.cx.viewport.h),
                Point::ZERO,
            ),
        };
        let vis = Point::new(pos.x - scroll.x, pos.y - scroll.y);
        let mut off = Point::ZERO;
        let px = |v: LengthPctAuto, basis: f32| v.resolve(basis);
        if let Some(t) = px(style.inset.top, port.h) {
            off.y = off.y.max(port.y + t - vis.y);
        }
        if let Some(b) = px(style.inset.bottom, port.h) {
            let over = vis.y + l.size.h - (port.bottom() - b);
            if over > 0.0 && px(style.inset.top, port.h).is_none() {
                off.y = -over;
            }
        }
        if let Some(le) = px(style.inset.left, port.w) {
            off.x = off.x.max(port.x + le - vis.x);
        }
        if let Some(r) = px(style.inset.right, port.w) {
            let over = vis.x + l.size.w - (port.right() - r);
            if over > 0.0 && px(style.inset.left, port.w).is_none() {
                off.x = -over;
            }
        }
        // Stay inside the containing block (the parent box).
        if let Some(p) = l.parent_box.and_then(|p| self.dom.element(p)) {
            let max_y = (p.layout.size.h - l.size.h - l.loc.y).max(0.0);
            let max_x = (p.layout.size.w - l.size.w - l.loc.x).max(0.0);
            off.y = off.y.clamp(-l.loc.y, max_y);
            off.x = off.x.clamp(-l.loc.x, max_x);
        }
        off
    }

    /// Maps local coordinates of `node` to the window. `include_own` applies the node's own transform.
    pub(crate) fn node_to_window(&self, node: NodeId, include_own: bool) -> Transform {
        let mut chain: Vec<NodeId> = Vec::with_capacity(16);
        let mut cur = Some(node);
        while let Some(c) = cur {
            let Some(el) = self.dom.element(c) else { break };
            chain.push(c);
            cur = el.layout.parent_box;
        }
        let mut m = Transform::IDENTITY;
        for &n in chain.iter().rev() {
            let Some(el) = self.dom.element(n) else {
                continue;
            };
            let l = &el.layout;
            let mut off = l.loc + self.sticky_offset(n);
            if let (Some(p), false) = (l.parent_box, l.fixed)
                && let Some(pe) = self.dom.element(p)
            {
                off = off - pe.scroll.offset;
            }
            let mut t = Transform::translate(off.x, off.y);
            if n != node || include_own {
                t = self.own_transform(n).then(&t);
            }
            m = t.then(&m);
        }
        m
    }

    /// The window point `p` in `node`'s local coordinates (None when the transform is singular).
    pub(crate) fn window_to_local(&self, node: NodeId, p: Point) -> Option<Point> {
        Some(self.node_to_window(node, true).invert()?.apply(p))
    }

    /// Border box in window coordinates (scroll and transforms of ancestors applied, not its own).
    pub fn rect(&self, node: NodeId) -> Rect {
        let Some(el) = self.dom.element(node) else {
            return match self.dom.parent(node) {
                Some(p) if self.dom.text(node).is_some() => self.rect(p),
                _ => Rect::ZERO,
            };
        };
        match el.layout.kind {
            BoxKind::None => Rect::ZERO,
            BoxKind::Block => {
                let m = self.node_to_window(node, false);
                m.map_rect(&Rect::new(0.0, 0.0, el.layout.size.w, el.layout.size.h))
            }
            BoxKind::Inline => {
                let Some(owner) = el.layout.inline_owner else {
                    return Rect::ZERO;
                };
                let m = self.node_to_window(owner, true);
                let scroll = self
                    .dom
                    .element(owner)
                    .map(|o| o.scroll.offset)
                    .unwrap_or(Point::ZERO);
                el.layout.inline_rects.iter().fold(Rect::ZERO, |acc, r| {
                    acc.union(&m.map_rect(&r.translate(Point::new(-scroll.x, -scroll.y))))
                })
            }
        }
    }

    pub fn content_rect(&self, node: NodeId) -> Rect {
        let Some(el) = self.dom.element(node) else {
            return Rect::ZERO;
        };
        let r = self.rect(node);
        if el.layout.kind != BoxKind::Block {
            return r;
        }
        let l = &el.layout;
        r.inset(weft_base::Edges::new(
            l.border.top + l.padding.top,
            l.border.right + l.padding.right,
            l.border.bottom + l.padding.bottom,
            l.border.left + l.padding.left,
        ))
    }
}

/// Resolves a border radius against a box size.
pub(crate) fn resolve_radii(r: &[LengthPct; 4], size: weft_base::Size) -> weft_base::Radii {
    weft_base::Radii {
        tl: r[0].resolve(size.w).max(0.0),
        tr: r[1].resolve(size.w).max(0.0),
        br: r[2].resolve(size.w).max(0.0),
        bl: r[3].resolve(size.w).max(0.0),
    }
    .clamp_to(size)
}
