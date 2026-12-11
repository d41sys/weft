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
    /// Gives each hover group's light to the item that has it now: the items under the pointer;
    /// with none, the item the pointer left for a gap of the group while it is still in the
    /// group; else the item the focus is on, from the keyboard. The chosen item of a group whose
    /// light is elsewhere is marked `yielded`. A node whose look changed is painted again.
    pub(super) fn relight(&mut self) {
        if !self.nodes.iter().any(|n| n.props.hover_group) {
            return;
        }
        let count = self.nodes.len();
        let focus = self
            .focus
            .filter(|_| self.focus_visible)
            .and_then(|id| self.index_of(id));
        // The group of each node (`NONE` outside one, or when it is disabled), and per group
        // node who has its light. Parents come before their children in the node list.
        let mut group = std::mem::take(&mut self.light_group);
        let mut hot = std::mem::take(&mut self.light_hot);
        group.clear();
        group.resize(count, NONE);
        hot.clear();
        hot.resize(count, NONE);
        let mut off = std::mem::take(&mut self.light_off);
        off.clear();
        off.resize(count, false);
        for i in 0..count {
            let n = &self.nodes[i];
            if let Some(p) = n.parent {
                off[i] = off[p] || n.props.disabled || n.leaving;
                group[i] = if self.nodes[p].props.hover_group {
                    p as u32
                } else {
                    group[p]
                };
            } else {
                off[i] = n.props.disabled;
            }
            let g = group[i];
            if g != NONE && !off[i] && n.props.hover_fill.is_some() && n.hovered {
                hot[g as usize] = BY_POINTER;
            }
        }
        let member = |nodes: &[keep::Node], i: usize| {
            group[i] != NONE && !off[i] && nodes[i].props.hover_fill.is_some()
        };
        // Over a gap: the item that had the light keeps it while the pointer is in the group.
        for (i, &g) in group.iter().enumerate() {
            if !member(&self.nodes, i) {
                continue;
            }
            let g = g as usize;
            if hot[g] == NONE && self.nodes[i].lit && self.nodes[g].hovered {
                hot[g] = i as u32;
            }
        }
        if let Some(f) = focus
            && member(&self.nodes, f)
        {
            let g = group[f] as usize;
            if hot[g] == NONE {
                hot[g] = f as u32;
            }
        }
        for i in 0..count {
            let g = group[i];
            let (lit, yielded) = if g == NONE || off[i] {
                (false, false)
            } else {
                let n = &self.nodes[i];
                let holder = hot[g as usize];
                let lit = n.props.hover_fill.is_some()
                    && match holder {
                        BY_POINTER => n.hovered,
                        NONE => false,
                        h => h as usize == i && (n.props.yield_fill.is_none() || n.lit),
                    };
                let yielded = n.props.yield_fill.is_some()
                    && holder != NONE
                    && holder as usize != i
                    && !(n.hovered || lit);
                (lit, yielded)
            };
            let n = &mut self.nodes[i];
            if n.lit != lit || n.yielded != yielded {
                n.lit = lit;
                n.yielded = yielded;
                self.list = None;
                self.targets_stale = true;
                keep::invalidate_paint(&mut self.nodes, i);
            }
        }
        self.light_group = group;
        self.light_hot = hot;
        self.light_off = off;
    }
}
