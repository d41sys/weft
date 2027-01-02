//! Paths as elements: where the drawing goes in the box, how a trim moves, a clip by a path and
//! what it brackets, with no window.

use serde_json::Value;
use weft_core::motion::Motion;
use weft_core::{
    Cap, Color, Cx, El, Path, Point, Rect, Repeat, Runtime, Transition, col, el, path, text,
};
use weft_gfx::{Cmd, DisplayList, Paint, Seg};

struct S {
    done: bool,
}

fn ring(s: &S, _: &Cx) -> El<S> {
    let end = if s.done { 1.0 } else { 0.0 };
    col().pad(10.0).child(
        path(Path::circle(Point::new(50.0, 50.0), 40.0))
            .key("ring")
            .size(100.0, 100.0)
            .path_stroke(Color::new(0.1, 0.4, 0.9, 1.0), 8.0)
            .stroke_cap(Cap::Round)
            .trim(0.0, end)
            .animate(Motion::linear(1.0)),
    )
}

fn rt(view: fn(&S, &Cx) -> El<S>) -> Runtime<S> {
    Runtime::new(S { done: false }, view, (200.0, 200.0), 1.0, false)
}

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

fn trim_of(rt: &mut Runtime<S>) -> (f64, f64) {
    let tree = rt.tree();
    let n = find(&tree, "ring").expect("the ring");
    (
        n["trim_start"].as_f64().unwrap(),
        n["trim_end"].as_f64().unwrap(),
    )
}

fn paths(list: &DisplayList) -> Vec<&Cmd> {
    list.cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Path { .. }))
        .collect()
}

#[test]
fn a_trim_set_by_the_view_moves_to_it_over_the_motion_and_the_drawing_follows() {
    let mut rt = rt(ring);
    rt.advance(0.0);
    assert_eq!(trim_of(&mut rt), (0.0, 0.0));
    rt.update(|s, _| s.done = true);
    rt.advance(0.0);
    rt.advance(0.5);
    let (start, end) = trim_of(&mut rt);
    assert_eq!(start, 0.0);
    assert!(
        (end - 0.5).abs() < 0.02,
        "half way through a linear second: {end}"
    );
    // What is drawn is what the tree says.
    let list = rt.frame().clone();
    let drawn = paths(&list);
    assert_eq!(drawn.len(), 1);
    let Cmd::Path { stroke, .. } = drawn[0] else {
        unreachable!()
    };
    let trim = stroke
        .as_ref()
        .unwrap()
        .stroke
        .trim
        .expect("a trimmed line");
    assert!(
        (f64::from(trim.end) - end).abs() < 0.01,
        "{trim:?} vs {end}"
    );
    rt.advance(1.0);
    assert_eq!(trim_of(&mut rt), (0.0, 1.0));
    let list = rt.frame().clone();
    let Cmd::Path { stroke, .. } = paths(&list)[0] else {
        unreachable!()
    };
    assert!(
        stroke.as_ref().unwrap().stroke.trim.is_none(),
        "all of the line is drawn whole"
    );
}

#[test]
fn the_view_box_is_fitted_in_proportion_in_the_middle_of_the_box_and_the_width_scales() {
    fn view(_: &S, _: &Cx) -> El<S> {
        // A 10 by 10 drawing in a box of 100 by 50: it is 5 times as big, in the middle.
        el().pad(20.0).child(
            path(Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)))
                .view_box(Rect::new(0.0, 0.0, 10.0, 10.0))
                .size(100.0, 50.0)
                .path_stroke(Color::BLACK, 2.0)
                .path_fill(Color::new(1.0, 0.0, 0.0, 1.0)),
        )
    }
    let mut rt = rt(view);
    let list = rt.frame().clone();
    let Cmd::Path {
        transform,
        fill,
        stroke,
        ..
    } = paths(&list)[0]
    else {
        unreachable!()
    };
    assert_eq!(transform.m[0], 5.0);
    assert_eq!(transform.m[3], 5.0);
    // The box is at 20, 20; the drawing is 50 wide, in the middle of 100.
    assert_eq!((transform.m[4], transform.m[5]), (45.0, 20.0));
    assert_eq!(
        stroke.as_ref().unwrap().stroke.width,
        2.0,
        "in the units of the view box"
    );
    assert!(matches!(fill.as_ref().unwrap().paint, Paint::Solid(c) if c.r == 1.0));
}

#[test]
fn a_path_clip_brackets_what_the_element_draws_and_the_children_are_inside() {
    fn view(_: &S, _: &Cx) -> El<S> {
        col().pad(10.0).child(
            col()
                .key("card")
                .size(80.0, 80.0)
                .fill(Color::new(0.9, 0.9, 0.2, 1.0))
                .clip_path(Path::circle(Point::new(40.0, 40.0), 40.0))
                .child(text("inside")),
        )
    }
    let mut rt = rt(view);
    let list = rt.frame().clone();
    let at = |f: fn(&Cmd) -> bool| list.cmds.iter().position(f).expect("the command");
    let push = at(|c| matches!(c, Cmd::PushPathClip { .. }));
    let pop = at(|c| matches!(c, Cmd::PopPathClip));
    assert!(push < pop);
    let Cmd::PushPathClip { transform, .. } = &list.cmds[push] else {
        unreachable!()
    };
    assert_eq!(
        (transform.m[4], transform.m[5]),
        (10.0, 10.0),
        "from the element's corner"
    );
    let fill = at(|c| matches!(c, Cmd::Rect { .. }));
    assert!(push < fill && fill < pop, "the fill is cut by it");
    let glyphs = at(|c| matches!(c, Cmd::Text { .. }));
    assert!(push < glyphs && glyphs < pop, "so is the text");
}

#[test]
fn a_path_with_nothing_to_paint_draws_nothing_and_is_decoration_to_assistive_tools() {
    fn view(_: &S, _: &Cx) -> El<S> {
        col().child(path(Path::circle(Point::new(5.0, 5.0), 5.0)).key("dot"))
    }
    let mut rt = rt(view);
    let list = rt.frame().clone();
    assert!(paths(&list).is_empty());
    let tree = rt.tree();
    assert_eq!(find(&tree, "dot").unwrap()["decorative"], true);
}

#[test]
fn a_stretched_view_box_fills_each_axis_and_keeps_the_line_width_in_px() {
    fn view(_: &S, _: &Cx) -> El<S> {
        // A 10 by 10 drawing stretched over a box of 100 by 50: 10 times as wide, 5 as tall.
        el().pad(20.0).child(
            path(Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)))
                .view_box_stretched(Rect::new(0.0, 0.0, 10.0, 10.0))
                .size(100.0, 50.0)
                .path_stroke(Color::BLACK, 2.0),
        )
    }
    let mut rt = rt(view);
    let list = rt.frame().clone();
    let Cmd::Path {
        path,
        transform,
        stroke,
        ..
    } = paths(&list)[0]
    else {
        unreachable!()
    };
    // Stretched point by point (so not scaled by the transform, which would scale the line),
    // then moved to the box.
    assert_eq!(
        transform.m,
        [1.0, 0.0, 0.0, 1.0, 20.0, 20.0],
        "moved point by point"
    );
    assert_eq!(path.bounds(), Rect::new(0.0, 0.0, 100.0, 50.0));
    assert_eq!(stroke.as_ref().unwrap().stroke.width, 2.0, "in px");
}

#[test]
fn a_view_box_set_after_a_stretched_one_fits_in_proportion_again() {
    fn view(_: &S, _: &Cx) -> El<S> {
        el().child(
            path(Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)))
                .view_box_stretched(Rect::new(0.0, 0.0, 10.0, 10.0))
                .view_box(Rect::new(0.0, 0.0, 10.0, 10.0))
                .size(100.0, 50.0)
                .path_stroke(Color::BLACK, 2.0),
        )
    }
    let mut rt = rt(view);
    let list = rt.frame().clone();
    let Cmd::Path { transform, .. } = paths(&list)[0] else {
        unreachable!()
    };
    assert_eq!((transform.m[0], transform.m[3]), (5.0, 5.0));
}

fn drawn_in(s: &S, _: &Cx) -> El<S> {
    let mut c = col().pad(10.0);
    if s.done {
        c = c.child(
            path(Path::circle(Point::new(50.0, 50.0), 40.0))
                .key("ring")
                .size(100.0, 100.0)
                .path_stroke(Color::BLACK, 4.0)
                .enter(Transition::new(Motion::linear(1.0)).draw(0.0)),
        );
    }
    c
}

#[test]
fn a_path_that_enters_with_draw_is_drawn_from_its_start() {
    let mut rt = rt(drawn_in);
    rt.advance(0.0);
    rt.update(|s, _| s.done = true);
    rt.advance(0.0);
    rt.advance(0.5);
    let (start, end) = trim_of(&mut rt);
    assert_eq!(start, 0.0);
    assert!((end - 0.5).abs() < 0.02, "half drawn: {end}");
    rt.advance(1.0);
    assert_eq!(trim_of(&mut rt), (0.0, 1.0));
}

#[test]
fn under_reduced_motion_a_path_that_enters_with_draw_is_whole_at_once() {
    let mut rt = rt(drawn_in);
    rt.set_reduced_motion(true);
    rt.advance(0.0);
    rt.update(|s, _| s.done = true);
    rt.advance(0.0);
    assert_eq!(trim_of(&mut rt), (0.0, 1.0));
}

#[test]
fn a_stretched_path_rounds_its_corners_by_screen_px_however_far_it_is_stretched() {
    fn view(_: &S, _: &Cx) -> El<S> {
        // A step from (0, 0) right to (5, 0), down to (5, 10), right to (10, 10), stretched ten
        // times across and five times down; the corners are cut 4 px either side on screen.
        let mut step = Path::new();
        step.move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(5.0, 0.0))
            .line_to(Point::new(5.0, 10.0))
            .line_to(Point::new(10.0, 10.0));
        el().child(
            path(step)
                .view_box_stretched(Rect::new(0.0, 0.0, 10.0, 10.0))
                .path_round_corners(4.0)
                .size(100.0, 50.0)
                .path_stroke(Color::BLACK, 2.0),
        )
    }
    let mut rt = rt(view);
    let list = rt.frame().clone();
    let Cmd::Path { path, .. } = paths(&list)[0] else {
        unreachable!()
    };
    let segs = path.segments();
    let corners: Vec<(Point, Point)> = segs
        .windows(2)
        .filter_map(|w| match (&w[0], &w[1]) {
            (Seg::Line(a), Seg::Quad(_, b)) => Some((*a, *b)),
            _ => None,
        })
        .collect();
    assert_eq!(corners.len(), 2, "{segs:?}");
    // The first corner is at (50, 0): the cut starts 4 px before it and ends 4 px below it.
    assert_eq!(corners[0], (Point::new(46.0, 0.0), Point::new(50.0, 4.0)));
    assert_eq!(corners[1], (Point::new(50.0, 46.0), Point::new(54.0, 50.0)));
}

#[test]
fn reduced_motion_leaves_a_line_that_draws_itself_over_and_over_whole() {
    fn view(_: &S, _: &Cx) -> El<S> {
        col().child(
            path(Path::circle(Point::new(50.0, 50.0), 40.0))
                .key("ring")
                .size(100.0, 100.0)
                .path_stroke(Color::BLACK, 4.0)
                .enter(
                    Transition::new(Motion::linear(1.0).repeat(Repeat::Forever, true)).draw(0.0),
                ),
        )
    }
    let mut rt = rt(view);
    rt.frame();
    rt.advance(0.25);
    assert!(trim_of(&mut rt).1 < 0.5);
    rt.set_reduced_motion(true);
    rt.frame();
    assert_eq!(trim_of(&mut rt), (0.0, 1.0));
}

/// The segments of the one path `view` draws.
fn drawn_segments(view: fn(&S, &Cx) -> El<S>) -> Vec<Seg> {
    let mut rt = rt(view);
    let list = rt.frame().clone();
    let Cmd::Path { path, .. } = paths(&list)[0] else {
        unreachable!()
    };
    path.segments().to_vec()
}

#[test]
fn a_path_in_small_units_rounds_its_corners_by_screen_px() {
    let segs = drawn_segments(|_, _| {
        let mut corner = Path::new();
        corner
            .move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(1.0, 0.0))
            .line_to(Point::new(1.0, 1.0));
        el().child(
            path(corner)
                .view_box(Rect::new(0.0, 0.0, 1.0, 1.0))
                .path_round_corners(10.0)
                .size(200.0, 200.0)
                .path_stroke(Color::BLACK, 2.0),
        )
    });
    // 10 px of 200 are a twentieth of the path's one unit.
    let near = |a: Point, x: f32, y: f32| (a.x - x).abs() < 1e-4 && (a.y - y).abs() < 1e-4;
    assert!(
        segs.iter().any(|s| matches!(s, Seg::Quad(c, p)
            if near(*c, 1.0, 0.0) && near(*p, 1.0, 0.05))),
        "{segs:?}"
    );
}

#[test]
fn a_line_after_a_close_is_kept_when_corners_are_rounded() {
    let segs = drawn_segments(|_, _| {
        let mut p = Path::new();
        p.move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(40.0, 0.0))
            .line_to(Point::new(40.0, 40.0))
            .close()
            .line_to(Point::new(0.0, 80.0));
        el().child(
            path(p)
                .path_round_corners(4.0)
                .size(80.0, 80.0)
                .path_stroke(Color::BLACK, 2.0),
        )
    });
    assert!(
        matches!(segs[..], [.., Seg::Close, Seg::Line(p)] if p == Point::new(0.0, 80.0)),
        "{segs:?}"
    );
}
