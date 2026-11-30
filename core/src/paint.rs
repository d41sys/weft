//! Turns placed nodes into a display list for the drawing crate.

use std::sync::Arc;

use weft_base::{BlendMode, Color, Edges, Point, Radii, Rect, Size, Transform};
use weft_gfx::{BorderKind, Cmd, DisplayList, Layer, Paint};

use crate::keep::Node;

/// What text is drawn in when an element names no colour, and what the window is cleared to.
fn ink(dark: bool) -> Color {
    if dark {
        Color::rgba8(242, 242, 247, 255)
    } else {
        Color::rgba8(28, 28, 30, 255)
    }
}

fn paper(dark: bool) -> Color {
    if dark {
        Color::rgba8(28, 28, 30, 255)
    } else {
        Color::WHITE
    }
}

/// The ring around the focused element when the focus came from the keyboard.
const RING_WIDTH: f32 = 2.0;
const RING_OFFSET: f32 = 2.0;

fn ring_color() -> Color {
    Color::rgba8(10, 132, 255, 255)
}

/// `ring` is the node to draw the focus ring around, if any.
pub(crate) fn display_list<S>(
    nodes: &[Node<S>],
    size: Size,
    scale: f32,
    dark: bool,
    ring: Option<usize>,
) -> DisplayList {
    let mut cmds = Vec::new();
    if !nodes.is_empty() {
        node(nodes, 0, dark, false, ring, &mut cmds);
    }
    DisplayList {
        cmds,
        clear: paper(dark),
        size,
        scale,
    }
}

/// The area everything the node draws can touch: its box, its shadow and its descendants.
fn visual_bounds<S>(nodes: &[Node<S>], i: usize) -> Rect {
    let n = &nodes[i];
    let mut r = n.rect;
    if let Some(s) = n.props.shadow {
        let reach = s.blur + s.spread.max(0.0);
        let sh = Rect::new(
            n.rect.x + s.offset.x - reach,
            n.rect.y + s.offset.y - reach,
            n.rect.w + 2.0 * reach,
            n.rect.h + 2.0 * reach,
        );
        r = r.union(&sh);
    }
    if !n.props.clip {
        for &c in &n.children {
            r = r.union(&visual_bounds(nodes, c));
        }
    }
    r
}

fn node<S>(
    nodes: &[Node<S>],
    i: usize,
    dark: bool,
    disabled: bool,
    ring: Option<usize>,
    cmds: &mut Vec<Cmd>,
) {
    let n = &nodes[i];
    let p = &n.props;
    let disabled = disabled || p.disabled;
    let rect = n.rect;
    let radii = Radii::all(p.radius).clamp_to(rect.size());
    let layer = p.opacity < 1.0;
    if layer {
        cmds.push(Cmd::PushLayer(Layer {
            id: i as u64 + 1,
            bounds: visual_bounds(nodes, i),
            radii: Radii::ZERO,
            opacity: p.opacity.clamp(0.0, 1.0),
            transform: Transform::IDENTITY,
            blend: BlendMode::Normal,
            filters: Vec::new(),
            backdrop: Vec::new(),
        }));
    }
    if let Some(s) = p.shadow {
        cmds.push(Cmd::Shadow {
            rect,
            radii,
            offset: s.offset,
            blur: s.blur,
            spread: s.spread,
            color: s.color,
            inset: false,
        });
    }
    let fill = if disabled {
        p.fill
    } else if n.pressed && p.pressed_fill.is_some() {
        p.pressed_fill
    } else if n.hovered && p.hover_fill.is_some() {
        p.hover_fill
    } else {
        p.fill
    };
    if let Some(color) = fill {
        cmds.push(Cmd::Rect {
            rect,
            radii,
            paint: Paint::Solid(color),
        });
    }
    if let Some((width, color)) = p.border
        && width > 0.0
    {
        cmds.push(Cmd::Border {
            rect,
            radii,
            widths: Edges::all(width),
            colors: Edges::all(color),
            kind: BorderKind::Solid,
        });
    }
    if p.clip {
        cmds.push(Cmd::PushClip { rect, radii });
    }
    if let Some(layout) = &n.text {
        let origin = Point::new(
            rect.x + n.border[3] + n.padding[3],
            rect.y + n.border[0] + n.padding[0],
        );
        let color = p.color.unwrap_or_else(|| ink(dark));
        cmds.push(Cmd::Text {
            origin,
            layout: Arc::clone(layout),
            colors: Arc::from([color]),
        });
    }
    for &c in &n.children {
        node(nodes, c, dark, disabled, ring, cmds);
    }
    if p.clip {
        cmds.push(Cmd::PopClip);
    }
    if ring == Some(i) {
        let reach = RING_OFFSET + RING_WIDTH;
        let outer = Rect::new(
            rect.x - reach,
            rect.y - reach,
            rect.w + 2.0 * reach,
            rect.h + 2.0 * reach,
        );
        cmds.push(Cmd::Border {
            rect: outer,
            radii: Radii::all(p.radius + reach).clamp_to(outer.size()),
            widths: Edges::all(RING_WIDTH),
            colors: Edges::all(p.focus_ring.unwrap_or_else(ring_color)),
            kind: BorderKind::Solid,
        });
    }
    if layer {
        cmds.push(Cmd::PopLayer);
    }
}
