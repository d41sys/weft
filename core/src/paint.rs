//! Turns placed nodes into a display list for the drawing crate.

use std::sync::Arc;

use weft_base::{BlendMode, Color, Edges, Point, Radii, Rect, Size, Transform};
use weft_gfx::{BorderKind, Cmd, DisplayList, Layer, Paint};

use crate::icon::{self, IconCache};
use crate::keep::Node;
use crate::rich;

/// What text is drawn in when an element names no colour, and what the window is cleared to.
fn ink(dark: bool) -> Color {
    if dark {
        Color::rgba8(242, 242, 247, 255)
    } else {
        Color::rgba8(28, 28, 30, 255)
    }
}

/// The colour of a text node's text.
pub(crate) fn text_color<S>(n: &Node<S>, dark: bool) -> Color {
    n.props.color.unwrap_or_else(|| ink(dark))
}

/// The fill the node's state asks for: its own, or the hover or pressed one.
pub(crate) fn fill_target<S>(n: &Node<S>, disabled: bool) -> Option<Color> {
    let p = &n.props;
    if disabled {
        p.fill
    } else if n.pressed && p.pressed_fill.is_some() {
        p.pressed_fill
    } else if n.hovered && p.hover_fill.is_some() {
        p.hover_fill
    } else {
        p.fill
    }
}

/// What a node looks like now: the values its state asks for, or, when they are moving, the
/// values they have got to.
struct Look {
    rect: Rect,
    xf: Transform,
    opacity: f32,
    radius: f32,
    fill: Option<Color>,
    border: Option<Color>,
    text: Color,
}

fn look<S>(n: &Node<S>, dark: bool, disabled: bool) -> Look {
    let (rect, xf) = n.shape();
    let p = &n.props;
    match &n.anim {
        Some(a) => Look {
            rect,
            xf,
            opacity: a.opacity(),
            radius: a.radius(),
            fill: a.fill(),
            border: a.border(),
            text: a.text().unwrap_or_else(|| text_color(n, dark)),
        },
        None => Look {
            rect,
            xf,
            opacity: p.opacity,
            radius: p.radius,
            fill: fill_target(n, disabled),
            border: p.border.map(|(_, c)| c),
            text: text_color(n, dark),
        },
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
/// Closer, around the pieces of a link, so that a ring does not cover the line next to it.
const FRAGMENT_RING_OFFSET: f32 = 1.0;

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
    icons: &mut IconCache,
) -> DisplayList {
    let mut cmds = Vec::new();
    if !nodes.is_empty() {
        node(nodes, 0, dark, false, ring, scale, icons, &mut cmds);
    }
    DisplayList {
        cmds,
        clear: paper(dark),
        size,
        scale,
    }
}

/// The area everything the node draws can touch, in its own space: its box, its shadow and
/// its descendants, each where its own transform puts it.
fn visual_bounds<S>(nodes: &[Node<S>], i: usize) -> Rect {
    let n = &nodes[i];
    let (rect, _) = n.shape();
    let mut r = rect;
    if let Some(s) = n.props.shadow {
        let reach = s.blur + s.spread.max(0.0);
        let sh = Rect::new(
            rect.x + s.offset.x - reach,
            rect.y + s.offset.y - reach,
            rect.w + 2.0 * reach,
            rect.h + 2.0 * reach,
        );
        r = r.union(&sh);
    }
    if !n.props.clip {
        for &c in &n.children {
            let b = visual_bounds(nodes, c);
            let (_, xf) = nodes[c].shape();
            r = r.union(&if xf.is_identity() { b } else { xf.map_rect(&b) });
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
    scale: f32,
    icons: &mut IconCache,
    cmds: &mut Vec<Cmd>,
) {
    let n = &nodes[i];
    let p = &n.props;
    let disabled = disabled || p.disabled;
    let look = look(n, dark, disabled);
    let rect = look.rect;
    let radii = Radii::all(look.radius).clamp_to(rect.size());
    let layer = look.opacity < 1.0 || !look.xf.is_identity();
    if layer {
        cmds.push(Cmd::PushLayer(Layer {
            id: i as u64 + 1,
            bounds: visual_bounds(nodes, i),
            radii: Radii::ZERO,
            opacity: look.opacity.clamp(0.0, 1.0),
            transform: look.xf,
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
    if let Some(color) = look.fill {
        cmds.push(Cmd::Rect {
            rect,
            radii,
            paint: Paint::Solid(color),
        });
    }
    if let (Some((width, _)), Some(color)) = (p.border, look.border)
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
    if let Some(paint) = &p.icon {
        let inner = Rect::new(
            rect.x + n.border[3] + n.padding[3],
            rect.y + n.border[0] + n.padding[0],
            rect.w - n.border[1] - n.border[3] - n.padding[1] - n.padding[3],
            rect.h - n.border[0] - n.border[2] - n.padding[0] - n.padding[2],
        );
        icon::draw(paint, inner, look.text, scale, icons, cmds);
    }
    rich::paint_under(n, cmds);
    if let Some(layout) = &n.text {
        let origin = Point::new(
            rect.x + n.border[3] + n.padding[3],
            rect.y + n.border[0] + n.padding[0],
        );
        let colors = match &p.para.spans {
            Some(spans) => rich::run_colors(spans, look.text),
            None => Arc::from([look.text]),
        };
        cmds.push(Cmd::Text {
            origin,
            layout: Arc::clone(layout),
            colors,
        });
        rich::paint_over(nodes, i, look.text, cmds);
    }
    for &c in &n.children {
        node(nodes, c, dark, disabled, ring, scale, icons, cmds);
    }
    if p.clip {
        cmds.push(Cmd::PopClip);
    }
    if ring == Some(i) {
        let color = p.focus_ring.unwrap_or_else(ring_color);
        let mut draw = |around: Rect, offset: f32, radius: f32| {
            let reach = offset + RING_WIDTH;
            let outer = Rect::new(
                around.x - reach,
                around.y - reach,
                around.w + 2.0 * reach,
                around.h + 2.0 * reach,
            );
            cmds.push(Cmd::Border {
                rect: outer,
                radii: Radii::all(radius + reach).clamp_to(outer.size()),
                widths: Edges::all(RING_WIDTH),
                colors: Edges::all(color),
                kind: BorderKind::Solid,
            });
        };
        if n.frags.is_empty() {
            draw(rect, RING_OFFSET, look.radius);
        } else {
            // A link that wraps has a ring around each of its pieces.
            for f in &n.frags {
                draw(*f, FRAGMENT_RING_OFFSET, 2.0);
            }
        }
    }
    if layer {
        cmds.push(Cmd::PopLayer);
    }
}
