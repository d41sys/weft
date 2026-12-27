//! [`Background`]: decorative layers behind a section (a glow of gradient, dots, a grid, lines,
//! grain, a spotlight) and a soft mask that fades them out, drawn by weft from the theme's
//! colours, with ready-made looks ([`BackgroundVariant`]). The GPU counterparts are the shader
//! presets ([`ShaderBackdrop`](crate::ShaderBackdrop)).

use weft::{Color, Cx, El, Key, Path, Point, Rect, Theme, col, el, path};

use crate::effects::{FxPointer, PointerGet, rand01, theme_palette};
use crate::look::snappy;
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
    /// Where the edge is, as a fraction of the way from the point to the farthest corner.
    pub reach: f32,
    /// How strongly it is drawn, `0.0..=1.0`.
    pub opacity: f32,
}

impl Default for GradientLayer {
    fn default() -> Self {
        GradientLayer {
            at: (0.5, 0.0),
            start: None,
            end: None,
            reach: 0.7,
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
    /// The colour of the lines (the theme's line, its strong line in dark themes, when `None`).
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
    /// The colour of the lines (the theme's line, its strong line in dark themes, when `None`).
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

/// A fine grain: square specks `size` px on a side, scattered over about `density` of the
/// spots a few specks apart, the same pattern every time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrainLayer {
    /// The side of a speck, px.
    pub size: f32,
    /// How many of the spots hold a speck, `0.0..=1.0`.
    pub density: f32,
    /// The colour of the specks (the theme's strong text when `None`).
    pub color: Option<Color>,
    /// How strongly they are drawn, `0.0..=1.0`.
    pub opacity: f32,
}

impl Default for GrainLayer {
    fn default() -> Self {
        GrainLayer {
            size: 1.0,
            density: 0.35,
            color: None,
            opacity: 0.06,
        }
    }
}

/// A ready-made look for a [`Background`], from the theme's colours at a quiet contrast. A
/// layer the app sets itself takes the place of the look's layer of that kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundVariant {
    /// A field of fine dots that fades out from the middle.
    DotGrid,
    /// Ruled square cells that fade out from the middle of the top edge.
    FadedGrid,
    /// Soft glows of the accent (of the warning tone when the accent is a grey), from the top
    /// and from the bottom corner on the end side.
    Glow,
    /// Soft glows of the theme's colour family from each corner, blending into one another.
    Mesh,
    /// A fine grain of specks over the surface.
    Grain,
    /// Fine diagonal lines that fade out from the middle.
    Diagonal,
    /// A glow of the accent (as [`Glow`](Self::Glow)) over a faint grid that follows the pointer once bound to an
    /// [`FxPointer`] ([`Background::follow`]); it rests at the top while the pointer is away.
    Spotlight,
    /// Architectural plus (`+`) crosshairs spaced across the surface, fading softly from the middle.
    PlusGrid,
    /// Concentric circular rings radiating from the center, fading softly toward the edges.
    Concentric,
    /// Subtle geometric honeycomb hexagonal grid fading softly from the middle.
    HexGrid,
    /// Layered multi-hue northern-lights ribbons sweeping gently across the top band.
    Aurora,
    /// Clean evenly spaced vertical architectural bands fading softly toward the bottom.
    Stripes,
}

/// A field of crisp `+` crosshairs spaced `spacing` px apart with half-arm `arm` px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlusLayer {
    /// Distance between crosshairs, px.
    pub spacing: f32,
    /// Half-length of each arm, px.
    pub arm: f32,
    /// Stroke thickness, px.
    pub thickness: f32,
    /// Colour of the crosshairs (theme's strong line when `None`).
    pub color: Option<Color>,
    /// Opacity, `0.0..=1.0`.
    pub opacity: f32,
}

impl Default for PlusLayer {
    fn default() -> Self {
        PlusLayer {
            spacing: 28.0,
            arm: 3.5,
            thickness: 1.0,
            color: None,
            opacity: 0.85,
        }
    }
}

/// Concentric rings `step` px apart around `(at.0, at.1)` (fractions of the box).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingsLayer {
    /// Centre as fractions of `(w, h)`.
    pub at: (f32, f32),
    /// Radial step between successive rings, px.
    pub step: f32,
    /// Stroke thickness, px.
    pub thickness: f32,
    /// Colour of the rings (theme's line, its strong line in dark themes, when `None`).
    pub color: Option<Color>,
    /// Opacity, `0.0..=1.0`.
    pub opacity: f32,
}

impl Default for RingsLayer {
    fn default() -> Self {
        RingsLayer {
            at: (0.5, 0.5),
            step: 36.0,
            thickness: 1.0,
            color: None,
            opacity: 0.9,
        }
    }
}

/// A flat-topped honeycomb hex lattice with circumradius `radius` px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HexLayer {
    /// Circumradius of each hexagon, px.
    pub radius: f32,
    /// Stroke thickness, px.
    pub thickness: f32,
    /// Colour of the edges (theme's line, its strong line in dark themes, when `None`).
    pub color: Option<Color>,
    /// Opacity, `0.0..=1.0`.
    pub opacity: f32,
}

impl Default for HexLayer {
    fn default() -> Self {
        HexLayer {
            radius: 24.0,
            thickness: 1.0,
            color: None,
            opacity: 0.8,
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

/// The specks of a grain over `w` × `h` px, `size` px each, as one path: one spot every
/// `size * 3` px holds a speck with a chance of `density`, nudged within its spot so no rows
/// show and set on whole px so it stays sharp. The same pattern every time.
pub(crate) fn grain_path(w: f32, h: f32, size: f32, density: f32) -> Path {
    /// Any fixed seed: the grain is decoration, the same on every run.
    const SEED: u64 = 0x0067_7261_696E;
    let s = size.max(0.5);
    let cell = s * 3.0;
    let (nx, ny) = ((w / cell).ceil() as u64, (h / cell).ceil() as u64);
    let density = density.clamp(0.0, 1.0);
    let mut p = Path::new();
    for j in 0..ny {
        for i in 0..nx {
            // Keyed by its cell alone, so the grain stays put when the box changes size.
            let n = (j << 32) | i;
            if rand01(SEED, n, 0) >= density {
                continue;
            }
            let spot = |at: u64, nudge: f32, end: f32| {
                (at as f32 * cell + nudge * (cell - s)).round().min(end - s)
            };
            let (x, y) = (
                spot(i, rand01(SEED, n, 1), w),
                spot(j, rand01(SEED, n, 2), h),
            );
            p.move_to(Point::new(x, y))
                .line_to(Point::new(x + s, y))
                .line_to(Point::new(x + s, y + s))
                .line_to(Point::new(x, y + s));
            p.close();
        }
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

/// Plus (`+`) crosshairs over `w` × `h` px, as one path.
pub(crate) fn plus_grid_path(w: f32, h: f32, spacing: f32, arm: f32) -> Path {
    let s = spacing.max(4.0);
    let a = arm.max(1.0);
    let mut p = Path::new();
    for c in dot_centres(w, h, s) {
        p.move_to(Point::new(c.x - a, c.y))
            .line_to(Point::new(c.x + a, c.y));
        p.move_to(Point::new(c.x, c.y - a))
            .line_to(Point::new(c.x, c.y + a));
    }
    p
}

/// Concentric circular rings `step` px apart centred at `(cx, cy)` covering `w` × `h` px.
pub(crate) fn concentric_path(w: f32, h: f32, at: (f32, f32), step: f32) -> Path {
    let s = step.max(4.0);
    let center = Point::new(w * at.0, h * at.1);
    let max_r = center.x.max(w - center.x).hypot(center.y.max(h - center.y));
    let mut p = Path::new();
    let mut r = s;
    while r <= max_r + s {
        p.move_to(Point::new(center.x + r, center.y));
        p.arc(center, r, r, 0.0, std::f32::consts::TAU);
        p.close();
        r += s;
    }
    p
}

/// Honeycomb hexagonal grid of circumradius `radius` px over `w` × `h` px.
pub(crate) fn hex_grid_path(w: f32, h: f32, radius: f32) -> Path {
    let r = radius.max(6.0);
    let dx = 1.5 * r;
    let dy = r * 3.0_f32.sqrt();
    let cols = (w / dx).ceil() as i32 + 2;
    let rows = (h / dy).ceil() as i32 + 2;
    let mut p = Path::new();
    for col_i in -1..=cols {
        let cx = col_i as f32 * dx;
        let y_off = if col_i.rem_euclid(2) == 1 {
            dy * 0.5
        } else {
            0.0
        };
        for row_i in -1..=rows {
            let cy = row_i as f32 * dy + y_off;
            for side in 0..6 {
                let a0 = (side as f32) * std::f32::consts::FRAC_PI_3;
                let a1 = ((side + 1) as f32) * std::f32::consts::FRAC_PI_3;
                // Draw only the 3 unique edges per cell (sides 0, 1, 2) to avoid double strokes.
                if side < 3 {
                    p.move_to(Point::new(cx + r * a0.cos(), cy + r * a0.sin()))
                        .line_to(Point::new(cx + r * a1.cos(), cy + r * a1.sin()));
                }
            }
        }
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

/// Decorative layers behind content: glows ([`GradientLayer`]), dots ([`DotsLayer`]), a grid
/// ([`GridLayer`]), lines ([`LinesLayer`]) and grain ([`GrainLayer`]), drawn in that order, all
/// of them seen through an optional mask ([`Background::mask`]) that fades them out toward the
/// edges. A look ([`Background::variant`]) sets the layers in one call. Children are laid out
/// on top.
///
/// The layers are drawn at the size of the background: give it one ([`Background::size`]), or
/// it is as wide as the window, as tall as `height`, and cut to the box it ends up in. It is
/// decoration, and hidden from tools; its children are not.
pub struct Background<S> {
    key: Key,
    width: Option<f32>,
    height: f32,
    variant: Option<BackgroundVariant>,
    gradients: Vec<GradientLayer>,
    dots: Option<DotsLayer>,
    grid: Option<GridLayer>,
    lines: Option<LinesLayer>,
    grain: Option<GrainLayer>,
    plus: Option<PlusLayer>,
    rings: Option<RingsLayer>,
    hex: Option<HexLayer>,
    mask: Option<(f32, f32, f32)>,
    linear_mask: Option<(f32, f32, f32)>,
    pointer: Option<(FxPointer, PointerGet<S>)>,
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
            variant: None,
            gradients: Vec::new(),
            dots: None,
            grid: None,
            lines: None,
            grain: None,
            plus: None,
            rings: None,
            hex: None,
            mask: None,
            linear_mask: None,
            pointer: None,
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

    /// One of the ready-made looks. A layer or mask the app sets itself takes the place of the
    /// look's of that kind.
    pub fn variant(mut self, variant: BackgroundVariant) -> Self {
        self.variant = Some(variant);
        self
    }

    /// Adds a glow (several may be added; they are drawn in the order they were added).
    pub fn gradient(mut self, layer: GradientLayer) -> Self {
        self.gradients.push(layer);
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

    /// Adds a fine grain.
    pub fn grain(mut self, layer: GrainLayer) -> Self {
        self.grain = Some(layer);
        self
    }

    /// Adds a field of `+` crosshairs.
    pub fn plus(mut self, layer: PlusLayer) -> Self {
        self.plus = Some(layer);
        self
    }

    /// Adds concentric circular rings.
    pub fn rings(mut self, layer: RingsLayer) -> Self {
        self.rings = Some(layer);
        self
    }

    /// Adds a honeycomb hex lattice.
    pub fn hex(mut self, layer: HexLayer) -> Self {
        self.hex = Some(layer);
        self
    }

    /// The layers fade out from a circle `radius` px round `(x, y)` (fractions of the
    /// background).
    pub fn mask(mut self, x: f32, y: f32, radius: f32) -> Self {
        self.mask = Some((x, y, radius));
        self.linear_mask = None;
        self
    }

    /// The layers fade out along a line at `angle` degrees clockwise from up, solid until `from`
    /// and gone by `to` (`0.0..=1.0`).
    pub fn mask_linear(mut self, angle: f32, from: f32, to: f32) -> Self {
        self.linear_mask = Some((angle, from.clamp(0.0, 1.0), to.clamp(0.0, 1.0)));
        self.mask = None;
        self
    }

    /// For [`BackgroundVariant::Spotlight`]: the spotlight follows the pointer that `get`
    /// finds in the state, to the nearest of the [`FxPointer`]'s zones, on the theme's snappy
    /// spring; the view runs again only when the pointer comes into another zone. The pointer
    /// is read over the whole background, children included. Other looks ignore it.
    pub fn follow(mut self, pointer: &FxPointer, get: PointerGet<S>) -> Self {
        self.pointer = Some((*pointer, get));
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

    /// The layers of the look that the app has not set itself.
    fn with_look(mut self, t: &Theme, rtl: bool, w: f32, h: f32) -> Self {
        let Some(v) = self.variant else {
            return self;
        };
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let reach = w.max(h);
        // A glow toward a side is mirrored in right-to-left text, so a glow on the end side
        // stays on the end side.
        let glow = |at: (f32, f32), start: Color, reach| GradientLayer {
            at: (if rtl { 1.0 - at.0 } else { at.0 }, at.1),
            start: Some(start),
            reach,
            ..GradientLayer::default()
        };
        let family = theme_palette(t).map(|col| glow_hue(t, col));
        match v {
            BackgroundVariant::DotGrid => {
                self.dots.get_or_insert(DotsLayer {
                    spacing: 18.0,
                    radius: 1.0,
                    ..DotsLayer::default()
                });
                self.mask.get_or_insert((0.5, 0.5, reach * 0.55));
            }
            BackgroundVariant::FadedGrid => {
                self.grid.get_or_insert(GridLayer {
                    cell: 40.0,
                    ..GridLayer::default()
                });
                self.mask.get_or_insert((0.5, 0.0, reach * 0.65));
            }
            BackgroundVariant::Glow => {
                if self.gradients.is_empty() {
                    let a = if dark { 0.14 } else { 0.22 };
                    let hue = family[0];
                    self.gradients
                        .push(glow((0.5, 0.0), hue.with_alpha(a), 0.65));
                    self.gradients
                        .push(glow((1.0, 1.0), hue.with_alpha(a * 0.6), 0.55));
                }
            }
            BackgroundVariant::Mesh => {
                if self.gradients.is_empty() {
                    let a = if dark { 0.14 } else { 0.26 };
                    let spots = [(0.1, 0.15), (0.9, 0.05), (0.85, 0.95), (0.2, 0.9)];
                    for (at, col) in spots.into_iter().zip(family) {
                        self.gradients.push(glow(at, col.with_alpha(a), 0.6));
                    }
                }
            }
            BackgroundVariant::Grain => {
                self.grain.get_or_insert(GrainLayer {
                    opacity: if dark { 0.14 } else { 0.12 },
                    ..GrainLayer::default()
                });
            }
            BackgroundVariant::Diagonal => {
                self.lines.get_or_insert(LinesLayer {
                    spacing: 9.0,
                    opacity: 0.8,
                    ..LinesLayer::default()
                });
                self.mask.get_or_insert((0.5, 0.5, reach * 0.55));
            }
            BackgroundVariant::Spotlight => {
                self.grid.get_or_insert(GridLayer {
                    cell: 32.0,
                    color: Some(c.line_strong),
                    opacity: 0.6,
                    ..GridLayer::default()
                });
                let at = self.pointer.and_then(|(p, _)| p.at()).unwrap_or(SPOT_REST);
                self.mask.get_or_insert((at.0, at.1, SPOT_RADIUS));
            }
            BackgroundVariant::PlusGrid => {
                self.plus.get_or_insert(PlusLayer::default());
                if self.linear_mask.is_none() {
                    self.mask.get_or_insert((0.5, 0.5, reach * 0.58));
                }
            }
            BackgroundVariant::Concentric => {
                self.rings.get_or_insert(RingsLayer::default());
                if self.linear_mask.is_none() {
                    self.mask.get_or_insert((0.5, 0.5, reach * 0.58));
                }
            }
            BackgroundVariant::HexGrid => {
                self.hex.get_or_insert(HexLayer::default());
                if self.linear_mask.is_none() {
                    self.mask.get_or_insert((0.5, 0.5, reach * 0.58));
                }
            }
            BackgroundVariant::Aurora => {
                if self.gradients.is_empty() {
                    let a = if dark { 0.18 } else { 0.24 };
                    self.gradients
                        .push(glow((0.2, 0.05), family[0].with_alpha(a), 0.72));
                    self.gradients
                        .push(glow((0.55, 0.12), family[1].with_alpha(a * 0.85), 0.68));
                    self.gradients
                        .push(glow((0.88, 0.08), family[2].with_alpha(a * 0.75), 0.62));
                }
                if self.mask.is_none() {
                    self.linear_mask.get_or_insert((180.0, 0.35, 1.0));
                }
            }
            BackgroundVariant::Stripes => {
                self.lines.get_or_insert(LinesLayer {
                    spacing: 24.0,
                    angle: 0.0,
                    opacity: 0.75,
                    ..LinesLayer::default()
                });
                if self.mask.is_none() {
                    self.linear_mask.get_or_insert((180.0, 0.25, 1.0));
                }
            }
        }
        self
    }

    /// Builds the background.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (w, h) = (self.width.unwrap_or(cx.size().0), self.height);
        let rtl = cx.direction() == Some(weft::Direction::Rtl);
        let me = self.with_look(t, rtl, w, h);
        let c = &t.colors;
        let k = me.key.as_str().to_owned();
        let mut layers = el().size(w, h);
        for g in &me.gradients {
            let start = g.start.unwrap_or(c.accent.with_alpha(0.35));
            let end = g.end.unwrap_or(Color::TRANSPARENT);
            layers = layers.child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(w, h)
                    .radial_gradient_at(
                        g.at.0,
                        g.at.1,
                        [(0.0, start), (g.reach.clamp(0.05, 1.0), end)],
                    )
                    .opacity(g.opacity.clamp(0.0, 1.0)),
            );
        }
        if let Some(d) = me.dots {
            layers = layers.child(
                pattern(dots_path(w, h, d.spacing, d.radius), w, h)
                    .path_fill(d.color.unwrap_or(c.line_strong))
                    .opacity(d.opacity.clamp(0.0, 1.0)),
            );
        }
        // The line of a frame is too faint for a pattern on a dark page.
        let hairline = if t.scheme.is_dark() {
            c.line_strong
        } else {
            c.line
        };
        if let Some(g) = me.grid {
            let mut e = pattern(grid_path(w, h, g.cell), w, h)
                .path_stroke(g.color.unwrap_or(hairline), g.thickness.max(0.25))
                .opacity(g.opacity.clamp(0.0, 1.0));
            if let Some((on, off)) = g.dash {
                e = e.stroke_dash(vec![on.max(0.5), off.max(0.5)]);
            }
            layers = layers.child(e);
        }
        if let Some(l) = me.lines {
            layers = layers.child(
                pattern(lines_path(w, h, l.spacing, l.angle), w, h)
                    .path_stroke(l.color.unwrap_or(hairline), l.thickness.max(0.25))
                    .opacity(l.opacity.clamp(0.0, 1.0)),
            );
        }
        if let Some(g) = me.grain {
            layers = layers.child(
                pattern(grain_path(w, h, g.size, g.density), w, h)
                    .path_fill(g.color.unwrap_or(c.text_strong))
                    .opacity(g.opacity.clamp(0.0, 1.0)),
            );
        }
        if let Some(pl) = me.plus {
            layers = layers.child(
                pattern(plus_grid_path(w, h, pl.spacing, pl.arm), w, h)
                    .path_stroke(pl.color.unwrap_or(c.line_strong), pl.thickness.max(0.25))
                    .opacity(pl.opacity.clamp(0.0, 1.0)),
            );
        }
        if let Some(rg) = me.rings {
            layers = layers.child(
                pattern(concentric_path(w, h, rg.at, rg.step), w, h)
                    .path_stroke(rg.color.unwrap_or(hairline), rg.thickness.max(0.25))
                    .opacity(rg.opacity.clamp(0.0, 1.0)),
            );
        }
        if let Some(hx) = me.hex {
            layers = layers.child(
                pattern(hex_grid_path(w, h, hx.radius), w, h)
                    .path_stroke(hx.color.unwrap_or(hairline), hx.thickness.max(0.25))
                    .opacity(hx.opacity.clamp(0.0, 1.0)),
            );
        }
        let layers = match (me.mask, me.linear_mask) {
            (Some((x, y, r)), _) => Mask::radial(format!("{k}:mask"), w, h, layers)
                .at(x, y)
                .radius(r)
                .build(cx),
            (None, Some((angle, from, to))) => {
                Mask::linear(format!("{k}:mask"), w, h, angle, layers)
                    .fade(from, to)
                    .build(cx)
            }
            (None, None) => layers,
        };
        let mut back = el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .a11y_hidden(true)
            .child(layers);
        let follow_spot = me.variant == Some(BackgroundVariant::Spotlight) || me.pointer.is_some();
        if follow_spot {
            // The glow of the spotlight, over the pattern and moved on a spring.
            let at = me.pointer.and_then(|(p, _)| p.at());
            let (fx, fy) = at.unwrap_or(SPOT_REST);
            let r = SPOT_RADIUS * 1.2;
            let a =
                if t.scheme.is_dark() { 0.14 } else { 0.16 } * if at.is_some() { 1.0 } else { 0.7 };
            back = back.child(
                el().key(format!("{k}:spot"))
                    .absolute()
                    .left(fx * w - r)
                    .top(fy * h - r)
                    .size(r * 2.0, r * 2.0)
                    .radial_gradient([
                        (0.0, glow_hue(t, theme_palette(t)[0]).with_alpha(a)),
                        (0.7, Color::TRANSPARENT),
                    ])
                    // The spring the mask's window moves on, so the two move as one.
                    .animate(snappy(t)),
            );
        }
        let mut out = el()
            .key(me.key)
            .h(h)
            .clip()
            .child(back)
            .child(col().w_full().h_full().children(me.children));
        if let Some((_, get)) = me.pointer {
            // The view runs again only when the pointer comes into another zone.
            out = out
                .on_pointer_move_with(move |s, a, p| {
                    if !get(s).place(p.x / w, p.y / h) {
                        a.view_unchanged();
                    }
                })
                .on_hover_with(move |s, _, on| {
                    if !on {
                        get(s).clear();
                    }
                });
        }
        out = match me.width {
            Some(w) => out.w(w),
            None => out.w_full(),
        };
        if me.radius > 0.0 {
            out = out.radius(me.radius);
        }
        out
    }
}

/// A glow's hue for the scheme: on a dark one, mixed with white so it lights the surface
/// instead of muddying it.
fn glow_hue(t: &Theme, hue: Color) -> Color {
    if t.scheme.is_dark() {
        hue.lerp(Color::WHITE, 0.35)
    } else {
        hue
    }
}

/// Where the spotlight of [`BackgroundVariant::Spotlight`] rests while the pointer is away, as
/// fractions of the background.
const SPOT_REST: (f32, f32) = (0.5, 0.3);

/// The radius of the grid a spotlight shows, px.
const SPOT_RADIUS: f32 = 150.0;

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

    #[test]
    fn grain_stays_in_the_box_and_spreads_over_it() {
        let b = grain_path(200.0, 100.0, 1.0, 0.35).bounds();
        assert!(b.x >= 0.0 && b.y >= 0.0 && b.x + b.w <= 200.0 && b.y + b.h <= 100.0);
        assert!(b.w > 190.0 && b.h > 90.0, "specks reach every edge: {b:?}");
        assert!(grain_path(200.0, 100.0, 1.0, 0.0).is_empty());
    }

    #[test]
    fn plus_concentric_and_hex_patterns_generate_non_empty_bounds() {
        let pb = plus_grid_path(160.0, 120.0, 28.0, 3.5).bounds();
        assert!(pb.w > 100.0 && pb.h > 80.0);
        let cb = concentric_path(160.0, 120.0, (0.5, 0.5), 32.0).bounds();
        assert!(cb.w >= 120.0 && cb.h >= 120.0);
        let hb = hex_grid_path(160.0, 120.0, 24.0).bounds();
        assert!(hb.w >= 160.0 && hb.h >= 120.0);
    }
}
