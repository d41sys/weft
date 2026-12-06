//! The kept tree: nodes that live from one frame to the next. A new element tree is matched
//! to it, so a node that is still there keeps its id and what is known about it (place, shaped
//! text, hover, pressed), and a frame can tell whether anything that affects layout changed.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use weft_base::{Direction, Rect, Transform};
use weft_gfx::Cmd;
use weft_text::TextLayout;

use crate::el::{Edges, Key, Props, RawEl};
use crate::field::{self, FieldState};
use crate::list::ListState;
use crate::motion::{self, Anim, Grow};
use crate::overlay::OverlayAt;
use crate::rich::{self, Mark};
use crate::scroll::Scroll;
use crate::shaping::{Stats, TextCache};

/// A name for a node that is the same for as long as the node is kept.
pub(crate) type NodeId = u64;

/// The element at the end of a text, as the layout has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Trail {
    /// Its size with its margins.
    pub size: (f32, f32),
}

/// Cached display commands for a static subtree so unchanged nodes (and shifted rows during
/// scroll) skip re-painting.
pub(crate) struct PaintCache {
    pub cmds: Vec<Cmd>,
    pub env_hash: u64,
    pub disabled: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub off: (f64, f64),
    pub has_layer: bool,
}

/// Clears the cached paint of node `i` and all of its ancestors up to the root.
pub(crate) fn invalidate_paint(nodes: &mut [Node], mut i: usize) {
    loop {
        if i >= nodes.len() {
            break;
        }
        nodes[i].paint = None;
        match nodes[i].parent {
            Some(p) => i = p,
            None => break,
        }
    }
}

/// One element after the view ran: its props, its place and its shaped text.
pub(crate) struct Node {
    pub id: NodeId,
    pub props: Props,
    /// Index of the parent in the node list; `None` for the root.
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// Window space, logical px.
    pub rect: Rect,
    pub border: [f32; 4],
    pub padding: [f32; 4],
    /// The direction chosen for this node: its own `dir`, or the one around it, or the
    /// window's; `None` when nothing was said (laid out left to right, text by its letters).
    pub dir: Option<Direction>,
    /// The node is laid out right to left: what is in it is mirrored.
    pub rtl: bool,
    /// The room outside the box as it is laid out: `margin`, with the start and the end
    /// of `margin_start` and `margin_end` put on the left and the right.
    pub margin: Edges,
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
    /// The height the element has in the layout while it eases (`ease_height`).
    pub ease: Option<Box<Grow>>,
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
    /// Where the search that is on has matches in the text of this node (bytes), and whether it
    /// is the current one.
    pub found: Vec<(std::ops::Range<usize>, bool)>,
    /// For a text with an element at its end (`trailing`): that element as the last layout
    /// measured it.
    pub trail: Option<Trail>,
    /// What a scroll view holds: the offset, and what is known of its content.
    pub scroll: Option<Box<Scroll>>,
    /// What a long list holds: the heights of its rows and which rows are built.
    pub list: Option<Box<ListState>>,
    /// What a text field holds: its text, caret, selection and history.
    pub field: Option<Box<FieldState>>,
    /// Where what is in this node is drawn, from where layout put it: minus the offset of a
    /// scroll view, plus the start of the first row built in a list. Window space, logical px.
    pub shift: (f64, f64),
    /// Where the pointer has taken the node, from its place, while it is held (`draggable`).
    pub lift: Option<(f32, f32)>,
    /// How far down a sticky node has been kept from its place (`sticky`), in px.
    pub nudge: f32,
    /// The decoded picture an `image` shows, once there is one.
    pub picture: Option<crate::image::Shown>,
    /// What a `video` shows: the frame to draw, and the size of the video.
    pub video: Option<crate::media::Shown>,
    /// Where a `picture_view`'s picture is zoomed and moved to.
    pub zoom: crate::zoom::ZoomView,
    /// The bytes of this text that the selection covers, when it is selectable text.
    pub selected: Option<std::ops::Range<usize>>,
    /// Where an overlay went, and what it was placed against.
    pub placed: Option<OverlayAt>,
    /// The node is new, or what places it or shapes its text changed since the nodes were last
    /// placed: its flex layout is to be measured again.
    pub relayout: bool,
    /// The clock when the node's `on_interval` last ran, or began to wait.
    pub timer: std::cell::Cell<Option<f64>>,
    /// Cached display commands for this subtree when static and unchanged.
    pub paint: Option<Box<PaintCache>>,
}

impl Node {
    /// The size, margins included, of the element at the end of this text, once it has one.
    pub(crate) fn trail_size(&self) -> Option<(f32, f32)> {
        if self.props.trailing {
            self.trail.map(|t| t.size)
        } else {
            None
        }
    }

    fn fresh(id: NodeId, props: Props, entering: bool) -> Node {
        Node {
            id,
            props,
            parent: None,
            children: Vec::new(),
            rect: Rect::ZERO,
            border: [0.0; 4],
            padding: [0.0; 4],
            dir: None,
            rtl: false,
            margin: Edges::default(),
            text: None,
            cache: TextCache::default(),
            hovered: false,
            pressed: false,
            memo_version: None,
            anim: None,
            ease: None,
            entering,
            leaving: false,
            marks: Vec::new(),
            frags: Vec::new(),
            found: Vec::new(),
            trail: None,
            scroll: None,
            list: None,
            field: None,
            shift: (0.0, 0.0),
            lift: None,
            nudge: 0.0,
            picture: None,
            video: None,
            zoom: crate::zoom::ZoomView::FIT,
            selected: None,
            placed: None,
            relayout: true,
            timer: std::cell::Cell::new(None),
            paint: None,
        }
    }

    /// Makes the state the props call for: a scroll view or a list has its own, anything else none.
    fn sync_state(&mut self, disabled: bool) {
        if self.props.ease_height.is_none() {
            self.ease = None;
        }
        if self.props.scroll.any() {
            let stick = self.props.scroll.stick;
            self.scroll
                .get_or_insert_with(|| Box::new(Scroll::new(stick)));
        } else {
            self.scroll = None;
        }
        if self.props.list.is_some() {
            self.list.get_or_insert_with(Default::default);
        } else {
            self.list = None;
        }
        match (&self.props.field, &mut self.field) {
            (Some(f), Some(state)) => {
                state.sync(f);
                // A text the view set moves the marks too.
                state.spell_note(f.checks_spelling(disabled), None);
            }
            (Some(f), None) => {
                let mut state = FieldState::new(f);
                state.spell_note(f.checks_spelling(disabled), None);
                self.field = Some(Box::new(state));
            }
            (None, _) => self.field = None,
        }
        if self.scroll.is_none() && self.list.is_none() {
            self.shift = (0.0, 0.0);
        }
    }

    /// The box as drawn, and the transform that carries it and what is in it to where it
    /// shows, in its parent's space: a held element is where the pointer has taken it, and
    /// a sticky one where the scrolling has kept it.
    pub fn shape(&self) -> (Rect, Transform) {
        let (rect, xf) = self.base_shape();
        let (dx, dy) = self.carried();
        if dx == 0.0 && dy == 0.0 {
            (rect, xf)
        } else {
            (rect, xf.then(&Transform::translate(dx, dy)))
        }
    }

    /// `shape` without what carries the node (`carried`): the box and the motion of the node
    /// itself.
    pub fn base_shape(&self) -> (Rect, Transform) {
        match &self.anim {
            Some(a) => a.shape(self.rect.origin()),
            None => {
                let scale = if self.pressed && !self.props.disabled {
                    self.props.pressed_scale.map_or(self.props.scale, |s| {
                        weft_base::Point::new(self.props.scale.x * s, self.props.scale.y * s)
                    })
                } else {
                    self.props.scale
                };
                (
                    self.rect,
                    motion::transform(self.rect, self.props.translate, scale, self.props.rotate),
                )
            }
        }
    }

    /// What is in the node is cut off at its box: it clips, or its height is held back while it
    /// eases to the height its content asks for.
    pub fn clips(&self) -> bool {
        self.props.clip || self.ease.as_deref().is_some_and(|e| e.forced)
    }

    /// How far the node is carried from its place: by the pointer holding it, or by the
    /// scrolling that keeps it in view (`sticky`).
    pub fn carried(&self) -> (f32, f32) {
        let (lx, ly) = self.lift.unwrap_or((0.0, 0.0));
        (lx, ly + self.nudge)
    }
}

/// The children of node `i` in the order they are drawn, the last on top, and the reverse of the
/// order the pointer finds them in: by `z_index`, the children with the same one in tree order,
/// and what a scroll view keeps at its top (`sticky`) after the rest. The children as they are
/// when that is the order they are in.
pub(crate) fn stack(nodes: &[Node], i: usize) -> Cow<'_, [usize]> {
    let kids = &nodes[i].children;
    if kids
        .iter()
        .all(|&c| nodes[c].props.z_index == 0 && nodes[c].nudge <= 0.0)
    {
        return Cow::Borrowed(kids);
    }
    let mut order = kids.clone();
    order.sort_by_key(|&c| (nodes[c].nudge > 0.0, nodes[c].props.z_index));
    Cow::Owned(order)
}

/// Whether two sets of props place their element the same way and shape its text the same way.
fn layout_eq(a: &Props, b: &Props) -> bool {
    a.text == b.text
        && a.dir == b.dir
        && a.width == b.width
        && a.height == b.height
        && a.grow == b.grow
        && a.shrink == b.shrink
        && a.gap == b.gap
        && a.line_gap == b.line_gap
        && a.wrap == b.wrap
        && a.pad == b.pad
        && a.margin == b.margin
        && a.pad_start == b.pad_start
        && a.pad_end == b.pad_end
        && a.margin_start == b.margin_start
        && a.margin_end == b.margin_end
        && a.inset_start == b.inset_start
        && a.inset_end == b.inset_end
        && a.bidi == b.bidi
        && a.align == b.align
        && a.align_self == b.align_self
        && a.justify == b.justify
        && a.absolute == b.absolute
        && a.left == b.left
        && a.top == b.top
        && a.right == b.right
        && a.bottom == b.bottom
        && a.min_w == b.min_w
        && a.max_w == b.max_w
        && a.min_h == b.min_h
        && a.max_h == b.max_h
        && a.aspect == b.aspect
        && a.border.map(|(w, _)| w) == b.border.map(|(w, _)| w)
        && a.font_size == b.font_size
        && a.weight == b.weight
        && a.grid == b.grid
        && a.para.layout_eq(&b.para)
        && a.scroll == b.scroll
        && a.ease_height.is_some() == b.ease_height.is_some()
        && a.list.is_some() == b.list.is_some()
        && match (&a.field, &b.field) {
            (None, None) => true,
            (Some(a), Some(b)) => a.layout_eq(b),
            _ => false,
        }
        && a.part == b.part
        && a.trailing == b.trailing
        && a.sticky == b.sticky
        && a.sticky_rows == b.sticky_rows
        && a.image == b.image
        && a.video == b.video
        && match (&a.overlay, &b.overlay) {
            (None, None) => true,
            (Some(a), Some(b)) => a.layout_eq(b),
            _ => false,
        }
}

/// Whether two sets of props draw the same visual output (given equal layout and state).
fn paint_eq(a: &Props, b: &Props) -> bool {
    a.fill == b.fill
        && a.gradient == b.gradient
        && a.border == b.border
        && a.radii == b.radii
        && a.shadows == b.shadows
        && a.opacity == b.opacity
        && a.blend == b.blend
        && a.backdrop_blur == b.backdrop_blur
        && a.material == b.material
        && a.reveal == b.reveal
        && a.clip == b.clip
        && a.path == b.path
        && a.clip_path == b.clip_path
        && a.icon == b.icon
        && a.color == b.color
        && a.hover_fill == b.hover_fill
        && a.pressed_fill == b.pressed_fill
        && a.hover_border == b.hover_border
        && a.pressed_scale == b.pressed_scale
        && a.disabled == b.disabled
        && a.focus_ring == b.focus_ring
        && a.translate == b.translate
        && a.scale == b.scale
        && a.rotate == b.rotate
        && a.z_index == b.z_index
        && a.para == b.para
        && a.link == b.link
        && a.part == b.part
        && a.image == b.image
        && a.video == b.video
        && a.zoom.is_some() == b.zoom.is_some()
        && a.overlay.is_some() == b.overlay.is_some()
        && a.animate == b.animate
        && a.enter == b.enter
        && a.exit == b.exit
        && a.ease_height == b.ease_height
}

/// Whether the kept node can stand for the new element: same key (or both without) and, as
/// a memo decides its element only when it is built, the same kind (text or box).
fn fits(old: &Node, new: &RawEl) -> bool {
    old.props.key == new.props.key
        && (new.memo.is_some() || old.props.text.is_some() == new.props.text.is_some())
}

struct Recon<'a> {
    old: Vec<Option<Node>>,
    out: Vec<Node>,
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
pub(crate) fn reconcile(
    old: Vec<Node>,
    root: RawEl,
    next_id: &mut NodeId,
    stats: &mut Stats,
) -> (Vec<Node>, bool) {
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

/// What `Recon::settle` leaves for `build`: a node that is finished, or one whose children are
/// still to be matched to the ones it had.
enum Settled {
    Done(usize, bool),
    Open {
        at: usize,
        old_children: Vec<usize>,
        children: Vec<RawEl>,
        own_dirty: bool,
    },
}

/// An element that stands for the kept node with this key, as it is, in `reconcile_rows`.
pub(crate) fn kept(key: Key) -> RawEl {
    let mut e = crate::el::make_raw(crate::el::Dir::Col, None);
    e.props.key = Some(key);
    e.props.reuse = true;
    e
}

/// Gives the list nodes named in `rows` the elements there as their children, matched to the
/// rows they had by key, and keeps every other node as it is. Returns the nodes for the new
/// frame (root first, children after their parent), and whether anything that affects layout
/// changed.
pub(crate) fn reconcile_rows(
    old: Vec<Node>,
    mut rows: HashMap<NodeId, Vec<RawEl>>,
    next_id: &mut NodeId,
    stats: &mut Stats,
) -> (Vec<Node>, bool) {
    // Rows built because they came into view do not play an `enter`.
    let mut r = Recon {
        first: true,
        old: old.into_iter().map(Some).collect(),
        out: Vec::new(),
        next_id,
        stats,
        changed: false,
    };
    if !r.old.is_empty() {
        r.rows(None, 0, &mut rows);
    }
    (r.out, r.changed)
}

impl Recon<'_> {
    /// Makes the node of `el` and its children's elements ready, and recurses through
    /// `reconcile_children`. The recursion is the only thing in this frame: an element is big
    /// (hundreds of bytes, and the node made from it thousands), and a debug build keeps every
    /// copy of them in the frame, so what holds them is `settle`, whose frame is gone before the
    /// children are built. A deep tree then costs a small frame for each level.
    fn build(&mut self, parent: Option<usize>, old_i: Option<usize>, el: RawEl) -> (usize, bool) {
        match self.settle(parent, old_i, el) {
            Settled::Done(at, dirty) => (at, dirty),
            Settled::Open {
                at,
                old_children,
                children,
                own_dirty,
            } => {
                let kids_dirty = self.reconcile_children(at, old_children, children, true);
                let dirty = own_dirty || kids_dirty;
                if dirty {
                    self.out[at].paint = None;
                }
                (at, dirty)
            }
        }
    }

    fn settle(&mut self, parent: Option<usize>, old_i: Option<usize>, el: RawEl) -> Settled {
        let RawEl {
            mut props,
            mut children,
            memo,
        } = el;
        let mut old_i = old_i;
        let mut version = None;
        if props.reuse
            && let Some(i) = old_i
        {
            return Settled::Done(self.keep(parent, i), false);
        }
        if let Some(m) = memo {
            let kept = old_i
                .and_then(|i| self.old[i].as_ref())
                .is_some_and(|n| n.memo_version == Some(m.version));
            if kept {
                let at = self.keep(parent, old_i.expect("a kept node was found"));
                if self.out[at].leaving {
                    self.out[at].leaving = false;
                    self.out[at].relayout = true;
                    self.out[at].paint = None;
                    self.changed = true;
                    return Settled::Done(at, true);
                }
                return Settled::Done(at, false);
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

        let (mut node, old_children, own_dirty) = match old_i.and_then(|i| self.old[i].take()) {
            Some(mut n) => {
                let layout_diff = !layout_eq(&n.props, &props) || n.leaving;
                if layout_diff {
                    self.changed = true;
                    n.relayout = true;
                }
                let dirty = layout_diff || !paint_eq(&n.props, &props);
                if dirty {
                    n.paint = None;
                }
                n.leaving = false;
                n.props = props;
                let kids = std::mem::take(&mut n.children);
                (n, kids, dirty)
            }
            None => {
                self.changed = true;
                let id = *self.next_id;
                *self.next_id += 1;
                let entering = !self.first && props.enter.is_some();
                (Node::fresh(id, props, entering), Vec::new(), true)
            }
        };
        node.parent = parent;
        node.memo_version = version;
        let effective_disabled = node.props.disabled || self.ancestor_disabled(parent);
        node.sync_state(effective_disabled);
        let is_text = node.props.text.is_some();
        let is_list = node.props.list.is_some();
        let at = self.out.len();
        self.out.push(node);
        if is_text {
            children = self.text_children(at, children);
        }
        if self.out[at].field.is_some() {
            children = self.field_children(at, children);
        }
        if is_list {
            // The rows are made by the runtime, which knows the state and what is in view
            // (see `reconcile_rows`); the ones built stay until it replaces them.
            let kids = old_children
                .into_iter()
                .map(|c| self.keep(Some(at), c))
                .collect();
            self.out[at].children = kids;
            return Settled::Done(at, own_dirty);
        }

        Settled::Open {
            at,
            old_children,
            children,
            own_dirty,
        }
    }

    /// Matches `children` to the kept children of the node at `at` (by key, else by position)
    /// and makes them its children. A keyed child with an `exit` that is not in `children` any
    /// more stays as leaving when `exits` (the rows of a list have no such thing).
    fn reconcile_children(
        &mut self,
        at: usize,
        old_children: Vec<usize>,
        children: Vec<RawEl>,
        exits: bool,
    ) -> bool {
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
        let mut kids_dirty = false;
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
                let reordered = !leaving[j] && rank[j] != pos;
                self.changed |= reordered;
                kids_dirty |= reordered;
            }
            let (child_at, child_dirty) =
                self.build(Some(at), matched.map(|j| old_children[j]), child);
            kids_dirty |= child_dirty;
            kids.push(child_at);
        }
        let len_diff = kids.len() != plain.len();
        self.changed |= len_diff;
        kids_dirty |= len_diff;
        // A keyed node with an `exit` that the view dropped stays, where it was in the list.
        for (j, &oi) in old_children.iter().enumerate() {
            let stays = exits
                && !used[j]
                && self.old[oi]
                    .as_ref()
                    .is_some_and(|n| n.props.key.is_some() && n.props.exit.is_some());
            if stays {
                let gone = self.keep(Some(at), oi);
                if !leaving[j] {
                    self.out[gone].leaving = true;
                    self.out[gone].paint = None;
                    self.changed = true;
                    kids_dirty = true;
                }
                kids.insert(j.min(kids.len()), gone);
            }
        }
        self.out[at].children = kids;
        kids_dirty
    }

    /// Moves the kept subtree at `old_i` into the new frame as it is, except that a node in
    /// `rows` takes the elements there as its children, matched to the ones it had by key.
    fn rows(
        &mut self,
        parent: Option<usize>,
        old_i: usize,
        rows: &mut HashMap<NodeId, Vec<RawEl>>,
    ) -> (usize, bool) {
        let mut node = self.old[old_i].take().expect("a kept node is taken once");
        let old_children = std::mem::take(&mut node.children);
        node.parent = parent;
        let at = self.out.len();
        let id = node.id;
        self.out.push(node);
        let dirty = if let Some(els) = rows.remove(&id) {
            self.reconcile_children(at, old_children, els, false)
        } else {
            let mut any = false;
            let kids = old_children
                .into_iter()
                .map(|c| {
                    let (ci, d) = self.rows(Some(at), c, rows);
                    any |= d;
                    ci
                })
                .collect();
            self.out[at].children = kids;
            any
        };
        if dirty {
            self.out[at].paint = None;
        }
        (at, dirty)
    }

    /// Whether any ancestor of `parent` (inclusive) is disabled.
    fn ancestor_disabled(&self, mut parent: Option<usize>) -> bool {
        while let Some(i) = parent {
            if self.out[i].props.disabled {
                return true;
            }
            parent = self.out[i].parent;
        }
        false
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

impl Recon<'_> {
    /// Children given to a text element are ignored, but the one at its end (`trailing`): its
    /// links are its children, then its inline pictures, then that one. Kept out of `keep`, which
    /// recurses, so that each level of a deep tree costs a small frame.
    #[inline(never)]
    fn text_children(&self, at: usize, mut children: Vec<RawEl>) -> Vec<RawEl> {
        let props = &self.out[at].props;
        let trailing = if props.trailing { children.pop() } else { None };
        let mut kids = rich::link_els(props);
        kids.extend(rich::picture_els(props));
        kids.extend(trailing);
        kids
    }

    /// A field is made of the parts the runtime makes for the text it holds, and what the view
    /// put at its end (`trailing`).
    #[inline(never)]
    fn field_children(&self, at: usize, mut children: Vec<RawEl>) -> Vec<RawEl> {
        let state = self.out[at].field.as_deref().expect("a field");
        let mut parts = field::part_els(&self.out[at].props, state);
        parts.append(&mut children);
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{col, el, text, text_field};

    fn dummy_paint() -> Box<PaintCache> {
        Box::new(PaintCache {
            cmds: Vec::new(),
            env_hash: 0,
            disabled: false,
            hovered: false,
            pressed: false,
            off: (0.0, 0.0),
            has_layer: false,
        })
    }

    #[test]
    fn ancestor_disabled_clears_and_rearms_field_spellcheck() {
        let mut next_id = 1;
        let mut stats = Stats::default();

        // Enabled container with a spellchecked field: spell state is armed.
        let root = col::<()>()
            .disabled(false)
            .child(col().child(text_field("f").value("helo").spellcheck(true)))
            .into_raw();
        let (mut nodes, _) = reconcile(Vec::new(), root, &mut next_id, &mut stats);
        let field_node = nodes.iter_mut().find(|n| n.field.is_some()).expect("field");
        let st = field_node.field.as_mut().unwrap();
        assert!(
            st.spell.delay(0.0, false).is_some(),
            "enabled field should schedule spellcheck"
        );
        let rev = st.buf.revision();
        assert!(st.spell.apply(rev, std::iter::once(0..4).collect()));
        assert!(st.spell.is_marked(&st.buf, &(0..4)));

        // Disabling an ancestor clears spellcheck marks and pending state even when the field
        // itself has disabled == false.
        let root = col::<()>()
            .disabled(true)
            .child(col().child(text_field("f").value("helo").spellcheck(true)))
            .into_raw();
        let (nodes, _) = reconcile(nodes, root, &mut next_id, &mut stats);
        let field_node = nodes.iter().find(|n| n.field.is_some()).expect("field");
        let st = field_node.field.as_ref().unwrap();
        assert!(
            st.spell.delay(0.0, false).is_none(),
            "ancestor-disabled field must not schedule spellcheck"
        );
        assert!(
            !st.spell.is_marked(&st.buf, &(0..4)),
            "ancestor-disabled field must clear existing spellcheck marks"
        );

        // A freshly mounted field inside a disabled container also starts cleared.
        let fresh = col::<()>()
            .disabled(true)
            .child(text_field("g").value("helo").spellcheck(true))
            .into_raw();
        let (fresh_nodes, _) = reconcile(Vec::new(), fresh, &mut next_id, &mut stats);
        let fresh_field = fresh_nodes
            .iter()
            .find(|n| n.field.is_some())
            .expect("fresh field");
        assert!(
            fresh_field
                .field
                .as_ref()
                .unwrap()
                .spell
                .delay(0.0, false)
                .is_none()
        );

        // Re-enabling the ancestor re-arms spellcheck on the kept field.
        let root = col::<()>()
            .disabled(false)
            .child(col().child(text_field("f").value("helo").spellcheck(true)))
            .into_raw();
        let (nodes, _) = reconcile(nodes, root, &mut next_id, &mut stats);
        let field_node = nodes.iter().find(|n| n.field.is_some()).expect("field");
        assert!(
            field_node
                .field
                .as_ref()
                .unwrap()
                .spell
                .delay(0.0, false)
                .is_some()
        );
    }

    #[test]
    fn layout_eq_detects_trailing_sticky_and_sticky_rows_changes() {
        let mut next_id = 1;
        let mut stats = Stats::default();

        // trailing toggle on a text node
        let t0 = text::<()>("hello").key("t").into_raw();
        let (mut nodes, _) = reconcile(Vec::new(), t0, &mut next_id, &mut stats);
        nodes[0].relayout = false;
        nodes[0].paint = Some(dummy_paint());
        let mut t1 = text::<()>("hello").key("t").into_raw();
        t1.props.trailing = true;
        let (nodes, changed) = reconcile(nodes, t1, &mut next_id, &mut stats);
        assert!(changed);
        assert!(nodes[0].relayout);
        assert!(nodes[0].paint.is_none());

        // sticky toggle
        let s0 = el::<()>().key("s").into_raw();
        let (mut nodes, _) = reconcile(Vec::new(), s0, &mut next_id, &mut stats);
        nodes[0].relayout = false;
        nodes[0].paint = Some(dummy_paint());
        let s1 = el::<()>().key("s").sticky_top().into_raw();
        let (nodes, changed) = reconcile(nodes, s1, &mut next_id, &mut stats);
        assert!(changed);
        assert!(nodes[0].relayout);
        assert!(nodes[0].paint.is_none());

        // sticky_rows change
        let g0 = el::<()>().key("g").sticky_rows(0).into_raw();
        let (mut nodes, _) = reconcile(Vec::new(), g0, &mut next_id, &mut stats);
        nodes[0].relayout = false;
        nodes[0].paint = Some(dummy_paint());
        let g1 = el::<()>().key("g").sticky_rows(1).into_raw();
        let (nodes, changed) = reconcile(nodes, g1, &mut next_id, &mut stats);
        assert!(changed);
        assert!(nodes[0].relayout);
        assert!(nodes[0].paint.is_none());
    }
}
