//! `on_pointer_move_with`: the element hears where the pointer is in its own box, and in the
//! window through `Act::pointer`.

use weft_core::{Cx, El, Point, Runtime, col, el};

#[derive(Default)]
struct Track {
    seen: Vec<Point>,
    window: Vec<Option<Point>>,
    outer: u32,
}

fn view(_: &Track, _: &Cx) -> El<Track> {
    col()
        .size(300.0, 200.0)
        .pad(40.0)
        .on_pointer_move_with(|s: &mut Track, _, _| s.outer += 1)
        .child(
            el().key("pad")
                .size(100.0, 50.0)
                .on_pointer_move_with(|s: &mut Track, a, at| {
                    s.seen.push(at);
                    s.window.push(a.pointer());
                }),
        )
}

#[test]
fn the_point_is_in_the_elements_own_box_and_only_while_over_it() {
    let mut rt = Runtime::new(Track::default(), view, (300.0, 200.0), 1.0, false);
    rt.frame();
    let r = rt.rect_of("pad").expect("pad laid out");
    rt.pointer_move(r.x + 10.0, r.y + 5.0);
    rt.pointer_move(r.x + 30.0, r.y + 20.0);
    assert_eq!(
        rt.state().seen,
        vec![Point::new(10.0, 5.0), Point::new(30.0, 20.0)]
    );
    assert_eq!(
        rt.state().window,
        vec![
            Some(Point::new(r.x + 10.0, r.y + 5.0)),
            Some(Point::new(r.x + 30.0, r.y + 20.0))
        ]
    );
    // Off the pad but still on the column: the column hears it, the pad does not.
    rt.pointer_move(r.x + r.w + 20.0, r.y);
    assert_eq!(rt.state().seen.len(), 2);
    assert_eq!(rt.state().outer, 3);
}
