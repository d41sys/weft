//! The kept tree: nodes that live from one frame to the next. A new element tree is matched
//! to it, so a node that is still there keeps its id and what is known about it (place, shaped
//! text, hover, pressed), and a frame can tell whether anything that affects layout changed.

use std::collections::HashMap;
use std::sync::Arc;

use weft_base::{Rect, Transform};
use weft_text::TextLayout;

use crate::el::{El, Key, Props};
use crate::motion::{self, Anim};
use crate::rich::{self, Mark};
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
    /// What moves on this node, made when the node first has something that moves.
    pub anim: Option<Anim>,
    /// The node came in new (not in the first frame) and has an `enter` to play.
    pub entering: bool,
    /// The view no longer has this node; it stays, drawn and out of reach, while its `exit`
    /// plays. It is out of the layout, and keeps the place it had.
    pub leaving: bool,
    /// What a rich paragraph draws around its letters, and, for a link, the underline it
    /// shows while hovered. Window space.
    pub marks: Vec<Mark>,
    /// The boxes a link is hit in, one for each line it is on; empty for any other node.
    pub frags: Vec<Rect>,
}

impl<S> Node<S> {
    fn fresh(id: NodeId, props: Props<S>, entering: bool) -> Node<S> {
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
            anim: None,
            entering,
            leaving: false,
            marks: Vec::new(),
            frags: Vec::new(),
        }
    }

    /// The box as drawn, and the transform that carries it and what is in it to where it
    /// shows, in its parent's space.
    pub fn shape(&self) -> (Rect, Transform) {
        match &self.anim {
            Some(a) => a.shape(self.rect.origin()),
            None => (
                self.rect,
                motion::transform(self.rect, self.props.translate, self.props.scale),
            ),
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
        && a.para.layout_eq(&b.para)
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
    /// There were no nodes before: nothing in this frame is new to the screen.
    first: bool,
}

/// Matches `root` to the kept nodes (root first, children after their parent) and returns the
/// nodes for the new frame, and whether anything that affects layout is different.
///
/// A child matches the kept child with its key when it has one, else the kept child at its
/// position (not counting nodes that are leaving) when that has no key and is of the same
/// kind. What does not match is new. Kept nodes nothing matched are dropped, except a keyed
/// node with an `exit`: it stays in its parent as leaving.
pub(crate) fn reconcile<S>(
    old: Vec<Node<S>>,
    root: El<S>,
    next_id: &mut NodeId,
    stats: &mut Stats,
) -> (Vec<Node<S>>, bool) {
    let old_root = old.first().is_some_and(|n| fits(n, &root)).then_some(0);
    let first = old.is_empty();
    let mut r = Recon {
        first,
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
                if !layout_eq(&n.props, &props) || n.leaving {
                    self.changed = true;
                }
                n.leaving = false;
                n.props = props;
                let kids = std::mem::take(&mut n.children);
                (n, kids)
            }
            None => {
                self.changed = true;
                let id = *self.next_id;
                *self.next_id += 1;
                let entering = !self.first && props.enter.is_some();
                (Node::fresh(id, props, entering), Vec::new())
            }
        };
        node.parent = parent;
        node.memo_version = version;
        let is_text = node.props.text.is_some();
        let at = self.out.len();
        self.out.push(node);
        if is_text {
            // Children given to a text element are ignored; its links are its children.
            children = rich::link_els(&self.out[at].props);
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
        // Leaving nodes are not part of the view's list: positions count the others only.
        let leaving: Vec<bool> = old_children
            .iter()
            .map(|&oi| self.old[oi].as_ref().is_some_and(|n| n.leaving))
            .collect();
        let mut rank = vec![0; old_children.len()];
        let mut plain = Vec::new();
        for (j, &gone) in leaving.iter().enumerate() {
            if !gone {
                rank[j] = plain.len();
                plain.push(j);
            }
        }
        let mut used = vec![false; old_children.len()];
        let mut kids = Vec::with_capacity(children.len());
        for (pos, child) in children.into_iter().enumerate() {
            let candidate = match &child.props.key {
                Some(k) => by_key.get(k).copied(),
                None => plain.get(pos).copied(),
            };
            let matched = candidate.filter(|&j| {
                !used[j]
                    && self.old[old_children[j]]
                        .as_ref()
                        .is_some_and(|n| fits(n, &child))
            });
            if let Some(j) = matched {
                used[j] = true;
                self.changed |= !leaving[j] && rank[j] != pos;
            }
            kids.push(self.build(Some(at), matched.map(|j| old_children[j]), child));
        }
        self.changed |= kids.len() != plain.len();
        // A keyed node with an `exit` that the view dropped stays, where it was in the list.
        for (j, &oi) in old_children.iter().enumerate() {
            let stays = !used[j]
                && self.old[oi]
                    .as_ref()
                    .is_some_and(|n| n.props.key.is_some() && n.props.exit.is_some());
            if stays {
                let gone = self.keep(Some(at), oi);
                if !leaving[j] {
                    self.out[gone].leaving = true;
                    self.changed = true;
                }
                kids.insert(j.min(kids.len()), gone);
            }
        }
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
