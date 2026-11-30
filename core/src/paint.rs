//! Turns placed nodes into a display list for the drawing crate.

use std::sync::Arc;

use weft_base::{BlendMode, Color, Edges, Point, Radii, Rect, Size, Transform};
use weft_gfx::{BorderKind, Cmd, DisplayList, Layer, Paint};

use crate::icon::{self, IconCache};
use crate::keep::Node;
use crate::rich;
use crate::scroll::{self, Axis};
use crate::theme::Theme;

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

/// What every node of a frame is drawn with.
struct Ctx<'a> {
    theme: &'a Theme,
    dark: bool,
    /// The node to draw the focus ring around, if any.
    ring: Option<usize>,
    /// Physical px per logical px.
    scale: f32,
}

pub(crate) fn display_list<S>(
    nodes: &[Node<S>],
    size: Size,
    scale: f32,
    theme: &Theme,
    ring: Option<usize>,
    icons: &mut IconCache,
) -> DisplayList {
    let dark = theme.scheme.is_dark();
    let ctx = Ctx {
        theme,
        dark,
        ring,
        scale,
    };
    let mut cmds = Vec::new();
    if !nodes.is_empty() {
        node(nodes, 0, &ctx, false, (0.0, 0.0), icons, &mut cmds);
    }
    DisplayList {
        cmds,
        clear: paper(dark),
        size,
        scale,
    }
}

pub(crate) fn moved(r: Rect, dx: f32, dy: f32) -> Rect {
    Rect::new(r.x + dx, r.y + dy, r.w, r.h)
}

/// The area everything the node draws can touch, in its own space: its box, its shadow and
/// its descendants, each where its own transform and its parent's shift put it.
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
            let b = if xf.is_identity() { b } else { xf.map_rect(&b) };
            r = r.union(&moved(b, n.shift.0 as f32, n.shift.1 as f32));
        }
    }
    r
}

/// `off` is where this node's space is in the space of the layer it is drawn in: the shifts of
/// what is around it. A layer carries its node's `off` in its transform, so inside it is zero.
fn node<S>(
    nodes: &[Node<S>],
    i: usize,
    ctx: &Ctx,
    disabled: bool,
    off: (f64, f64),
    icons: &mut IconCache,
    cmds: &mut Vec<Cmd>,
) {
    let n = &nodes[i];
    let p = &n.props;
    let disabled = disabled || p.disabled;
    let look = look(n, ctx.dark, disabled);
    let layer = look.opacity < 1.0 || !look.xf.is_identity();
    let here = if layer { (0.0, 0.0) } else { off };
    let (dx, dy) = (here.0 as f32, here.1 as f32);
    let rect = moved(look.rect, dx, dy);
    let radii = Radii::all(look.radius).clamp_to(rect.size());
    if layer {
        let xf = if off == (0.0, 0.0) {
            look.xf
        } else {
            look.xf
                .then(&Transform::translate(off.0 as f32, off.1 as f32))
        };
        cmds.push(Cmd::PushLayer(Layer {
            id: i as u64 + 1,
            bounds: visual_bounds(nodes, i),
            radii: Radii::ZERO,
            opacity: look.opacity.clamp(0.0, 1.0),
            transform: xf,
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
        icon::draw(paint, inner, look.text, ctx.scale, icons, cmds);
    }
    rich::paint_under(n, (dx, dy), cmds);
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
        rich::paint_over(nodes, i, look.text, (dx, dy), cmds);
    }
    let inner = (here.0 + n.shift.0, here.1 + n.shift.1);
    for &c in &n.children {
        node(nodes, c, ctx, disabled, inner, icons, cmds);
    }
    if let Some(sc) = &n.scroll {
        bars(rect, sc, p.scroll, &ctx.theme.scrollbar, cmds);
    }
    if p.clip {
        cmds.push(Cmd::PopClip);
    }
    if ctx.ring == Some(i) {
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
                draw(moved(*f, dx, dy), FRAGMENT_RING_OFFSET, 2.0);
            }
        }
    }
    if layer {
        cmds.push(Cmd::PopLayer);
    }
}

/// The overlay bars of a scroll view drawn in `rect`: a track while the pointer is over a bar,
/// and the thumb, all as visible as the view's `idle` time leaves them.
fn bars(
    rect: Rect,
    sc: &scroll::Scroll,
    props: scroll::ScrollProps,
    tb: &crate::theme::Scrollbar,
    cmds: &mut Vec<Cmd>,
) {
    let alpha = sc.alpha(tb);
    if alpha <= 0.0 {
        return;
    }
    let active = sc.grab.or(sc.over);
    let fade = |c: Color| c.with_alpha(c.a * alpha);
    for bar in scroll::bars(rect, sc, props, tb, active)
        .into_iter()
        .flatten()
    {
        let is_active = active == Some(bar.axis);
        let r = match bar.axis {
            Axis::X => bar.track.h,
            Axis::Y => bar.track.w,
        } / 2.0;
        if is_active {
            cmds.push(Cmd::Rect {
                rect: bar.track,
                radii: Radii::all(r),
                paint: Paint::Solid(fade(tb.track)),
            });
        }
        let color = if is_active { tb.thumb_active } else { tb.thumb };
        cmds.push(Cmd::Rect {
            rect: bar.thumb,
            radii: Radii::all(r),
            paint: Paint::Solid(fade(color)),
        });
    }
}
