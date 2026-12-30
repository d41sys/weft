//! The flex layout kept from frame to frame. Taffy keeps what it measured on each of its nodes and
//! measures a node again only when the node, or something in it, is marked as changed. So the
//! tree is not built again for a frame: each kept node has a taffy node of its own that lives as
//! long as it does, and a frame updates the ones whose style, children or text changed, makes
//! those for the nodes that are new, and drops those of the nodes that are gone.

use foldhash::{HashMap, HashMapExt as _};
use taffy::TaffyTree;
use taffy::style as tf;

use super::{RowLimit, adjust_style, intrinsic_size, style_of};
use crate::el::Dir;
use crate::field::Part;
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
    /// Whether this node was the layout root (`i == 0`) when `style` was built.
    was_root: bool,
    /// Whether the parent box was laid out right to left when `style` was built.
    outer_rtl: bool,
    /// Whether the parent prevented flex shrinking (`scroll.any() || along`) when `style` was built.
    parent_no_shrink: bool,
    /// Whether this node was a pinned or header overlay row in a virtual list when `style` was built.
    was_list_overlay: bool,
    /// The multiline field row height limit applied when `style` was built.
    row_limit: RowLimit,
    /// The decoded image or video intrinsic size applied when `style` was built.
    intrinsic_size: Option<(u32, u32)>,
    /// Whether the parent was a grid when `style` was built.
    in_grid: bool,
}

pub(super) struct Placing {
    tree: TaffyTree<usize>,
    /// The family lists the text was measured with: another theme measures it again.
    families: Option<Families>,
    /// The viewport size used for the root node during the last sync.
    last_size: Option<(f32, f32)>,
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
    /// For each node of the list: is it, or anything in it, measured again.
    resized: Vec<bool>,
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
            last_size: None,
            slots: Vec::new(),
            free: Vec::new(),
            by_id: HashMap::new(),
            epoch: 0,
            node_of: Vec::new(),
            in_tree: Vec::new(),
            touched: Vec::new(),
            resized: Vec::new(),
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
        self.last_size = None;
        self.slots.clear();
        self.free.clear();
        self.by_id.clear();
        self.node_of.clear();
    }

    /// Makes the taffy tree what `nodes` are now, touching only what is different, and returns
    /// its root. `size` is the window's.
    pub(super) fn sync(
        &mut self,
        nodes: &[Node],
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
        self.resized.clear();
        self.resized.resize(n, false);
        self.tid.clear();
        self.tid.resize(n, taffy::NodeId::from(0u64));
        self.node_of.resize(self.slots.len(), 0);
        let mut seen = 0;
        // Children are made before their parent.
        for i in (0..n).rev() {
            let node = &nodes[i];
            let mut own = node.relayout;
            let mut kids_resized = false;
            let mut below = false;
            for &c in &node.children {
                below |= self.touched[c];
                kids_resized |= self.resized[c];
            }
            // The text measures itself with the element at its end: when that changes, so does it.
            if node.props.trailing
                && let Some(&c) = node.children.last()
            {
                kids_resized |= self.touched[c];
            }
            if !self.in_tree[i] {
                self.touched[i] = own | below;
                continue;
            }
            seen += 1;
            let is_root = i == 0;
            let outer_rtl = node.parent.is_some_and(|p| nodes[p].rtl);
            let parent_no_shrink = node.parent.is_some_and(|p| {
                let parent = &nodes[p];
                let along = match parent.props.dir {
                    Dir::Row => parent.props.ease_width.is_some(),
                    Dir::Col => parent.props.ease_height.is_some(),
                };
                parent.props.scroll.any() || along
            });
            let in_grid = node.parent.is_some_and(|p| nodes[p].props.grid.is_some());
            let is_list_overlay = node.parent.is_some_and(|p| {
                nodes[p]
                    .list
                    .as_deref()
                    .is_some_and(|l| l.pinned_id == Some(node.id) || l.header_id == Some(node.id))
            });
            let row_limit = limits[i];
            let intrinsic = intrinsic_size(node);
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
                    let root_changed =
                        is_root != slot.was_root || (is_root && self.last_size != Some(size));
                    let dynamic = node.ease.is_some()
                        || node.ease_w.is_some()
                        || node.props.ease_width.is_some()
                        || matches!(node.props.part, Part::Text | Part::Placeholder)
                        || is_list_overlay
                        || slot.was_list_overlay
                        || node.list.is_some()
                        || node.field.is_some();
                    let needs_style = own
                        || root_changed
                        || dynamic
                        || slot.outer_rtl != outer_rtl
                        || slot.parent_no_shrink != parent_no_shrink
                        || slot.in_grid != in_grid
                        || slot.row_limit != row_limit
                        || slot.intrinsic_size != intrinsic;
                    let mut resized = own;
                    if needs_style {
                        let mut style =
                            style_of(&node.props, is_root.then_some(size), node.rtl, outer_rtl);
                        // Other words in a box of a fixed size are no change to the tree.
                        resized &= !adjust_style(nodes, i, &mut style, limits);
                        if slot.style != style {
                            self.tree
                                .set_style(slot.taffy, style.clone())
                                .expect("the node is there");
                            slot.style = style;
                            own = true;
                            resized = true;
                        }
                        slot.was_root = is_root;
                        slot.outer_rtl = outer_rtl;
                        slot.parent_no_shrink = parent_no_shrink;
                        slot.in_grid = in_grid;
                        slot.was_list_overlay = is_list_overlay;
                        slot.row_limit = row_limit;
                        slot.intrinsic_size = intrinsic;
                    } else {
                        stats.layout_styles_skipped += 1;
                    }
                    if slot.kids != self.scratch {
                        self.tree
                            .set_children(slot.taffy, &self.scratch)
                            .expect("the children are there");
                        slot.kids.clone_from(&self.scratch);
                        own = true;
                        resized = true;
                    }
                    slot.epoch = epoch;
                    self.node_of[s] = i;
                    self.tid[i] = slot.taffy;
                    self.resized[i] = resized || kids_resized;
                    if self.resized[i] {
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
                    let mut style =
                        style_of(&node.props, is_root.then_some(size), node.rtl, outer_rtl);
                    adjust_style(nodes, i, &mut style, limits);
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
                        was_root: is_root,
                        outer_rtl,
                        parent_no_shrink,
                        was_list_overlay: is_list_overlay,
                        row_limit,
                        intrinsic_size: intrinsic,
                        in_grid,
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
                    self.resized[i] = true;
                    stats.layout_nodes_built += 1;
                }
            }
            self.touched[i] = own | below;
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
        self.last_size = Some(size);
        self.tid[0]
    }
}
