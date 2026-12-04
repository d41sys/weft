//! Elements that stay at the top of their scroll view (`sticky_top`): how far each is carried
//! from its place, from where the scrolling has put it.

use super::RuntimeCore;

/// Less than this is no move.
const EPSILON: f32 = 0.01;

impl RuntimeCore {
    /// Works out how far each sticky node is from its place. True when one moved.
    pub(super) fn update_sticky(&mut self) -> bool {
        let count = self.nodes.len();
        let mut sticky = Vec::new();
        for (li, n) in self.nodes.iter().enumerate() {
            if let Some(id) = self.section_header(li) {
                sticky.push(id);
            }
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
        let mut dirty = Vec::new();
        for (i, (n, to)) in self.nodes.iter_mut().zip(nudges).enumerate() {
            if (n.nudge - to).abs() > EPSILON {
                n.nudge = to;
                dirty.push(i);
                moved = true;
            }
        }
        for i in dirty {
            crate::keep::invalidate_paint(&mut self.nodes, i);
        }
        if moved {
            self.list = None;
        }
        moved
    }

    /// The node of the section header of the list `li` that governs the top of its view, when the
    /// list has headers (`sticky_header_rows`) and the row is built.
    fn section_header(&self, li: usize) -> Option<crate::keep::NodeId> {
        let n = &self.nodes[li];
        if n.leaving {
            return None;
        }
        let headers = n.props.list.as_ref()?.headers.as_deref()?;
        let st = n.list.as_deref()?;
        let (v0, _) = self.view_span(li);
        let row = headers.row_of(headers.governing(st.heights.row_at(v0))?);
        let k = st.child_of(row)?;
        Some(self.nodes[*n.children.get(k)?].id)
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
        // A section header does not go past the next one: it is pushed up as that comes.
        let list = &self.nodes[parent];
        if let (Some(l), Some(headers)) = (
            list.list.as_deref(),
            list.props.list.as_ref().and_then(|s| s.headers.as_deref()),
        ) && let Some(&row) = list
            .children
            .iter()
            .position(|&c| c == i)
            .and_then(|k| l.idx.get(k))
            && let Some(at) = headers.governing(row)
            && headers.row_of(at) == row
            && at + 1 < headers.count
        {
            let next = headers.row_of(at + 1).min(l.heights.len());
            let room = l.heights.offset(next) - l.heights.offset(row) - f64::from(n.rect.h);
            nudge = nudge.min(room.max(0.0));
        }
        nudge as f32
    }
}
