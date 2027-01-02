//! Frame-to-frame comparison: which window-space region differs between two display lists.

use std::sync::Arc;

use weft_base::{Point, Radii, Rect};

use crate::filters;
use crate::{Cmd, DisplayList, Layer, Paint};

/// The box of a text drawn at `origin`. Lines that end at the end of a wider box start past the
/// size of the text.
pub(crate) fn text_box(origin: &Point, layout: &weft_text::TextLayout) -> Rect {
    let right = |l: &weft_text::LineInfo| l.x + l.width;
    let w = layout.lines.iter().map(right).fold(layout.size.w, f32::max);
    Rect::new(origin.x, origin.y, w, layout.size.h)
}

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
        (
            Cmd::Path {
                path: p1,
                transform: x1,
                fill: f1,
                stroke: s1,
            },
            Cmd::Path {
                path: p2,
                transform: x2,
                fill: f2,
                stroke: s2,
            },
        ) => x1 == x2 && f1 == f2 && s1 == s2 && (Arc::ptr_eq(p1, p2) || p1 == p2),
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
        (
            Paint::Conic {
                center: c1,
                start: a1,
                stops: t1,
                repeat: r1,
            },
            Paint::Conic {
                center: c2,
                start: a2,
                stops: t2,
                repeat: r2,
            },
        ) => c1 == c2 && a1 == a2 && r1 == r2 && (Arc::ptr_eq(t1, t2) || t1 == t2),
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
    /// A clip by a path: the box round the path (in the space of what is around it), and
    /// whether what is outside the path is what stays.
    PathClip(Rect, bool),
}

/// Follows the clip/layer stack while walking a list, to put a command's bounds in window space.
#[derive(Default)]
struct Tracker {
    stack: Vec<Ent>,
}

fn is_structural(c: &Cmd) -> bool {
    matches!(
        c,
        Cmd::PushClip { .. }
            | Cmd::PopClip
            | Cmd::PushLayer(_)
            | Cmd::PopLayer
            | Cmd::PushPathClip { .. }
            | Cmd::PopPathClip
    )
}

impl Tracker {
    /// Window-space bounds of `r` given in the current layer space: clipped by every clip,
    /// each enclosing layer's bounds, spread by its filters and moved by its transform.
    fn lift(&self, r: Rect) -> Rect {
        let mut b = r;
        for e in self.stack.iter().rev() {
            if !is_finite_rect(&b) {
                return b;
            }
            if b.is_empty() {
                return Rect::ZERO;
            }
            match e {
                Ent::Clip(c, _) => b = b.intersect(c),
                Ent::PathClip(c, invert) => {
                    if !invert {
                        b = b.intersect(c)
                    }
                }
                Ent::Layer(l) => {
                    b = b.intersect(&l.bounds);
                    if !is_finite_rect(&b) {
                        return b;
                    }
                    if b.is_empty() {
                        return Rect::ZERO;
                    }
                    // An effect can draw any part of the layer anywhere in it.
                    if l.effect.is_some() {
                        b = l.bounds;
                    }
                    b = l.transform.map_rect(&b.outset(filters::outset(&l.filters)));
                }
            }
        }
        if !is_finite_rect(&b) {
            b
        } else if b.is_empty() {
            Rect::ZERO
        } else {
            b
        }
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
                self.lift(text_box(origin, layout).outset(2.0 + 0.3 * layout.em))
            }
            Cmd::Path {
                path,
                transform,
                stroke,
                ..
            } => {
                let [a, b, c, d, ..] = transform.m;
                let reach = stroke.as_ref().map_or(0.0, |s| {
                    let miter = if s.stroke.join == crate::Join::Miter {
                        s.stroke.miter_limit.max(1.5)
                    } else {
                        1.5
                    };
                    s.stroke.width * 0.5 * miter * a.hypot(b).max(c.hypot(d))
                });
                self.lift(transform.map_rect(&path.bounds()).outset(reach + 1.5))
            }
            Cmd::PushPathClip {
                path,
                transform,
                invert,
                ..
            } => {
                if *invert {
                    self.lift(Rect::new(-1.0e6, -1.0e6, 2.0e6, 2.0e6))
                } else {
                    self.lift(transform.map_rect(&path.bounds()).outset(1.5))
                }
            }
            Cmd::PopPathClip => Rect::ZERO,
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
            Cmd::PushPathClip {
                path,
                transform,
                invert,
                ..
            } => self
                .stack
                .push(Ent::PathClip(transform.map_rect(&path.bounds()), *invert)),
            Cmd::PopPathClip => {
                if matches!(self.stack.last(), Some(Ent::PathClip(..))) {
                    self.stack.pop();
                }
            }
            _ => {}
        }
    }
}

/// Some commands of a list that stand by themselves: each clip and layer they begin, they end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// The command after the last of them. They begin where the stretch before ends.
    pub end: usize,
    /// Where they can change pixels.
    pub bounds: Rect,
}

/// `cmds` in stretches of `least` commands or a little more, so that what is out of sight in a
/// long list of commands can be left out. Bounds that are no numbers are everywhere; a stretch
/// that changes no pixel has no size.
pub fn stretches(cmds: &[Cmd], least: usize) -> Vec<Stretch> {
    const EVERYWHERE: Rect = Rect::new(-1.0e9, -1.0e9, 2.0e9, 2.0e9);
    let mut out = Vec::with_capacity(cmds.len() / least.max(1) + 1);
    let mut around = Tracker::default();
    let (mut from, mut bounds) = (0, None::<Rect>);
    for (i, c) in cmds.iter().enumerate() {
        let b = around.bounds(c);
        if !is_finite_rect(&b) {
            bounds = Some(EVERYWHERE);
        } else if !b.is_empty() {
            bounds = Some(bounds.map_or(b, |r| r.union(&b)));
        }
        around.apply(c);
        let last = i + 1 == cmds.len();
        if last || (around.stack.is_empty() && i + 1 - from >= least) {
            out.push(Stretch {
                end: i + 1,
                bounds: bounds.take().unwrap_or(Rect::ZERO),
            });
            from = i + 1;
        }
    }
    out
}

/// Window-space regions each backdrop layer reads (its box spread by the filter reach).
fn backdrop_reads(list: &DisplayList) -> Vec<Rect> {
    let mut t = Tracker::default();
    let mut out = Vec::new();
    for c in &list.cmds {
        if let Cmd::PushLayer(l) = c
            && !l.backdrop.is_empty()
        {
            let scale = l.transform.max_scale_on(&l.bounds).max(1.0);
            let reach = filters::outset(&l.backdrop) * scale;
            out.push(t.lift(l.transform.map_rect(&l.bounds)).outset(reach));
        }
        t.apply(c);
    }
    out
}

fn is_finite_rect(r: &Rect) -> bool {
    r.x.is_finite()
        && r.y.is_finite()
        && r.w.is_finite()
        && r.h.is_finite()
        && r.right().is_finite()
        && r.bottom().is_finite()
}

fn contains(a: &Rect, b: &Rect) -> bool {
    b.x >= a.x && b.y >= a.y && b.right() <= a.right() && b.bottom() <= a.bottom()
}

/// The most rectangles a frame is redrawn in: more than this are merged, the nearest first.
pub(crate) const MAX_RECTS: usize = 8;

/// Two damaged rectangles are one when their union is not much larger than the two together.
const MERGE_WASTE: f32 = 1.3;

/// What a rectangle of its own costs beyond its pixels (a plan of the list, a pass, a
/// submission: about 0.3 ms of the CPU each), as the logical area worth redrawing to save one.
/// Changes this close are redrawn together: a row of spinners is one rectangle, two corners of
/// a window stay two.
const PASS_AREA: f32 = 128.0 * 128.0;

fn area(r: &Rect) -> f32 {
    r.w.max(0.0) * r.h.max(0.0)
}

/// Rectangles that together hold what changed: each added rectangle is merged with the ones it
/// overlaps or that it would cost little to redraw with, and the count is kept to `MAX_RECTS`.
#[derive(Default)]
pub(crate) struct Rects {
    rects: Vec<Rect>,
    poisoned: bool,
}

impl Rects {
    pub(crate) fn add(&mut self, r: Rect) {
        if !is_finite_rect(&r) {
            self.poisoned = true;
            return;
        }
        if r.is_empty() {
            return;
        }
        let mut r = r;
        // What `r` merges with may in turn merge with what is left: until nothing does.
        while let Some(k) = self
            .rects
            .iter()
            .position(|o| o.intersects(&r) || contains(o, &r) || cheap(o, &r))
        {
            let merged = r.union(&self.rects.swap_remove(k));
            if !is_finite_rect(&merged) {
                self.poisoned = true;
                return;
            }
            r = merged;
        }
        self.rects.push(r);
        while self.rects.len() > MAX_RECTS {
            if !self.merge_nearest() {
                self.poisoned = true;
                return;
            }
        }
    }

    /// Merges the two rectangles whose union wastes the least.
    fn merge_nearest(&mut self) -> bool {
        let mut best = (f32::INFINITY, 0, 1);
        for i in 0..self.rects.len() {
            for j in i + 1..self.rects.len() {
                let u = self.rects[i].union(&self.rects[j]);
                if !is_finite_rect(&u) {
                    continue;
                }
                let waste = area(&u) - area(&self.rects[i]) - area(&self.rects[j]);
                if waste.is_finite() && waste < best.0 {
                    best = (waste, i, j);
                }
            }
        }
        let (_, i, j) = best;
        let o = self.rects.swap_remove(j);
        let merged = self.rects[i].union(&o);
        if !is_finite_rect(&merged) {
            return false;
        }
        self.rects[i] = merged;
        // The union may now overlap others.
        let r = self.rects.swap_remove(i);
        self.add(r);
        !self.poisoned
    }

    fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    fn touches(&self, r: &Rect) -> bool {
        self.rects.iter().any(|d| d.intersects(r))
    }

    fn holds(&self, r: &Rect) -> bool {
        self.rects.iter().any(|d| contains(d, r))
    }

    fn clipped(self, to: &Rect) -> Vec<Rect> {
        let mut out = Rects::default();
        for r in self.rects {
            out.add(r.intersect(to));
        }
        let mut rects = out.rects;
        // A stable order, top to bottom: the frame is drawn the same way each time.
        rects.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        rects
    }
}

fn cheap(a: &Rect, b: &Rect) -> bool {
    let u = a.union(b);
    if !is_finite_rect(&u) {
        return false;
    }
    let ua = area(&u);
    let together = area(a) + area(b);
    let limit = (together * MERGE_WASTE).max(together + PASS_AREA);
    ua.is_finite() && limit.is_finite() && ua <= limit
}

/// The window-space (logical) regions that differ between `old` and `new`, which must have the
/// same size and scale: several rectangles, apart from each other, where the changes are apart.
/// Empty when the differences cannot be seen. Falls back to the whole window when the command
/// streams differ structurally.
pub(crate) fn damage_rects(old: &DisplayList, new: &DisplayList) -> Vec<Rect> {
    let full = Rect::new(0.0, 0.0, new.size.w, new.size.h);
    if !is_finite_rect(&full) || full.is_empty() {
        return Vec::new();
    }
    if !old.scale.is_finite() || !new.scale.is_finite() || old.scale <= 0.0 || new.scale <= 0.0 {
        return vec![full];
    }
    let (n, m) = (old.cmds.len(), new.cmds.len());
    let mut d = Rects::default();
    if n == m {
        let (mut to, mut tn) = (Tracker::default(), Tracker::default());
        for i in 0..n {
            let (a, b) = (&old.cmds[i], &new.cmds[i]);
            if !cmds_equal(a, b) {
                if (is_structural(a) || is_structural(b))
                    && std::mem::discriminant(a) != std::mem::discriminant(b)
                {
                    return vec![full];
                }
                d.add(to.bounds(a));
                d.add(tn.bounds(b));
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
                d.add(to.bounds(c));
            }
            to.apply(c);
        }
        for (i, c) in new.cmds.iter().enumerate() {
            if i == m - s {
                sig_new = Some(tn.stack.clone());
            }
            if i >= p && i < m - s {
                d.add(tn.bounds(c));
            }
            tn.apply(c);
        }
        let sig_old = sig_old.unwrap_or_else(|| to.stack.clone());
        let sig_new = sig_new.unwrap_or_else(|| tn.stack.clone());
        if sig_old != sig_new {
            return vec![full];
        }
    }
    if d.poisoned {
        return vec![full];
    }
    // A backdrop layer reads pixels around it; when the damage touches that area the whole area is
    // redrawn, or the read would see stale pixels from above the layer.
    let reads = backdrop_reads(new);
    if !d.is_empty() {
        if reads.iter().any(|r| !is_finite_rect(r)) {
            return vec![full];
        }
        let mut added = vec![false; reads.len()];
        let mut changed = true;
        while changed {
            changed = false;
            for (i, r) in reads.iter().enumerate() {
                if !r.is_empty() && !added[i] && d.touches(r) {
                    added[i] = true;
                    if !d.holds(r) {
                        d.add(*r);
                        if d.poisoned {
                            return vec![full];
                        }
                        changed = true;
                    }
                }
            }
        }
    }
    d.clipped(&full)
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

#[cfg(test)]
mod tests {
    use weft_base::{Color, Projective, Radii, Size};

    use super::*;

    fn rect(x: f32, y: f32, color: Color) -> Cmd {
        Cmd::Rect {
            rect: Rect::new(x, y, 20.0, 20.0),
            radii: Radii::ZERO,
            paint: Paint::Solid(color),
        }
    }

    fn list(cmds: Vec<Cmd>) -> DisplayList {
        DisplayList {
            cmds,
            clear: Color::WHITE,
            size: Size::new(400.0, 400.0),
            scale: 1.0,
        }
    }

    const A: Color = Color::new(0.1, 0.2, 0.9, 1.0);
    const B: Color = Color::new(0.9, 0.2, 0.1, 1.0);

    /// Squares in a grid, `cols` to a row, 50 px apart.
    fn squares(n: usize, changed: &[usize]) -> DisplayList {
        list(
            (0..n)
                .map(|i| {
                    rect(
                        (i % 8) as f32 * 50.0,
                        (i / 8) as f32 * 50.0,
                        if changed.contains(&i) { B } else { A },
                    )
                })
                .collect(),
        )
    }

    #[test]
    fn changes_far_apart_are_damage_apart() {
        let rects = damage_rects(&squares(64, &[]), &squares(64, &[0, 63]));
        assert_eq!(rects.len(), 2, "{rects:?}");
        // Each holds its square and no more than a few px around it.
        assert!(rects.iter().all(|r| r.w < 30.0 && r.h < 30.0), "{rects:?}");
    }

    #[test]
    fn a_row_of_small_changes_with_gaps_between_is_one_rectangle() {
        // Five spinners in a row, 40 px apart: the gaps cost less to redraw than four more
        // passes would.
        let row = |color: Color| {
            list(
                (0..5)
                    .map(|i| rect(i as f32 * 60.0, 200.0, color))
                    .collect(),
            )
        };
        let rects = damage_rects(&row(A), &row(B));
        assert_eq!(rects.len(), 1, "{rects:?}");
        assert!(contains(&rects[0], &Rect::new(0.0, 200.0, 260.0, 20.0)));
    }

    #[test]
    fn changes_that_overlap_or_are_close_are_one_rectangle() {
        let two = |color: Color| {
            list(vec![
                rect(100.0, 100.0, color),
                rect(115.0, 105.0, color),
                // Next to them: the two together are hardly larger than the three.
                rect(136.0, 100.0, color),
            ])
        };
        let rects = damage_rects(&two(A), &two(B));
        assert_eq!(rects.len(), 1, "{rects:?}");
        assert!(contains(&rects[0], &Rect::new(100.0, 100.0, 56.0, 25.0)));
    }

    #[test]
    fn scattered_changes_are_held_to_the_most_rectangles_and_all_of_them_are_inside() {
        let many: Vec<usize> = (0..64).filter(|i| i % 2 == 0 && (i / 8) % 2 == 0).collect();
        let (old, new) = (squares(64, &[]), squares(64, &many));
        let rects = damage_rects(&old, &new);
        assert!(
            !rects.is_empty() && rects.len() <= MAX_RECTS,
            "{}",
            rects.len()
        );
        for i in &many {
            let sq = Rect::new((i % 8) as f32 * 50.0, (i / 8) as f32 * 50.0, 20.0, 20.0);
            assert!(
                rects.iter().any(|r| contains(r, &sq)),
                "square {i} is in no rectangle"
            );
        }
    }

    #[test]
    fn nothing_changed_is_nothing_and_a_different_structure_is_the_whole_window() {
        assert!(damage_rects(&squares(8, &[]), &squares(8, &[])).is_empty());
        let mut with_clip = squares(8, &[]);
        with_clip.cmds.insert(
            0,
            Cmd::PushClip {
                rect: Rect::new(0.0, 0.0, 100.0, 100.0),
                radii: Radii::ZERO,
            },
        );
        with_clip.cmds.push(Cmd::PopClip);
        let rects = damage_rects(&squares(10, &[]), &with_clip);
        assert_eq!(rects, [Rect::new(0.0, 0.0, 400.0, 400.0)]);
    }

    fn glass(x: f32, y: f32) -> Vec<Cmd> {
        vec![
            Cmd::PushLayer(Layer {
                id: 7,
                bounds: Rect::new(x, y, 100.0, 100.0),
                radii: Radii::ZERO,
                opacity: 1.0,
                transform: Projective::IDENTITY,
                blend: weft_base::BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: vec![crate::Filter::Blur(8.0)],
            }),
            Cmd::PopLayer,
        ]
    }

    #[test]
    fn a_change_under_a_backdrop_redraws_all_it_reads_and_a_change_away_from_it_stays_apart() {
        let with = |first: Color, far: Color| {
            let mut cmds = vec![rect(150.0, 150.0, first)];
            cmds.extend(glass(100.0, 100.0));
            cmds.push(rect(350.0, 350.0, far));
            list(cmds)
        };
        let rects = damage_rects(&with(A, A), &with(B, B));
        assert_eq!(rects.len(), 2, "{rects:?}");
        // The blur reads 3 sigma around the box: that is redrawn whole.
        let read = rects
            .iter()
            .find(|r| r.intersects(&Rect::new(100.0, 100.0, 100.0, 100.0)))
            .unwrap();
        assert!(
            contains(read, &Rect::new(76.0, 76.0, 148.0, 148.0)),
            "{read:?}"
        );
    }

    #[test]
    fn backdrop_expansion_terminates_on_ulp_rounding_union() {
        // Exact repro from #308: union(16.2..38.2, 16.4..116.4) stores w = 100.2,
        // and 16.2_f32 + 100.2_f32 rounds 1 ULP below 116.4_f32.
        let with = |color: Color| {
            list(vec![
                Cmd::Rect {
                    rect: Rect::new(17.2, 100.0, 20.0, 20.0),
                    radii: Radii::ZERO,
                    paint: Paint::Solid(color),
                },
                Cmd::PushLayer(Layer {
                    id: 9,
                    bounds: Rect::new(40.4, 100.0, 52.0, 100.0),
                    radii: Radii::ZERO,
                    opacity: 1.0,
                    transform: Projective::IDENTITY,
                    blend: weft_base::BlendMode::Normal,
                    filters: Vec::new(),
                    effect: None,
                    backdrop: vec![crate::Filter::Blur(8.0)],
                }),
                Cmd::PopLayer,
            ])
        };
        let rects = damage_rects(&with(A), &with(B));
        assert_eq!(rects.len(), 1, "{rects:?}");
        let r = rects[0];
        assert!(is_finite_rect(&r), "{r:?}");
        // Must cover both the changed rect and the backdrop box itself.
        assert!(contains(&r, &Rect::new(17.2, 100.0, 20.0, 20.0)), "{r:?}");
        assert!(contains(&r, &Rect::new(40.4, 100.0, 52.0, 100.0)), "{r:?}");
        // Must cover the 3-sigma blur read region (within 1 f32 ULP).
        assert!(r.x <= 16.4 && r.y <= 76.0, "{r:?}");
        assert!(
            r.right() >= 116.4 - 1e-4 && r.bottom() >= 224.0 - 1e-4,
            "{r:?}"
        );
    }

    #[test]
    fn cascading_backdrops_all_expand_and_terminate() {
        let with = |color: Color| {
            let mut cmds = vec![rect(20.0, 100.0, color)];
            cmds.extend(glass(50.0, 100.0));
            cmds.extend(glass(180.0, 100.0));
            list(cmds)
        };
        let rects = damage_rects(&with(A), &with(B));
        assert_eq!(rects.len(), 1, "{rects:?}");
        assert!(
            contains(&rects[0], &Rect::new(180.0, 100.0, 100.0, 100.0)),
            "{rects:?}"
        );
    }

    #[test]
    fn non_finite_rects_and_bounds_do_not_hang_or_emit_nan() {
        let mut r = Rects::default();
        r.add(Rect::new(f32::NAN, 0.0, 20.0, 20.0));
        r.add(Rect::new(0.0, 0.0, f32::INFINITY, 20.0));
        r.add(Rect::new(10.0, 10.0, 20.0, 20.0));
        assert!(r.poisoned);
        assert_eq!(r.rects.len(), 1);
        assert!(is_finite_rect(&r.rects[0]));

        // Non-finite command rect falls back cleanly to finite full window.
        let bad = |x: f32, color: Color| {
            list(vec![Cmd::Rect {
                rect: Rect::new(x, 0.0, 20.0, 20.0),
                radii: Radii::ZERO,
                paint: Paint::Solid(color),
            }])
        };
        for &v in &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let rects = damage_rects(&bad(v, A), &bad(v, B));
            assert_eq!(rects, [Rect::new(0.0, 0.0, 400.0, 400.0)]);
            assert!(rects.iter().all(is_finite_rect));
        }

        // Non-finite backdrop read falls back cleanly to finite full window.
        let bad_backdrop = |color: Color| {
            list(vec![
                rect(10.0, 10.0, color),
                Cmd::PushLayer(Layer {
                    id: 1,
                    bounds: Rect::new(0.0, 0.0, 100.0, 100.0),
                    radii: Radii::ZERO,
                    opacity: 1.0,
                    transform: Projective {
                        m: [f32::INFINITY, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                    },
                    blend: weft_base::BlendMode::Normal,
                    filters: Vec::new(),
                    effect: None,
                    backdrop: vec![crate::Filter::Blur(8.0)],
                }),
                Cmd::PopLayer,
            ])
        };
        let rects = damage_rects(&bad_backdrop(A), &bad_backdrop(B));
        assert_eq!(rects, [Rect::new(0.0, 0.0, 400.0, 400.0)]);

        // Non-finite display list size emits no NaN/Inf damage.
        let mut nan_size = list(vec![rect(10.0, 10.0, A)]);
        nan_size.size = Size::new(f32::NAN, 400.0);
        let mut nan_size2 = list(vec![rect(10.0, 10.0, B)]);
        nan_size2.size = Size::new(f32::NAN, 400.0);
        assert!(damage_rects(&nan_size, &nan_size2).is_empty());

        // Non-finite scale falls back cleanly to finite full window.
        let mut nan_scale = list(vec![rect(10.0, 10.0, A)]);
        nan_scale.scale = f32::NAN;
        let mut nan_scale2 = list(vec![rect(10.0, 10.0, B)]);
        nan_scale2.scale = f32::NAN;
        assert_eq!(
            damage_rects(&nan_scale, &nan_scale2),
            [Rect::new(0.0, 0.0, 400.0, 400.0)]
        );
    }
}
