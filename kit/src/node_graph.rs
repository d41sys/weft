//! [`NodeGraph`]: nodes with named sockets and the wires between them; with a
//! [`NodeGraphModel`], nodes to move with their wires following and wires to pull from socket
//! to socket.

use std::rc::Rc;

use weft::{
    Act, Align, Cap, Cursor, Cx, DragEvent, DragPhase, El, Family, Key, KeyEvent, Path, Point,
    Rect, Role, Theme, col, el, path, row, text,
};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{Action, Handler, Press, Pressing, mark_border, pressable, scaled, tone_tint};
use crate::status_indicator::{StatusIndicator, StatusSize};

/// One node box inside a [`NodeGraph`].
#[derive(Clone, Debug, PartialEq)]
pub struct GraphNode {
    /// Stable node identifier.
    pub id: String,
    /// Node header title.
    pub title: String,
    /// Optional detail line inside the node body.
    pub subtitle: Option<String>,
    /// Top-left `(x, y)` coordinates in canvas px.
    pub pos: Point,
    /// Semantic header accent tone.
    pub tone: Tone,
    /// Input port labels shown on the left edge.
    pub inputs: Vec<String>,
    /// Output port labels shown on the right edge.
    pub outputs: Vec<String>,
}

impl GraphNode {
    /// Creates a graph node at `(x, y)`.
    pub fn new(id: impl Into<String>, title: impl Into<String>, x: f32, y: f32) -> GraphNode {
        GraphNode {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            pos: Point::new(x, y),
            tone: Tone::Accent,
            inputs: Vec::new(),
            outputs: Vec::new(),
        }
    }

    /// Sets an optional detail line inside the node.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// Sets the semantic header tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Adds input socket labels on the left edge.
    pub fn inputs(mut self, names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.inputs = names.into_iter().map(Into::into).collect();
        self
    }

    /// Adds output socket labels on the right edge.
    pub fn outputs(mut self, names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.outputs = names.into_iter().map(Into::into).collect();
        self
    }
}

/// Directed wire connecting an output socket of `from` to an input socket of `to`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphEdge {
    /// Source node ID.
    pub from_node: String,
    /// Output port index on `from_node`.
    pub from_port: usize,
    /// Target node ID.
    pub to_node: String,
    /// Input port index on `to_node`.
    pub to_port: usize,
}

impl GraphEdge {
    /// Creates a directed wire between two node ports.
    pub fn new(
        from_node: impl Into<String>,
        from_port: usize,
        to_node: impl Into<String>,
        to_port: usize,
    ) -> GraphEdge {
        GraphEdge {
            from_node: from_node.into(),
            from_port,
            to_node: to_node.into(),
            to_port,
        }
    }
}

/// How wide a node is, px.
const NODE_W: f32 = 148.0;
/// The line round a node.
const LINE: f32 = 1.5;
/// The line under its header.
const RULE: f32 = 1.0;
/// The room above and below what is under a node's header.
const PAD_Y: f32 = 6.0;
/// The room between two sockets' rows.
const ROW_GAP: f32 = 4.0;
/// How near an input a wire held by its end takes hold of it, px.
const REACH: f32 = 22.0;
/// The side of the box round a socket that takes the pointer.
const GRIP: f32 = 20.0;

/// The heights of a node's parts, which grow with the theme's text.
#[derive(Clone, Copy)]
struct Sizes {
    header: f32,
    row: f32,
}

impl Sizes {
    fn of(t: &Theme) -> Sizes {
        Sizes {
            header: scaled(t, 26.0),
            row: scaled(t, 18.0),
        }
    }

    /// How tall a node is whose detail line takes one line.
    fn height(self, node: &GraphNode) -> f32 {
        let rows = node.inputs.len().max(node.outputs.len()) + usize::from(node.subtitle.is_some());
        LINE * 2.0
            + RULE
            + self.header
            + PAD_Y * 2.0
            + rows as f32 * self.row
            + rows.saturating_sub(1) as f32 * ROW_GAP
    }

    /// The middle of a socket: on the node's edge, level with its name.
    fn socket(self, node: &GraphNode, is_output: bool, index: usize) -> Point {
        let x = if is_output { NODE_W } else { 0.0 };
        let y = LINE
            + RULE
            + self.header
            + PAD_Y
            + self.row * 0.5
            + index as f32 * (self.row + ROW_GAP);
        Point::new(node.pos.x + x, node.pos.y + y)
    }
}

/// Adds a smooth wire from `a` to `b`, level where it meets each.
fn add_wire(p: &mut Path, a: Point, b: Point) {
    let dx = ((b.x - a.x).abs() * 0.5).max(32.0);
    p.move_to(a)
        .cubic_to(Point::new(a.x + dx, a.y), Point::new(b.x - dx, b.y), b);
}

/// What the pointer holds.
#[derive(Clone, Debug, PartialEq)]
enum Held {
    /// The last node, which started here.
    Node { start: Point, moved: bool },
    /// The end of a wire from an output.
    Wire {
        from: (String, usize),
        end: Point,
        /// The input it would join.
        over: Option<(String, usize)>,
        /// The wire it was, when it was pulled off an input.
        was: Option<GraphEdge>,
    },
}

/// The nodes and wires of an editable [`NodeGraph`] and what a person does to them. Keep one in
/// the state and give the graph a function to it ([`NodeGraph::editable`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeGraphModel {
    /// The nodes, in the order they are drawn: a node that is moved comes to the front.
    pub nodes: Vec<GraphNode>,
    /// The wires.
    pub edges: Vec<GraphEdge>,
    /// The id of the chosen node.
    pub selected: Option<String>,
    held: Option<Held>,
}

impl NodeGraphModel {
    /// A graph of `nodes` and `edges`, none chosen.
    pub fn new(
        nodes: impl IntoIterator<Item = GraphNode>,
        edges: impl IntoIterator<Item = GraphEdge>,
    ) -> NodeGraphModel {
        NodeGraphModel {
            nodes: nodes.into_iter().collect(),
            edges: edges.into_iter().collect(),
            ..NodeGraphModel::default()
        }
    }

    /// Joins an output to an input, which gives up the wire it had. A node is not joined to
    /// itself. Returns true when that changed the wires.
    pub fn connect(&mut self, edge: GraphEdge) -> bool {
        if edge.from_node == edge.to_node || self.edges.contains(&edge) {
            return false;
        }
        self.edges
            .retain(|e| (&e.to_node, e.to_port) != (&edge.to_node, edge.to_port));
        self.edges.push(edge);
        true
    }

    /// A drag on node `id`: it is chosen, comes to the front and moves with the pointer, inside
    /// a canvas of `canvas` px. Returns true when it ended having moved.
    fn drag_node(&mut self, id: &str, ev: DragEvent, canvas: (f32, f32)) -> bool {
        match ev.phase {
            DragPhase::Start => {
                if let Some(i) = self.nodes.iter().position(|n| n.id == id) {
                    self.held = Some(Held::Node {
                        start: self.nodes[i].pos,
                        moved: false,
                    });
                }
                false
            }
            DragPhase::Move => {
                let Some(Held::Node { start, moved }) = &mut self.held else {
                    return false;
                };
                let Some(i) = self.nodes.iter().position(|n| n.id == id) else {
                    return false;
                };
                let to = Point::new(
                    (start.x + ev.dx).clamp(0.0, (canvas.0 - ev.size.w).max(0.0)),
                    (start.y + ev.dy).clamp(0.0, (canvas.1 - ev.size.h).max(0.0)),
                );
                if !*moved && to != *start {
                    *moved = true;
                    self.selected = Some(id.to_string());
                    let node = self.nodes.remove(i);
                    self.nodes.push(node);
                }
                // By id: the app may have added or removed nodes under the drag.
                if *moved && let Some(node) = self.nodes.iter_mut().rev().find(|n| n.id == id) {
                    node.pos = to;
                }
                false
            }
            DragPhase::End => matches!(self.held.take(), Some(Held::Node { moved: true, .. })),
        }
    }

    /// A drag on a socket: from an output it pulls a new wire, from an input the one that is
    /// there; let go on an input it joins it, anywhere else it is gone. Returns true when it
    /// ended and the wires are not what they were.
    fn drag_socket(
        &mut self,
        node: &str,
        is_output: bool,
        port: usize,
        ev: DragEvent,
        sizes: Sizes,
    ) -> bool {
        if ev.phase == DragPhase::Start {
            let (from, was) = if is_output {
                ((node.to_string(), port), None)
            } else {
                let into = |e: &GraphEdge| e.to_node == node && e.to_port == port;
                let Some(i) = self.edges.iter().position(into) else {
                    return false;
                };
                let edge = self.edges.remove(i);
                ((edge.from_node.clone(), edge.from_port), Some(edge))
            };
            self.held = Some(Held::Wire {
                from,
                end: Point::ZERO,
                over: None,
                was,
            });
        }
        if ev.phase == DragPhase::End {
            let Some(Held::Wire {
                from, over, was, ..
            }) = self.held.take()
            else {
                return false;
            };
            let now = over.map(|(to, port)| GraphEdge::new(from.0, from.1, to, port));
            let changed = now != was;
            let joined = now.is_some_and(|e| self.connect(e));
            return changed && (joined || was.is_some());
        }
        let Some(n) = self.nodes.iter().find(|n| n.id == node) else {
            return false;
        };
        let at = sizes.socket(n, is_output, port);
        let pointer = Point::new(at.x + ev.at.x - GRIP * 0.5, at.y + ev.at.y - GRIP * 0.5);
        if let Some(Held::Wire {
            from, end, over, ..
        }) = &mut self.held
        {
            let near = |p: Point| (p.x - pointer.x).hypot(p.y - pointer.y);
            let input = self
                .nodes
                .iter()
                .filter(|n| n.id != from.0)
                .flat_map(|n| {
                    (0..n.inputs.len()).map(move |i| (sizes.socket(n, false, i), &n.id, i))
                })
                .filter(|(p, ..)| near(*p) <= REACH)
                .min_by(|a, b| near(a.0).total_cmp(&near(b.0)));
            *end = input.map_or(pointer, |(p, ..)| p);
            *over = input.map(|(_, id, i)| (id.clone(), i));
        }
        false
    }
}

/// Where a [`NodeGraph`] finds its model in the state.
type ModelAt<S> = fn(&mut S) -> &mut NodeGraphModel;

/// Nodes with named sockets on a canvas and the wires between them.
///
/// [`NodeGraph::new`] only shows a graph, and tells when a node is pressed. One made with
/// [`NodeGraph::editable`] is worked on: a press chooses a node (a press on the canvas or Escape
/// none), a drag moves it with its wires following, and so do the arrows. A wire is pulled from
/// an output to an input, which it takes hold of when it is near; pulled off an input it can be
/// taken to another one, or let go to be gone. The pulling of wires is for the pointer alone:
/// offer [`NodeGraphModel::connect`] by another way for the keyboard.
pub struct NodeGraph<S> {
    key: Key,
    nodes: Vec<GraphNode>,
    edges: Vec<GraphEdge>,
    selected: Option<String>,
    held: Option<Held>,
    model: Option<ModelAt<S>>,
    width: f32,
    height: f32,
    on_select: Option<Handler<S, String>>,
    on_change: Option<Action<S>>,
}

impl<S: 'static> NodeGraph<S> {
    /// A graph of `nodes` and `edges` that is only looked at.
    pub fn new(
        key: impl Into<Key>,
        nodes: impl IntoIterator<Item = GraphNode>,
        edges: impl IntoIterator<Item = GraphEdge>,
    ) -> NodeGraph<S> {
        NodeGraph {
            key: key.into(),
            nodes: nodes.into_iter().collect(),
            edges: edges.into_iter().collect(),
            selected: None,
            held: None,
            model: None,
            width: 560.0,
            height: 220.0,
            on_select: None,
            on_change: None,
        }
    }

    /// The graph of `model`, which `get` finds in the state, to be worked on.
    pub fn editable(
        key: impl Into<Key>,
        model: &NodeGraphModel,
        get: fn(&mut S) -> &mut NodeGraphModel,
    ) -> NodeGraph<S> {
        let mut graph = NodeGraph::new(key, model.nodes.clone(), model.edges.clone());
        graph.selected.clone_from(&model.selected);
        graph.held.clone_from(&model.held);
        graph.model = Some(get);
        graph
    }

    /// The id of the chosen node of a graph that is only looked at; an editable one has it in
    /// its model.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// Sets the canvas viewport dimensions in logical px.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.max(260.0);
        self.height = height.max(140.0);
        self
    }

    /// Called with the id of a pressed node.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Runs when a person changed the model: a move ended, a wire was joined or taken off, or
    /// another node was chosen.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the graph.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let sizes = Sizes::of(t);
        let (w, h) = (self.width, self.height);
        let layer = |p: Path| {
            path(p)
                .view_box(Rect::new(0.0, 0.0, w, h))
                .size(w, h)
                .absolute()
                .left(0.0)
                .top(0.0)
                .ignore_pointer()
        };
        let tell = |s: &mut S, a: &mut Act, f: &Option<Action<S>>| {
            if let Some(f) = f {
                f(s, a);
            }
        };

        let mut grid = Path::new();
        let step = 24.0;
        for i in 1..(w / step).ceil() as usize {
            let x = i as f32 * step;
            grid.move_to(Point::new(x, 0.0)).line_to(Point::new(x, h));
        }
        for i in 1..(h / step).ceil() as usize {
            let y = i as f32 * step;
            grid.move_to(Point::new(0.0, y)).line_to(Point::new(w, y));
        }

        let find = |id: &str| self.nodes.iter().find(|n| n.id == id);
        let mut wires = Path::new();
        for edge in &self.edges {
            if let (Some(from), Some(to)) = (find(&edge.from_node), find(&edge.to_node)) {
                add_wire(
                    &mut wires,
                    sizes.socket(from, true, edge.from_port),
                    sizes.socket(to, false, edge.to_port),
                );
            }
        }
        let wire = |p: Path| layer(p).path_stroke(c.accent, 2.0).stroke_cap(Cap::Round);

        let mut canvas = card_frame(
            t,
            CardStyle::Sunken,
            el().key(self.key.clone())
                .role(Role::Region)
                .label("Node graph")
                .size(w, h)
                .shrink(0.0)
                .clip()
                .child(layer(grid).path_stroke(c.line.with_alpha(0.45), 1.0))
                .child(wire(wires)),
        );
        if let Some(get) = self.model {
            let changed = self.on_change.clone();
            canvas = canvas.on_press_with(move |s, a| {
                if get(s).selected.take().is_some() {
                    tell(s, a, &changed);
                }
            });
        }

        for node in &self.nodes {
            let chosen = self.selected.as_deref() == Some(node.id.as_str());
            let mut card = self.card(node, chosen, sizes, cx);
            if let Some(cb) = &self.on_select {
                let (cb, id) = (Rc::clone(cb), node.id.clone());
                card = card.on_press_with(move |s, a| cb(s, a, id.clone()));
            }
            card = pressable(t, card, false);
            if let Some(get) = self.model {
                card = self.movable(card, node, sizes, get);
            }
            canvas = canvas.child(card);

            let sockets = (0..node.inputs.len())
                .map(|i| (false, i))
                .chain((0..node.outputs.len()).map(|i| (true, i)));
            for (is_output, i) in sockets {
                let at = sizes.socket(node, is_output, i);
                let aimed = matches!(&self.held, Some(Held::Wire { over: Some((id, port)), .. })
                    if !is_output && *id == node.id && *port == i);
                let dot = el().size(8.0, 8.0).radius(t.radii.pill);
                let mut socket = el()
                    .key(format!(
                        "{k}:{}:{}:{i}",
                        if is_output { "out" } else { "in" },
                        node.id
                    ))
                    .absolute()
                    .left(at.x - GRIP * 0.5)
                    .top(at.y - GRIP * 0.5)
                    .size(GRIP, GRIP)
                    .radius(t.radii.pill)
                    .center()
                    .a11y_hidden(true)
                    .child(if is_output {
                        dot.fill(c.accent)
                    } else {
                        dot.fill(if aimed { c.accent } else { c.raised })
                            .border(1.5, c.accent)
                    });
                if aimed {
                    socket = socket.fill(c.accent.with_alpha(0.16));
                }
                // An input has something to pull only when a wire is in it.
                let live = is_output
                    || (self.edges.iter()).any(|e| e.to_node == node.id && e.to_port == i)
                    || matches!(&self.held, Some(Held::Wire { was: Some(e), .. })
                        if e.to_node == node.id && e.to_port == i);
                if let Some(get) = self.model.filter(|_| live) {
                    let (id, changed) = (node.id.clone(), self.on_change.clone());
                    socket = socket
                        .cursor(Cursor::Crosshair)
                        .hover_fill(c.accent.with_alpha(0.16))
                        .on_drag_with(move |s, a, ev| {
                            if get(s).drag_socket(&id, is_output, i, ev, sizes) {
                                tell(s, a, &changed);
                            }
                        });
                }
                canvas = canvas.child(socket);
            }
        }

        // The wire that is pulled, over everything.
        if let Some(Held::Wire { from, end, .. }) = &self.held
            && let Some(node) = find(&from.0)
        {
            let mut held = Path::new();
            add_wire(&mut held, sizes.socket(node, true, from.1), *end);
            canvas = canvas.child(wire(held));
        }
        canvas
    }

    /// A node: its header, its sockets' names and its detail line.
    fn card(&self, node: &GraphNode, chosen: bool, sizes: Sizes, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let header = row()
            .w_full()
            .h(sizes.header)
            .pad_xy(10.0, 0.0)
            .gap(6.0)
            .align(Align::Center)
            .fill(tone_tint(t, node.tone))
            .child(
                StatusIndicator::tone(node.tone)
                    .dot_only()
                    .size(StatusSize::Small)
                    .build(cx)
                    .a11y_hidden(true),
            )
            .child(
                text(node.title.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .wrap(false),
            );
        let mut body = col().w_full().pad_xy(10.0, PAD_Y).gap(ROW_GAP);
        let name = |names: &[String], i: usize| {
            text(names.get(i).cloned().unwrap_or_default())
                .family(Family::Mono)
                .font_size(t.text.xs.size)
        };
        for i in 0..node.inputs.len().max(node.outputs.len()) {
            body = body.child(
                row()
                    .w_full()
                    .h(sizes.row)
                    .align(Align::Center)
                    .child(name(&node.inputs, i).color(c.text_muted).grow(1.0))
                    .child(name(&node.outputs, i).color(c.text_body)),
            );
        }
        if let Some(sub) = &node.subtitle {
            body = body.child(
                text(sub.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        }
        // Not animated here: its place is the pointer's while it is held, and its wires are drawn to
        // where it is.
        let mut card = col()
            .key(format!("{}:node:{}", self.key.as_str(), node.id))
            .role(Role::Button)
            .label(node.title.clone())
            .selected(chosen)
            .absolute()
            .left(node.pos.x)
            .top(node.pos.y)
            .w(NODE_W)
            .fill(c.raised)
            // As wide chosen or not, so nothing in it moves.
            .border(LINE, if chosen { c.accent } else { c.line_strong })
            .radius(t.radii.small)
            .clip()
            .child(header)
            .child(Divider::horizontal().build(cx))
            .child(body);
        if !chosen {
            card = card.hover_border(mark_border(t));
        }
        // One that can be moved goes with the pointer instead.
        if self.model.is_none() {
            card = card.press(t, Press::Card);
        }
        card
    }

    /// `card` of an editable graph: chosen by a press, moved by a drag and the arrows.
    fn movable(&self, card: El<S>, node: &GraphNode, sizes: Sizes, get: ModelAt<S>) -> El<S> {
        /// How far an arrow moves a node, px.
        const STEP: f32 = 8.0;
        // Inside the canvas's line of 1 px.
        let canvas = (self.width - 2.0, self.height - 2.0);
        let height = sizes.height(node);
        let (id_drag, id_press, id_key) = (node.id.clone(), node.id.clone(), node.id.clone());
        let changed = |f: &Option<Action<S>>| {
            let f = f.clone();
            move |s: &mut S, a: &mut Act| {
                if let Some(f) = &f {
                    f(s, a);
                }
            }
        };
        let (dragged, pressed, keyed) = (
            changed(&self.on_change),
            changed(&self.on_change),
            changed(&self.on_change),
        );
        let select = self.on_select.clone();
        card.cursor(Cursor::Grab)
            .on_drag_with(move |s, a, ev| {
                if get(s).drag_node(&id_drag, ev, canvas) {
                    a.cancel_press();
                    dragged(s, a);
                }
            })
            .on_press_with(move |s, a| {
                let m = get(s);
                if m.selected.as_deref() != Some(id_press.as_str()) {
                    m.selected = Some(id_press.clone());
                    pressed(s, a);
                }
                if let Some(f) = &select {
                    f(s, a, id_press.clone());
                }
            })
            .on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let m = get(s);
                // The arrows move a node the way they point, whichever way the text runs.
                let (dx, dy) = match ev.key.as_str() {
                    "ArrowLeft" => (-STEP, 0.0),
                    "ArrowRight" => (STEP, 0.0),
                    "ArrowUp" => (0.0, -STEP),
                    "ArrowDown" => (0.0, STEP),
                    "Escape" if m.selected.is_some() => {
                        m.selected = None;
                        keyed(s, a);
                        return true;
                    }
                    _ => return false,
                };
                let Some(n) = m.nodes.iter_mut().find(|n| n.id == id_key) else {
                    return false;
                };
                n.pos.x = (n.pos.x + dx).clamp(0.0, (canvas.0 - NODE_W).max(0.0));
                n.pos.y = (n.pos.y + dy).clamp(0.0, (canvas.1 - height).max(0.0));
                m.selected = Some(id_key.clone());
                keyed(s, a);
                true
            })
    }
}
