//! `NodeGraph`: moving nodes and pulling wires, as a person does it.

use crate::common;

use common::{key, rect};
use weft::{Cx, El, Runtime, SystemSettings, col};
use weft_kit::{GraphEdge, GraphNode, NodeGraph, NodeGraphModel};

struct Ui {
    graph: NodeGraphModel,
    changes: usize,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().key("root").child(
        NodeGraph::editable("g", &s.graph, |s: &mut Ui| &mut s.graph)
            .size(600.0, 300.0)
            .on_change(|s, _| s.changes += 1)
            .build(cx),
    )
}

fn app() -> Runtime<Ui> {
    let graph = NodeGraphModel::new(
        [
            GraphNode::new("a", "A", 20.0, 20.0).outputs(["x", "y"]),
            GraphNode::new("b", "B", 240.0, 20.0).inputs(["p", "q"]),
            GraphNode::new("c", "C", 420.0, 160.0).inputs(["r"]),
        ],
        [GraphEdge::new("a", 0, "b", 0)],
    );
    Runtime::new(Ui { graph, changes: 0 }, view, (640.0, 400.0), 1.0, false)
}

fn middle(rt: &mut Runtime<Ui>, id: &str) -> (f32, f32) {
    let r = rect(rt, id);
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

fn drag(rt: &mut Runtime<Ui>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_down(from.0, from.1);
    rt.pointer_move((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    rt.pointer_move(to.0, to.1);
    rt.pointer_up(to.0, to.1);
}

#[test]
fn a_held_node_and_its_sockets_are_under_the_pointer_in_the_same_frame() {
    let mut rt = app();
    let (node, socket) = (rect(&mut rt, "g:node:b"), rect(&mut rt, "g:in:b:0"));
    let grip = (node.x + 60.0, node.y + 12.0);
    rt.pointer_down(grip.0, grip.1);
    for (dx, dy) in [(10.0, 4.0), (37.0, 51.0), (-25.0, 90.0)] {
        rt.pointer_move(grip.0 + dx, grip.1 + dy);
        rt.frame();
        for (key, was) in [("g:node:b", node), ("g:in:b:0", socket)] {
            let now = rt.rect_of(key).unwrap();
            assert_eq!((now.x, now.y), (was.x + dx, was.y + dy), "{key}");
        }
    }
    assert_eq!(rt.state().changes, 0, "not told until it is let go");
    rt.pointer_up(grip.0 - 25.0, grip.1 + 90.0);
    assert_eq!(rt.state().changes, 1);
    assert_eq!(rt.state().graph.selected.as_deref(), Some("b"));
    assert_eq!(rt.state().graph.nodes.last().unwrap().id, "b", "in front");

    // Not past the canvas.
    drag(&mut rt, (grip.0 - 25.0, grip.1 + 90.0), (2000.0, 2000.0));
    let (g, b) = (rect(&mut rt, "g"), rect(&mut rt, "g:node:b"));
    assert!(b.right() <= g.right() && b.bottom() <= g.bottom(), "{b:?}");
}

#[test]
fn a_wire_is_pulled_to_an_input_taken_to_another_and_dropped() {
    let mut rt = app();
    let wires = |rt: &Runtime<Ui>| rt.state().graph.edges.clone();
    let first = GraphEdge::new("a", 0, "b", 0);
    // Near the input is enough.
    let (from, to) = (middle(&mut rt, "g:out:a:1"), middle(&mut rt, "g:in:c:0"));
    drag(&mut rt, from, (to.0 - 12.0, to.1 + 9.0));
    let second = GraphEdge::new("a", 1, "c", 0);
    assert_eq!(wires(&rt), [first.clone(), second.clone()]);
    // A press on a wired input leaves the wire where it is.
    rt.pointer_down(to.0, to.1);
    rt.pointer_up(to.0, to.1);
    assert!(wires(&rt).contains(&second));
    assert_eq!(rt.state().changes, 1);
    // Onto an input that has a wire: that one gives way.
    let b0 = middle(&mut rt, "g:in:b:0");
    drag(&mut rt, to, b0);
    assert_eq!(wires(&rt), [GraphEdge::new("a", 1, "b", 0)]);
    // Let go over nothing, it is gone; from an input with no wire there is nothing to pull.
    drag(&mut rt, b0, (b0.0 - 40.0, b0.1 + 150.0));
    assert!(wires(&rt).is_empty());
    drag(&mut rt, b0, to);
    assert!(wires(&rt).is_empty());
    assert_eq!(rt.state().changes, 3);
}

#[test]
fn the_keyboard_and_the_empty_canvas_work_on_the_choice() {
    let mut rt = app();
    let (x, y) = middle(&mut rt, "g:node:c");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    assert_eq!(rt.state().graph.selected.as_deref(), Some("c"));
    key(&mut rt, "ArrowRight");
    let at = rt.state().graph.nodes.iter().find(|n| n.id == "c").unwrap();
    assert_eq!((at.pos.x, at.pos.y), (428.0, 160.0));
    let g = rect(&mut rt, "g");
    rt.pointer_down(g.x + 20.0, g.bottom() - 20.0);
    rt.pointer_up(g.x + 20.0, g.bottom() - 20.0);
    assert_eq!(rt.state().graph.selected, None);
}

#[test]
fn a_socket_is_level_with_its_name_at_every_text_size() {
    let mut rt = app();
    for scale in [1.0, 2.0] {
        rt.set_system(SystemSettings {
            text_scale: scale,
            ..SystemSettings::default()
        });
        rt.frame();
        let node = rect(&mut rt, "g:node:b");
        let (_, last) = middle(&mut rt, "g:in:b:1");
        // The last of two rows: half a row and the room under it from the node's edge.
        let below = node.bottom() - 1.5 - 6.0 - 9.0 * scale;
        assert!((last - below).abs() < 0.6, "at {scale}: {last} and {below}");
    }
}
