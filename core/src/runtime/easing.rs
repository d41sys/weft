//! Sizes that ease (`El::ease_height`, `El::ease_width`): an element whose content grows takes
//! the new size over a motion, and everything that is laid out after it, and the end of a list
//! that sticks to it, follow it frame by frame.
//!
//! The layout is told how big such an element is while it eases (a fixed height or width, which
//! its content overflows and is clipped to). What a held height asks for is read from where its
//! children end. What a held width asks for is measured by a layout with it let go, made when
//! anything but the eased sizes changed; its children are laid out in the held width as they
//! would be in any other, so nothing in it jumps when it is held or let go. Once it is at rest
//! it has no size of its own again, and the layout measures it.

use super::RuntimeCore;
use crate::keep::{Node, NodeState};
use crate::motion::{Grow, MAX_STEP, Motion};

/// A size is the same as another within this many px.
const SAME: f32 = 0.01;

/// A layout is made again, for a size that was held back, at most this many times in a row.
const RELAYOUTS: usize = 3;

/// What is laid out together: the page, or the overlays, which are placed after it, each on its
/// own. Until its part is laid out, a node has no size to ease to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Page,
    Overlays,
}

/// Which size of an element eases.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Height,
    Width,
}

impl Axis {
    fn grow(self, n: &Node) -> Option<&Grow> {
        match self {
            Axis::Height => n.ease.as_deref(),
            Axis::Width => n.ease_w.as_deref(),
        }
    }
}

impl RuntimeCore {
    /// The children of node `i` that take room in it.
    fn in_flow(&self, i: usize) -> impl Iterator<Item = &Node> {
        self.nodes[i]
            .children
            .iter()
            .map(|&c| &self.nodes[c])
            .filter(|c| !c.leaving && c.props.overlay.is_none() && !c.props.absolute)
    }

    /// Where the children of node `i` end, as a height of the node: what it asks for when it
    /// is held to another.
    fn content_height(&self, i: usize) -> f32 {
        let n = &self.nodes[i];
        let top = n.rect.y + n.border[0] + n.padding[0];
        let bottom = self
            .in_flow(i)
            .map(|c| c.rect.bottom() + c.props.margin.bottom)
            .fold(top, f32::max);
        // The element's own least and most hold its content as layout holds its box, the least
        // winning; a bound that is no number is none.
        let bound = |v: Option<f32>| v.filter(|v| v.is_finite());
        let least = bound(n.props.min_h).unwrap_or(0.0);
        let h = (bottom - n.rect.y + n.padding[2] + n.border[2]).max(least);
        bound(n.props.max_h).map_or(h, |most| h.min(most.max(least)))
    }

    /// The nodes laid out in `part`, in tree order.
    fn part(&self, part: Part) -> Vec<usize> {
        let mut over = vec![false; self.nodes.len()];
        for i in 0..self.nodes.len() {
            let n = &self.nodes[i];
            over[i] = n.props.overlay.is_some() || n.parent.is_some_and(|p| over[p]);
        }
        (0..over.len())
            .filter(|&i| over[i] == (part == Part::Overlays))
            .collect()
    }

    /// Lays the nodes of `part` out.
    fn place(&mut self, part: Part) {
        match part {
            Part::Page => self.layout_once(),
            Part::Overlays => self.place_overlays(),
        }
    }

    /// Lays the nodes of `part` out with every held width let go, and eases each to the width
    /// it gets there. Done before a layout that is not only of eased sizes: what changed may
    /// change what a held width asks for, and the eased steps after it keep what is measured
    /// here.
    pub(super) fn probe_widths(&mut self, part: Part) {
        if !self.lively.iter().any(|&i| self.nodes[i].ease_w.is_some()) {
            return;
        }
        let mut held = self.part(part);
        held.retain(|&i| self.nodes[i].ease_w.as_deref().is_some_and(|e| e.forced));
        if held.is_empty() {
            return;
        }
        for &i in &held {
            if let Some(e) = self.nodes[i].ease_w.as_deref_mut() {
                e.forced = false;
            }
        }
        self.place(part);
        let reduced = self.reduced;
        for &i in &held {
            let n = &mut self.nodes[i];
            let (w, motion) = (n.rect.w, n.props.ease_width);
            if let Some(e) = n.ease_w.as_deref_mut() {
                e.forced = true;
                if let Some(m) = motion
                    && (w - e.target()).abs() > SAME
                {
                    e.go(w, m, reduced);
                }
            }
        }
    }

    /// Lays the nodes of `part` out, and again for as long as the size of an element that eases
    /// is not the one it was laid out with (a layout that holds one back is followed by one
    /// that reads what its content asks for).
    pub(super) fn layout_eased(&mut self, part: Part) {
        self.place(part);
        for _ in 0..RELAYOUTS {
            if !self.ease_sizes(part) {
                break;
            }
            self.place(part);
        }
    }

    /// After a layout of `part`: notes the size each easing element in it asks for, and starts
    /// it moving to it from the size it has. True when the elements are to be placed again because of it:
    /// one that begins to be held back, or ends being held, or has a size other than the one
    /// it was given.
    fn ease_sizes(&mut self, part: Part) -> bool {
        let eases = |n: &Node| n.props.ease_height.is_some() || n.props.ease_width.is_some();
        if !self.lively.iter().any(|&i| eases(&self.nodes[i])) {
            self.growing = false;
            return false;
        }
        let reduced = self.reduced;
        let mut again = false;
        for i in self.part(part) {
            for axis in [Axis::Height, Axis::Width] {
                let n = &self.nodes[i];
                let motion = match axis {
                    Axis::Height => n.props.ease_height,
                    Axis::Width => n.props.ease_width,
                };
                let Some(motion) = motion else {
                    continue;
                };
                if n.leaving || n.props.overlay.is_some() || n.props.text.is_some() {
                    continue;
                }
                let (laid, across) = match axis {
                    Axis::Height => (n.rect.h, n.rect.w),
                    // Along the width, the height that follows is never a reason to snap.
                    Axis::Width => (n.rect.w, 0.0),
                };
                let held = axis.grow(n).is_some_and(|e| e.forced);
                let natural = match (held, axis) {
                    (false, _) => laid,
                    (true, Axis::Height) => self.content_height(i),
                    (true, Axis::Width) => axis.grow(n).map_or(laid, Grow::target),
                };
                // A width that eases takes the height along, which goes on easing.
                let rewrapped = axis.grow(n).is_some_and(|e| (e.width - across).abs() > 0.5)
                    && n.props.ease_width.is_none()
                    && !std::iter::successors(n.parent, |&up| self.nodes[up].parent)
                        .any(|up| self.nodes[up].ease_w.as_deref().is_some_and(|e| e.forced));
                let n = &mut self.nodes[i];
                let slot = match axis {
                    Axis::Height => &mut n.ease,
                    Axis::Width => &mut n.ease_w,
                };
                let e = slot.get_or_insert_with(|| Box::new(Grow::at(natural, across)));
                e.width = across;
                if rewrapped {
                    e.snap(natural);
                } else if (natural - e.target()).abs() > SAME {
                    e.go(natural, motion, reduced);
                }
                let want = e.running() || (e.value() - e.target()).abs() > SAME;
                e.forced = want;
                again |= if want {
                    !held || (laid - e.value()).abs() > SAME
                } else {
                    held
                };
            }
        }
        self.growing = self.lively.iter().any(|&i| {
            let n = &self.nodes[i];
            let held = |motion: Option<Motion>, axis: Axis| {
                motion.is_some() && axis.grow(n).is_some_and(|e| e.forced)
            };
            !n.leaving
                && (held(n.props.ease_height, Axis::Height)
                    || held(n.props.ease_width, Axis::Width))
        });
        again
    }

    /// The held sizes of node `n`.
    fn grows(n: &mut NodeState) -> impl Iterator<Item = &mut Grow> {
        [n.ease.as_deref_mut(), n.ease_w.as_deref_mut()]
            .into_iter()
            .flatten()
            .filter(|e| e.forced)
    }

    /// Takes the sizes that ease to where they are going, as reduced motion asks.
    pub(super) fn finish_eases(&mut self) {
        let mut any = false;
        for &i in &self.lively {
            for e in Self::grows(&mut self.nodes[i]) {
                let to = e.target();
                e.snap(to);
                any = true;
            }
        }
        if any {
            self.layout_stale = true;
            self.list = None;
        }
    }

    /// Moves the sizes that ease `seconds` on. True when any was moving: the nodes are to be
    /// placed again, and what that moves is carried there rather than animated to it.
    pub(super) fn step_eases(&mut self, seconds: f32) -> bool {
        let dt = seconds.min(MAX_STEP);
        let mut moved = false;
        for &i in &self.lively {
            for e in Self::grows(&mut self.nodes[i]) {
                e.step(dt);
                moved = true;
            }
        }
        if moved {
            self.layout_stale = true;
            self.list = None;
            self.eased_only = true;
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use crate::motion::Motion;
    use crate::{Cx, El, Runtime, col, el};

    struct Ui {
        lines: usize,
    }

    fn view(s: &Ui, _: &Cx) -> El<Ui> {
        let mut box_el = col().key("msg").ease_height(Motion::ease(0.3));
        for i in 0..s.lines {
            box_el = box_el.child(el().key(format!("l{i}")).h(20.0).shrink(0.0));
        }
        col().child(box_el)
    }

    fn msg_index(rt: &Runtime<Ui>) -> usize {
        rt.core
            .nodes
            .iter()
            .position(|n| n.props.key.as_ref().is_some_and(|k| k.as_str() == "msg"))
            .expect("msg node")
    }

    #[test]
    fn a_width_in_an_overlay_eases_from_the_width_it_has() {
        let view = |wide: &bool, _: &Cx| {
            let w = if *wide { 300.0 } else { 200.0 };
            let mut pane = col().key("pane").w(w).ease_width(Motion::ease(0.3));
            pane = pane.child(el().key(if *wide { "b" } else { "a" }).h(20.0));
            col().child(crate::overlay().key("popup").child(pane))
        };
        let mut rt = Runtime::new(false, view, (600.0, 400.0), 1.0, false);
        rt.frame();
        let width = |rt: &mut Runtime<bool>| rt.rect_of("pane").expect("pane").w;
        assert_eq!(width(&mut rt), 200.0, "the first width is taken at once");
        rt.update(|wide, _| *wide = true);
        rt.frame();
        rt.advance(0.1);
        let mid = width(&mut rt);
        assert!(mid > 200.0 && mid < 300.0, "on its way at {mid}");
        for _ in 0..10 {
            rt.advance(0.1);
        }
        assert_eq!(width(&mut rt), 300.0);
    }

    #[test]
    fn content_height_holds_to_the_least_and_most_height() {
        let mut rt = Runtime::new(Ui { lines: 4 }, view, (300.0, 400.0), 1.0, false);
        rt.frame();
        let idx = msg_index(&rt);

        // Normal max_h clamp (4 * 20 = 80 -> clamped to 50).
        rt.core.nodes[idx].props.min_h = Some(10.0);
        rt.core.nodes[idx].props.max_h = Some(50.0);
        assert_eq!(rt.core.content_height(idx), 50.0);

        // Inverted max_h < min_h does not panic and respects min_h.
        rt.core.nodes[idx].props.min_h = Some(90.0);
        rt.core.nodes[idx].props.max_h = Some(50.0);
        assert_eq!(rt.core.content_height(idx), 90.0);

        // Non-finite min_h / max_h are ignored.
        rt.core.nodes[idx].props.min_h = Some(-20.0);
        rt.core.nodes[idx].props.max_h = Some(f32::NAN);
        assert_eq!(rt.core.content_height(idx), 80.0);
        rt.core.nodes[idx].props.min_h = Some(f32::INFINITY);
        rt.core.nodes[idx].props.max_h = Some(f32::NEG_INFINITY);
        assert_eq!(rt.core.content_height(idx), 80.0);
    }
}
