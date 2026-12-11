//! The one light of a hover group (`El::hover_group`): of the items in it that light up under
//! the pointer, one shows its fill at a time, and the chosen item (`El::yield_fill`) gives its
//! own fill up while another has the light. Moved with the hover and the focus, with no view run.

use super::RuntimeCore;
use crate::keep;

/// No group, or no item with the light, in the scratch lists.
const NONE: u32 = u32::MAX;

/// Who has the light of a group: nobody, an item under the pointer, or one item in particular.
const BY_POINTER: u32 = u32::MAX - 1;

impl RuntimeCore {
    /// Gives each hover group's light to the item that has it now. When a key was the last to
    /// act, that is the item the focus is on, or nobody. When the pointer was, it is the item
    /// under the pointer; over a gap of the group (the pointer on the group itself, not on an
    /// item or on a group inside it) the item it left keeps the light. The chosen item of a
    /// group whose light is elsewhere is marked `yielded`, unless it sits inside the item that
    /// has the light. A node whose look changed is painted again.
    pub(super) fn relight(&mut self) {
        if !self.nodes.iter().any(|n| n.props.hover_group) {
            self.unlight();
            return;
        }
        let count = self.nodes.len();
        let focus = self
            .focus
            .filter(|_| self.key_last)
            .and_then(|id| self.index_of(id));
        // The group of each node (`NONE` outside one; an overlay starts afresh), whether it is
        // disabled or leaving, and per group node who has its light. Parents come before their
        // children in the node list.
        let mut group = std::mem::take(&mut self.light_group);
        let mut hot = std::mem::take(&mut self.light_hot);
        let mut off = std::mem::take(&mut self.light_off);
        let mut under = std::mem::take(&mut self.light_under);
        for v in [&mut group, &mut hot] {
            v.clear();
            v.resize(count, NONE);
        }
        for v in [&mut off, &mut under] {
            v.clear();
            v.resize(count, false);
        }
        // The deepest node under the pointer: the path is a chain, so it comes last.
        let mut deepest = None;
        for i in 0..count {
            let n = &self.nodes[i];
            if let Some(p) = n.parent {
                off[i] = off[p] || n.props.disabled || n.leaving;
                group[i] = if n.props.overlay.is_some() {
                    NONE
                } else if self.nodes[p].props.hover_group {
                    p as u32
                } else {
                    group[p]
                };
            } else {
                off[i] = n.props.disabled;
            }
            if n.hovered {
                deepest = Some(i);
            }
            let g = group[i];
            if !self.key_last && g != NONE && !off[i] && n.props.hover_fill.is_some() && n.hovered {
                hot[g as usize] = BY_POINTER;
            }
        }
        let member = |nodes: &[keep::Node], i: usize| {
            group[i] != NONE && !off[i] && nodes[i].props.hover_fill.is_some()
        };
        if self.key_last {
            if let Some(f) = focus
                && member(&self.nodes, f)
            {
                hot[group[f] as usize] = f as u32;
            }
        } else if let Some(d) = deepest {
            // Over a gap: the group the pointer is in, as nothing nearer takes it, keeps the
            // light where it was.
            let gap = if self.nodes[d].props.hover_group {
                d as u32
            } else {
                group[d]
            };
            if gap != NONE && hot[gap as usize] == NONE {
                let g = gap as usize;
                if let Some(i) = (g + 1..count)
                    .find(|&i| group[i] == gap && self.nodes[i].lit && member(&self.nodes, i))
                {
                    hot[g] = i as u32;
                }
            }
        }
        for i in 0..count {
            let g = group[i];
            under[i] = self.nodes[i]
                .parent
                .is_some_and(|p| under[p] || self.nodes[p].lit);
            let grouped = g != NONE && !off[i] && self.nodes[i].props.hover_fill.is_some();
            let (lit, yielded) = if g == NONE || off[i] {
                (false, false)
            } else {
                let n = &self.nodes[i];
                let holder = hot[g as usize];
                let lit = grouped
                    && match holder {
                        BY_POINTER => n.hovered,
                        NONE => false,
                        h => h as usize == i && (n.props.yield_fill.is_none() || n.lit),
                    };
                let yielded = n.props.yield_fill.is_some()
                    && holder != NONE
                    && holder as usize != i
                    && !lit
                    && !under[i]
                    && !(holder == BY_POINTER && n.hovered);
                (lit, yielded)
            };
            let n = &mut self.nodes[i];
            if n.lit != lit || n.yielded != yielded || n.grouped != grouped {
                n.lit = lit;
                n.yielded = yielded;
                n.grouped = grouped;
                self.list = None;
                self.targets_stale = true;
                keep::invalidate_paint(&mut self.nodes, i);
            }
        }
        self.light_group = group;
        self.light_hot = hot;
        self.light_off = off;
        self.light_under = under;
    }

    /// With no hover group left, no node keeps a light or gives one up.
    fn unlight(&mut self) {
        for i in 0..self.nodes.len() {
            let n = &mut self.nodes[i];
            if n.lit || n.yielded || n.grouped {
                n.lit = false;
                n.yielded = false;
                n.grouped = false;
                self.list = None;
                self.targets_stale = true;
                keep::invalidate_paint(&mut self.nodes, i);
            }
        }
    }
}
