//! A focus ring reaches past its element, into the gap between it and its siblings: it is drawn
//! after them, so a sibling's fill (a hovered neighbour, a later half of a split button) does not
//! cover it, whatever the order or z-index of the siblings.

use weft_core::{Color, Cx, El, KeyEvent, Runtime, el, row};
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
