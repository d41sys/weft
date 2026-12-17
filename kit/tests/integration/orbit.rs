//! OrbitDiagram: the spoke runs from the hub's rim to the picked node's rim under both, the
//! nodes sit evenly on their ring lines at one size, and a right-to-left box keeps the figure.

use weft::{Builtin, Color, ColorExt, Cx, Direction, El, Point, Rect, Runtime, Theme, col};
use weft_gfx::{Cmd, Paint, Seg};
use weft_kit::{OrbitDiagram, OrbitNode};

struct Ui {
    picked: usize,
    rtl: bool,
}

/// The inner ring's angles, then the outer ring's: three nodes each, 120 degrees apart.
const INNER: [f32; 3] = [270.0, 30.0, 150.0];
const OUTER: [f32; 3] = [330.0, 90.0, 210.0];

fn view(ui: &Ui, cx: &Cx) -> El<Ui> {
    let icons = [Builtin::Zap, Builtin::Compass, Builtin::Sun];
    let nodes = INNER
        .iter()
        .zip(icons)
        .map(|(&a, i)| OrbitNode::new("n", "d", i, 0, a))
        .chain(
            OUTER
                .iter()
                .zip(icons)
                .map(|(&a, i)| OrbitNode::new("n", "d", i, 1, a)),
        );
    let page = col()
        .pad(20.0)
        .child(OrbitDiagram::new("orbit", "hub", nodes, ui.picked).build(cx));
    if ui.rtl {
        page.dir(Direction::Rtl)
    } else {
        page
    }
}

fn centre(r: Rect) -> Point {
    Point::new(r.x + r.w * 0.5, r.y + r.h * 0.5)
}

fn dist(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The spoke's two ends on screen, and the index of its draw command.
fn spoke(rt: &mut Runtime<Ui>) -> (Point, Point, usize) {
    let mut layers = Vec::new();
    for (i, c) in rt.frame().cmds.iter().enumerate() {
        match c {
            Cmd::PushLayer(l) => {
                let to_screen = layers.last().map_or(l.transform, |o| l.transform.then(o));
                layers.push(to_screen);
            }
            Cmd::PopLayer => {
                layers.pop();
            }
            Cmd::Path {
                path,
                transform,
                stroke: Some(_),
                ..
            } => {
                if let [Seg::Move(a), Seg::Line(b)] = path.segments() {
                    let p = weft::Projective::from(*transform);
                    let to_screen = layers.last().map_or(p, |o| p.then(o));
                    return (
                        to_screen.apply(*a).expect("in front"),
                        to_screen.apply(*b).expect("in front"),
                        i,
                    );
                }
            }
            _ => {}
        }
    }
    panic!("the spoke is drawn");
}

/// The indices of the ring draw commands: stroked closed outlines of many segments.
fn rings(rt: &mut Runtime<Ui>) -> Vec<usize> {
    rt.frame()
        .cmds
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c {
            Cmd::Path {
                path,
                stroke: Some(_),
                ..
            } if path.segments().len() >= 16
                && matches!(path.segments().last(), Some(Seg::Close)) =>
            {
                Some(i)
            }
            _ => None,
        })
        .collect()
}

/// The index and colour of the first fill command that paints exactly `r`.
fn fill_of(rt: &mut Runtime<Ui>, r: Rect) -> (usize, Color) {
    rt.frame()
        .cmds
        .iter()
        .enumerate()
        .find_map(|(i, c)| match c {
            Cmd::Rect {
                rect,
                paint: Paint::Solid(col),
                ..
            } if (rect.x - r.x).abs() < 0.01
                && (rect.y - r.y).abs() < 0.01
                && (rect.w - r.w).abs() < 0.01 =>
            {
                Some((i, *col))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("a fill paints {r:?}"))
}

fn runtime(picked: usize, rtl: bool, theme: Theme) -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui { picked, rtl }, view, (420.0, 520.0), 1.0, false);
    rt.set_direction(Direction::Ltr);
    rt.set_theme(theme);
    rt.advance(2.0);
    rt.frame();
    rt
}

/// Each node's centre as an offset from the hub's centre.
fn offsets(rt: &mut Runtime<Ui>) -> Vec<Point> {
    let hub = centre(rt.rect_of("orbit-hub").expect("the hub"));
    (0..6)
        .map(|i| {
            let c = centre(rt.rect_of(&format!("orbit-node-{i}")).expect("a node"));
            Point::new(c.x - hub.x, c.y - hub.y)
        })
        .collect()
}

#[test]
fn the_spoke_runs_rim_to_rim_under_the_hub_and_the_node() {
    for theme in [Theme::light(), Theme::dark()] {
        for picked in [0, 4] {
            let mut rt = runtime(picked, false, theme.clone());
            let hub = rt.rect_of("orbit-hub").expect("the hub");
            let node = rt
                .rect_of(&format!("orbit-node-{picked}"))
                .expect("the picked node");
            let (from, to, at) = spoke(&mut rt);
            assert!(
                (dist(from, centre(hub)) - hub.w * 0.5).abs() < 0.05,
                "the spoke starts on the hub's rim: {from:?} vs {hub:?}"
            );
            assert!(
                (dist(to, centre(node)) - node.w * 0.5).abs() < 0.05,
                "the spoke ends on the node's rim: {to:?} vs {node:?}"
            );
            let (hc, nc) = (centre(hub), centre(node));
            let (ax, ay) = (nc.x - hc.x, nc.y - hc.y);
            for (end, name) in [(from, "start"), (to, "end")] {
                let (bx, by) = (end.x - hc.x, end.y - hc.y);
                assert!(
                    (ax * by - ay * bx).abs() / ax.hypot(ay) < 0.05,
                    "the spoke's {name} is on the line between the centres: {end:?}"
                );
                let along = (ax * bx + ay * by) / (ax * ax + ay * ay);
                assert!(
                    along > 0.0 && along < 1.0,
                    "the spoke's {name} lies between the centres: {along}"
                );
            }
            let ring_at = rings(&mut rt);
            assert_eq!(ring_at.len(), 2, "both rings are drawn");
            let (hub_at, hub_fill) = fill_of(&mut rt, hub);
            let (node_at, node_fill) = fill_of(&mut rt, node);
            assert!(
                ring_at.iter().all(|&r| r < at) && at < hub_at && at < node_at,
                "the spoke is drawn over the rings and under the hub and the node"
            );
            assert_eq!(hub_fill.a, 1.0, "the hub hides what is under it");
            assert!(
                node_fill.contrast(theme.colors.on_accent) >= 4.5,
                "the picked node's icon reads on its fill"
            );
        }
    }
}

#[test]
fn nodes_are_one_size_and_evenly_spaced_on_their_ring_lines() {
    let mut rt = runtime(0, false, Theme::light());
    let size = rt.rect_of("orbit-node-0").expect("a node");
    for i in 0..6 {
        let r = rt.rect_of(&format!("orbit-node-{i}")).expect("a node");
        assert!(
            (r.w - size.w).abs() < 0.01 && (r.h - size.h).abs() < 0.01 && (r.w - r.h).abs() < 0.01,
            "node {i} is the size of the others: {r:?}"
        );
    }
    let off = offsets(&mut rt);
    for (ring, angles) in [(0..3, INNER), (3..6, OUTER)] {
        let pts = &off[ring];
        let radius = pts[0].x.hypot(pts[0].y);
        for (p, want) in pts.iter().zip(angles) {
            assert!(
                (p.x.hypot(p.y) - radius).abs() < 0.05,
                "each node's centre is on its ring line: {p:?}"
            );
            let got = p.y.atan2(p.x).to_degrees().rem_euclid(360.0);
            assert!((got - want).abs() < 0.05, "a node sits at {want}: {got}");
        }
        let mut a: Vec<f32> = pts
            .iter()
            .map(|p| p.y.atan2(p.x).to_degrees().rem_euclid(360.0))
            .collect();
        a.sort_by(f32::total_cmp);
        let gaps = [a[1] - a[0], a[2] - a[1], 360.0 - a[2] + a[0]];
        assert!(
            gaps.iter().all(|g| (g - 120.0).abs() < 0.05),
            "the nodes are evenly spaced: {gaps:?}"
        );
    }
}

#[test]
fn a_right_to_left_box_keeps_the_nodes_on_the_rings() {
    let mut ltr = runtime(4, false, Theme::light());
    let mut rtl = runtime(4, true, Theme::light());
    let (a, b) = (offsets(&mut ltr), offsets(&mut rtl));
    for (p, q) in a.iter().zip(&b) {
        assert!(
            dist(*p, *q) < 0.05,
            "a node keeps its place round the hub: {p:?} vs {q:?}"
        );
    }
    let hub = rtl.rect_of("orbit-hub").expect("the hub");
    let node = rtl.rect_of("orbit-node-4").expect("the picked node");
    let (from, to, _) = spoke(&mut rtl);
    assert!(
        (dist(from, centre(hub)) - hub.w * 0.5).abs() < 0.05
            && (dist(to, centre(node)) - node.w * 0.5).abs() < 0.05,
        "the spoke still runs rim to rim: {from:?} {to:?}"
    );
}
