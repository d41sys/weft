//! A focus ring reaches past its element, into the gap between it and its siblings: it is drawn
//! after them, so a sibling's fill (a hovered neighbour, a later half of a split button) does not
//! cover it, whatever the order or z-index of the siblings.

use weft_core::{Color, Cx, El, KeyEvent, Runtime, col, el, row};
use weft_gfx::{Cmd, Paint};

const RING: Color = Color::new(0.9, 0.1, 0.1, 1.0);
const NEIGHBOUR: Color = Color::new(0.1, 0.6, 0.2, 1.0);

struct Pair;

fn view(_: &Pair, _: &Cx) -> El<Pair> {
    row()
        .pad(20.0)
        .gap(1.0)
        .child(
            el().key("a")
                .size(60.0, 30.0)
                .focusable()
                .focus_ring(RING)
                // Under its siblings, as a sliding selection is.
                .z_index(-1),
        )
        .child(el().key("b").size(60.0, 30.0).fill(NEIGHBOUR))
}

/// A list that fills its rounded, bordered box and scrolls.
fn boxed(_: &Pair, _: &Cx) -> El<Pair> {
    el().pad(20.0).child(
        col()
            .key("box")
            .size(100.0, 60.0)
            .border(1.0, NEIGHBOUR)
            .radius(8.0)
            .scroll_y()
            .children((0..4).map(|i| {
                el().key(format!("row{i}"))
                    .w_full()
                    .h(30.0)
                    .shrink(0.0)
                    .focusable()
                    .focus_ring(RING)
            })),
    )
}

#[test]
fn a_focus_ring_is_whole_in_a_box_that_clips() {
    let mut rt = Runtime::new(Pair, boxed, (300.0, 120.0), 1.0, false);
    rt.frame();
    for row in 0..4 {
        rt.key_down(&KeyEvent::new("Tab"));
        rt.advance(1.0);
        let (rect, radii) = rt
            .frame()
            .cmds
            .iter()
            .find_map(|c| match c {
                Cmd::Border {
                    rect,
                    radii,
                    colors,
                    ..
                } if colors.top == RING => Some((*rect, *radii)),
                _ => None,
            })
            .expect("the ring of the focused row");
        assert!(
            rect.x >= 21.0 && rect.y >= 21.0 && rect.right() <= 119.0 && rect.bottom() <= 79.0,
            "row {row}: the ring {rect:?} is cut off by its box"
        );
        if row == 0 {
            assert_eq!(radii.tl, 7.0, "the ring follows the corner of the box");
        }
    }
}

/// One box turned over, which is drawn in a layer of its own.
fn turned(_: &Pair, _: &Cx) -> El<Pair> {
    el().pad(20.0).child(
        el().key("a")
            .size(60.0, 30.0)
            .fill(NEIGHBOUR)
            .focusable()
            .focus_ring(RING)
            .rotate(180.0),
    )
}

#[test]
fn a_focus_ring_is_whole_around_an_element_that_is_turned() {
    let mut rt = Runtime::new(Pair, turned, (300.0, 120.0), 1.0, false);
    rt.frame();
    rt.key_down(&KeyEvent::new("Tab"));
    rt.advance(1.0);
    let cmds = &rt.frame().cmds;
    let layer = cmds
        .iter()
        .find_map(|c| match c {
            Cmd::PushLayer(l) => Some(l.bounds),
            _ => None,
        })
        .expect("the layer of the turned box");
    let ring = cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Border { rect, colors, .. } if colors.top == RING => Some(*rect),
            _ => None,
        })
        .expect("the ring of the focused element");
    assert_eq!(
        layer.union(&ring),
        layer,
        "the layer cuts the ring {ring:?} off"
    );
}

#[test]
fn a_focus_ring_is_drawn_over_the_siblings_of_its_element() {
    let mut rt = Runtime::new(Pair, view, (300.0, 100.0), 1.0, false);
    rt.frame();
    rt.key_down(&KeyEvent::new("Tab"));
    let cmds = &rt.frame().cmds;
    let neighbour = cmds
        .iter()
        .position(|c| matches!(c, Cmd::Rect { paint: Paint::Solid(c), .. } if *c == NEIGHBOUR))
        .expect("the neighbour's fill");
    let ring = cmds
        .iter()
        .position(|c| matches!(c, Cmd::Border { colors, .. } if colors.top == RING))
        .expect("the ring of the focused element");
    assert!(ring > neighbour, "the ring is drawn after the neighbour");
}
