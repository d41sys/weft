//! [`Background`]: decorative layers behind a section (a glow of gradient, dots, a grid, lines)
//! and a soft mask that fades them out, drawn by weft from the theme's colours. The GPU
//! counterparts are the shader presets ([`ShaderBackdrop`](crate::ShaderBackdrop)).

use weft::{Color, Cx, El, Key, Path, Point, Rect, col, el, path};

use crate::mask::Mask;

/// A glow: a radial gradient from `start` at a point to `end` at the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientLayer {
    /// Where the glow is brightest, as fractions of the background (`(0.5, 0.0)`: the middle of
    /// the top edge).
    pub at: (f32, f32),
    /// The colour at the point (the accent's wash when `None`).
    pub start: Option<Color>,
    /// The colour at the edge (clear when `None`).
    pub end: Option<Color>,
    /// How strongly it is drawn, `0.0..=1.0`.
    pub opacity: f32,
}

impl Default for GradientLayer {
    fn default() -> Self {
        GradientLayer {
            at: (0.5, 0.0),
            start: None,
            end: None,
            opacity: 1.0,
        }
    }
}

/// A field of dots `spacing` px apart, `radius` px round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DotsLayer {
    /// The distance between the middles of two dots, px.
    pub spacing: f32,
    /// The radius of a dot, px.
    pub radius: f32,
    /// The colour of the dots (the theme's strong line when `None`).
    pub color: Option<Color>,
    /// How strongly they are drawn, `0.0..=1.0`.
    pub opacity: f32,
}

impl Default for DotsLayer {
    fn default() -> Self {
        DotsLayer {
            spacing: 16.0,
            radius: 1.0,
            color: None,
            opacity: 1.0,
        }
    }
}

/// Square cells `cell` px on a side, ruled with lines `thickness` px wide (dashed when `dash`
/// is set: the length of a dash and of a gap, px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLayer {
    /// The side of a cell, px.
    pub cell: f32,
    /// The width of a line, px.
    pub thickness: f32,
    /// A dash pattern for the lines.
    pub dash: Option<(f32, f32)>,
    /// The colour of the lines (the theme's line when `None`).
    pub color: Option<Color>,
    /// How strongly they are drawn, `0.0..=1.0`.
    pub opacity: f32,
}

impl Default for GridLayer {
    fn default() -> Self {
        GridLayer {
            cell: 32.0,
            thickness: 1.0,
            dash: None,
            color: None,
            opacity: 1.0,
        }
    }
}

/// Parallel lines `spacing` px apart at `angle` degrees clockwise from up (0: upright, 90:
/// level, 45: rising to the right).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinesLayer {
    /// The distance between two lines, px.
    pub spacing: f32,
    /// The width of a line, px.
    pub thickness: f32,
    /// The direction of the lines, degrees clockwise from up.
    pub angle: f32,
    /// The colour of the lines (the theme's line when `None`).
    pub color: Option<Color>,
    /// How strongly they are drawn, `0.0..=1.0`.
    pub opacity: f32,
}

impl Default for LinesLayer {
    fn default() -> Self {
        LinesLayer {
            spacing: 12.0,
            thickness: 1.0,
            angle: 45.0,
            color: None,
            opacity: 1.0,
        }
    }
}

/// The centres of the dots of a field `spacing` px apart over `w` × `h` px, starting half a
/// spacing in.
pub fn dot_centres(w: f32, h: f32, spacing: f32) -> Vec<Point> {
    let s = spacing.max(2.0);
    let (nx, ny) = ((w / s).ceil() as usize, (h / s).ceil() as usize);
    let mut out = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            out.push(Point::new((i as f32 + 0.5) * s, (j as f32 + 0.5) * s));
        }
    }
    out
}

/// The dots of a field over `w` × `h` px, as one path.
pub(crate) fn dots_path(w: f32, h: f32, spacing: f32, radius: f32) -> Path {
    let mut p = Path::new();
    let r = radius.max(0.25);
    for c in dot_centres(w, h, spacing) {
        p.move_to(Point::new(c.x + r, c.y));
        p.arc(c, r, r, 0.0, std::f32::consts::TAU);
        p.close();
    }
    p
}

/// The rules of a grid of `cell` px cells over `w` × `h` px, as one path.
pub(crate) fn grid_path(w: f32, h: f32, cell: f32) -> Path {
    let s = cell.max(2.0);
    let mut p = Path::new();
    let mut x = 0.0;
    while x <= w {
        p.move_to(Point::new(x, 0.0)).line_to(Point::new(x, h));
        x += s;
    }
    let mut y = 0.0;
    while y <= h {
        p.move_to(Point::new(0.0, y)).line_to(Point::new(w, y));
        y += s;
    }
    p
}

/// Parallel lines `spacing` px apart at `angle` degrees clockwise from up over `w` × `h` px, as
/// one path (each long enough to cross the whole box).
pub(crate) fn lines_path(w: f32, h: f32, spacing: f32, angle: f32) -> Path {
    let s = spacing.max(2.0);
    let a = angle.to_radians();
    let (dir, normal) = ((a.sin(), -a.cos()), (a.cos(), a.sin()));
    let (mx, my) = (w * 0.5, h * 0.5);
    let reach = w.hypot(h) * 0.5 + s;
    let n = (reach / s).ceil() as i32;
    let mut p = Path::new();
    for k in -n..=n {
        let off = k as f32 * s;
        let (ox, oy) = (mx + normal.0 * off, my + normal.1 * off);
        p.move_to(Point::new(ox - dir.0 * reach, oy - dir.1 * reach))
            .line_to(Point::new(ox + dir.0 * reach, oy + dir.1 * reach));
    }
    p
}

/// A pattern path stretched over `w` × `h` px at the top left of what it is in.
pub(crate) fn pattern<S>(p: Path, w: f32, h: f32) -> El<S> {
    path(p)
        .view_box(Rect::new(0.0, 0.0, w, h))
        .size(w, h)
        .absolute()
        .left(0.0)
        .top(0.0)
}

/// Decorative layers behind content (Once UI's `Background`): a glow ([`GradientLayer`]), dots
/// ([`DotsLayer`]), a grid ([`GridLayer`]) and lines ([`LinesLayer`]), drawn in that order,
/// all of them seen through an optional radial mask ([`Background::mask`]) that fades them out
/// toward the edges. Children are laid out on top.
///
/// The layers are drawn at the size of the background: give it one ([`Background::size`]), or
/// it is as wide as the window, as tall as `height`, and cut to the box it ends up in. It is
/// decoration, and hidden from tools; its children are not.
pub struct Background<S> {
    key: Key,
    width: Option<f32>,
    height: f32,
    gradient: Option<GradientLayer>,
    dots: Option<DotsLayer>,
    grid: Option<GridLayer>,
    lines: Option<LinesLayer>,
    mask: Option<(f32, f32, f32)>,
    radius: f32,
    children: Vec<El<S>>,
}

impl<S: 'static> Background<S> {
    /// An empty background 240 px tall.
    pub fn new(key: impl Into<Key>) -> Background<S> {
        Background {
            key: key.into(),
            width: None,
            height: 240.0,
            gradient: None,
            dots: None,
            grid: None,
            lines: None,
            mask: None,
            radius: 0.0,
            children: Vec::new(),
        }
    }

    /// The size of the background, px.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = Some(width.max(1.0));
        self.height = height.max(1.0);
        self
    }

    /// The height of the background, px (it takes the width of what it is in).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(1.0);
        self
    }

    /// Adds a glow.
    pub fn gradient(mut self, layer: GradientLayer) -> Self {
        self.gradient = Some(layer);
        self
    }

    /// Adds a field of dots.
    pub fn dots(mut self, layer: DotsLayer) -> Self {
        self.dots = Some(layer);
        self
    }

    /// Adds a grid.
    pub fn grid(mut self, layer: GridLayer) -> Self {
        self.grid = Some(layer);
        self
    }

    /// Adds lines.
    pub fn lines(mut self, layer: LinesLayer) -> Self {
        self.lines = Some(layer);
        self
    }

    /// The layers fade out from a circle `radius` px round `(x, y)` (fractions of the
    /// background).
    pub fn mask(mut self, x: f32, y: f32, radius: f32) -> Self {
        self.mask = Some((x, y, radius));
        self
    }

    /// Rounds the corners, px.
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = px.max(0.0);
        self
    }

    /// Appends content drawn over the layers.
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    /// Builds the background.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let (w, h) = (self.width.unwrap_or(cx.size().0), self.height);
        let mut layers = el().size(w, h);
        if let Some(g) = self.gradient {
            let start = g.start.unwrap_or(c.accent.with_alpha(0.35));
            let end = g.end.unwrap_or(Color::TRANSPARENT);
            layers = layers.child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(w, h)
                    .radial_gradient_at(g.at.0, g.at.1, [(0.0, start), (0.7, end)])
                    .opacity(g.opacity.clamp(0.0, 1.0)),
            );
        }
        if let Some(d) = self.dots {
            layers = layers.child(
                pattern(dots_path(w, h, d.spacing, d.radius), w, h)
                    .path_fill(d.color.unwrap_or(c.line_strong))
                    .opacity(d.opacity.clamp(0.0, 1.0)),
            );
        }
        if let Some(g) = self.grid {
            let mut e = pattern(grid_path(w, h, g.cell), w, h)
                .path_stroke(g.color.unwrap_or(c.line), g.thickness.max(0.25))
                .opacity(g.opacity.clamp(0.0, 1.0));
            if let Some((on, off)) = g.dash {
                e = e.stroke_dash(vec![on.max(0.5), off.max(0.5)]);
            }
            layers = layers.child(e);
        }
        if let Some(l) = self.lines {
            layers = layers.child(
                pattern(lines_path(w, h, l.spacing, l.angle), w, h)
                    .path_stroke(l.color.unwrap_or(c.line), l.thickness.max(0.25))
                    .opacity(l.opacity.clamp(0.0, 1.0)),
            );
        }
        let layers = match self.mask {
            Some((x, y, r)) => Mask::radial(format!("{k}:mask"), w, h, layers)
                .at(x, y)
                .radius(r)
                .build(cx),
            None => layers,
        };
        let mut out = el()
            .key(self.key)
            .h(h)
            .clip()
            .child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .a11y_hidden(true)
                    .child(layers),
            )
            .child(col().w_full().h_full().children(self.children));
        out = match self.width {
            Some(w) => out.w(w),
            None => out.w_full(),
        };
        if self.radius > 0.0 {
            out = out.radius(self.radius);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_cover_the_box_a_spacing_apart() {
        let dots = dot_centres(64.0, 32.0, 16.0);
        assert_eq!(dots.len(), 8);
        assert_eq!(dots[0], Point::new(8.0, 8.0));
        assert_eq!(dots[5], Point::new(24.0, 24.0));
    }

    #[test]
    fn lines_reach_past_every_corner() {
        let b = lines_path(100.0, 50.0, 10.0, 45.0).bounds();
        assert!(b.x <= 0.0 && b.y <= 0.0 && b.x + b.w >= 100.0 && b.y + b.h >= 50.0);
    }
}
