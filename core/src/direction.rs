//! Which way a node is laid out and its text set: left to right or right to left.
//!
//! The direction of a node is its own `dir`, else the one of the node around it, else the
//! window's. `Ltr` and `Rtl` are what they say. `Auto` takes the direction of the first strong
//! letter of the text in the node, as HTML's `dir=auto` does, leaving out the text of fields (it
//! is the person's, and changes as they type) and of what has a direction of its own. A node
//! that nothing, window included, gave a direction is laid out left to right, and the
//! paragraphs of its text follow their own first letters.
//!
//! Layout works in the logical space of the direction, with the start on the left, and the
//! runtime mirrors a right-to-left box's children about its middle when it has the places:
//! a row, the alignment, the margins and the insets of the start and the end, a column's cross
//! axis, a grid's columns and an absolute element all follow from that one move.

use weft_base::Direction;
use weft_text::first_strong;

use crate::el::{Edges, Props};
use crate::field::Part;
use crate::keep::Node;

/// Left and right of `margin` as they are drawn for a box laid out in `rtl`: the start and end
/// of `margin_start` and `margin_end` put on their sides, the rest as given.
pub(crate) fn margin_of<S>(p: &Props<S>, rtl: bool) -> Edges {
    Edges {
        left: if rtl { p.margin_end } else { p.margin_start }.unwrap_or(p.margin.left),
        right: if rtl { p.margin_start } else { p.margin_end }.unwrap_or(p.margin.right),
        ..p.margin
    }
}

/// The padding at the start and at the end of a box laid out in `rtl`.
pub(crate) fn pad_of<S>(p: &Props<S>, rtl: bool) -> (f32, f32) {
    (
        p.pad_start
            .unwrap_or(if rtl { p.pad.right } else { p.pad.left }),
        p.pad_end
            .unwrap_or(if rtl { p.pad.left } else { p.pad.right }),
    )
}

/// The first strong direction of the text in the subtree of `i`, in the order it is read.
fn first_strong_in<S>(nodes: &[Node<S>], i: usize) -> Option<Direction> {
    let n = &nodes[i];
    if n.leaving || n.props.overlay.is_some() || n.field.is_some() || n.props.part == Part::Text {
        return None;
    }
    if let Some(t) = &n.props.text {
        return first_strong(t);
    }
    n.children
        .iter()
        .filter(|&&c| matches!(nodes[c].props.bidi, None | Some(Direction::Auto)))
        .find_map(|&c| first_strong_in(nodes, c))
}

/// Works out the direction of every node. A node whose direction, or whose margin, changed is
/// to be placed again. A parent comes before its children in `nodes`.
pub(crate) fn resolve<S>(nodes: &mut [Node<S>], window: Option<Direction>) {
    for i in 0..nodes.len() {
        // What a node says of itself, or what the window says of the top; else the node
        // around it has settled it, `Auto` and all: a box that took its direction from its
        // text gives that direction, and not the wish to take one, to what is in it.
        let own = match nodes[i].parent {
            Some(_) => nodes[i].props.bidi,
            None => nodes[i].props.bidi.or(window),
        };
        let (dir, rtl) = match (own, nodes[i].parent) {
            (Some(Direction::Auto), _) => (own, first_strong_in(nodes, i) == Some(Direction::Rtl)),
            (Some(d), _) => (own, d == Direction::Rtl),
            (None, Some(p)) => (nodes[p].dir, nodes[p].rtl),
            (None, None) => (None, false),
        };
        let margin = margin_of(&nodes[i].props, rtl);
        let n = &mut nodes[i];
        if n.dir != dir || n.rtl != rtl || n.margin != margin {
            n.relayout = true;
        }
        n.dir = dir;
        n.rtl = rtl;
        n.margin = margin;
    }
}
