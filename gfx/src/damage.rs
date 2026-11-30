//! Frame-to-frame comparison: which window-space region differs between two display lists.

use std::sync::Arc;

use weft_base::{Radii, Rect};

use crate::filters;
use crate::{Cmd, DisplayList, Layer, Paint};

/// Equality that avoids deep comparisons when the shared data is the same allocation.
pub(crate) fn cmds_equal(a: &Cmd, b: &Cmd) -> bool {
    match (a, b) {
        (
            Cmd::Text {
                origin: o1,
                layout: l1,
                colors: c1,
            },
            Cmd::Text {
                origin: o2,
                layout: l2,
                colors: c2,
            },
        ) => o1 == o2 && (Arc::ptr_eq(l1, l2) || l1 == l2) && (Arc::ptr_eq(c1, c2) || c1 == c2),
        (
            Cmd::Image {
                rect: r1,
                radii: d1,
                image: i1,
                opacity: p1,
                tint: t1,
                exact: x1,
            },
            Cmd::Image {
                rect: r2,
                radii: d2,
                image: i2,
                opacity: p2,
                tint: t2,
                exact: x2,
            },
        ) => {
            r1 == r2
                && d1 == d2
                && p1 == p2
                && t1 == t2
                && x1 == x2
                && (Arc::ptr_eq(i1, i2) || i1.id == i2.id)
        }
        (
            Cmd::Rect {
                rect: r1,
                radii: d1,
                paint: p1,
            },
            Cmd::Rect {
                rect: r2,
                radii: d2,
                paint: p2,
            },
        ) => r1 == r2 && d1 == d2 && paint_equal(p1, p2),
        _ => a == b,
    }
}

fn paint_equal(a: &Paint, b: &Paint) -> bool {
    match (a, b) {
        (
            Paint::Linear {
                start: s1,
                end: e1,
                stops: t1,
                repeat: r1,
            },
            Paint::Linear {
                start: s2,
                end: e2,
                stops: t2,
                repeat: r2,
            },
        ) => s1 == s2 && e1 == e2 && r1 == r2 && (Arc::ptr_eq(t1, t2) || t1 == t2),
        (
            Paint::Radial {
                center: c1,
                radius: d1,
                stops: t1,
                repeat: r1,
            },
            Paint::Radial {
                center: c2,
                radius: d2,
                stops: t2,
                repeat: r2,
            },
        ) => c1 == c2 && d1 == d2 && r1 == r2 && (Arc::ptr_eq(t1, t2) || t1 == t2),
        _ => a == b,
    }
}

pub(crate) fn lists_equal(a: &DisplayList, b: &DisplayList) -> bool {
    a.clear == b.clear
        && a.size == b.size
        && a.scale == b.scale
        && a.cmds.len() == b.cmds.len()
        && a.cmds.iter().zip(&b.cmds).all(|(x, y)| cmds_equal(x, y))
}

#[derive(Clone, PartialEq)]
enum Ent {
    Clip(Rect, Radii),
    Layer(Layer),
}

/// Follows the clip/layer stack while walking a list, to put a command's bounds in window space.
#[derive(Default)]
struct Tracker {
    stack: Vec<Ent>,
}

fn is_structural(c: &Cmd) -> bool {
    matches!(
        c,
        Cmd::PushClip { .. } | Cmd::PopClip | Cmd::PushLayer(_) | Cmd::PopLayer
    )
}

impl Tracker {
    /// Window-space bounds of `r` given in the current layer space: clipped by every clip,
    /// each enclosing layer's bounds, spread by its filters and moved by its transform.
    fn lift(&self, r: Rect) -> Rect {
        let mut b = r;
        for e in self.stack.iter().rev() {
            if b.is_empty() {
                return Rect::ZERO;
            }
            match e {
                Ent::Clip(c, _) => b = b.intersect(c),
                Ent::Layer(l) => {
                    b = b.intersect(&l.bounds);
                    if b.is_empty() {
                        return Rect::ZERO;
                    }
                    b = l.transform.map_rect(&b.outset(filters::outset(&l.filters)));
                }
            }
        }
        if b.is_empty() { Rect::ZERO } else { b }
    }

    /// Where `c` can change pixels.
    fn bounds(&self, c: &Cmd) -> Rect {
        match c {
            Cmd::Rect { rect, .. } | Cmd::Border { rect, .. } | Cmd::Image { rect, .. } => {
                self.lift(rect.outset(1.0))
            }
            Cmd::Shadow {
                rect,
                offset,
                blur,
                spread,
                inset,
                ..
            } => {
                if *inset {
                    self.lift(rect.outset(1.0))
                } else {
                    let reach = spread.max(0.0) + 3.0 * (blur / 2.0).max(0.0) + 1.0;
                    self.lift(rect.translate(*offset).outset(reach))
                }
            }
            Cmd::Text { origin, layout, .. } => {
                let em = layout.glyphs.iter().fold(0.0f32, |m, g| m.max(g.size));
                let r = Rect::new(origin.x, origin.y, layout.size.w, layout.size.h);
                self.lift(r.outset(2.0 + 0.3 * em))
            }
            Cmd::PushClip { rect, .. } => self.lift(rect.outset(1.0)),
            Cmd::PushLayer(l) => self.lift(
                l.transform
                    .map_rect(&l.bounds.outset(filters::outset(&l.filters))),
            ),
            Cmd::PopClip | Cmd::PopLayer => Rect::ZERO,
        }
    }

    fn apply(&mut self, c: &Cmd) {
        match c {
            Cmd::PushClip { rect, radii } => self.stack.push(Ent::Clip(*rect, *radii)),
            Cmd::PushLayer(l) => self.stack.push(Ent::Layer(l.clone())),
            Cmd::PopClip => {
                if matches!(self.stack.last(), Some(Ent::Clip(..))) {
                    self.stack.pop();
                }
            }
            Cmd::PopLayer => {
                if matches!(self.stack.last(), Some(Ent::Layer(_))) {
                    self.stack.pop();
                }
            }
            _ => {}
        }
    }
}

/// Window-space regions each backdrop layer reads (its box spread by the filter reach).
fn backdrop_reads(list: &DisplayList) -> Vec<Rect> {
    let mut t = Tracker::default();
    let mut out = Vec::new();
    for c in &list.cmds {
        if let Cmd::PushLayer(l) = c
            && !l.backdrop.is_empty()
        {
            let [a, b, ..] = l.transform.m;
            let scale = (a * a + b * b).sqrt().max(1.0);
            let reach = filters::outset(&l.backdrop) * scale;
            out.push(t.lift(l.transform.map_rect(&l.bounds)).outset(reach));
        }
        t.apply(c);
    }
    out
}

fn contains(a: &Rect, b: &Rect) -> bool {
    b.x >= a.x && b.y >= a.y && b.right() <= a.right() && b.bottom() <= a.bottom()
}

/// The window-space (logical) region that differs between `old` and `new`, which must have the
/// same size and scale. Empty when the differences cannot be seen. Falls back to the whole
/// window when the command streams differ structurally.
pub(crate) fn damage(old: &DisplayList, new: &DisplayList) -> Rect {
    let full = Rect::new(0.0, 0.0, new.size.w, new.size.h);
    let (n, m) = (old.cmds.len(), new.cmds.len());
    let mut d = Rect::ZERO;
    if n == m {
        let (mut to, mut tn) = (Tracker::default(), Tracker::default());
        for i in 0..n {
            let (a, b) = (&old.cmds[i], &new.cmds[i]);
            if !cmds_equal(a, b) {
                if (is_structural(a) || is_structural(b))
                    && std::mem::discriminant(a) != std::mem::discriminant(b)
                {
                    return full;
                }
                d = d.union(&to.bounds(a)).union(&tn.bounds(b));
            }
            to.apply(a);
            tn.apply(b);
        }
    } else {
        let max = n.min(m);
        let mut p = 0;
        while p < max && cmds_equal(&old.cmds[p], &new.cmds[p]) {
            p += 1;
        }
        let mut s = 0;
        while s < max - p && cmds_equal(&old.cmds[n - 1 - s], &new.cmds[m - 1 - s]) {
            s += 1;
        }
        let (mut to, mut tn) = (Tracker::default(), Tracker::default());
        let (mut sig_old, mut sig_new) = (None, None);
        for (i, c) in old.cmds.iter().enumerate() {
            if i == n - s {
                sig_old = Some(to.stack.clone());
            }
            if i >= p && i < n - s {
                d = d.union(&to.bounds(c));
            }
            to.apply(c);
        }
        for (i, c) in new.cmds.iter().enumerate() {
            if i == m - s {
                sig_new = Some(tn.stack.clone());
            }
            if i >= p && i < m - s {
                d = d.union(&tn.bounds(c));
            }
            tn.apply(c);
        }
        let sig_old = sig_old.unwrap_or_else(|| to.stack.clone());
        let sig_new = sig_new.unwrap_or_else(|| tn.stack.clone());
        if sig_old != sig_new {
            return full;
        }
    }
    // A backdrop layer reads pixels around it; when the damage touches that area the whole area is
    // redrawn, or the read would see stale pixels from above the layer.
    let reads = backdrop_reads(new);
    loop {
        let mut changed = false;
        for r in &reads {
            if !d.is_empty() && r.intersects(&d) && !contains(&d, r) {
                d = d.union(r);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    d.intersect(&full)
}

/// Layers of `list` (id, window-space bounds, has backdrop), counts included.
pub(crate) fn layers(list: &DisplayList) -> Vec<(u64, Rect, bool)> {
    let mut t = Tracker::default();
    let mut out = Vec::new();
    for c in &list.cmds {
        if let Cmd::PushLayer(l) = c {
            let mut b = l.transform.map_rect(&l.bounds);
            for e in t.stack.iter().rev() {
                if let Ent::Layer(p) = e {
                    b = p.transform.map_rect(&b);
                }
            }
            out.push((l.id, b, !l.backdrop.is_empty()));
        }
        t.apply(c);
    }
    out
}
