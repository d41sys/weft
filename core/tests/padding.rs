//! Room inside a box, a different amount on each side (`pad_edges`), and the same amount
//! (`pad_xy`) as before.

use weft_core::{Cx, Edges, El, Runtime, col, el};

struct Boxes;

fn view(_: &Boxes, _: &Cx) -> El<Boxes> {
    col()
        .child(
            col()
                .key("sides")
                .w(56.0)
                .pad_edges(Edges {
                    top: 1.0,
                    right: 2.0,
                    bottom: 3.0,
                    left: 4.0,
                })
                .child(el().key("in").w(50.0).h(20.0)),
        )
        .child(
            col()
                .key("xy")
                .w(60.0)
                .pad_xy(5.0, 7.0)
                .child(el().key("xy-in").w(50.0).h(20.0)),
        )
}

#[test]
fn each_side_has_its_own_room() {
    let mut rt = Runtime::new(Boxes, view, (400.0, 400.0), 1.0, false);
    let outer = rt.rect_of("sides").unwrap();
    let inner = rt.rect_of("in").unwrap();
    assert_eq!(inner.x - outer.x, 4.0);
    assert_eq!(inner.y - outer.y, 1.0);
    assert_eq!(outer.w - inner.w - 4.0, 2.0);
    assert_eq!(outer.w, 56.0);
    assert_eq!(outer.h - inner.h - 1.0, 3.0);
}

#[test]
fn pad_xy_is_the_same_on_opposite_sides() {
    let mut rt = Runtime::new(Boxes, view, (400.0, 400.0), 1.0, false);
    let outer = rt.rect_of("xy").unwrap();
    let inner = rt.rect_of("xy-in").unwrap();
    assert_eq!((inner.x - outer.x, inner.y - outer.y), (5.0, 7.0));
    assert_eq!((outer.w - inner.w, outer.h - inner.h), (10.0, 14.0));
    assert_eq!(Edges::xy(5.0, 7.0).x(), 10.0);
    assert_eq!(Edges::xy(5.0, 7.0).y(), 14.0);
}
