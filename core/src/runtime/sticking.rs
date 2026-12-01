//! Elements that stay at the top of their scroll view (`sticky_top`): how far each is carried
//! from its place, from where the scrolling has put it.

use super::Runtime;

/// Less than this is no move.
const EPSILON: f32 = 0.01;

impl<S: 'static> Runtime<S> {
    /// Works out how far each sticky node is from its place. True when one moved.
    pub(super) fn update_sticky(&mut self) -> bool {
        let count = self.nodes.len();
        let mut sticky = Vec::new();
        for n in &self.nodes {
            if n.leaving {
                continue;
            }
            if n.props.sticky {
                sticky.push(n.id);
            }
            if n.props.sticky_rows > 0 {
                let cols = n.props.grid.as_ref().map_or(1, |g| g.len()).max(1);
                let cells = n.props.sticky_rows.saturating_mul(cols);
                sticky.extend(n.children.iter().take(cells).map(|&c| self.nodes[c].id));
            }
        }
        if sticky.is_empty() && self.nodes.iter().all(|n| n.nudge == 0.0) {
            return false;
        }
        let mut nudges = vec![0.0f32; count];
        for id in sticky {
            if let Some(i) = self.index_of(id) {
                nudges[i] = self.sticky_nudge(i);
            }
        }
        let mut moved = false;
        for (n, to) in self.nodes.iter_mut().zip(nudges) {
            if (n.nudge - to).abs() > EPSILON {
                n.nudge = to;
                moved = true;
            }
        }
        if moved {
            self.list = None;
        }
        moved
    }

    /// How far down from its place the node `i` is kept: as far as the scrolling has taken
    /// its place above the top of the view, and no further than the bottom of its parent.
    fn sticky_nudge(&self, i: usize) -> f32 {
        let n = &self.nodes[i];
        let Some(parent) = n.parent else { return 0.0 };
        // The shifts of what the node is in, up to the scroll view: where it is drawn from where
        // the layout put it. What is above the view moves the view as much, and cancels.
        let mut shifts = 0.0f64;
        let mut at = Some(parent);
        let mut view = None;
        while let Some(j) = at {
            let a = &self.nodes[j];
            shifts += a.shift.1;
            if a.props.scroll.y {
                view = Some(j);
                break;
            }
            at = a.parent;
        }
        let Some(view) = view else { return 0.0 };
        let v = &self.nodes[view];
        let top = f64::from(v.rect.y + v.border[0]);
        let node_top = f64::from(n.rect.y) + shifts - top;
        let mut nudge = (-node_top).max(0.0);
        if parent != view {
            // The parent is drawn by what is above it, not by its own shift.
            let p = &self.nodes[parent];
            let end = f64::from(p.rect.y + p.rect.h - p.border[2]) + shifts - p.shift.1 - top;
            nudge = nudge.min((end - (node_top + f64::from(n.rect.h))).max(0.0));
        }
        nudge as f32
    }
}
