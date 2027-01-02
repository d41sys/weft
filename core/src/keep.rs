//! The kept tree: nodes that live from one frame to the next. A new element tree is matched
//! to it, so a node that is still there keeps its id and what is known about it (place, shaped
//! text, hover, pressed), and a frame can tell whether anything that affects layout changed.

use std::borrow::Cow;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use foldhash::{HashMap, HashMapExt as _};
use weft_base::{Direction, Projective, Rect};
use weft_gfx::Cmd;
use weft_text::TextLayout;

use crate::el::{Edges, Key, Props, RawEl, Stand, StandIn};
use crate::field::{self, FieldState};
use crate::list::ListState;
use crate::motion::{self, Anim, Glow, Grow};
use crate::overlay::OverlayAt;
use crate::rich::{self, Mark};
use crate::scroll::Scroll;
use crate::shaping::{Stats, TextCache};
use crate::theme::Theme;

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
    /// Found when it is first asked for.
    pub stretches: std::cell::OnceCell<Vec<weft_gfx::Stretch>>,
}

impl PaintCache {
    /// The commands in stretches that can be left out when they are out of sight.
    pub fn stretches(&self) -> &[weft_gfx::Stretch] {
        /// How many commands are left out or drawn together.
        const STRETCH: usize = 16;
        self.stretches
            .get_or_init(|| weft_gfx::stretches(&self.cmds, STRETCH))
    }

    /// How far the commands are moved when the node's space is at `off`.
    pub fn moved_to(&self, off: (f64, f64)) -> (f32, f32) {
        ((off.0 - self.off.0) as f32, (off.1 - self.off.1) as f32)
    }
}

/// How many children one band of `Bands` is of.
pub(crate) const BAND: usize = 32;

/// Where the many children of a node that is drawn anew each time draw (a scroll view with all of
/// its rows in the tree): what a band of them out of sight is left out by, with none of them
/// looked at. They are cleared with the paint of the node, which anything that changes in it
/// clears.
pub(crate) struct Bands {
    /// For each `BAND` children in their order the box round all they draw, in the space of the
    /// node's children when it was at `off`. `None` when it is not known, or one of them is drawn
    /// anew each time or over the others.
    pub bounds: Vec<Option<Rect>>,
    /// How many children there were: one that is taken out moves those after it to other bands.
    pub count: usize,
    pub off: (f64, f64),
    pub env_hash: u64,
    pub disabled: bool,
}

/// Clears the cached paint of node `i` and all of its ancestors up to the root.
pub(crate) fn invalidate_paint(nodes: &mut [Node], mut i: usize) {
    loop {
        if i >= nodes.len() {
            break;
        }
        nodes[i].redraw();
        match nodes[i].parent {
            Some(p) => i = p,
            None => break,
        }
    }
}

/// Clears what is kept of node `i`, whose children are carried somewhere else, and of all it is
/// in. What its children draw is as it was.
pub(crate) fn invalidate_shifted(nodes: &mut [Node], i: usize) {
    let bands = nodes[i].bands.take();
    invalidate_paint(nodes, i);
    nodes[i].bands = bands;
}

/// A node of the kept tree. The tree is made anew when the view has run, of the nodes it had and
/// the new ones, so a node is a box: one that is as it was costs a pointer to move, and not its
/// thousands of bytes.
pub(crate) struct Node(Box<NodeState>);

impl std::ops::Deref for Node {
    type Target = NodeState;

    fn deref(&self) -> &NodeState {
        &self.0
    }
}

impl std::ops::DerefMut for Node {
    fn deref_mut(&mut self) -> &mut NodeState {
        &mut self.0
    }
}

/// One element after the view ran: its props, its place and its shaped text.
pub(crate) struct NodeState {
    pub id: NodeId,
    pub props: Box<Props>,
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
    /// The node has the light of its hover group: the pointer is over it, or was until it went
    /// over a gap of the group, or the focus is on it and a key was the last to act.
    pub lit: bool,
    /// The node is the chosen item of its hover group and another item has the light: it is
    /// drawn with its `yield_fill`.
    pub yielded: bool,
    /// The node is an item of a hover group: it shows its hover fill when it is `lit`, not
    /// whenever the pointer is over it.
    pub grouped: bool,
    /// The light of the item's hover group is on its way here (`Glow`), and is drawn in place of
    /// the item's hover fill.
    pub aglow: bool,
    /// A light that slides is on part of it, and it shows its own fill on the rest.
    pub shares: bool,
    /// For a hover group: the item that had its light when the motions were last aimed.
    pub lit_was: Option<NodeId>,
    /// The light that slides between items in this node, drawn under its children.
    pub glow: Option<Box<Glow>>,
    /// The version of the `memo` that built this subtree.
    pub memo_version: Option<u64>,
    /// What moves on this node, made when the node first has something that moves.
    pub anim: Option<Box<Anim>>,
    /// The height the element has in the layout while it eases (`ease_height`).
    pub ease: Option<Box<Grow>>,
    /// The width the element has in the layout while it eases (`ease_width`).
    pub ease_w: Option<Box<Grow>>,
    /// The node came in new (not in the first frame, unless its `enter` loops for ever) and
    /// has an `enter` to play.
    pub entering: bool,
    /// The view asked for a shake that is not begun.
    pub shaken: bool,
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
    /// What a `shader` or a `mesh` last drew.
    pub drawn: crate::drawn::DrawnCell,
    /// The seconds it has played.
    pub played: f64,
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
    /// The node is out of the window or cut off by what clips around it, as of the last
    /// layout or scroll: what moves for ever on it is held, and its `Cx::phased` steps and
    /// `on_visible_interval` timers do not wake the window. Only known for nodes with one of
    /// those; false for every other.
    pub unseen: bool,
    /// Cached display commands for this subtree when static and unchanged.
    pub paint: Option<Box<PaintCache>>,
    /// How often its paint was kept since what was kept was last drawn.
    pub unused: std::cell::Cell<u8>,
    /// Where its children draw, when they are many.
    pub bands: Option<Box<Bands>>,
    /// The element's path as last shaped for its box (`vector::command`).
    pub shaped: crate::vector::ShapedCell,
}

impl Node {
    fn fresh(id: NodeId, props: Box<Props>, entering: bool) -> Node {
        Node(Box::new(NodeState {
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
            lit: false,
            yielded: false,
            grouped: false,
            aglow: false,
            shares: false,
            lit_was: None,
            glow: None,
            memo_version: None,
            anim: None,
            ease: None,
            ease_w: None,
            entering,
            shaken: false,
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
            drawn: Default::default(),
            played: 0.0,
            zoom: crate::zoom::ZoomView::FIT,
            selected: None,
            placed: None,
            relayout: true,
            timer: std::cell::Cell::new(None),
            unseen: false,
            paint: None,
            unused: std::cell::Cell::new(0),
            bands: None,
            shaped: Default::default(),
        }))
    }

    /// Whether to keep what the node just drew. What was kept some times and never drawn again
    /// is of a node that changes with every frame: it is kept now and then, for when it stops.
    pub(crate) fn worth_keeping(&self) -> bool {
        let unused = self.unused.get().wrapping_add(1);
        self.unused.set(unused);
        unused <= 3 || unused.is_multiple_of(8)
    }

    /// Something about the node changed, or in it: nothing kept of what it draws holds.
    pub(crate) fn redraw(&mut self) {
        self.paint = None;
        self.bands = None;
    }
}

impl NodeState {
    /// The size, margins included, of the element at the end of this text, once it has one.
    pub(crate) fn trail_size(&self) -> Option<(f32, f32)> {
        if self.props.trailing {
            self.trail.map(|t| t.size)
        } else {
            None
        }
    }

    /// Makes the state the props call for: a scroll view or a list has its own, anything else none.
    fn sync_state(&mut self, disabled: bool) {
        if self.props.ease_height.is_none() {
            self.ease = None;
        }
        if self.props.ease_width.is_none() {
            self.ease_w = None;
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
        if self.props.interval.is_none() {
            self.timer.set(None);
        }
    }

    /// The box as drawn, and the transform that carries it and what is in it to where it
    /// shows, in its parent's space: a held element is where the pointer has taken it, and
    /// a sticky one where the scrolling has kept it.
    pub fn shape(&self) -> (Rect, Projective) {
        let (rect, xf) = self.base_shape();
        let (dx, dy) = self.carried();
        if dx == 0.0 && dy == 0.0 {
            (rect, xf)
        } else {
            (rect, xf.then(&Projective::translate(dx, dy)))
        }
    }

    /// `shape` without what carries the node (`carried`): the box and the motion of the node
    /// itself.
    pub fn base_shape(&self) -> (Rect, Projective) {
        let (rect, xf) = self.own_shape();
        (rect, self.turned(&rect, xf))
    }

    /// `xf`, a transform of the node at `rect`, after the turn about its middle of one that is
    /// mirrored.
    pub fn turned(&self, rect: &Rect, xf: Projective) -> Projective {
        if !(self.props.mirror && self.rtl) {
            return xf;
        }
        let c = rect.x + rect.w * 0.5;
        Projective::translate(-c, 0.0)
            .then(&Projective::scale(-1.0, 1.0))
            .then(&Projective::translate(c, 0.0))
            .then(&xf)
    }

    fn own_shape(&self) -> (Rect, Projective) {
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
                    motion::transform(
                        self.rect,
                        self.props.translate,
                        scale,
                        self.props.rotate,
                        self.props.rotate_x,
                        self.props.rotate_y,
                        self.props.perspective,
                        self.props.transform_origin,
                    ),
                )
            }
        }
    }

    /// What is in the node is cut off at its box: it clips, or its height or width is held back
    /// while it eases to the one it asks for.
    pub fn clips(&self) -> bool {
        self.props.clip
            || self.ease.as_deref().is_some_and(|e| e.forced)
            || self.ease_w.as_deref().is_some_and(|e| e.forced)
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
/// and what a scroll view keeps at its top (`sticky`) after the rest: once one of them is stuck,
/// each sticky child, stuck yet or not, so that one still on its way covers those already there.
/// The children as they are when that is the order they are in.
pub(crate) fn stack(nodes: &[Node], i: usize) -> Cow<'_, [usize]> {
    let kids = &nodes[i].children;
    if !kids.iter().any(|&c| is_stacked(&nodes[c])) {
        return Cow::Borrowed(kids);
    }
    let mut order = kids.clone();
    sort_stack(nodes, &mut order);
    Cow::Owned(order)
}

/// Where a child stands in that order.
fn over(n: &Node) -> (bool, i32) {
    (n.nudge > 0.0 || n.props.sticky, n.props.z_index)
}

/// Appends node `i`'s children in paint order into `out` without allocating a fresh `Vec` per node.
pub(crate) fn push_stack(nodes: &[Node], i: usize, out: &mut Vec<usize>) {
    let start = out.len();
    out.extend_from_slice(&nodes[i].children);
    if out[start..].iter().any(|&c| is_stacked(&nodes[c])) {
        sort_stack(nodes, &mut out[start..]);
    }
}

/// Whether a node is drawn over or under its siblings, and not in its order among them.
pub(crate) fn is_stacked(n: &Node) -> bool {
    n.props.z_index != 0 || n.nudge > 0.0
}

/// Puts the siblings `kids` in the order they are drawn in.
pub(crate) fn sort_stack(nodes: &[Node], kids: &mut [usize]) {
    kids.sort_by_key(|&c| over(&nodes[c]));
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
        && a.inset_start_frac == b.inset_start_frac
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
        && a.ease_width.is_some() == b.ease_width.is_some()
        && a.list.is_some() == b.list.is_some()
        && match (&a.field, &b.field) {
            (None, None) => true,
            (Some(a), Some(b)) => a.layout_eq(b),
            _ => false,
        }
        && a.part == b.part
        && a.trailing == b.trailing
        && a.trailing_close == b.trailing_close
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
        && a.sheen == b.sheen
        && a.border == b.border
        && a.radii == b.radii
        && a.shadows == b.shadows
        && a.opacity == b.opacity
        && a.blur == b.blur
        && a.effect == b.effect
        && a.blend == b.blend
        && a.backdrop_blur == b.backdrop_blur
        && a.material == b.material
        && a.reveal == b.reveal
        && a.mirror == b.mirror
        && a.clip == b.clip
        && a.path == b.path
        && a.clip_path == b.clip_path
        && a.icon == b.icon
        && a.color == b.color
        && a.hover_fill == b.hover_fill
        && a.pressed_fill == b.pressed_fill
        && a.hover_border == b.hover_border
        && a.hover_group == b.hover_group
        && a.yield_fill == b.yield_fill
        && a.pressed_scale == b.pressed_scale
        && a.disabled == b.disabled
        && a.focus_ring == b.focus_ring
        && a.theme == b.theme
        && a.translate == b.translate
        && a.round == b.round
        && a.toward == b.toward
        && a.scale == b.scale
        && a.rotate == b.rotate
        && a.rotate_x == b.rotate_x
        && a.rotate_y == b.rotate_y
        && a.perspective == b.perspective
        && a.transform_origin == b.transform_origin
        && a.z_index == b.z_index
        && a.para == b.para
        && a.link == b.link
        && a.part == b.part
        && a.image == b.image
        && a.video == b.video
        && a.drawn == b.drawn
        && a.zoom.is_some() == b.zoom.is_some()
        && a.overlay.is_some() == b.overlay.is_some()
        && a.animate == b.animate
        && a.enter == b.enter
        && a.exit == b.exit
        && a.ease_height == b.ease_height
        && a.ease_width == b.ease_width
}

/// The theme of the innermost part with one of its own (`Cx::themed`) that node `i` is in.
pub(crate) fn part_theme(nodes: &[Node], i: usize) -> Option<&Rc<Theme>> {
    std::iter::successors(Some(i), |&i| nodes[i].parent).find_map(|i| nodes[i].props.theme.as_ref())
}

/// Whether the kept node can stand for the new element: same key (or both without) and, as
/// a memo decides its element only when it is built, the same kind (text or box). What stands
/// for the kept node as it is (`kept`) has no kind of its own.
fn fits(old: &Node, new: &RawEl) -> bool {
    old.props.key.as_ref() == new.key()
        && (new.stand.is_some() || old.props.text.is_some() == new.props.text.is_some())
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
    let settled = r.settle(None, old_root, root);
    r.finish(settled);
    (r.out, r.changed)
}

/// How `Recon::reconcile_children` matches elements to the kept children `old_children`: by
/// key, else by place among those not `leaving` (`plain`, and each one's `rank` there); `used`
/// says which are taken.
struct Matching {
    old_children: Vec<usize>,
    /// Made when a child is first not in the place it had.
    by_key: Option<HashMap<Key, usize>>,
    /// The three are empty when none of them is leaving: each is in its own place.
    leaving: Vec<bool>,
    rank: Vec<usize>,
    plain: Vec<usize>,
    used: Vec<bool>,
}

impl Matching {
    fn leaves(&self, j: usize) -> bool {
        self.leaving.get(j).is_some_and(|l| *l)
    }

    fn rank(&self, j: usize) -> usize {
        self.rank.get(j).copied().unwrap_or(j)
    }

    /// How many of the kept children are part of the view's list.
    fn staying(&self) -> usize {
        if self.leaving.is_empty() {
            self.old_children.len()
        } else {
            self.plain.len()
        }
    }

    /// The kept child at `pos` of the view's list.
    fn at(&self, pos: usize) -> Option<usize> {
        if self.leaving.is_empty() {
            (pos < self.old_children.len()).then_some(pos)
        } else {
            self.plain.get(pos).copied()
        }
    }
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
    RawEl::standing(Stand::Kept, key)
}

/// Gives the list nodes named in `rows` the elements there as their children, matched to the
/// rows they had by key, and keeps every other node as it is. Returns the nodes for the new
/// frame (root first, children after their parent), and whether anything that affects layout
/// changed.
pub(crate) fn reconcile_rows(
    old: Vec<Node>,
    mut rows: HashMap<NodeId, Vec<RawEl>>,
    entering: &HashSet<NodeId>,
    next_id: &mut NodeId,
    stats: &mut Stats,
) -> (Vec<Node>, bool) {
    // Rows built because they came into view do not play an `enter`; new rows of a list in
    // `entering` (the state changed under rows that were built) do.
    let mut r = Recon {
        first: true,
        old: old.into_iter().map(Some).collect(),
        out: Vec::new(),
        next_id,
        stats,
        changed: false,
    };
    if !r.old.is_empty() {
        r.rows(None, 0, &mut rows, entering);
    }
    (r.out, r.changed)
}

impl Recon<'_> {
    /// Makes the node of the last element of `els`, which it takes, and its children's elements
    /// ready, and recurses through `reconcile_children`. The recursion is the only thing in this
    /// frame: an element is big (thousands of bytes, and the node made from it more), and a debug
    /// build keeps every copy of them in the frame, so what holds them is `settle_last`, whose
    /// frame is gone before the children are built. A deep tree then costs a small frame for
    /// each level.
    fn build(
        &mut self,
        parent: Option<usize>,
        old_i: Option<usize>,
        els: &mut Vec<RawEl>,
    ) -> (usize, bool) {
        let settled = self.settle_last(parent, old_i, els);
        self.finish(settled)
    }

    /// Builds the children of a node `settle` left open.
    fn finish(&mut self, settled: Settled) -> (usize, bool) {
        match settled {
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
                    self.out[at].redraw();
                }
                (at, dirty)
            }
        }
    }

    #[inline(never)]
    fn settle_last(
        &mut self,
        parent: Option<usize>,
        old_i: Option<usize>,
        els: &mut Vec<RawEl>,
    ) -> Settled {
        let el = els.pop().expect("an element is left to build");
        self.settle(parent, old_i, el)
    }

    fn settle(&mut self, parent: Option<usize>, old_i: Option<usize>, el: RawEl) -> Settled {
        let RawEl {
            mut props,
            mut children,
            stand,
        } = el;
        let mut old_i = old_i;
        let mut version = None;
        if let Some(stand) = stand {
            let StandIn { of, key, theme } = *stand;
            let kept = old_i.filter(|&i| match &of {
                Stand::Kept => true,
                Stand::Memo { version, .. } => self.old[i]
                    .as_ref()
                    .is_some_and(|n| n.memo_version == Some(*version)),
            });
            if let Some(i) = kept {
                let at = self.keep(parent, i);
                if matches!(of, Stand::Kept) {
                    return Settled::Done(at, false);
                }
                let node = &mut self.out[at];
                let (rethemed, back) = (node.props.theme != theme, node.leaving);
                if rethemed {
                    node.props.theme = theme;
                }
                if back {
                    node.leaving = false;
                    node.relayout = true;
                    self.changed = true;
                }
                if rethemed || back {
                    node.redraw();
                }
                return Settled::Done(at, rethemed || back);
            }
            if let Stand::Memo { version: v, build } = of {
                version = Some(v);
                self.stats.memos_run += 1;
                let mut built = build();
                while let Some(inner) = built.stand.take() {
                    let Stand::Memo { build, .. } = inner.of else {
                        break;
                    };
                    self.stats.memos_run += 1;
                    built = build();
                }
                props = built.props;
                children = built.children;
            }
            props.key = key;
            if props.theme.is_none() {
                props.theme = theme;
            }
            let is_text = props.text.is_some();
            if old_i
                .and_then(|i| self.old[i].as_ref())
                .is_some_and(|n| n.props.text.is_some() != is_text)
            {
                old_i = None;
            }
        }
        let props = props.into_box();

        let (mut node, old_children, own_dirty) = match old_i.and_then(|i| self.old[i].take()) {
            Some(mut n) => {
                let layout_diff = !layout_eq(&n.props, &props) || n.leaving;
                if layout_diff {
                    self.changed = true;
                    n.relayout = true;
                }
                let dirty = layout_diff || !paint_eq(&n.props, &props);
                if dirty {
                    n.redraw();
                }
                n.leaving = false;
                n.shaken |= n.props.shake != props.shake;
                n.props = props;
                if n.props.image.is_none() && n.props.video.is_none() {
                    (n.picture, n.video) = (None, None);
                }
                let kids = std::mem::take(&mut n.children);
                (n, kids, dirty)
            }
            None => {
                self.changed = true;
                let id = *self.next_id;
                *self.next_id += 1;
                // A loop is not an entrance: it plays for what is there from the start too.
                let entering = props
                    .enter
                    .is_some_and(|e| !self.first || e.motion.forever());
                (Node::fresh(id, props, entering), Vec::new(), true)
            }
        };
        node.parent = parent;
        node.memo_version = version;
        // Only a field reads it: whether it or what it is in is disabled.
        let disabled =
            node.props.field.is_some() && (node.props.disabled || self.ancestor_disabled(parent));
        node.sync_state(disabled);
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
        mut children: Vec<RawEl>,
        exits: bool,
    ) -> bool {
        let mut m = self.matching(old_children);
        let count = children.len();
        let mut kids = Vec::with_capacity(count);
        let mut kids_dirty = false;
        // Taken from the end, one by one, by `build`: an element never passes through this
        // frame, which recurses.
        children.reverse();
        for pos in 0..count {
            let child = children.last().expect("an element for each position");
            let (old_i, reordered) = self.match_child(&mut m, child, pos);
            kids_dirty |= reordered;
            let (child_at, child_dirty) = self.build(Some(at), old_i, &mut children);
            kids_dirty |= child_dirty;
            kids.push(child_at);
        }
        self.end_children(at, m, kids, exits) || kids_dirty
    }

    /// What the kept children `old_children` are matched by. Out of `reconcile_children`, which
    /// recurses, as `match_child` and `end_children` are: a debug build keeps a slot in the frame
    /// for every value made.
    #[inline(never)]
    fn matching(&self, old_children: Vec<usize>) -> Matching {
        let leaves = |&oi: &usize| self.old[oi].as_ref().is_some_and(|n| n.leaving);
        // Leaving nodes are not part of the view's list: positions count the others only.
        let (mut leaving, mut rank, mut plain) = (Vec::new(), Vec::new(), Vec::new());
        if old_children.iter().any(leaves) {
            leaving.extend(old_children.iter().map(leaves));
            rank.resize(old_children.len(), 0);
            for (j, &gone) in leaving.iter().enumerate() {
                if !gone {
                    rank[j] = plain.len();
                    plain.push(j);
                }
            }
        }
        let used = vec![false; old_children.len()];
        Matching {
            old_children,
            by_key: None,
            leaving,
            rank,
            plain,
            used,
        }
    }

    /// The kept node `child`, at `pos` among the children, matches, if any, and whether
    /// matching it moved it.
    #[inline(never)]
    fn match_child(
        &mut self,
        m: &mut Matching,
        child: &RawEl,
        pos: usize,
    ) -> (Option<usize>, bool) {
        let here = m.at(pos);
        let old = &self.old;
        let key_of = |oi: usize| old[oi].as_ref().and_then(|n| n.props.key.as_ref());
        let candidate = match child.key() {
            None => here,
            Some(k) if here.is_some_and(|j| key_of(m.old_children[j]) == Some(k)) => here,
            Some(k) => {
                let old_children = &m.old_children;
                let by_key = m.by_key.get_or_insert_with(|| {
                    let mut by_key = HashMap::new();
                    for (j, &oi) in old_children.iter().enumerate() {
                        if let Some(k) = key_of(oi) {
                            by_key.entry(k.clone()).or_insert(j);
                        }
                    }
                    by_key
                });
                by_key.get(k).copied()
            }
        };
        let matched = candidate.filter(|&j| {
            !m.used[j]
                && self.old[m.old_children[j]]
                    .as_ref()
                    .is_some_and(|n| fits(n, child))
        });
        let mut reordered = false;
        if let Some(j) = matched {
            m.used[j] = true;
            reordered = !m.leaves(j) && m.rank(j) != pos;
            self.changed |= reordered;
        }
        (matched.map(|j| m.old_children[j]), reordered)
    }

    /// Makes `kids` the children of the node at `at`, with the kept ones that stay as leaving,
    /// and says whether the list changed.
    #[inline(never)]
    fn end_children(&mut self, at: usize, m: Matching, mut kids: Vec<usize>, exits: bool) -> bool {
        let mut kids_dirty = false;
        let len_diff = kids.len() != m.staying();
        self.changed |= len_diff;
        kids_dirty |= len_diff;
        // A keyed node with an `exit` that the view dropped stays, where it was in the list.
        for (j, &oi) in m.old_children.iter().enumerate() {
            let stays = exits
                && !m.used[j]
                && self.old[oi]
                    .as_ref()
                    .is_some_and(|n| n.props.key.is_some() && n.props.exit.is_some());
            if stays {
                let gone = self.keep(Some(at), oi);
                if !m.leaves(j) {
                    self.out[gone].leaving = true;
                    self.out[gone].redraw();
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
        entering: &HashSet<NodeId>,
    ) -> (usize, bool) {
        let (at, mut kids) = self.carry(parent, old_i);
        let id = self.out[at].id;
        let dirty = if let Some(els) = rows.remove(&id) {
            self.first = !entering.contains(&id);
            let dirty = self.reconcile_children(at, kids, els, false);
            self.first = true;
            dirty
        } else {
            let mut any = false;
            for c in &mut kids {
                let (ci, d) = self.rows(Some(at), *c, rows, entering);
                any |= d;
                *c = ci;
            }
            self.out[at].children = kids;
            any
        };
        if dirty {
            self.out[at].redraw();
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
        let (at, mut kids) = self.carry(parent, old_i);
        for c in &mut kids {
            *c = self.keep(Some(at), *c);
        }
        self.out[at].children = kids;
        at
    }

    /// Moves the kept node at `old_i` into the new frame under `parent`, without its children,
    /// and returns where it is and the kept indices of its children. Out of `keep` and `rows`,
    /// which recurse: a node is thousands of bytes, and a debug build keeps every copy of it in
    /// the frame.
    #[inline(never)]
    fn carry(&mut self, parent: Option<usize>, old_i: usize) -> (usize, Vec<usize>) {
        let mut node = self.old[old_i].take().expect("a kept node is taken once");
        let old_children = std::mem::take(&mut node.children);
        node.parent = parent;
        let at = self.out.len();
        self.out.push(node);
        (at, old_children)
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
            stretches: Default::default(),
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
