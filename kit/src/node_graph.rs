//! Visual [`NodeGraph`] pipeline canvas: renders positioned nodes with colored header bands,
//! input/output port sockets,
//! smooth GPU cubic-Bézier wires between ports, and node selection.

use std::rc::Rc;

use weft::{
    Act, Align, Cap, Cx, El, Family, Key, Path, Point, Rect, Role, col, el, path, row, text,
};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{Handler, Press, Pressing, pressable, quick, tone_tint};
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

const NODE_W: f32 = 148.0;
const HEADER_H: f32 = 26.0;
const PORT_STEP: f32 = 22.0;

fn port_anchor(node: &GraphNode, is_output: bool, index: usize) -> Point {
    let x = if is_output {
        node.pos.x + NODE_W
    } else {
        node.pos.x
    };
    let y = node.pos.y + HEADER_H + 14.0 + index as f32 * PORT_STEP;
    Point::new(x, y)
}

/// Samples a smooth horizontal S-curve wire from `a` to `b` into `path`.
fn add_wire(p: &mut Path, a: Point, b: Point) {
    let dx = ((b.x - a.x).abs() * 0.5).max(32.0);
    let c1 = Point::new(a.x + dx, a.y);
    let c2 = Point::new(b.x - dx, b.y);
    p.move_to(a);
    let steps = 24;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let uu = u * u;
        let tt = t * t;
        let x = uu * u * a.x + 3.0 * uu * t * c1.x + 3.0 * u * tt * c2.x + tt * t * b.x;
        let y = uu * u * a.y + 3.0 * uu * t * c1.y + 3.0 * u * tt * c2.y + tt * t * b.y;
        p.line_to(Point::new(x, y));
    }
}

/// Visual node-based pipeline canvas with GPU Bézier wires and selectable nodes.
pub struct NodeGraph<S> {
    key: Key,
    nodes: Vec<GraphNode>,
    edges: Vec<GraphEdge>,
    selected: Option<String>,
    width: f32,
    height: f32,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> NodeGraph<S> {
    /// Creates a node graph from `nodes` and `edges`.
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
            width: 560.0,
            height: 220.0,
            on_select: None,
        }
    }

    /// Highlights the selected node ID.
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

    /// Called with the clicked node ID.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the node graph element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let w = self.width;
        let h = self.height;
        let view = Rect::new(0.0, 0.0, w, h);

        // Subtle background grid
        let mut grid = Path::new();
        let step = 24.0;
        let mut gx = step;
        while gx < w {
            grid.move_to(Point::new(gx, 0.0));
            grid.line_to(Point::new(gx, h));
            gx += step;
        }
        let mut gy = step;
        while gy < h {
            grid.move_to(Point::new(0.0, gy));
            grid.line_to(Point::new(w, gy));
            gy += step;
        }

        // Smooth GPU Bézier wires
        let mut wires = Path::new();
        for edge in &self.edges {
            let from = self.nodes.iter().find(|n| n.id == edge.from_node);
            let to = self.nodes.iter().find(|n| n.id == edge.to_node);
            if let (Some(f), Some(to)) = (from, to) {
                add_wire(
                    &mut wires,
                    port_anchor(f, true, edge.from_port),
                    port_anchor(to, false, edge.to_port),
                );
            }
        }

        let mut canvas = card_frame(
            t,
            CardStyle::Sunken,
            el().key(self.key)
                .role(Role::Region)
                .label("Node graph")
                .size(w, h)
                .shrink(0.0)
                .clip()
                .child(
                    path(grid)
                        .view_box(view)
                        .path_stroke(c.line.with_alpha(0.45), 1.0)
                        .size(w, h)
                        .absolute()
                        .left(0.0)
                        .top(0.0),
                )
                .child(
                    path(wires)
                        .view_box(view)
                        .path_stroke(c.accent, 2.0)
                        .stroke_cap(Cap::Round)
                        .size(w, h)
                        .absolute()
                        .left(0.0)
                        .top(0.0),
                ),
        );

        for node in &self.nodes {
            let is_sel = self.selected.as_deref() == Some(node.id.as_str());
            let port_rows = node.inputs.len().max(node.outputs.len());

            let header = row()
                .w_full()
                .min_h(HEADER_H)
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

            let mut body = col().w_full().pad_xy(10.0, 6.0).gap(4.0);
            for i in 0..port_rows {
                let in_lbl = node.inputs.get(i).cloned().unwrap_or_default();
                let out_lbl = node.outputs.get(i).cloned().unwrap_or_default();
                body = body.child(
                    row()
                        .w_full()
                        .min_h(18.0)
                        .align(Align::Center)
                        .child(
                            text(in_lbl)
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted)
                                .grow(1.0),
                        )
                        .child(
                            text(out_lbl)
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_body),
                        ),
                );
            }
            if let Some(sub) = &node.subtitle {
                body = body.child(
                    text(sub.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );
            }

            let mut card = col()
                .key(format!("{key_str}:node:{}", node.id))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label(node.title.clone())
                .absolute()
                .left(node.pos.x)
                .top(node.pos.y)
                .w(NODE_W)
                .fill(c.raised)
                .border(
                    if is_sel { 1.5 } else { 1.0 },
                    if is_sel { c.accent } else { c.line_strong },
                )
                .radius(t.radii.small)
                .clip()
                .animate(quick(t))
                .child(header)
                .child(Divider::horizontal().build(cx))
                .child(body);

            if let Some(cb) = &self.on_select {
                let cb = Rc::clone(cb);
                let id = node.id.clone();
                card = card.on_press_with(move |s, a| cb(s, a, id.clone()));
            }
            canvas = canvas.child(pressable(t, card, false));

            // Socket pins on left/right node borders
            for i in 0..node.inputs.len() {
                let pt = port_anchor(node, false, i);
                canvas = canvas.child(
                    el().absolute()
                        .left(pt.x - 4.0)
                        .top(pt.y - 4.0)
                        .size(8.0, 8.0)
                        .radius(t.radii.pill)
                        .fill(c.raised)
                        .border(1.5, c.accent),
                );
            }
            for i in 0..node.outputs.len() {
                let pt = port_anchor(node, true, i);
                canvas = canvas.child(
                    el().absolute()
                        .left(pt.x - 4.0)
                        .top(pt.y - 4.0)
                        .size(8.0, 8.0)
                        .radius(t.radii.pill)
                        .fill(c.accent),
                );
            }
        }

        canvas
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_anchor_positions_inputs_and_outputs() {
        let n = GraphNode::new("n", "Shader", 20.0, 40.0)
            .inputs(["uv"])
            .outputs(["rgba"]);
        let inp = port_anchor(&n, false, 0);
        let out = port_anchor(&n, true, 0);
        assert_eq!(inp.x, 20.0);
        assert_eq!(out.x, 20.0 + NODE_W);
        assert_eq!(inp.y, out.y);
    }
}
