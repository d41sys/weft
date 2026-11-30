//! The kept tree: nodes that live from one frame to the next. A new element tree is matched
//! to it, so a node that is still there keeps its id and what is known about it (place, shaped
//! text, hover, pressed), and a frame can tell whether anything that affects layout changed.

use std::collections::HashMap;
use std::sync::Arc;

use weft_base::Rect;
use weft_text::TextLayout;

use crate::el::{El, Key, Props};
use crate::shaping::{Stats, TextCache};

/// A name for a node that is the same for as long as the node is kept.
pub(crate) type NodeId = u64;

/// One element after the view ran: its props, its place and its shaped text.
pub(crate) struct Node<S> {
    pub id: NodeId,
    pub props: Props<S>,
    /// Index of the parent in the node list; `None` for the root.
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// Window space, logical px.
    pub rect: Rect,
    pub border: [f32; 4],
    pub padding: [f32; 4],
    pub text: Option<Arc<TextLayout>>,
    pub cache: TextCache,
    /// The pointer is over this node or something in it.
    pub hovered: bool,
    /// A press that started here is held and the pointer is still over it.
    pub pressed: bool,
    /// The version of the `memo` that built this subtree.
    pub memo_version: Option<u64>,
}

impl<S> Node<S> {
    fn fresh(id: NodeId, props: Props<S>) -> Node<S> {
        Node {
            id,
            props,
            parent: None,
            children: Vec::new(),
            rect: Rect::ZERO,
            border: [0.0; 4],
            padding: [0.0; 4],
            text: None,
            cache: TextCache::default(),
            hovered: false,
            pressed: false,
            memo_version: None,
        }
    }
}

/// Whether two sets of props place their element the same way and shape its text the same way.
fn layout_eq<S>(a: &Props<S>, b: &Props<S>) -> bool {
    a.text == b.text
        && a.dir == b.dir
        && a.width == b.width
        && a.height == b.height
        && a.grow == b.grow
        && a.shrink == b.shrink
        && a.gap == b.gap
        && a.pad_x == b.pad_x
        && a.pad_y == b.pad_y
        && a.align == b.align
        && a.justify == b.justify
        && a.absolute == b.absolute
        && a.left == b.left
        && a.top == b.top
        && a.right == b.right
        && a.bottom == b.bottom
        && a.border.map(|(w, _)| w) == b.border.map(|(w, _)| w)
        && a.font_size == b.font_size
        && a.weight == b.weight
}

/// Whether the kept node can stand for the new element: same key (or both without) and, as
/// a memo decides its element only when it is built, the same kind (text or box).
fn fits<S>(old: &Node<S>, new: &El<S>) -> bool {
    old.props.key == new.props.key
        && (new.memo.is_some() || old.props.text.is_some() == new.props.text.is_some())
}

struct Recon<'a, S> {
    old: Vec<Option<Node<S>>>,
    out: Vec<Node<S>>,
    next_id: &'a mut NodeId,
    stats: &'a mut Stats,
    /// Something that decides places or text changed: a node came, went, moved or was restyled.
    changed: bool,
}

/// Matches `root` to the kept nodes (root first, children after their parent) and returns the
/// nodes for the new frame, and whether anything that affects layout is different.
///
/// A child matches the kept child with its key when it has one, else the kept child at its
/// position when that has no key and is of the same kind. What does not match is new; kept
/// nodes nothing matched are dropped.
pub(crate) fn reconcile<S>(
    old: Vec<Node<S>>,
    root: El<S>,
    next_id: &mut NodeId,
    stats: &mut Stats,
) -> (Vec<Node<S>>, bool) {
    let old_root = old.first().is_some_and(|n| fits(n, &root)).then_some(0);
    let mut r = Recon {
        old: old.into_iter().map(Some).collect(),
        out: Vec::new(),
        next_id,
        stats,
        changed: false,
    };
    r.build(None, old_root, root);
    (r.out, r.changed)
}

impl<S> Recon<'_, S> {
    fn build(&mut self, parent: Option<usize>, old_i: Option<usize>, el: El<S>) -> usize {
        let El {
            mut props,
            mut children,
            memo,
        } = el;
        let mut old_i = old_i;
        let mut version = None;
        if let Some(m) = memo {
            let kept = old_i
                .and_then(|i| self.old[i].as_ref())
                .is_some_and(|n| n.memo_version == Some(m.version));
            if kept {
                return self.keep(parent, old_i.expect("a kept node was found"));
            }
            version = Some(m.version);
            let key = props.key.take();
            self.stats.memos_run += 1;
            let mut built = (m.build)();
            while let Some(inner) = built.memo.take() {
                self.stats.memos_run += 1;
                built = (inner.build)();
            }
            built.props.key = key;
            props = built.props;
            children = built.children;
            let is_text = props.text.is_some();
            if old_i
                .and_then(|i| self.old[i].as_ref())
                .is_some_and(|n| n.props.text.is_some() != is_text)
            {
                old_i = None;
            }
        }

        let (mut node, old_children) = match old_i.and_then(|i| self.old[i].take()) {
            Some(mut n) => {
                if !layout_eq(&n.props, &props) {
                    self.changed = true;
                }
                n.props = props;
                let kids = std::mem::take(&mut n.children);
                (n, kids)
            }
            None => {
                self.changed = true;
                let id = *self.next_id;
                *self.next_id += 1;
                (Node::fresh(id, props), Vec::new())
            }
        };
        node.parent = parent;
        node.memo_version = version;
        let is_text = node.props.text.is_some();
        let at = self.out.len();
        self.out.push(node);
        if is_text {
            // Children of a text element are ignored.
            self.changed |= !old_children.is_empty();
            return at;
        }

        let by_key: HashMap<Key, usize> = if children.iter().any(|c| c.props.key.is_some()) {
            let mut m = HashMap::new();
            for (j, &oi) in old_children.iter().enumerate() {
                if let Some(k) = self.old[oi].as_ref().and_then(|n| n.props.key.clone()) {
                    m.entry(k).or_insert(j);
                }
            }
            m
        } else {
            HashMap::new()
        };
        let mut used = vec![false; old_children.len()];
        let mut kids = Vec::with_capacity(children.len());
        for (pos, child) in children.into_iter().enumerate() {
            let candidate = match &child.props.key {
                Some(k) => by_key.get(k).copied(),
                None => (pos < old_children.len()).then_some(pos),
            };
            let matched = candidate.filter(|&j| {
                !used[j]
                    && self.old[old_children[j]]
                        .as_ref()
                        .is_some_and(|n| fits(n, &child))
            });
            if let Some(j) = matched {
                used[j] = true;
                self.changed |= j != pos;
            }
            kids.push(self.build(Some(at), matched.map(|j| old_children[j]), child));
        }
        self.changed |= kids.len() != old_children.len();
        self.out[at].children = kids;
        at
    }

    /// Moves a kept subtree, as it is, into the new frame.
    fn keep(&mut self, parent: Option<usize>, old_i: usize) -> usize {
        let mut node = self.old[old_i].take().expect("a kept node is taken once");
        let old_children = std::mem::take(&mut node.children);
        node.parent = parent;
        let at = self.out.len();
        self.out.push(node);
        let kids = old_children
            .into_iter()
            .map(|c| self.keep(Some(at), c))
            .collect();
        self.out[at].children = kids;
        at
    }
}
