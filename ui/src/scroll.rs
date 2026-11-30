//! Scrolling: offsets, clamping, smooth scrolling, wheel routing helpers and
//! the overlay scrollbar model (thumb geometry, hover/drag, fade).
//!
//! OWNER: events agent (also owns `events.rs`).
//!
//! Scroll ranges are `scroll_size - client_size` per axis (client = padding box). Offsets of nodes whose
//! overflow does not clip on an axis are forced to 0 on it. A registry of nodes with a non-zero offset or a
//! running timer (smooth scroll, scrollbar fade) keeps per-frame work proportional to the scrolled nodes only.
//!
//! Overlay scrollbars: the strip along the edge is `STRIP` px wide (`THIN_STRIP` for `scrollbar-width: thin`),
//! the thumb sits `INSET` px from the edge, is 6 px wide (10 hovered or dragged; 4/6 when thin) and at least
//! `MIN_THUMB` long. Bars show while the pointer is over the container, while dragging, and for `HOLD`
//! after the last scroll, then fade out over `FADE`.

use std::time::{Duration, Instant};

use weft_base::{Color, Point, Rect, Size};
use weft_style::ScrollbarWidth;

use crate::layout::BoxKind;
use crate::{NodeId, Ui, UiEvent};

/// Smooth-scroll duration.
const SMOOTH: Duration = Duration::from_millis(200);
/// How long the bars stay fully visible after the last scroll.
const HOLD: Duration = Duration::from_millis(1000);
/// Fade-out time after `HOLD`.
const FADE: Duration = Duration::from_millis(300);
/// Frame pacing while something animates.
const FRAME: Duration = Duration::from_millis(16);
const STRIP: f32 = 14.0;
const THIN_STRIP: f32 = 10.0;
const INSET: f32 = 2.0;
const MIN_THUMB: f32 = 24.0;
/// Content must overflow by more than this before a bar shows.
const MIN_OVERFLOW: f32 = 0.5;

/// A scroll axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    X,
    Y,
}

/// A running smooth scroll.
#[derive(Clone, Copy)]
struct Smooth {
    from: Point,
    to: Point,
    start: Instant,
}

/// Per-element scroll state (field of `Element::scroll`). `offset` is read by
/// `geom.rs`, `paint.rs` and `forms.rs`; only this module writes it.
#[derive(Default)]
pub(crate) struct NodeScroll {
    pub offset: Point,
    smooth: Option<Smooth>,
    /// Last scroll (or pointer leave): the fade-out clock starts here.
    last_active: Option<Instant>,
    /// The pointer is over the container.
    hover: bool,
    /// The pointer is over this axis' bar strip.
    bar_hover: Option<Axis>,
    /// A thumb drag: axis and the grab distance from the thumb start along the axis.
    drag: Option<(Axis, f32)>,
}

/// Global scroll state (field `Ui::scroll_st`).
#[derive(Default)]
pub(crate) struct ScrollState {
    /// Nodes with a non-zero offset or a running timer.
    registry: Vec<NodeId>,
}

/// What the paint code needs to draw a node's overlay scrollbars. Rects are in the node's
/// local (border-box) coordinates, scroll offset already applied to the thumb position.
/// Each pair is `(track strip, thumb)`.
pub(crate) struct ScrollbarPaint {
    pub vertical: Option<(Rect, Rect)>,
    pub horizontal: Option<(Rect, Rect)>,
    /// 0..=1, fades ~1 s after the last scroll; 1 while hovered or dragged.
    pub opacity: f32,
    pub thumb: Color,
    pub track: Color,
}

/// Geometry of one bar along its axis, in the node's local coordinates.
#[derive(Clone, Copy)]
struct Bar {
    strip: Rect,
    thumb: Rect,
    /// Start and length of the thumb's travel along the axis.
    start: f32,
    len: f32,
    thumb_len: f32,
    /// Maximum scroll offset on the axis.
    max: f32,
}

/// What a pointer over a scrollbar hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BarHit {
    pub axis: Axis,
    pub thumb: bool,
}

impl Axis {
    fn of(self, p: Point) -> f32 {
        match self {
            Axis::X => p.x,
            Axis::Y => p.y,
        }
    }
}

fn ease_out(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

fn sane(p: Point) -> Point {
    Point::new(
        if p.x.is_finite() { p.x } else { 0.0 },
        if p.y.is_finite() { p.y } else { 0.0 },
    )
}

impl Ui {
    /// `overflow` scrolls on at least one axis (auto/scroll) and has a box.
    pub(crate) fn is_scroll_container(&self, node: NodeId) -> bool {
        let Some(el) = self.dom.element(node) else {
            return false;
        };
        if el.layout.kind != BoxKind::Block {
            return false;
        }
        self.style_of(node)
            .is_some_and(|s| s.overflow_x.scrolls() || s.overflow_y.scrolls())
    }

    /// Opacity of the bars of `el` at `now`.
    fn scrollbar_opacity(&self, node: NodeId, now: Instant) -> f32 {
        let Some(el) = self.dom.element(node) else {
            return 0.0;
        };
        let s = &el.scroll;
        if s.hover || s.drag.is_some() || s.bar_hover.is_some() {
            return 1.0;
        }
        match s.last_active {
            None => 0.0,
            Some(t) => {
                let e = now.saturating_duration_since(t);
                if e < HOLD {
                    1.0
                } else if e < HOLD + FADE {
                    1.0 - (e - HOLD).as_secs_f32() / FADE.as_secs_f32()
                } else {
                    0.0
                }
            }
        }
    }

    /// The vertical and horizontal bars of a container, regardless of visibility.
    fn scrollbar_bars(&self, node: NodeId) -> (Option<Bar>, Option<Bar>) {
        let Some(el) = self.dom.element(node) else {
            return (None, None);
        };
        let l = &el.layout;
        if l.kind != BoxKind::Block {
            return (None, None);
        }
        let Some(style) = self.style_of(node) else {
            return (None, None);
        };
        if style.scrollbar_width == ScrollbarWidth::None {
            return (None, None);
        }
        let client = self.client_size(node);
        let content = self.scroll_size(node);
        let max_x = content.w - client.w;
        let max_y = content.h - client.h;
        let show_x = style.overflow_x.scrolls() && max_x > MIN_OVERFLOW;
        let show_y = style.overflow_y.scrolls() && max_y > MIN_OVERFLOW;
        let thin = style.scrollbar_width == ScrollbarWidth::Thin;
        let strip_w = if thin { THIN_STRIP } else { STRIP };
        let s = &el.scroll;
        let widen =
            |axis: Axis| s.bar_hover == Some(axis) || s.drag.is_some_and(|(a, _)| a == axis);
        let thickness = |axis: Axis| match (thin, widen(axis)) {
            (false, false) => 6.0,
            (false, true) => 10.0,
            (true, false) => 4.0,
            (true, true) => 6.0,
        };
        let (ox, oy) = (l.border.left, l.border.top);
        let corner = if show_x && show_y { strip_w } else { 0.0 };

        let vertical = show_y.then(|| {
            let strip = Rect::new(
                ox + client.w - strip_w,
                oy,
                strip_w,
                (client.h - corner).max(0.0),
            );
            let start = strip.y + INSET;
            let len = (strip.h - 2.0 * INSET).max(0.0);
            let thumb_len = (len * client.h / content.h).max(MIN_THUMB).min(len);
            let frac = (s.offset.y / max_y).clamp(0.0, 1.0);
            let w = thickness(Axis::Y);
            let thumb = Rect::new(
                strip.right() - INSET - w,
                start + frac * (len - thumb_len),
                w,
                thumb_len,
            );
            Bar {
                strip,
                thumb,
                start,
                len,
                thumb_len,
                max: max_y,
            }
        });
        let horizontal = show_x.then(|| {
            let strip = Rect::new(
                ox,
                oy + client.h - strip_w,
                (client.w - corner).max(0.0),
                strip_w,
            );
            let start = strip.x + INSET;
            let len = (strip.w - 2.0 * INSET).max(0.0);
            let thumb_len = (len * client.w / content.w).max(MIN_THUMB).min(len);
            let frac = (s.offset.x / max_x).clamp(0.0, 1.0);
            let h = thickness(Axis::X);
            let thumb = Rect::new(
                start + frac * (len - thumb_len),
                strip.bottom() - INSET - h,
                thumb_len,
                h,
            );
            Bar {
                strip,
                thumb,
                start,
                len,
                thumb_len,
                max: max_x,
            }
        });
        (vertical, horizontal)
    }

    fn scrollbar_bar(&self, node: NodeId, axis: Axis) -> Option<Bar> {
        let (v, h) = self.scrollbar_bars(node);
        match axis {
            Axis::X => h,
            Axis::Y => v,
        }
    }

    /// The scrollbars to draw now (None when hidden, `scrollbar-width: none`, or nothing to scroll).
    pub(crate) fn scrollbar_paint(&self, node: NodeId, now: Instant) -> Option<ScrollbarPaint> {
        let opacity = self.scrollbar_opacity(node, now);
        if opacity <= 0.0 {
            return None;
        }
        let (v, h) = self.scrollbar_bars(node);
        if v.is_none() && h.is_none() {
            return None;
        }
        let el = self.dom.element(node)?;
        let active = el.scroll.bar_hover.is_some() || el.scroll.drag.is_some();
        let (thumb, track) = match self.style_of(node).and_then(|s| s.scrollbar_color) {
            Some((thumb, track)) => (thumb, track),
            None => (
                Color::new(0.5, 0.5, 0.5, if active { 0.75 } else { 0.55 }),
                Color::TRANSPARENT,
            ),
        };
        Some(ScrollbarPaint {
            vertical: v.map(|b| (b.strip, b.thumb)),
            horizontal: h.map(|b| (b.strip, b.thumb)),
            opacity,
            thumb,
            track,
        })
    }

    /// What `local` (the node's border-box coordinates) hits among the visible scrollbars of `node`.
    pub(crate) fn scrollbar_hit(&self, node: NodeId, local: Point, now: Instant) -> Option<BarHit> {
        if self.scrollbar_opacity(node, now) <= 0.0 {
            return None;
        }
        let (v, h) = self.scrollbar_bars(node);
        for (axis, bar) in [(Axis::Y, v), (Axis::X, h)] {
            let Some(bar) = bar else { continue };
            if bar.strip.contains(local) {
                let c = axis.of(local);
                let t0 = axis.of(bar.thumb.origin());
                let thumb = c >= t0 && c < t0 + bar.thumb_len;
                return Some(BarHit { axis, thumb });
            }
        }
        None
    }

    /// Records whether the pointer is over `node`'s bar strip (widens the thumb).
    pub(crate) fn scroll_set_bar_hover(&mut self, node: NodeId, axis: Option<Axis>) {
        let Some(el) = self.dom.element_mut(node) else {
            return;
        };
        if el.scroll.bar_hover == axis {
            return;
        }
        el.scroll.bar_hover = axis;
        if axis.is_none() {
            el.scroll.last_active = Some(self.now);
            self.scroll_register(node);
        }
        self.dirty.paint = true;
    }

    /// The pointer entered or left the container: bars show while it is inside.
    pub(crate) fn scroll_set_hover(&mut self, node: NodeId, on: bool) {
        if !self.is_scroll_container(node) {
            return;
        }
        let now = self.now;
        let Some(el) = self.dom.element_mut(node) else {
            return;
        };
        if el.scroll.hover == on {
            return;
        }
        el.scroll.hover = on;
        if !on {
            el.scroll.last_active = Some(now);
            self.scroll_register(node);
        }
        let (v, h) = self.scrollbar_bars(node);
        if v.is_some() || h.is_some() {
            self.dirty.paint = true;
        }
    }

    /// Starts a thumb drag on `axis`. A press on the track outside the thumb centres the thumb on the pointer.
    /// `local` is the pointer in the node's border-box coordinates.
    pub(crate) fn scrollbar_drag_begin(
        &mut self,
        node: NodeId,
        axis: Axis,
        local: Point,
        on_thumb: bool,
    ) -> bool {
        let Some(bar) = self.scrollbar_bar(node, axis) else {
            return false;
        };
        let thumb_start = axis.of(bar.thumb.origin());
        let grab = if on_thumb {
            axis.of(local) - thumb_start
        } else {
            bar.thumb_len * 0.5
        };
        let Some(el) = self.dom.element_mut(node) else {
            return false;
        };
        el.scroll.drag = Some((axis, grab));
        el.scroll.smooth = None;
        self.scroll_register(node);
        self.dirty.paint = true;
        if !on_thumb {
            self.scrollbar_drag_move(node, local);
        }
        true
    }

    /// The pointer moved during a thumb drag (`local` in the node's border-box coordinates).
    pub(crate) fn scrollbar_drag_move(&mut self, node: NodeId, local: Point) {
        let Some((axis, grab)) = self.dom.element(node).and_then(|e| e.scroll.drag) else {
            return;
        };
        let Some(bar) = self.scrollbar_bar(node, axis) else {
            return;
        };
        let travel = bar.len - bar.thumb_len;
        let frac = if travel > 0.0 {
            ((axis.of(local) - grab - bar.start) / travel).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut off = self.scroll_offset(node);
        match axis {
            Axis::X => off.x = frac * bar.max,
            Axis::Y => off.y = frac * bar.max,
        }
        let now = self.now;
        self.scroll_set_offset(node, off, true, now);
    }

    /// The drag ended: the fade-out clock restarts.
    pub(crate) fn scrollbar_drag_end(&mut self, node: NodeId) {
        let now = self.now;
        let Some(el) = self.dom.element_mut(node) else {
            return;
        };
        if el.scroll.drag.take().is_some() {
            el.scroll.last_active = Some(now);
            self.scroll_register(node);
            self.dirty.paint = true;
        }
    }

    fn scroll_register(&mut self, node: NodeId) {
        if !self.scroll_st.registry.contains(&node) {
            self.scroll_st.registry.push(node);
        }
    }

    /// Per-axis maximum offset: `scroll_size - client_size`, 0 where the overflow does not clip.
    pub(crate) fn scroll_max(&self, node: NodeId) -> Point {
        let Some(style) = self.style_of(node) else {
            return Point::ZERO;
        };
        let client = self.client_size(node);
        let content = self.scroll_size(node);
        Point::new(
            if style.overflow_x.clips() {
                (content.w - client.w).max(0.0)
            } else {
                0.0
            },
            if style.overflow_y.clips() {
                (content.h - client.h).max(0.0)
            } else {
                0.0
            },
        )
    }

    fn scroll_clamp(&self, node: NodeId, off: Point) -> Point {
        let off = sane(off);
        let max = self.scroll_max(node);
        Point::new(off.x.clamp(0.0, max.x), off.y.clamp(0.0, max.y))
    }

    /// Writes the (clamped) offset; emits `Scroll` and invalidates paint/a11y when it changed.
    /// `flash` shows the scrollbars. Returns whether the offset changed.
    fn scroll_set_offset(&mut self, node: NodeId, off: Point, flash: bool, now: Instant) -> bool {
        let off = self.scroll_clamp(node, off);
        let Some(el) = self.dom.element_mut(node) else {
            return false;
        };
        if el.scroll.offset == off {
            return false;
        }
        el.scroll.offset = off;
        if flash {
            el.scroll.last_active = Some(now);
        }
        self.scroll_register(node);
        self.events.push(UiEvent::Scroll { node, offset: off });
        self.dirty.paint = true;
        self.dirty.a11y = true;
        self.input.hover_stale = true;
        true
    }

    /// Advances one registered node; returns whether it stays in the registry.
    fn scroll_tick_node(&mut self, node: NodeId, now: Instant) -> bool {
        let Some(el) = self.dom.element(node) else {
            return false;
        };
        if let Some(s) = el.scroll.smooth {
            let t = now.saturating_duration_since(s.start).as_secs_f32() / SMOOTH.as_secs_f32();
            let off = if t >= 1.0 {
                s.to
            } else {
                let e = ease_out(t);
                Point::new(
                    s.from.x + (s.to.x - s.from.x) * e,
                    s.from.y + (s.to.y - s.from.y) * e,
                )
            };
            if t >= 1.0
                && let Some(el) = self.dom.element_mut(node)
            {
                el.scroll.smooth = None;
            }
            self.scroll_set_offset(node, off, true, now);
        }
        let Some(el) = self.dom.element(node) else {
            return false;
        };
        let sc = &el.scroll;
        if let Some(t0) = sc.last_active
            && !sc.hover
            && sc.drag.is_none()
            && sc.bar_hover.is_none()
        {
            let e = now.saturating_duration_since(t0);
            if e >= HOLD {
                let (v, h) = self.scrollbar_bars(node);
                if v.is_some() || h.is_some() {
                    self.dirty.paint = true;
                }
                if e >= HOLD + FADE
                    && let Some(el) = self.dom.element_mut(node)
                {
                    el.scroll.last_active = None;
                }
            }
        }
        let Some(el) = self.dom.element(node) else {
            return false;
        };
        let sc = &el.scroll;
        sc.smooth.is_some()
            || sc.last_active.is_some()
            || sc.drag.is_some()
            || sc.offset != Point::ZERO
    }

    /// Advances smooth scrolls and scrollbar fades to `now`; emits `UiEvent::Scroll`; sets `dirty.paint` and
    /// `dirty.a11y` when something moved.
    pub(crate) fn scroll_tick(&mut self, now: Instant) {
        let mut i = 0;
        while i < self.scroll_st.registry.len() {
            let node = self.scroll_st.registry[i];
            if self.scroll_tick_node(node, now) {
                i += 1;
            } else {
                self.scroll_st.registry.swap_remove(i);
            }
        }
    }

    /// When the next frame is needed for a running smooth scroll or scrollbar fade.
    pub(crate) fn scroll_next_due(&self, now: Instant) -> Option<Instant> {
        let mut due: Option<Instant> = None;
        let mut want = |t: Instant| due = Some(due.map_or(t, |d| d.min(t)));
        for &node in &self.scroll_st.registry {
            let Some(el) = self.dom.element(node) else {
                continue;
            };
            let sc = &el.scroll;
            if sc.smooth.is_some() {
                want(now + FRAME);
            }
            if let Some(t0) = sc.last_active
                && !sc.hover
                && sc.drag.is_none()
                && sc.bar_hover.is_none()
            {
                let e = now.saturating_duration_since(t0);
                if e < HOLD {
                    want(t0 + HOLD);
                } else if e < HOLD + FADE {
                    want(now + FRAME);
                } else {
                    want(now);
                }
            }
        }
        due
    }

    /// Called after every relayout: clamps all offsets to the new scroll ranges.
    pub(crate) fn scroll_after_layout(&mut self) {
        let now = self.now;
        for i in 0..self.scroll_st.registry.len() {
            let node = self.scroll_st.registry[i];
            let Some(el) = self.dom.element(node) else {
                continue;
            };
            let (off, smooth) = (el.scroll.offset, el.scroll.smooth);
            self.scroll_set_offset(node, off, false, now);
            if let Some(mut s) = smooth {
                s.to = self.scroll_clamp(node, s.to);
                if let Some(el) = self.dom.element_mut(node) {
                    el.scroll.smooth = Some(s);
                }
            }
        }
    }

    // ---- public API owned by this module ----

    pub fn scroll_offset(&self, node: NodeId) -> Point {
        self.dom
            .element(node)
            .map_or(Point::ZERO, |e| e.scroll.offset)
    }

    /// Where the offset is heading: the end of a running smooth scroll, else the offset.
    pub(crate) fn scroll_target(&self, node: NodeId) -> Point {
        self.dom.element(node).map_or(Point::ZERO, |e| {
            e.scroll.smooth.map_or(e.scroll.offset, |s| s.to)
        })
    }

    /// Clamped to the scroll range. `smooth` animates it.
    pub fn scroll_to(&mut self, node: NodeId, offset: Point, smooth: bool) {
        if self.dom.element(node).is_none() {
            return;
        }
        let to = self.scroll_clamp(node, offset);
        let now = self.now;
        if !smooth {
            if let Some(el) = self.dom.element_mut(node) {
                el.scroll.smooth = None;
            }
            self.scroll_set_offset(node, to, true, now);
            return;
        }
        let Some(el) = self.dom.element_mut(node) else {
            return;
        };
        let from = el.scroll.offset;
        if from == to {
            el.scroll.smooth = None;
            return;
        }
        el.scroll.smooth = Some(Smooth {
            from,
            to,
            start: now,
        });
        el.scroll.last_active = Some(now);
        self.scroll_register(node);
        self.dirty.paint = true;
    }

    /// Scrolls every scrolling ancestor so `node` is visible.
    pub fn scroll_into_view(&mut self, node: NodeId, smooth: bool) {
        let mut target = node;
        if self.dom.element(target).is_none() {
            match self.dom.parent(target) {
                Some(p) => target = p,
                None => return,
            }
        }
        let mut t = self.rect(target);
        if t.is_empty() {
            return;
        }
        let mut cur = self.dom.element(target).and_then(|e| e.layout.parent_box);
        while let Some(a) = cur {
            if self.is_scroll_container(a) {
                let border = match self.dom.element(a) {
                    Some(e) => e.layout.border,
                    None => break,
                };
                let r = self.rect(a);
                let view = Rect::new(
                    r.x + border.left,
                    r.y + border.top,
                    (r.w - border.left - border.right).max(0.0),
                    (r.h - border.top - border.bottom).max(0.0),
                );
                let d = Point::new(
                    Self::reveal_delta(t.x, t.right(), view.x, view.right()),
                    Self::reveal_delta(t.y, t.bottom(), view.y, view.bottom()),
                );
                if d != Point::ZERO {
                    let base = self.scroll_offset(a);
                    let to = self.scroll_clamp(a, base + d);
                    self.scroll_to(a, to, smooth);
                    t = t.translate(base - to);
                }
            }
            cur = self.dom.element(a).and_then(|e| e.layout.parent_box);
        }
    }

    /// Minimal movement along one axis that brings `[lo, hi]` into `[view_lo, view_hi]`
    /// (aligns the start when the span is larger than the view).
    fn reveal_delta(lo: f32, hi: f32, view_lo: f32, view_hi: f32) -> f32 {
        if hi - lo > view_hi - view_lo || lo < view_lo {
            lo - view_lo
        } else if hi > view_hi {
            hi - view_hi
        } else {
            0.0
        }
    }

    /// Size of the scrolled content (≥ the client size).
    pub fn scroll_size(&self, node: NodeId) -> Size {
        let Some(el) = self.dom.element(node) else {
            return Size::ZERO;
        };
        let client = self.client_size(node);
        let s = el.layout.scroll_size;
        Size::new(client.w.max(s.w), client.h.max(s.h))
    }

    /// The padding box size a scroller shows.
    pub fn client_size(&self, node: NodeId) -> Size {
        let Some(el) = self.dom.element(node) else {
            return Size::ZERO;
        };
        let l = &el.layout;
        if l.kind != BoxKind::Block {
            return Size::ZERO;
        }
        Size::new(
            (l.size.w - l.border.left - l.border.right).max(0.0),
            (l.size.h - l.border.top - l.border.bottom).max(0.0),
        )
    }
}
