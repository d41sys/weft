//! The flex layout kept from frame to frame. Taffy keeps what it measured on each of its nodes and
//! measures a node again only when the node, or something in it, is marked as changed. So the
//! tree is not built again for a frame: each kept node has a taffy node of its own that lives as
//! long as it does, and a frame updates the ones whose style, children or text changed, makes
//! those for the nodes that are new, and drops those of the nodes that are gone.

use std::collections::HashMap;

use taffy::TaffyTree;
use taffy::style as tf;

use super::{RowLimit, adjust_style, style_of};
use crate::keep::{Node, NodeId};
use crate::rich::Families;
use crate::shaping::Stats;

/// What is kept for one node.
struct Slot {
    id: NodeId,
    taffy: taffy::NodeId,
    /// The style the taffy node has.
    style: tf::Style,
    /// The children the taffy node has.
    kids: Vec<taffy::NodeId>,
    /// The last frame this node was in.
    epoch: u64,
}

pub(super) struct Placing {
    tree: TaffyTree<usize>,
    /// The family lists the text was measured with: another theme measures it again.
    families: Option<Families>,
    /// One for each kept node that is in the layout, by the number the taffy node carries.
    slots: Vec<Option<Slot>>,
    free: Vec<usize>,
    by_id: HashMap<NodeId, usize>,
    epoch: u64,
    /// The index in the node list a slot's node has now (nodes move when others come or go).
    node_of: Vec<usize>,
    /// For each node of the list: is it in the layout.
    in_tree: Vec<bool>,
    /// For each node of the list: did it, or anything in it, come or change.
    touched: Vec<bool>,
    /// For each node of the list: its taffy node, when it is in the layout.
    tid: Vec<taffy::NodeId>,
    scratch: Vec<taffy::NodeId>,
}

impl Placing {
    pub(super) fn new() -> Placing {
        let mut tree = TaffyTree::new();
        tree.disable_rounding();
        Placing {
            tree,
            families: None,
            slots: Vec::new(),
            free: Vec::new(),
            by_id: HashMap::new(),
            epoch: 0,
            node_of: Vec::new(),
            in_tree: Vec::new(),
            touched: Vec::new(),
            tid: Vec::new(),
            scratch: Vec::new(),
        }
    }

    pub(super) fn tree(&self) -> &TaffyTree<usize> {
        &self.tree
    }

    /// The tree to measure, and, for each slot, the index of its node: what a measured leaf
    /// says it is.
    pub(super) fn solving(&mut self) -> (&mut TaffyTree<usize>, &[usize]) {
        (&mut self.tree, &self.node_of)
    }

    /// Whether node `i` of the list is in the layout.
    pub(super) fn in_layout(&self, i: usize) -> bool {
        self.in_tree.get(i).copied().unwrap_or(false)
    }

    /// The taffy node of each node of the list that is in the layout.
    pub(super) fn ids(&self) -> &[taffy::NodeId] {
        &self.tid
    }

    /// For each node of the list: whether it, or anything in it, came or changed since the last
    /// time the nodes were placed.
    pub(super) fn touched(&self) -> &[bool] {
        &self.touched
    }

    /// Forgets everything: the next sync makes the tree again.
    fn reset(&mut self) {
        self.tree.clear();
        self.slots.clear();
        self.free.clear();
        self.by_id.clear();
        self.node_of.clear();
    }

    /// Makes the taffy tree what `nodes` are now, touching only what is different, and returns
    /// its root. `size` is the window's.
    pub(super) fn sync<S>(
        &mut self,
        nodes: &[Node<S>],
        size: (f32, f32),
        limits: &[RowLimit],
        families: Families,
        stats: &mut Stats,
    ) -> taffy::NodeId {
        if self.families != Some(families) {
            self.reset();
            self.families = Some(families);
        }
        self.epoch += 1;
        let epoch = self.epoch;
        let n = nodes.len();
        // Who is in the layout: the root, and the children of those that are not text, except
        // the ones leaving and the overlays (they are placed on their own). A parent comes before
        // its children in the list.
        self.in_tree.clear();
        self.in_tree.resize(n, false);
        self.in_tree[0] = true;
        for i in 0..n {
            if !self.in_tree[i] || nodes[i].props.text.is_some() {
                continue;
            }
            for &c in &nodes[i].children {
                if !nodes[c].leaving && nodes[c].props.overlay.is_none() {
                    self.in_tree[c] = true;
                }
            }
        }
        self.touched.clear();
        self.touched.resize(n, false);
        self.tid.clear();
        self.tid.resize(n, taffy::NodeId::from(0u64));
        self.node_of.resize(self.slots.len(), 0);
        let mut seen = 0;
        // Children are made before their parent.
        for i in (0..n).rev() {
            let node = &nodes[i];
            let mut own = node.relayout;
            let mut kids_changed = false;
            let mut below = false;
            for &c in &node.children {
                if self.in_tree[c] {
                    kids_changed |= self.touched[c];
                } else {
                    below |= self.touched[c];
                }
            }
            // The text measures itself with the element at its end: when that changes, so does it.
            if node.props.trailing
                && let Some(&c) = node.children.last()
            {
                kids_changed |= self.touched[c];
            }
            if !self.in_tree[i] {
                self.touched[i] = own | below | kids_changed;
                continue;
            }
            seen += 1;
            let outer_rtl = node.parent.is_some_and(|p| nodes[p].rtl);
            let mut style = style_of(&node.props, (i == 0).then_some(size), node.rtl, outer_rtl);
            adjust_style(nodes, i, &mut style, limits);
            let is_text = node.props.text.is_some();
            self.scratch.clear();
            if !is_text {
                for &c in &node.children {
                    if self.in_tree[c] {
                        self.scratch.push(self.tid[c]);
                    }
                }
            }
            match self.by_id.get(&node.id).copied() {
                Some(s) => {
                    let slot = self.slots[s].as_mut().expect("a slot in use");
                    if slot.style != style {
                        self.tree
                            .set_style(slot.taffy, style.clone())
                            .expect("the node is there");
                        slot.style = style;
                        own = true;
                    }
                    if slot.kids != self.scratch {
                        self.tree
                            .set_children(slot.taffy, &self.scratch)
                            .expect("the children are there");
                        slot.kids.clone_from(&self.scratch);
                        own = true;
                    }
                    slot.epoch = epoch;
                    self.node_of[s] = i;
                    self.tid[i] = slot.taffy;
                    if own || kids_changed {
                        // Everything above is measured again, whatever taffy knows of the
                        // state of its caches.
                        self.tree.mark_dirty(slot.taffy).expect("the node is there");
                    }
                    if own {
                        stats.layout_nodes_changed += 1;
                    }
                }
                None => {
                    own = true;
                    let s = self.free.pop().unwrap_or(self.slots.len());
                    let taffy = if is_text {
                        self.tree.new_leaf_with_context(style.clone(), s)
                    } else {
                        self.tree.new_with_children(style.clone(), &self.scratch)
                    }
                    .expect("taffy accepts a new node");
                    let slot = Slot {
                        id: node.id,
                        taffy,
                        style,
                        kids: self.scratch.clone(),
                        epoch,
                    };
                    if s == self.slots.len() {
                        self.slots.push(Some(slot));
                        self.node_of.push(i);
                    } else {
                        self.slots[s] = Some(slot);
                        self.node_of[s] = i;
                    }
                    self.by_id.insert(node.id, s);
                    self.tid[i] = taffy;
                    stats.layout_nodes_built += 1;
                }
            }
            self.touched[i] = own | below | kids_changed;
        }
        if seen != self.by_id.len() {
            // The nodes that were not in this frame's layout have gone, or are out of it for now.
            for (s, slot) in self.slots.iter_mut().enumerate() {
                if slot.as_ref().is_some_and(|k| k.epoch != epoch) {
                    let gone = slot.take().expect("checked to be there");
                    self.tree.remove(gone.taffy).expect("the node is there");
                    self.by_id.remove(&gone.id);
                    self.free.push(s);
                    stats.layout_nodes_dropped += 1;
                }
            }
        }
        self.tid[0]
    }
}
