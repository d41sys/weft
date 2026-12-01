//! Heights that ease (`El::ease_height`): an element whose content grows takes the new height over
//! a motion, and everything that is laid out after it, and the end of a list that sticks to it,
//! follow it frame by frame.
//!
//! The layout is told how tall such an element is while it eases (a fixed height, which its
//! content overflows and is clipped to), so what it asks for is read from where its children
//! end. Once it is at rest it has no height of its own again, and the layout measures it.

use super::Runtime;
use crate::motion::{Grow, MAX_STEP};

/// A height is the same as another within this many px.
const SAME: f32 = 0.01;

/// A layout is made again, for a height that was held back, at most this many times in a row.
pub(super) const RELAYOUTS: usize = 3;

impl<S: 'static> Runtime<S> {
    /// Where the children of node `i` end, as a height of the node: what it asks for when it
    /// is held to another.
    fn content_height(&self, i: usize) -> f32 {
        let n = &self.nodes[i];
        let top = n.rect.y + n.border[0] + n.padding[0];
        let bottom = n
            .children
            .iter()
            .map(|&c| &self.nodes[c])
            .filter(|c| !c.leaving && c.props.overlay.is_none() && !c.props.absolute)
            .map(|c| c.rect.bottom() + c.props.margin.bottom)
            .fold(top, f32::max);
        let h = bottom - n.rect.y + n.padding[2] + n.border[2];
        h.max(n.props.min_h.unwrap_or(0.0))
    }

    /// After a layout: notes the height each easing element asks for, and starts it moving to
    /// it from the height it has. True when the elements are to be placed again because of it:
    /// one that begins to be held back, or ends being held, or has a height other than the one
    /// it was given.
    pub(super) fn ease_heights(&mut self) -> bool {
        let reduced = self.reduced;
        let mut again = false;
        let mut growing = false;
        for i in 0..self.nodes.len() {
            let n = &self.nodes[i];
            let Some(motion) = n.props.ease_height else {
                continue;
            };
            if n.leaving || n.props.overlay.is_some() || n.props.text.is_some() {
                continue;
            }
            let (width, laid) = (n.rect.w, n.rect.h);
            let held = n.ease.as_deref().is_some_and(|e| e.forced);
            let natural = if held { self.content_height(i) } else { laid };
            let e = self.nodes[i]
                .ease
                .get_or_insert_with(|| Box::new(Grow::at(natural, width)));
            if (e.width - width).abs() > 0.5 {
                e.snap(natural);
                e.width = width;
            } else if (natural - e.target()).abs() > SAME {
                e.go(natural, motion, reduced);
            }
            let want = e.running() || (e.value() - e.target()).abs() > SAME;
            e.forced = want;
            growing |= want;
            again |= if want {
                !held || (laid - e.value()).abs() > SAME
            } else {
                held
            };
        }
        self.growing = growing;
        again
    }

    /// Takes the heights that ease to where they are going, as reduced motion asks.
    pub(super) fn finish_eases(&mut self) {
        let mut any = false;
        for n in &mut self.nodes {
            if let Some(e) = n.ease.as_deref_mut().filter(|e| e.forced) {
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

    /// Moves the heights that ease `seconds` on. True when any was moving: the nodes are to be
    /// placed again.
    pub(super) fn step_eases(&mut self, seconds: f32) -> bool {
        let dt = seconds.min(MAX_STEP);
        let mut moved = false;
        for n in &mut self.nodes {
            if let Some(e) = n.ease.as_deref_mut().filter(|e| e.forced) {
                e.step(dt);
                moved = true;
            }
        }
        if moved {
            self.layout_stale = true;
            self.list = None;
        }
        moved
    }
}
