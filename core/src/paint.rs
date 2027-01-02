//! Turns placed nodes into a display list for the drawing crate.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use weft_base::{BlendMode, Color, Edges, Filter, Point, Projective, Radii, Rect, Size, Transform};
use weft_gfx::{BorderKind, Cmd, DisplayList, GradientStop, Layer, Paint, PathFill, PathStroke};

use crate::el::Gradient;
use crate::field::{CARET_WIDTH, FieldState, Part};
use crate::icon::{self, IconCache};
use crate::keep::{self, Node, PaintCache};
use crate::rich;
use crate::runtime::WRAP_SLACK;
use crate::scroll::{self, Axis};
use crate::shaping::Stats;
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
pub(crate) fn text_color(n: &Node, dark: bool) -> Color {
    n.props.color.unwrap_or_else(|| ink(dark))
}

/// The fill the node's state asks for: its own, or the hover or pressed one, or, while another
/// item of its hover group has the light, its `yield_fill` (a clear one is none, so the fill
/// fades out in its own hue). An item of a hover group shows its hover fill only when it has
/// the group's light.
pub(crate) fn fill_target(n: &Node, disabled: bool) -> Option<Color> {
    let p = &n.props;
    let over = if n.grouped { n.lit } else { n.hovered };
    if disabled {
        p.fill
    } else if n.aglow {
        // The light that slides here is drawn under it, and is all it shows.
        p.yield_fill.filter(|c| c.a > 0.0)
    } else if n.pressed && p.pressed_fill.is_some() {
        p.pressed_fill
    } else if over && p.hover_fill.is_some() {
        p.hover_fill
    } else if n.yielded {
        p.yield_fill.filter(|c| c.a > 0.0)
    } else {
        p.fill
    }
}

/// The fill an item shows when it has the light of its group.
pub(crate) fn light_fill(n: &Node) -> Option<Color> {
    let p = &n.props;
    p.pressed_fill.filter(|_| n.pressed).or(p.hover_fill)
}

/// The border colour the node's state asks for: its own, or the hover border colour.
pub(crate) fn border_target(n: &Node, disabled: bool) -> Option<Color> {
    let p = &n.props;
    let (_, base) = p.border.filter(|(w, _)| *w > 0.0)?;
    if !disabled
        && n.hovered
        && let Some(c) = p.hover_border
    {
        Some(c)
    } else {
        Some(base)
    }
}

/// The scale the node's state asks for: its own, multiplied by `pressed_scale` while held.
pub(crate) fn scale_target(n: &Node, disabled: bool) -> Point {
    let p = &n.props;
    if !disabled
        && n.pressed
        && let Some(s) = p.pressed_scale
    {
        Point::new(p.scale.x * s, p.scale.y * s)
    } else {
        p.scale
    }
}
struct Look {
    rect: Rect,
    xf: Projective,
    opacity: f32,
    /// Standard deviation of the blur of the element, in px.
    blur: f32,
    /// How far the element's shader has taken it, 0 to 1.
    effect: f32,
    radius: [f32; 4],
    fill: Option<Color>,
    border: Option<Color>,
    text: Color,
    /// The part of the length of a path's line that is drawn.
    trim: (f32, f32),
}

fn look(n: &Node, dark: bool, disabled: bool) -> Look {
    let (rect, xf) = n.base_shape();
    let p = &n.props;
    match &n.anim {
        Some(a) => Look {
            rect,
            xf,
            opacity: a.opacity(),
            blur: a.blur(),
            effect: a.effect(),
            radius: a.radius(),
            fill: a.fill(),
            border: a.border(),
            text: a.text().unwrap_or_else(|| text_color(n, dark)),
            trim: a.trim(),
        },
        None => Look {
            rect,
            xf,
            opacity: p.opacity,
            blur: p.blur,
            effect: p.effect.as_deref().map_or(0.0, |e| e.progress),
            radius: p.radii,
            fill: fill_target(n, disabled),
            border: border_target(n, disabled),
            text: text_color(n, dark),
            trim: p.path.as_deref().map_or((0.0, 1.0), |s| s.trim),
        },
    }
}

/// A blur under this, in px, cannot be seen: the end of a motion does not keep a layer.
const MIN_BLUR: f32 = 0.05;

/// Radii from `[top left, top right, bottom right, bottom left]`.
fn corners([tl, tr, br, bl]: [f32; 4]) -> Radii {
    Radii { tl, tr, br, bl }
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

/// The nearest box around the node at `i` that cuts off what is drawn past it, moved to where
/// the node is drawn (`dx`, `dy`), and its corners.
fn cut_around(nodes: &[Node], i: usize, ctx: &Ctx, dx: f32, dy: f32) -> Option<(Rect, [f32; 4])> {
    let (cx, cy) = nodes[i].carried();
    let mut off = (f64::from(dx - cx), f64::from(dy - cy));
    let mut at = nodes[i].parent;
    while let Some(a) = at {
        let n = &nodes[a];
        off = (off.0 - n.shift.0, off.1 - n.shift.1);
        if n.clips() {
            let look = look(n, ctx.dark, false);
            let line = n.props.border.map_or(0.0, |(w, _)| w);
            return Some((
                moved(look.rect, off.0 as f32, off.1 as f32).inset(Edges::all(line)),
                look.radius.map(|r| (r - line).max(0.0)),
            ));
        }
        let (cx, cy) = n.carried();
        off = (off.0 - f64::from(cx), off.1 - f64::from(cy));
        at = n.parent;
    }
    None
}

/// A ring at `ring` around `around` whose sides that `cut` would cut off run along the edge of
/// `cut` instead, over the element, so that the ring shows whole in a box that clips, with the
/// rounder of the two corners where it runs along both. A side where the element itself is cut
/// (scrolled out of view) stays where it is.
fn ring_within(
    ring: Rect,
    mut radius: [f32; 4],
    around: Rect,
    own: [f32; 4],
    cut: (Rect, [f32; 4]),
) -> (Rect, [f32; 4]) {
    let (edge, corner) = cut;
    let held = |own: f32, out: f32, edge: f32| own <= edge + 0.5 && out > edge;
    let top = held(-around.y, -ring.y, -edge.y);
    let right = held(around.right(), ring.right(), edge.right());
    let bottom = held(around.bottom(), ring.bottom(), edge.bottom());
    let left = held(-around.x, -ring.x, -edge.x);
    let x = if left { edge.x } else { ring.x };
    let y = if top { edge.y } else { ring.y };
    let to_x = if right { edge.right() } else { ring.right() };
    let to_y = if bottom { edge.bottom() } else { ring.bottom() };
    let sides = [(top, left), (top, right), (bottom, right), (bottom, left)];
    for (k, (a, b)) in sides.into_iter().enumerate() {
        if a && b {
            radius[k] = corner[k].max(own[k]);
        }
    }
    (Rect::new(x, y, to_x - x, to_y - y), radius)
}

fn ring_color() -> Color {
    Color::rgba8(10, 132, 255, 255)
}

/// What every node of a frame is drawn with.
#[derive(Clone, Copy)]
struct Ctx<'a> {
    theme: &'a Theme,
    dark: bool,
    /// The node to draw the focus ring around, if any.
    ring: Option<usize>,
    /// The node that has the focus, whether or not a ring is drawn.
    focus: Option<usize>,
    /// Physical px per logical px.
    scale: f32,
    /// The system draws the materials under the boxes that are one.
    system_materials: bool,
    /// The person asked for less transparency: a box that blurs what is behind it is an opaque
    /// colour instead.
    opaque: bool,
    /// Fingerprint of theme, scale, and backdrop for subtree paint-cache validation.
    env_hash: u64,
    backdrop: Backdrop,
}

impl Ctx<'_> {
    /// The same under the theme of a part.
    fn under<'b>(&self, theme: &'b Theme) -> Ctx<'b> {
        Ctx {
            theme,
            dark: theme.scheme.is_dark(),
            env_hash: env_hash(theme, self.scale, self.backdrop),
            ring: self.ring,
            focus: self.focus,
            scale: self.scale,
            system_materials: self.system_materials,
            opaque: self.opaque,
            backdrop: self.backdrop,
        }
    }
}

fn hash_color(h: &mut std::collections::hash_map::DefaultHasher, c: Color) {
    c.r.to_bits().hash(h);
    c.g.to_bits().hash(h);
    c.b.to_bits().hash(h);
    c.a.to_bits().hash(h);
}

fn env_hash(theme: &Theme, scale: f32, backdrop: Backdrop) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    theme.scheme.is_dark().hash(&mut h);
    theme.control_shape.hash(&mut h);
    let c = &theme.colors;
    for col in [
        c.page,
        c.raised,
        c.sunken,
        c.overlay,
        c.text_strong,
        c.text_body,
        c.text_muted,
        c.text_faint,
        c.on_accent,
        c.line,
        c.line_strong,
        c.accent,
        c.accent_hover,
        c.danger,
        c.warning,
        c.success,
        c.focus_ring,
        c.selection,
        c.misspelled,
    ] {
        hash_color(&mut h, col);
    }
    if let Some(g) = &theme.gradient {
        for col in [g.accent, g.danger, g.warning, g.success] {
            hash_color(&mut h, col);
        }
    }
    scale.to_bits().hash(&mut h);
    backdrop.system.hash(&mut h);
    backdrop.opaque.hash(&mut h);
    std::mem::discriminant(&backdrop.window).hash(&mut h);
    h.finish()
}

fn translate_paint(paint: &Paint, dx: f32, dy: f32) -> Paint {
    match paint {
        Paint::Solid(c) => Paint::Solid(*c),
        Paint::Linear {
            start,
            end,
            stops,
            repeat,
        } => Paint::Linear {
            start: Point::new(start.x + dx, start.y + dy),
            end: Point::new(end.x + dx, end.y + dy),
            stops: Arc::clone(stops),
            repeat: *repeat,
        },
        Paint::Radial {
            center,
            radius,
            stops,
            repeat,
        } => Paint::Radial {
            center: Point::new(center.x + dx, center.y + dy),
            radius: *radius,
            stops: Arc::clone(stops),
            repeat: *repeat,
        },
        Paint::Conic {
            center,
            start,
            stops,
            repeat,
        } => Paint::Conic {
            center: Point::new(center.x + dx, center.y + dy),
            start: *start,
            stops: Arc::clone(stops),
            repeat: *repeat,
        },
    }
}

/// `cmd` drawn with its colours at `alpha` of their opacity: what a layer of that opacity with
/// only `cmd` in it draws, without the offscreen texture the layer costs. `None` for a command
/// that is not one flat shape of its own colours (a gradient, a path that is filled and
/// stroked, where the stroke over the fill would show through), which keeps its layer.
fn faded(cmd: &Cmd, alpha: f32) -> Option<Cmd> {
    let fade = |c: Color| c.with_alpha(c.a * alpha);
    Some(match cmd {
        Cmd::Rect {
            rect,
            radii,
            paint: Paint::Solid(c),
        } => Cmd::Rect {
            rect: *rect,
            radii: *radii,
            paint: Paint::Solid(fade(*c)),
        },
        Cmd::Border {
            rect,
            radii,
            widths,
            colors,
            kind,
        } => Cmd::Border {
            rect: *rect,
            radii: *radii,
            widths: *widths,
            colors: colors.map(fade),
            kind: *kind,
        },
        Cmd::Text {
            origin,
            layout,
            colors,
        } => Cmd::Text {
            origin: *origin,
            layout: Arc::clone(layout),
            colors: colors.iter().map(|c| fade(*c)).collect(),
        },
        Cmd::Image {
            rect,
            radii,
            image,
            opacity,
            tint,
            exact,
        } => Cmd::Image {
            rect: *rect,
            radii: *radii,
            image: Arc::clone(image),
            opacity: opacity * alpha,
            tint: *tint,
            exact: *exact,
        },
        _ => return None,
    })
}

fn push_translated(src: &[Cmd], dx: f32, dy: f32, out: &mut Vec<Cmd>) {
    out.reserve(src.len());
    let shift = Transform::translate(dx, dy);
    for cmd in src {
        out.push(match cmd {
            Cmd::Rect { rect, radii, paint } => Cmd::Rect {
                rect: moved(*rect, dx, dy),
                radii: *radii,
                paint: translate_paint(paint, dx, dy),
            },
            Cmd::Border {
                rect,
                radii,
                widths,
                colors,
                kind,
            } => Cmd::Border {
                rect: moved(*rect, dx, dy),
                radii: *radii,
                widths: *widths,
                colors: *colors,
                kind: *kind,
            },
            Cmd::Shadow {
                rect,
                radii,
                offset,
                blur,
                spread,
                color,
                inset,
            } => Cmd::Shadow {
                rect: moved(*rect, dx, dy),
                radii: *radii,
                offset: *offset,
                blur: *blur,
                spread: *spread,
                color: *color,
                inset: *inset,
            },
            Cmd::Text {
                origin,
                layout,
                colors,
            } => Cmd::Text {
                origin: Point::new(origin.x + dx, origin.y + dy),
                layout: Arc::clone(layout),
                colors: Arc::clone(colors),
            },
            Cmd::Image {
                rect,
                radii,
                image,
                opacity,
                tint,
                exact,
            } => Cmd::Image {
                rect: moved(*rect, dx, dy),
                radii: *radii,
                image: Arc::clone(image),
                opacity: *opacity,
                tint: *tint,
                exact: *exact,
            },
            Cmd::Path {
                path,
                transform,
                fill,
                stroke,
            } => Cmd::Path {
                path: Arc::clone(path),
                transform: transform.then(&shift),
                fill: fill.as_ref().map(|f| PathFill {
                    paint: translate_paint(&f.paint, dx, dy),
                    rule: f.rule,
                }),
                stroke: stroke.as_ref().map(|s| PathStroke {
                    paint: translate_paint(&s.paint, dx, dy),
                    stroke: s.stroke.clone(),
                }),
            },
            Cmd::PushClip { rect, radii } => Cmd::PushClip {
                rect: moved(*rect, dx, dy),
                radii: *radii,
            },
            Cmd::PopClip => Cmd::PopClip,
            Cmd::PushPathClip {
                path,
                transform,
                rule,
                invert,
            } => Cmd::PushPathClip {
                path: Arc::clone(path),
                transform: transform.then(&shift),
                rule: *rule,
                invert: *invert,
            },
            Cmd::PopPathClip => Cmd::PopPathClip,
            Cmd::PushLayer(l) => Cmd::PushLayer(l.clone()),
            Cmd::PopLayer => Cmd::PopLayer,
        });
    }
}

/// What is behind the window: the system's materials, and the one under all of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Backdrop {
    /// The system draws a material under each box that is one, which is left transparent here.
    /// Otherwise the box is a colour of the theme.
    pub system: bool,
    /// A material under the whole window.
    pub window: Option<weft_platform::Material>,
    /// Less transparency was asked for: no blur behind boxes, and the fill of a box that blurs is
    /// made opaque.
    pub opaque: bool,
}

/// The colour a material is when the system draws none.
fn material_fill(theme: &Theme, material: weft_platform::Material) -> Color {
    use weft_platform::Material;
    match material {
        Material::Sidebar => theme.colors.sunken,
        Material::Content => theme.colors.page,
        Material::Popover | Material::Glass => theme.colors.overlay,
    }
}

pub(crate) struct PaintFrame<'a> {
    pub(crate) size: Size,
    pub(crate) scale: f32,
    pub(crate) theme: &'a Theme,
    pub(crate) ring: Option<usize>,
    pub(crate) focus: Option<usize>,
    pub(crate) backdrop: Backdrop,
    /// The nodes that may be overlays, in tree order.
    pub(crate) lively: &'a [usize],
    /// The node the pointer holds.
    pub(crate) carried: Option<usize>,
}

struct PaintResources<'a> {
    icons: &'a mut IconCache,
    stats: &'a mut Stats,
    /// The focus ring, held back until the siblings of its element are drawn, so that none of
    /// them is drawn over it (a ring reaches past its element into the gap between them).
    ring: Vec<Cmd>,
    /// LIFO stack of sibling focus rings across recursive `node` calls, avoiding a per-node `Vec`.
    ring_stack: Vec<Cmd>,
    /// LIFO stack of child paint indices across recursive `node` calls, avoiding a per-node `Vec`.
    order_buf: Vec<usize>,
}

pub(crate) fn display_list(
    nodes: &mut [Node],
    frame: PaintFrame<'_>,
    icons: &mut IconCache,
    stats: &mut Stats,
) -> DisplayList {
    let PaintFrame {
        size,
        scale,
        theme,
        ring,
        focus,
        backdrop,
        lively,
        carried,
    } = frame;
    let dark = theme.scheme.is_dark();
    if let Some(r) = ring {
        keep::invalidate_paint(nodes, r);
    }
    if let Some(f) = focus {
        keep::invalidate_paint(nodes, f);
    }
    let ctx = Ctx {
        theme,
        dark,
        ring,
        focus,
        scale,
        system_materials: backdrop.system,
        opaque: backdrop.opaque,
        env_hash: env_hash(theme, scale, backdrop),
        backdrop,
    };
    let mut cmds = Vec::with_capacity(nodes.len().min(8192).saturating_mul(2));
    let mut res = PaintResources {
        icons,
        stats,
        ring: Vec::new(),
        ring_stack: Vec::new(),
        order_buf: Vec::with_capacity(64),
    };
    let mut clear = paper(dark);
    if let Some(material) = backdrop.window {
        if backdrop.system {
            // The window is the material: nothing of the page's own is under it.
            clear = Color::TRANSPARENT;
        } else {
            clear = material_fill(theme, material);
        }
    }
    if !nodes.is_empty() {
        let place = Place {
            off: (0.0, 0.0),
            view: Rect::new(0.0, 0.0, size.w, size.h),
            loose: true,
        };
        node(nodes, 0, &ctx, false, place, &mut res, &mut cmds);
        cmds.append(&mut res.ring);
        // The overlays are drawn over all of it, where they are in the window and not where they
        // were written, the one later in the tree over the one before it.
        for &i in lively {
            if i > 0 && nodes[i].props.overlay.is_some() {
                // It is drawn apart from the part it was written in, with that one's theme.
                let part = keep::part_theme(nodes, i).cloned();
                let ctx = part.as_deref().map_or(ctx, |t| ctx.under(t));
                node(nodes, i, &ctx, false, place, &mut res, &mut cmds);
                cmds.append(&mut res.ring);
            }
        }
        // What the pointer holds is over all of it, where the pointer has it.
        if let Some(i) = carried.filter(|&i| nodes[i].lift.is_some() && !nodes[i].leaving) {
            let place = Place {
                off: carried_around(nodes, i),
                ..place
            };
            let part = keep::part_theme(nodes, i).cloned();
            let ctx = part.as_deref().map_or(ctx, |t| ctx.under(t));
            node(nodes, i, &ctx, false, place, &mut res, &mut cmds);
            cmds.append(&mut res.ring);
        }
    }
    DisplayList {
        cmds,
        clear,
        size,
        scale,
    }
}

/// The ids of the layers that blur what is behind a box are these ORed with the node's index,
/// apart from the ids of the layers of the nodes (which are the index and one).
const BACKDROP_LAYER: u64 = 1 << 40;

/// The ids of the layers that take a material's place out of the picture.
const MATERIAL_LAYER: u64 = 1 << 41;

/// The ids of the layers that hold a text with a sheen, and of the masks of its band.
const SHEEN_LAYER: u64 = 1 << 42;
const SHEEN_MASK_LAYER: u64 = 1 << 43;

/// The paint of a gradient over `rect`.
/// The paint of a solid `color` in `rect`: a gradient when the theme makes one of it.
pub(crate) fn theme_paint(theme: &Theme, color: Color, rect: Rect) -> Paint {
    match theme.gradient_end(color) {
        Some(end) => gradient_paint(
            &Gradient::Linear {
                angle: 135.0,
                stops: Arc::new([
                    GradientStop { offset: 0.0, color },
                    GradientStop {
                        offset: 1.0,
                        color: end,
                    },
                ]),
            },
            rect,
        ),
        None => Paint::Solid(color),
    }
}

pub(crate) fn gradient_paint(g: &Gradient, rect: Rect) -> Paint {
    let finite = |v: f32, fallback: f32| if v.is_finite() { v } else { fallback };
    match g {
        Gradient::Linear { angle, stops } => {
            // The line goes through the middle of the box and is long enough that the corners
            // are on its ends' perpendiculars.
            let (s, c) = finite(*angle, 0.0).to_radians().sin_cos();
            let half = (rect.w * s.abs() + rect.h * c.abs()) / 2.0;
            let mid = rect.center();
            Paint::Linear {
                start: Point::new(mid.x - s * half, mid.y + c * half),
                end: Point::new(mid.x + s * half, mid.y - c * half),
                stops: Arc::clone(stops),
                repeat: false,
            }
        }
        Gradient::Radial { center, stops } => {
            let cx = finite(center.x, 0.5);
            let cy = finite(center.y, 0.5);
            let at = Point::new(rect.x + cx * rect.w, rect.y + cy * rect.h);
            // The ellipse that reaches the farthest corner, with the box's proportions about `at`.
            let reach = std::f32::consts::SQRT_2;
            let rx = cx.max(1.0 - cx) * rect.w * reach;
            let ry = cy.max(1.0 - cy) * rect.h * reach;
            Paint::Radial {
                center: at,
                radius: Size::new(rx.max(0.01), ry.max(0.01)),
                stops: Arc::clone(stops),
                repeat: false,
            }
        }
        Gradient::RadialCircle {
            center,
            radius,
            stops,
        } => {
            let cx = finite(center.x, 0.5);
            let cy = finite(center.y, 0.5);
            let at = Point::new(rect.x + cx * rect.w, rect.y + cy * rect.h);
            let r = match radius {
                Some(px) if px.is_finite() && *px > 0.0 => *px,
                _ => (cx.max(1.0 - cx) * rect.w).hypot(cy.max(1.0 - cy) * rect.h),
            };
            let r = r.max(0.01);
            Paint::Radial {
                center: at,
                radius: Size::new(r, r),
                stops: Arc::clone(stops),
                repeat: false,
            }
        }
        Gradient::Conic {
            center,
            angle,
            stops,
        } => {
            let cx = finite(center.x, 0.5);
            let cy = finite(center.y, 0.5);
            Paint::Conic {
                center: Point::new(rect.x + cx * rect.w, rect.y + cy * rect.h),
                start: finite(*angle, 0.0).to_radians(),
                stops: Arc::clone(stops),
                repeat: false,
            }
        }
    }
}

pub(crate) fn moved(r: Rect, dx: f32, dy: f32) -> Rect {
    Rect::new(r.x + dx, r.y + dy, r.w, r.h)
}

/// The content box inside a node's border and padding, with non-negative finite dimensions.
fn inner_rect(rect: Rect, border: [f32; 4], padding: [f32; 4]) -> Rect {
    let inset = |b: f32, p: f32| {
        let s = (if b.is_finite() { b } else { 0.0 }) + (if p.is_finite() { p } else { 0.0 });
        if s.is_finite() { s } else { 0.0 }
    };
    let top = inset(border[0], padding[0]);
    let right = inset(border[1], padding[1]);
    let bottom = inset(border[2], padding[2]);
    let left = inset(border[3], padding[3]);
    let w = rect.w - right - left;
    let h = rect.h - top - bottom;
    Rect::new(
        rect.x + left,
        rect.y + top,
        if w.is_finite() { w.max(0.0) } else { 0.0 },
        if h.is_finite() { h.max(0.0) } else { 0.0 },
    )
}

/// Where the space of node `i`'s parent is in the window: the shifts and the carrying of what
/// the node is in.
pub(crate) fn carried_around(nodes: &[Node], i: usize) -> (f64, f64) {
    let mut off = (0.0, 0.0);
    let mut at = nodes[i].parent;
    while let Some(a) = at {
        let (cx, cy) = nodes[a].carried();
        off.0 += nodes[a].shift.0 + f64::from(cx);
        off.1 += nodes[a].shift.1 + f64::from(cy);
        at = nodes[a].parent;
    }
    off
}

/// The picture of an `image` in `inner`, the box inside its border and padding: placed by its
/// fit, cut off at the box where it is larger or the box has rounded corners. While there is no
/// picture (it is being decoded, or could not be) the box shows a quiet fill, unless it has a
/// fill of its own.
fn picture(n: &Node, inner: Rect, radii: Radii, filled: bool, ctx: &Ctx, cmds: &mut Vec<Cmd>) {
    let Some(spec) = n.props.image.as_deref() else {
        return;
    };
    let Some(shown) = &n.picture else {
        if !filled {
            cmds.push(Cmd::Rect {
                rect: inner,
                radii,
                paint: Paint::Solid(ctx.theme.colors.sunken),
            });
        }
        return;
    };
    let (at, mut overflows) =
        crate::image::placed(spec.fit, inner, shown.decoded.width, shown.decoded.height);
    let at = if n.props.zoom.is_some() && !n.zoom.is_fit() {
        overflows = true;
        n.zoom.within(at, inner).applied(at, inner)
    } else {
        at
    };
    // The copy of the picture nearest the size it is drawn at, not smaller.
    let data = shown.level_for(at.w, at.h, ctx.scale);
    let rounded = radii != Radii::ZERO;
    let clip = overflows || rounded;
    if clip {
        cmds.push(Cmd::PushClip {
            rect: inner,
            radii: if rounded { radii } else { Radii::ZERO },
        });
    }
    let exact = (at.w * ctx.scale).round() == data.width as f32
        && (at.h * ctx.scale).round() == data.height as f32;
    cmds.push(Cmd::Image {
        rect: at,
        radii: Radii::ZERO,
        image: Arc::clone(data),
        opacity: 1.0,
        tint: None,
        exact,
    });
    if clip {
        cmds.push(Cmd::PopClip);
    }
}

/// The frame of a `video` in `inner`, placed by the video's fit and cut off at the box where it
/// is larger or the box has rounded corners.
fn video_frame(
    n: &Node,
    frame: &Arc<weft_gfx::ImageData>,
    inner: Rect,
    radii: Radii,
    cmds: &mut Vec<Cmd>,
) {
    let Some(spec) = n.props.video.as_deref() else {
        return;
    };
    let (at, overflows) = crate::image::placed(spec.fit, inner, frame.width, frame.height);
    let rounded = radii != Radii::ZERO;
    let clip = overflows || rounded;
    if clip {
        cmds.push(Cmd::PushClip {
            rect: inner,
            radii: if rounded { radii } else { Radii::ZERO },
        });
    }
    cmds.push(Cmd::Image {
        rect: at,
        radii: Radii::ZERO,
        image: Arc::clone(frame),
        opacity: 1.0,
        tint: None,
        exact: false,
    });
    if clip {
        cmds.push(Cmd::PopClip);
    }
}

/// The handle of a resizable area: three rows of dots in a triangle in its corner.
fn grip(rect: Rect, color: Color, cmds: &mut Vec<Cmd>) {
    for i in 0..3 {
        for j in 0..3 {
            if i + j > 2 {
                continue;
            }
            cmds.push(Cmd::Rect {
                rect: Rect::new(
                    rect.x + rect.w - 5.0 - 4.0 * i as f32,
                    rect.y + rect.h - 5.0 - 4.0 * j as f32,
                    2.0,
                    2.0,
                ),
                radii: Radii::all(1.0),
                paint: Paint::Solid(color),
            });
        }
    }
}
/// The area everything the node draws can touch, in its own space: its box, its shadow and
/// its descendants, each where its own transform and its parent's shift put it.
fn visual_bounds(nodes: &[Node], i: usize, ring: Option<usize>) -> Rect {
    let n = &nodes[i];
    let (rect, _) = n.shape();
    let mut r = rect;
    if let Some(spec) = n.props.path.as_deref() {
        let reach = spec.reach(rect);
        if reach > 0.0 {
            r = r.union(&rect.outset(reach));
        }
    }
    for s in n.props.shadows.iter().filter(|s| !s.inset) {
        let reach = s.blur + s.spread.max(0.0);
        let sh = Rect::new(
            rect.x + s.offset.x - reach,
            rect.y + s.offset.y - reach,
            rect.w + 2.0 * reach,
            rect.h + 2.0 * reach,
        );
        r = r.union(&sh);
    }
    if let Some(e) = n.props.effect.as_deref() {
        r = r.union(&rect.outset(e.reach));
    }
    if ring == Some(i) {
        r = r.union(&rect.outset(RING_OFFSET + RING_WIDTH));
    }
    if !n.clips() {
        // The lines of a text that do not fit its box, and the highlights and lines of its runs.
        let text = n.text.iter().flat_map(|t| &t.lines).map(|l| {
            Rect::new(
                rect.x + n.border[3] + n.padding[3] + l.x,
                rect.y + n.border[0] + n.padding[0] + l.y,
                l.width,
                l.height,
            )
        });
        // A line may be wider than its box by what the wrap allows, which is not seen.
        let fits = rect.outset(WRAP_SLACK);
        for b in text.chain(rich::reaches(n)) {
            let out = b.x < fits.x
                || b.y < fits.y
                || b.right() > fits.right()
                || b.bottom() > fits.bottom();
            if out {
                r = r.union(&b);
            }
        }
        for &c in n
            .children
            .iter()
            .filter(|&&c| nodes[c].props.overlay.is_none())
        {
            // What a child's own blur spreads is drawn too.
            let c_blur = nodes[c]
                .anim
                .as_ref()
                .map_or(nodes[c].props.blur, |a| a.blur());
            let b = visual_bounds(nodes, c, ring).outset(3.0 * c_blur);
            let (_, xf) = nodes[c].shape();
            let b = if xf.is_identity() { b } else { xf.map_rect(&b) };
            r = r.union(&moved(b, n.shift.0 as f32, n.shift.1 as f32));
        }
    }
    r
}

/// Where a node is drawn, in the space of the layer it is drawn in.
#[derive(Clone, Copy)]
struct Place {
    /// Where the node's space is: the shifts of what is around it. A layer carries its node's
    /// `off` in its transform, so inside it is zero.
    off: (f64, f64),
    /// What can be seen of it: nothing outside this changes a pixel.
    view: Rect,
    /// What is around the node is drawn anew each time, and keeps nothing of what it draws.
    loose: bool,
}

/// In a layer nothing is known to be out of sight: it can be put anywhere.
const ANYWHERE: Rect = Rect::new(-1.0e9, -1.0e9, 2.0e9, 2.0e9);

/// Whether what is kept of a node is drawn without some of it that is out of sight: when it is
/// much, or nothing around keeps it.
fn leaves_out(cache: &PaintCache, place: Place) -> bool {
    /// Fewer commands than this are drawn whole for what keeps them.
    const MANY: usize = 64;
    (place.loose || cache.cmds.len() >= MANY)
        && cache
            .stretches()
            .iter()
            .any(|s| !s.bounds.is_empty() && !seen(cache, s, place))
}

/// Whether `s` of what is kept can be seen.
fn seen(cache: &PaintCache, s: &weft_gfx::Stretch, place: Place) -> bool {
    let (dx, dy) = cache.moved_to(place.off);
    moved(s.bounds, dx, dy).intersects(&place.view)
}

/// Draws what is kept of a node. True when some was left out.
fn draw_kept(cache: &PaintCache, place: Place, cmds: &mut Vec<Cmd>) -> bool {
    let (dx, dy) = cache.moved_to(place.off);
    let mut draw = |some: &[Cmd]| {
        if place.off == cache.off {
            cmds.extend_from_slice(some);
        } else {
            push_translated(some, dx, dy, cmds);
        }
    };
    if !leaves_out(cache, place) {
        draw(&cache.cmds);
        return false;
    }
    let mut from = 0;
    for s in cache.stretches() {
        if seen(cache, s, place) {
            draw(&cache.cmds[from..s.end]);
        }
        from = s.end;
    }
    true
}

/// Returns `true` when this subtree contains dynamic state (animations, focus, scroll, fields,
/// video, overlays, selection, find, lists) or was not drawn whole, and therefore must not be
/// cached at an ancestor.
fn node(
    nodes: &mut [Node],
    i: usize,
    ctx: &Ctx,
    disabled: bool,
    place: Place,
    res: &mut PaintResources<'_>,
    cmds: &mut Vec<Cmd>,
) -> bool {
    let off = place.off;
    // A part with a theme of its own: the element and all that is in it are drawn with it.
    let part = nodes[i].props.theme.clone();
    let of_part;
    let ctx = match &part {
        Some(theme) => {
            of_part = ctx.under(theme);
            &of_part
        }
        None => ctx,
    };
    let mut dynamic = {
        let n = &nodes[i];
        let p = &n.props;
        let own_dynamic = n.anim.is_some()
            || n.glow.is_some()
            || n.ease.is_some()
            || n.ease_w.is_some()
            || n.field.is_some()
            || matches!(p.part, Part::Text | Part::Placeholder)
            || n.video.is_some()
            || n.scroll.is_some()
            || p.list.is_some()
            || n.lift.is_some()
            || n.nudge != 0.0
            || p.overlay.is_some()
            || p.reveal.is_some()
            || p.animate.is_some()
            || p.enter.is_some()
            || p.exit.is_some()
            || p.ease_height.is_some()
            || p.ease_width.is_some()
            || ctx.ring == Some(i)
            || ctx.focus == Some(i)
            || n.selected.is_some()
            || !n.found.is_empty();
        if !own_dynamic
            && let Some(cache) = n.paint.as_deref()
            && cache.env_hash == ctx.env_hash
            && cache.disabled == disabled
            && cache.hovered == n.hovered
            && cache.pressed == n.pressed
            && (cache.off == off || !cache.has_layer)
        {
            res.stats.paint_reused += 1;
            n.unused.set(0);
            return draw_kept(cache, place, cmds);
        }
        own_dynamic
    };

    let start = cmds.len();
    let open = open(nodes, i, ctx, disabled, off, res, cmds);
    if let Some((rect, radius, Some(color))) = nodes[i].glow.as_deref().map(|g| g.look()) {
        let rect = moved(rect, open.inner.0 as f32, open.inner.1 as f32);
        cmds.push(Cmd::Rect {
            rect,
            radii: corners(radius).clamp_to(rect.size()),
            paint: Paint::Solid(color),
        });
    }
    let inside = Place {
        off: open.inner,
        view: match (open.layer, open.clips) {
            (false, false) => place.view,
            (false, true) => place.view.intersect(&open.rect),
            (true, false) => ANYWHERE,
            (true, true) => open.rect,
        },
        loose: dynamic,
    };
    // What is kept at the top of a scroll view is drawn after what passes under it, and a
    // z-index puts a child over or under its siblings; what the pointer holds is drawn last
    // of all, elsewhere.
    let child_count = nodes[i].children.len();
    if child_count == 1 {
        let c = nodes[i].children[0];
        if nodes[c].props.overlay.is_some() || nodes[c].lift.is_some() {
            dynamic = true;
        } else {
            dynamic |= node(nodes, c, ctx, open.child_disabled, inside, res, cmds);
            if !res.ring.is_empty() {
                cmds.append(&mut res.ring);
            }
        }
    } else if child_count > 1 {
        let order_start = res.order_buf.len();
        let banded = inside.loose && child_count >= 2 * keep::BAND;
        if banded {
            dynamic |= push_in_sight(nodes, i, ctx, open.child_disabled, inside, res);
        } else {
            keep::push_stack(nodes, i, &mut res.order_buf);
        }
        let order_end = res.order_buf.len();
        // A child's ring, kept from the next child's own children and drawn over all of its siblings.
        let ring_start = res.ring_stack.len();
        for idx in order_start..order_end {
            let c = res.order_buf[idx];
            if nodes[c].props.overlay.is_some() || nodes[c].lift.is_some() {
                // An overlay or lifted child is skipped here and painted in the top-level pass.
                dynamic = true;
                continue;
            }
            dynamic |= node(nodes, c, ctx, open.child_disabled, inside, res, cmds);
            if !res.ring.is_empty() {
                res.ring_stack.append(&mut res.ring);
            }
        }
        if banded {
            note_bands(nodes, i, inside.off);
        }
        res.order_buf.truncate(order_start);
        if res.ring_stack.len() > ring_start {
            cmds.extend(res.ring_stack.drain(ring_start..));
        }
    }
    close(nodes, i, ctx, &open, res, cmds);
    if !dynamic && cmds.len() > start && nodes[i].worth_keeping() {
        keep_paint(nodes, i, ctx, disabled, off, &open, &cmds[start..]);
        if let Some(cache) = nodes[i].paint.as_deref()
            && leaves_out(cache, place)
        {
            // The next frame leaves out what this one does.
            cmds.truncate(start);
            dynamic = draw_kept(cache, place, cmds);
        }
    } else {
        nodes[i].paint = None;
    }
    dynamic
}

/// The children of the node at `i` in the order they are drawn, without the bands of them that are
/// known to be out of sight (`Bands`). True when some were left out.
#[inline(never)]
fn push_in_sight(
    nodes: &mut [Node],
    i: usize,
    ctx: &Ctx,
    disabled: bool,
    inside: Place,
    res: &mut PaintResources<'_>,
) -> bool {
    let n = &mut *nodes[i];
    let count = n.children.len();
    let bands = n.bands.get_or_insert_with(|| {
        Box::new(keep::Bands {
            bounds: Vec::new(),
            count,
            off: inside.off,
            env_hash: ctx.env_hash,
            disabled,
        })
    });
    if bands.env_hash != ctx.env_hash || bands.disabled != disabled || bands.count != count {
        bands.bounds.clear();
        bands.count = count;
        (bands.env_hash, bands.disabled) = (ctx.env_hash, disabled);
    }
    bands.bounds.resize(count.div_ceil(keep::BAND), None);
    let (dx, dy) = (
        (inside.off.0 - bands.off.0) as f32,
        (inside.off.1 - bands.off.1) as f32,
    );
    // The ring of a child that has the focus is not in what is kept of it.
    let view = inside.view.outset(RING_OFFSET + RING_WIDTH);
    let from = res.order_buf.len();
    let mut left_out = false;
    let mut stacked = false;
    let n = &nodes[i];
    let bounds = &n.bands.as_deref().expect("just made").bounds;
    for (kids, band) in n.children.chunks(keep::BAND).zip(bounds) {
        if band.is_some_and(|b| !moved(b, dx, dy).intersects(&view)) {
            left_out = true;
            continue;
        }
        stacked |= band.is_none() && kids.iter().any(|&c| keep::is_stacked(&nodes[c]));
        res.order_buf.extend_from_slice(kids);
    }
    if stacked {
        keep::sort_stack(nodes, &mut res.order_buf[from..]);
    }
    left_out
}

/// Finds where the bands of children that were just drawn, and were not known, draw.
#[inline(never)]
fn note_bands(nodes: &mut [Node], i: usize, off: (f64, f64)) {
    let Some(mut bands) = nodes[i].bands.take() else {
        return;
    };
    if bands.bounds.iter().all(Option::is_none) {
        bands.off = off;
    }
    let kids = nodes[i].children.chunks(keep::BAND);
    for (kids, band) in kids.zip(&mut bands.bounds) {
        if band.is_none() {
            *band = kids.iter().try_fold(Rect::ZERO, |all, &c| {
                let n = &nodes[c];
                if keep::is_stacked(n) || n.lift.is_some() || n.props.overlay.is_some() {
                    return None;
                }
                let cache = n.paint.as_deref()?;
                let (dx, dy) = cache.moved_to(bands.off);
                let drawn = cache.stretches().iter().filter(|s| !s.bounds.is_empty());
                Some(drawn.fold(all, |all, s| {
                    let b = moved(s.bounds, dx, dy);
                    if all.is_empty() { b } else { all.union(&b) }
                }))
            });
        }
    }
    nodes[i].bands = Some(bands);
}

/// What `node` drew of a node before its children that it closes after them. The drawing is
/// done out of `node` (`open`, `close`, `keep_paint`): a command is big, and a debug build keeps
/// a slot in the frame for each one made, so `node`, which recurses, would cost kilobytes for
/// each level of the tree.
struct Opened {
    child_disabled: bool,
    /// Where the children's space is in the layer they are drawn in.
    inner: (f64, f64),
    rect: Rect,
    radii: Radii,
    radius: [f32; 4],
    opacity: f32,
    layer: bool,
    fades: bool,
    layer_at: usize,
    eff_off: (f64, f64),
    dx: f32,
    dy: f32,
    border_spec: Option<(f32, Color)>,
    clips: bool,
    has_clip_path: bool,
    has_scroll: bool,
    hovered: bool,
    pressed: bool,
}

/// Draws what the node at `i` has under its children: its material, shadows, fill, border,
/// picture and text, in a layer or a clip that `close` ends.
#[inline(never)]
fn open(
    nodes: &[Node],
    i: usize,
    ctx: &Ctx,
    disabled: bool,
    off: (f64, f64),
    res: &mut PaintResources<'_>,
    cmds: &mut Vec<Cmd>,
) -> Opened {
    let n = &nodes[i];
    let p = &n.props;
    let child_disabled = disabled || p.disabled;
    let look = look(n, ctx.dark, child_disabled);
    // Where the pointer has the node, or the scrolling keeps it, carries what it draws.
    let (cx, cy) = n.carried();
    let eff_off = (off.0 + f64::from(cx), off.1 + f64::from(cy));
    let opacity = if look.opacity.is_finite() {
        look.opacity.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let blur = look.blur > MIN_BLUR;
    let effect = p.effect.as_deref().filter(|e| e.draws(look.effect));
    let layer = opacity < 1.0
        || !look.xf.is_identity()
        || p.blend != BlendMode::Normal
        || blur
        || effect.is_some();
    // A layer for opacity alone that holds one shape is that shape drawn fainter (`faded`).
    let fades = look.xf.is_identity() && p.blend == BlendMode::Normal && !blur && effect.is_none();
    let here = if layer { (0.0, 0.0) } else { eff_off };
    let (dx, dy) = (here.0 as f32, here.1 as f32);
    let rect = moved(look.rect, dx, dy);
    let radii = corners(look.radius).clamp_to(rect.size());
    // Where the layer is in its parent: the node's own transform and where what it is in is.
    let xf = if eff_off == (0.0, 0.0) {
        look.xf
    } else {
        look.xf
            .then(&Projective::translate(eff_off.0 as f32, eff_off.1 as f32))
    };
    if p.material.is_some() && ctx.system_materials {
        // The system draws the material behind the window: what is under the box is taken out of
        // the picture so that it shows through.
        cmds.push(Cmd::PushLayer(Layer {
            id: MATERIAL_LAYER | i as u64,
            bounds: rect,
            radii,
            opacity: 1.0,
            transform: if layer { xf } else { Projective::IDENTITY },
            blend: BlendMode::DestinationOut,
            filters: Vec::new(),
            effect: None,
            backdrop: Vec::new(),
        }));
        cmds.push(Cmd::Rect {
            rect,
            radii,
            paint: Paint::Solid(Color::WHITE),
        });
        cmds.push(Cmd::PopLayer);
    }
    if p.backdrop_blur > 0.0 && opacity > 0.0 && !ctx.opaque {
        // The blurred copy of what is behind the box goes in before the box, shadow and all:
        // a layer of the box's own size that holds no commands.
        cmds.push(Cmd::PushLayer(Layer {
            id: BACKDROP_LAYER | i as u64,
            bounds: rect,
            radii,
            opacity: 1.0,
            transform: if layer { xf } else { Projective::IDENTITY },
            blend: BlendMode::Normal,
            filters: Vec::new(),
            effect: None,
            backdrop: vec![Filter::Blur(p.backdrop_blur)],
        }));
        cmds.push(Cmd::PopLayer);
    }
    let layer_at = cmds.len();
    if layer {
        cmds.push(Cmd::PushLayer(Layer {
            id: i as u64 + 1,
            bounds: visual_bounds(nodes, i, ctx.ring),
            radii: Radii::ZERO,
            opacity,
            transform: xf,
            blend: p.blend,
            filters: if blur {
                vec![Filter::Blur(look.blur)]
            } else {
                Vec::new()
            },
            effect: effect.map(|e| e.layer(rect, look.effect, n.played)),
            backdrop: Vec::new(),
        }));
    }
    if let Some(material) = p.material.filter(|_| !ctx.system_materials) {
        // The colour that stands in for the material fades and moves with the element.
        cmds.push(Cmd::Rect {
            rect,
            radii,
            paint: Paint::Solid(material_fill(ctx.theme, material)),
        });
    }
    if let Some(spec) = p.clip_path.as_deref() {
        cmds.push(crate::vector::clip_command(spec, rect));
    }
    // The first shadow is on top, so the last is drawn first.
    for s in p.shadows.iter().rev().filter(|s| !s.inset) {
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
        // A fill that was meant to be seen through is laid on the page.
        let color = if ctx.opaque && p.backdrop_blur > 0.0 && color.a < 1.0 {
            ctx.theme.colors.page.lerp(color.with_alpha(1.0), color.a)
        } else {
            color
        };
        cmds.push(Cmd::Rect {
            rect,
            radii,
            paint: if p.gradient.is_some() {
                Paint::Solid(color)
            } else {
                theme_paint(ctx.theme, color, rect)
            },
        });
    }
    if let Some(g) = &p.gradient {
        cmds.push(Cmd::Rect {
            rect,
            radii,
            paint: gradient_paint(g, rect),
        });
    }
    // An inset shadow is inside the border, over the fill, and under the border, the text and
    // what is in the box.
    if p.shadows.iter().any(|s| s.inset) {
        let w = p.border.map_or(0.0, |(w, _)| w);
        let inside = rect.inset(Edges::all(w));
        let inner = Radii {
            tl: (radii.tl - w).max(0.0),
            tr: (radii.tr - w).max(0.0),
            br: (radii.br - w).max(0.0),
            bl: (radii.bl - w).max(0.0),
        };
        for s in p.shadows.iter().rev().filter(|s| s.inset) {
            cmds.push(Cmd::Shadow {
                rect: inside,
                radii: inner,
                offset: s.offset,
                blur: s.blur,
                spread: s.spread,
                color: s.color,
                inset: true,
            });
        }
    }
    let border_spec = p
        .border
        .zip(look.border)
        .filter(|((w, _), _)| *w > 0.0)
        .map(|((w, _), c)| (w, c));
    let border_w = border_spec.map_or(0.0, |(w, _)| w);
    let clips = n.clips();
    if !clips && let Some((width, color)) = border_spec {
        cmds.push(Cmd::Border {
            rect,
            radii,
            widths: Edges::all(width),
            colors: Edges::all(color),
            kind: BorderKind::Solid,
        });
    }
    if clips {
        let clip_rect = if border_w > 0.0 {
            rect.inset(Edges::all(border_w))
        } else {
            rect
        };
        let clip_radii = if border_w > 0.0 {
            radii.shrink(Edges::all(border_w))
        } else {
            radii
        };
        cmds.push(Cmd::PushClip {
            rect: clip_rect,
            radii: clip_radii,
        });
    }
    if let Some(paint) = &p.icon {
        let inner = inner_rect(rect, n.border, n.padding);
        icon::draw(paint, inner, look.text, n.rtl, ctx.scale, res.icons, cmds);
    }
    if let Some(spec) = p.path.as_deref() {
        let inner = inner_rect(rect, n.border, n.padding);
        path_cmd(
            spec,
            ctx.theme,
            n.anim.as_deref(),
            &n.shaped,
            inner,
            look.trim,
            cmds,
        );
    }
    if let Some(spec) = p.drawn.as_deref() {
        let inner = inner_rect(rect, n.border, n.padding);
        if let Some(cmd) = crate::drawn::command(spec, n.played, inner, ctx.scale, &n.drawn) {
            let rounded = radii != Radii::ZERO;
            if rounded {
                cmds.push(Cmd::PushClip { rect: inner, radii });
            }
            cmds.push(cmd);
            if rounded {
                cmds.push(Cmd::PopClip);
            }
        }
    }
    if p.image.is_some() || p.video.is_some() {
        let inner = inner_rect(rect, n.border, n.padding);
        // A video shows its poster until its first frame comes.
        let frame = n.video.as_ref().and_then(|v| v.frame.as_ref());
        if let Some(frame) = frame {
            video_frame(n, frame, inner, radii, cmds);
        } else if p.image.is_some() {
            picture(n, inner, radii, look.fill.is_some(), ctx, cmds);
        }
    }
    if p.part == Part::Grip {
        grip(rect, ctx.theme.colors.text_faint, cmds);
    }
    rich::paint_under(n, (dx, dy), cmds);
    if let Some(layout) = &n.text {
        let origin = Point::new(
            rect.x + n.border[3] + n.padding[3],
            rect.y + n.border[0] + n.padding[0],
        );
        let field = field_of(nodes, i);
        let mut ink = look.text;
        if field.is_some() {
            if p.part == Part::Placeholder {
                ink = ctx.theme.colors.text_muted;
            }
            if child_disabled {
                ink = ink.with_alpha(ink.a * 0.5);
            }
        }
        let mut colors = match &p.para.spans {
            Some(spans) => rich::run_colors(spans, ink),
            None => Arc::from([ink]),
        };
        let editing = field.filter(|&(f, _)| ctx.focus == Some(f)).map(|(f, st)| {
            let props = nodes[f].props.field.as_deref();
            (
                st,
                props.is_some_and(|f| f.read_only),
                props
                    .and_then(|f| f.caret)
                    .unwrap_or(ctx.theme.colors.text_strong),
            )
        });
        // A field whose text is drawn clear (an editor that draws its text under it) still
        // shows what an input method composes, and the line under it: in the caret's colour,
        // or the strongest text when that is clear too.
        let mut composing_ink = ink;
        if let Some((st, _, caret_ink)) = editing
            && p.part == Part::Text
            && ink.a == 0.0
            && let Some(range) = st.buf.preedit_range()
        {
            composing_ink = if caret_ink.a > 0.0 {
                caret_ink
            } else {
                ctx.theme.colors.text_strong
            };
            // `field::part_els` makes the composition a run of its own, after the text before
            // it.
            let mut runs = colors.to_vec();
            if let Some(c) = runs.get_mut(usize::from(range.start > 0)) {
                *c = composing_ink;
            }
            colors = runs.into();
        }
        if let Some((st, _, _)) = editing {
            selection(st, layout, origin, ctx.theme.colors.selection, cmds);
        }
        if let Some(range) = &n.selected
            && layout.text_len == p.text.as_deref().map_or(0, str::len)
        {
            if range.is_empty() {
                // Caret browsing: a caret that does not blink.
                let c = layout.caret_rect(range.start);
                cmds.push(Cmd::Rect {
                    rect: Rect::new(origin.x + c.x, origin.y + c.y, CARET_WIDTH, c.h),
                    radii: Radii::ZERO,
                    paint: Paint::Solid(ink),
                });
            } else {
                highlight(
                    layout,
                    range.clone(),
                    origin,
                    ctx.theme.colors.selection,
                    cmds,
                );
            }
        }
        if !n.found.is_empty() && layout.text_len == p.text.as_deref().map_or(0, str::len) {
            found(&n.found, layout, origin, &ctx.theme.colors, cmds);
        }
        if let Some((_, st)) = field.filter(|_| p.part == Part::Text) {
            marks(st, layout, origin, &ctx.theme.colors, cmds);
        }
        let sheen = p.sheen.as_ref().filter(|_| !layout.glyphs.is_empty());
        // The words lit by a band of light: drawn once in a layer of their own, which a mask
        // of the band's opacity at its place on the laid-out lines then takes from. The layer
        // holds the lines where they are drawn (a line aligned to the centre or the end, or
        // right to left, starts past the layout's start).
        let sheen_at = sheen.map(|sh| {
            let em = layout.em;
            let pad = 2.0 + 0.3 * em;
            let (x0, x1) = layout.lines.iter().fold((f32::MAX, f32::MIN), |(a, b), l| {
                (a.min(l.x), b.max(l.x + l.width))
            });
            let bounds = Rect::new(
                origin.x + x0 - pad,
                origin.y - pad,
                (x1 - x0) + pad * 2.0,
                layout.size.h + pad * 2.0,
            );
            cmds.push(Cmd::PushLayer(Layer {
                id: SHEEN_LAYER | i as u64,
                bounds,
                radii: Radii::ZERO,
                // A hair under one: a layer at one is drawn inline, and the mask would then
                // take from what is under the words too.
                opacity: 1.0 - f32::EPSILON,
                transform: Projective::IDENTITY,
                blend: BlendMode::Normal,
                filters: Vec::new(),
                effect: None,
                backdrop: Vec::new(),
            }));
            (sh, bounds)
        });
        cmds.push(Cmd::Text {
            origin,
            layout: Arc::clone(layout),
            colors,
        });
        if let Some((sh, bounds)) = sheen_at {
            cmds.push(Cmd::PushLayer(Layer {
                id: SHEEN_MASK_LAYER | i as u64,
                bounds,
                radii: Radii::ZERO,
                opacity: 1.0,
                transform: Projective::IDENTITY,
                blend: BlendMode::DestinationIn,
                filters: Vec::new(),
                effect: None,
                backdrop: Vec::new(),
            }));
            sheen_mask(sh, layout, origin, bounds, n.anim.as_deref(), cmds);
            cmds.push(Cmd::PopLayer);
            cmds.push(Cmd::PopLayer);
        }
        if let Some((f, st)) = field.filter(|_| p.part == Part::Text) {
            spelling(
                st,
                layout,
                origin,
                ctx.focus == Some(f),
                ctx.theme.colors.misspelled,
                cmds,
            );
        }
        if let Some((st, read_only, caret_ink)) = editing {
            composition(st, layout, origin, composing_ink, cmds);
            if !read_only {
                let empty = p.part == Part::Placeholder;
                caret(st, layout, origin, empty, caret_ink, cmds);
            }
        }
        rich::paint_over(nodes, i, look.text, (dx, dy), cmds);
    }
    Opened {
        child_disabled,
        inner: (here.0 + n.shift.0, here.1 + n.shift.1),
        rect,
        radii,
        radius: look.radius,
        opacity,
        layer,
        fades,
        layer_at,
        eff_off,
        dx,
        dy,
        border_spec,
        clips,
        has_clip_path: p.clip_path.is_some(),
        has_scroll: n.scroll.is_some(),
        hovered: n.hovered,
        pressed: n.pressed,
    }
}

/// Draws what the node at `i` has over its children (its scroll bars, the border of a box that
/// clips, its focus ring) and ends what `open` began.
#[inline(never)]
fn close(
    nodes: &[Node],
    i: usize,
    ctx: &Ctx,
    open: &Opened,
    res: &mut PaintResources<'_>,
    cmds: &mut Vec<Cmd>,
) {
    let Opened {
        rect,
        radii,
        radius,
        opacity,
        layer,
        fades,
        layer_at,
        eff_off,
        dx,
        dy,
        border_spec,
        clips,
        has_clip_path,
        has_scroll,
        ..
    } = *open;
    if has_scroll && let Some(sc) = &nodes[i].scroll {
        bars(
            rect,
            sc,
            nodes[i].props.scroll,
            &ctx.theme.scrollbar,
            nodes[i].rtl,
            cmds,
        );
    }
    if clips {
        cmds.push(Cmd::PopClip);
        if let Some((width, color)) = border_spec {
            cmds.push(Cmd::Border {
                rect,
                radii,
                widths: Edges::all(width),
                colors: Edges::all(color),
                kind: BorderKind::Solid,
            });
        }
    }
    if has_clip_path {
        cmds.push(Cmd::PopPathClip);
    }
    if ctx.ring == Some(i) && !nodes[i].props.field.as_deref().is_some_and(|f| f.plain) {
        let color = nodes[i].props.focus_ring.unwrap_or_else(|| {
            if nodes[i].props.field.is_some() {
                ctx.theme.colors.focus_ring
            } else {
                ring_color()
            }
        });
        // In a layer of its own (turned, sunk by a press, fading) the ring goes with the
        // element; otherwise it waits for the element's siblings, and is drawn over them.
        let out: &mut Vec<Cmd> = if layer { &mut *cmds } else { &mut res.ring };
        let cut = cut_around(nodes, i, ctx, dx, dy);
        let mut draw = |around: Rect, offset: f32, radius: [f32; 4]| {
            let reach = offset + RING_WIDTH;
            let outer = Rect::new(
                around.x - reach,
                around.y - reach,
                around.w + 2.0 * reach,
                around.h + 2.0 * reach,
            );
            let grown = radius.map(|r| r + reach);
            let (outer, radius) = match cut {
                Some(cut) => ring_within(outer, grown, around, radius, cut),
                None => (outer, grown),
            };
            out.push(Cmd::Border {
                rect: outer,
                radii: corners(radius).clamp_to(outer.size()),
                widths: Edges::all(RING_WIDTH),
                colors: Edges::all(color),
                kind: BorderKind::Solid,
            });
        };
        if nodes[i].frags.is_empty() {
            draw(rect, RING_OFFSET, radius);
        } else {
            // A link that wraps has a ring around each of its pieces.
            for f in &nodes[i].frags {
                draw(moved(*f, dx, dy), FRAGMENT_RING_OFFSET, [2.0; 4]);
            }
        }
    }
    if layer {
        let one = (fades && cmds.len() == layer_at + 2)
            .then(|| faded(&cmds[layer_at + 1], opacity.clamp(0.0, 1.0)))
            .flatten();
        match one {
            Some(one) => {
                // Drawn where the layer would have put it.
                cmds.truncate(layer_at);
                push_translated(
                    std::slice::from_ref(&one),
                    eff_off.0 as f32,
                    eff_off.1 as f32,
                    cmds,
                );
            }
            None => cmds.push(Cmd::PopLayer),
        }
    }
}

/// Keeps what the node at `i` drew, `drawn`, to be drawn again as it is while nothing about it
/// changes.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn keep_paint(
    nodes: &mut [Node],
    i: usize,
    ctx: &Ctx,
    disabled: bool,
    off: (f64, f64),
    open: &Opened,
    drawn: &[Cmd],
) {
    let has_layer = drawn.iter().any(|c| matches!(c, Cmd::PushLayer(_)));
    // Free redundant caches on unkeyed/non-memo children once absorbed by this parent so
    // deep static subtrees hold ~1x command memory rather than duplicating at every level.
    let n_kids = nodes[i].children.len();
    for k in 0..n_kids {
        let c = nodes[i].children[k];
        if nodes[c].props.key.is_none() && nodes[c].memo_version.is_none() {
            nodes[c].paint = None;
        }
    }
    nodes[i].paint = Some(Box::new(PaintCache {
        stretches: std::cell::OnceCell::new(),
        cmds: drawn.to_vec(),
        env_hash: ctx.env_hash,
        disabled,
        hovered: open.hovered,
        pressed: open.pressed,
        off,
        has_layer,
    }));
}

/// The overlay bars of a scroll view drawn in `rect`: a track that fades in as the bar expands
/// under the pointer, and the thumb, all as visible as the view's `idle` time leaves them.
fn bars(
    rect: Rect,
    sc: &scroll::Scroll,
    props: scroll::ScrollProps,
    tb: &crate::theme::Scrollbar,
    rtl: bool,
    cmds: &mut Vec<Cmd>,
) {
    let alpha = sc.alpha(tb);
    if alpha <= 0.0 {
        return;
    }
    let active = sc.hover_axis.map(|ax| (ax, sc.hover_t));
    let fade = |c: Color| c.with_alpha(c.a * alpha);
    for bar in scroll::bars(rect, sc, props, tb, active, rtl)
        .into_iter()
        .flatten()
    {
        let expand = match active {
            Some((ax, t)) if ax == bar.axis => {
                let t = t.clamp(0.0, 1.0);
                1.0 - (1.0 - t) * (1.0 - t)
            }
            _ => 0.0,
        };
        let r = match bar.axis {
            Axis::X => bar.track.h,
            Axis::Y => bar.track.w,
        } / 2.0;
        let hovered = sc.grab.or(sc.over) == Some(bar.axis);
        if hovered || expand > 0.01 {
            let track_alpha = if hovered { expand.max(0.05) } else { expand };
            cmds.push(Cmd::Rect {
                rect: bar.track,
                radii: Radii::all(r),
                paint: Paint::Solid(fade(tb.track.with_alpha(tb.track.a * track_alpha))),
            });
        }
        let color = if expand <= 0.0 {
            tb.thumb
        } else if expand >= 1.0 {
            tb.thumb_active
        } else {
            tb.thumb.lerp(tb.thumb_active, expand)
        };
        cmds.push(Cmd::Rect {
            rect: bar.thumb,
            radii: Radii::all(r),
            paint: Paint::Solid(fade(color)),
        });
    }
}

/// The field a text node is the text of, and what it holds.
fn field_of(nodes: &[Node], i: usize) -> Option<(usize, &FieldState)> {
    let n = &nodes[i];
    if !matches!(n.props.part, Part::Text | Part::Placeholder) {
        return None;
    }
    let f = n.parent.and_then(|v| nodes[v].parent)?;
    nodes[f].field.as_deref().map(|st| (f, st))
}

/// The highlight of the selection of a field that has the focus, a rectangle for each line it
/// is on. A composition replaces the selection, so there is none to draw while it goes on.
fn selection(
    st: &FieldState,
    layout: &weft_text::TextLayout,
    origin: Point,
    color: Color,
    cmds: &mut Vec<Cmd>,
) {
    let sel = st.buf.selection();
    let shown = st.shown();
    if sel.is_empty() || st.buf.is_composing() || layout.text_len != shown.len() {
        return;
    }
    for r in layout.selection_rects(shown.range(sel)) {
        let rect = moved(r, origin.x, origin.y);
        cmds.push(Cmd::Rect {
            rect,
            radii: Radii::all(2.0).clamp_to(rect.size()),
            paint: Paint::Solid(color),
        });
    }
}

/// The highlight of text that is selected outside fields: a rectangle for each line the bytes
/// `range` of the text are on.
fn highlight(
    layout: &weft_text::TextLayout,
    range: std::ops::Range<usize>,
    origin: Point,
    color: Color,
    cmds: &mut Vec<Cmd>,
) {
    for r in layout.selection_rects(range) {
        let rect = moved(r, origin.x, origin.y);
        cmds.push(Cmd::Rect {
            rect,
            radii: Radii::all(2.0).clamp_to(rect.size()),
            paint: Paint::Solid(color),
        });
    }
}

/// The command of a vector `spec` in `inner`: a line whose values changed morphs to them. Out
/// of `node`, so the frame of its recursion keeps none of this.
fn path_cmd(
    spec: &crate::vector::PathSpec,
    theme: &Theme,
    anim: Option<&crate::motion::Anim>,
    shaped: &crate::vector::ShapedCell,
    inner: Rect,
    trim: (f32, f32),
    cmds: &mut Vec<Cmd>,
) {
    match anim.and_then(|a| a.morph_path()) {
        Some(path) => {
            let morphed = crate::vector::PathSpec {
                path: Arc::new(path),
                ..spec.clone()
            };
            cmds.extend(crate::vector::command(&morphed, theme, inner, trim, shaped));
        }
        None => cmds.extend(crate::vector::command(spec, theme, inner, trim, shaped)),
    }
}

/// The mask of a text's sheen (`El::text_sheen`), inside the layer `bounds`: the band runs
/// along the lines in reading order, as one line laid end to end, each line in its own
/// direction; the node's sweep says how far along it is. Each line takes the strip of the
/// layer down to the next line's top, so the strips meet without overlapping.
fn sheen_mask(
    sh: &crate::el::Sheen,
    layout: &weft_text::TextLayout,
    origin: Point,
    bounds: Rect,
    anim: Option<&crate::motion::Anim>,
    cmds: &mut Vec<Cmd>,
) {
    let total: f32 = layout.lines.iter().map(|l| l.width).sum();
    let sweep = anim.map_or(1.0, crate::motion::Anim::sweep);
    let half = sh.band / 2.0;
    let mut along = -half + sweep * (total + sh.band);
    for (k, line) in layout.lines.iter().enumerate() {
        let top = if k == 0 { bounds.y } else { origin.y + line.y };
        let bottom = layout
            .lines
            .get(k + 1)
            .map_or(bounds.y + bounds.h, |next| origin.y + next.y);
        let centre = if line.rtl {
            origin.x + line.x + line.width - along
        } else {
            origin.x + line.x + along
        };
        let y = origin.y + line.y + line.height / 2.0;
        cmds.push(Cmd::Rect {
            rect: Rect::new(bounds.x, top, bounds.w, (bottom - top).max(0.0)),
            radii: Radii::ZERO,
            paint: Paint::Linear {
                start: Point::new(centre - half, y),
                end: Point::new(centre + half, y),
                stops: Arc::clone(&sh.stops),
                repeat: false,
            },
        });
        along -= line.width;
    }
}

/// What a search is drawn as: a tint behind each match, one box for each line it is on, and a
/// stronger one, outlined, behind the current match. The text does not move.
fn found(
    found: &[(std::ops::Range<usize>, bool)],
    layout: &weft_text::TextLayout,
    origin: Point,
    colors: &crate::theme::Colors,
    cmds: &mut Vec<Cmd>,
) {
    let tint = colors.warning;
    for (range, current) in found {
        for r in layout.selection_rects(range.clone()) {
            let rect = moved(r, origin.x, origin.y);
            let radii = Radii::all(3.0).clamp_to(rect.size());
            let alpha = if *current { 0.6 } else { 0.35 };
            cmds.push(Cmd::Rect {
                rect,
                radii,
                paint: Paint::Solid(tint.with_alpha(tint.a * alpha)),
            });
            if *current {
                cmds.push(Cmd::Border {
                    rect,
                    radii,
                    widths: Edges::all(1.5),
                    colors: Edges::all(colors.text_strong.with_alpha(0.7)),
                    kind: BorderKind::Solid,
                });
            }
        }
    }
}

/// What marks of a field look like: a rounded tint behind each, one box for each line it is on,
/// and a line under a link.
fn marks(
    st: &FieldState,
    layout: &weft_text::TextLayout,
    origin: Point,
    colors: &crate::theme::Colors,
    cmds: &mut Vec<Cmd>,
) {
    if st.buf.marks().is_empty() {
        return;
    }
    let shown = st.shown();
    if layout.text_len != shown.len() {
        return;
    }
    for m in st.buf.marks() {
        for r in layout.selection_rects(shown.range(m.range.clone())) {
            let r = moved(r, origin.x, origin.y);
            if m.is_link() {
                cmds.push(Cmd::Rect {
                    rect: Rect::new(r.x, r.bottom() - 2.0, r.w, 1.0),
                    radii: Radii::ZERO,
                    paint: Paint::Solid(colors.accent),
                });
            } else {
                cmds.push(Cmd::Rect {
                    rect: r,
                    radii: Radii::all(4.0).clamp_to(r.size()),
                    paint: Paint::Solid(colors.accent.with_alpha(colors.accent.a * 0.18)),
                });
            }
        }
    }
}

/// Upper bound on wave dots emitted for a single spelling-underline rect so huge spans cannot OOM.
const MAX_SPELLING_DOTS: usize = 4096;

/// Emits the dotted wave under a single misspelled text rect.
fn spelling_dots(r: Rect, color: Color, cmds: &mut Vec<Cmd>) {
    const DOT: f32 = 1.5;
    const STEP: f32 = 2.5;
    let right = r.right();
    let bottom = r.bottom();
    if !r.x.is_finite()
        || !r.y.is_finite()
        || !r.w.is_finite()
        || !r.h.is_finite()
        || !right.is_finite()
        || !bottom.is_finite()
        || r.w <= 0.0
    {
        return;
    }
    let steps = ((r.w / STEP).ceil() as usize).min(MAX_SPELLING_DOTS);
    for i in 0..steps {
        let x = r.x + i as f32 * STEP;
        if x >= right {
            break;
        }
        let w = DOT.min(right - x);
        let y = bottom - DOT - 0.5 - if i % 2 == 1 { 0.0 } else { 1.5 };
        cmds.push(Cmd::Rect {
            rect: Rect::new(x, y, w, DOT),
            radii: Radii::ZERO,
            paint: Paint::Solid(color),
        });
    }
}

/// The line under each word of a field that a spelling checker says is wrong: dots, every
/// other one a little lower, so that it reads as a wave at the size of text. The word the caret is
/// in is left alone while the field has the focus.
fn spelling(
    st: &FieldState,
    layout: &weft_text::TextLayout,
    origin: Point,
    focused: bool,
    color: Color,
    cmds: &mut Vec<Cmd>,
) {
    if layout.text_len != st.buf.display_text().len()
        || !origin.x.is_finite()
        || !origin.y.is_finite()
    {
        return;
    }
    for range in st.spell.shown(&st.buf, focused) {
        for r in layout.selection_rects(range) {
            spelling_dots(moved(r, origin.x, origin.y), color, cmds);
        }
    }
}

/// A line under the composition in a field, thicker under the active clause or part the input
/// method marks. Multi-clause compositions draw segmented underlines with a small visual gap
/// between clauses so clause boundaries remain legible.
fn composition(
    st: &FieldState,
    layout: &weft_text::TextLayout,
    origin: Point,
    color: Color,
    cmds: &mut Vec<Cmd>,
) {
    let Some(range) = st.buf.preedit_range() else {
        return;
    };
    let mut line = |range: std::ops::Range<usize>, thickness: f32, gap: f32| {
        for r in layout.selection_rects(range) {
            let r = moved(r, origin.x, origin.y);
            let inset = (gap * 0.5).min((r.w - 1.0).max(0.0) * 0.5);
            cmds.push(Cmd::Rect {
                rect: Rect::new(
                    r.x + inset,
                    r.bottom() - thickness - 1.0,
                    (r.w - 2.0 * inset).max(0.0),
                    thickness,
                ),
                radii: Radii::ZERO,
                paint: Paint::Solid(color),
            });
        }
    };
    let clauses = st.buf.preedit_clauses();
    if clauses.is_empty() {
        line(range, 1.0, 0.0);
        if let Some(marked) = st.buf.preedit_cursor().filter(|c| !c.is_empty()) {
            line(marked, 2.0, 0.0);
        }
    } else {
        let gap = if clauses.len() > 1 { 2.0 } else { 0.0 };
        for clause in clauses {
            let thickness = if clause.selected { 2.0 } else { 1.0 };
            line(clause.range, thickness, gap);
        }
    }
}

/// The caret of a field that has the focus, while it is in its shown half of the blink.
fn caret(
    st: &FieldState,
    layout: &weft_text::TextLayout,
    origin: Point,
    empty: bool,
    color: Color,
    cmds: &mut Vec<Cmd>,
) {
    if !st.caret_on {
        return;
    }
    // With nothing typed the layout is the placeholder's, and the caret is before it.
    let shown = st.shown();
    let at = if empty {
        Some(0)
    } else if st.buf.is_composing() {
        st.buf.preedit_cursor().map(|c| shown.at_display(c.end))
    } else if st.buf.selection().is_empty() {
        Some(shown.at(st.buf.head()))
    } else {
        None
    };
    let Some(at) = at.filter(|_| empty || layout.text_len == shown.len()) else {
        return;
    };
    let c = layout.caret_rect(at);
    cmds.push(Cmd::Rect {
        rect: Rect::new(origin.x + c.x, origin.y + c.y, CARET_WIDTH, c.h),
        radii: Radii::ZERO,
        paint: Paint::Solid(color),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use weft_gfx::GradientStop;

    fn stops() -> Arc<[GradientStop]> {
        Arc::from([
            GradientStop {
                offset: 0.0,
                color: Color::BLACK,
            },
            GradientStop {
                offset: 1.0,
                color: Color::WHITE,
            },
        ])
    }

    #[test]
    fn spelling_dots_terminates_and_stays_bounded_on_extreme_rects() {
        let mut cmds = Vec::new();
        // Normal word rect produces alternating wave dots.
        spelling_dots(Rect::new(10.0, 20.0, 10.0, 16.0), Color::BLACK, &mut cmds);
        assert_eq!(cmds.len(), 4);

        // Large x where x + 2.5 == x in f32 must terminate without hanging or OOMing.
        cmds.clear();
        spelling_dots(Rect::new(1e8, 0.0, 20.0, 16.0), Color::BLACK, &mut cmds);
        assert!(cmds.len() <= 8, "expected bounded dots, got {}", cmds.len());

        // Non-finite dimensions or bounds must emit nothing.
        for bad in [
            Rect::new(0.0, 0.0, f32::INFINITY, 16.0),
            Rect::new(0.0, 0.0, f32::NAN, 16.0),
            Rect::new(f32::NAN, 0.0, 20.0, 16.0),
            Rect::new(0.0, f32::INFINITY, 20.0, 16.0),
            Rect::new(f32::MAX, 0.0, f32::MAX, 16.0),
            Rect::new(0.0, 0.0, 0.0, 16.0),
            Rect::new(0.0, 0.0, -5.0, 16.0),
        ] {
            cmds.clear();
            spelling_dots(bad, Color::BLACK, &mut cmds);
            assert!(cmds.is_empty(), "expected no dots for {bad:?}");
        }

        // Huge finite width is capped at MAX_SPELLING_DOTS.
        cmds.clear();
        spelling_dots(Rect::new(0.0, 0.0, 1e6, 16.0), Color::BLACK, &mut cmds);
        assert_eq!(cmds.len(), MAX_SPELLING_DOTS);
    }

    #[test]
    fn inner_rect_clamps_negative_dimensions_and_sanitizes_non_finite_insets() {
        let clamped = inner_rect(
            Rect::new(10.0, 20.0, 12.0, 8.0),
            [4.0, 4.0, 4.0, 4.0],
            [10.0, 10.0, 10.0, 10.0],
        );
        assert_eq!(clamped, Rect::new(24.0, 34.0, 0.0, 0.0));

        let sanitized = inner_rect(
            Rect::new(0.0, 0.0, 40.0, 30.0),
            [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 2.0],
            [3.0, f32::NAN, 1.0, 4.0],
        );
        assert_eq!(sanitized, Rect::new(6.0, 3.0, 34.0, 26.0));
    }

    #[test]
    fn gradient_paint_sanitizes_non_finite_angles_and_centers() {
        let rect = Rect::new(10.0, 20.0, 100.0, 50.0);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            match gradient_paint(
                &Gradient::Linear {
                    angle: bad,
                    stops: stops(),
                },
                rect,
            ) {
                Paint::Linear { start, end, .. } => {
                    assert!(start.x.is_finite() && start.y.is_finite());
                    assert!(end.x.is_finite() && end.y.is_finite());
                }
                other => panic!("expected linear paint, got {other:?}"),
            }

            match gradient_paint(
                &Gradient::Radial {
                    center: Point::new(bad, bad),
                    stops: stops(),
                },
                rect,
            ) {
                Paint::Radial { center, radius, .. } => {
                    assert!(center.x.is_finite() && center.y.is_finite());
                    assert!(radius.w.is_finite() && radius.h.is_finite());
                    assert!(radius.w >= 0.01 && radius.h >= 0.01);
                }
                other => panic!("expected radial paint, got {other:?}"),
            }

            match gradient_paint(
                &Gradient::Conic {
                    center: Point::new(bad, bad),
                    angle: bad,
                    stops: stops(),
                },
                rect,
            ) {
                Paint::Conic { center, start, .. } => {
                    assert!(center.x.is_finite() && center.y.is_finite());
                    assert!(start.is_finite());
                }
                other => panic!("expected conic paint, got {other:?}"),
            }
        }
    }
}
