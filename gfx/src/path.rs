//! Paths: the outline of a shape as lines, quadratic and cubic curves and arcs, and what is
//! made of one to be drawn: its flattened polygons for a fill, and the polygons of its stroke,
//! with joins, caps, dashes and a trimmed part of its length.
//!
//! Everything here is plain geometry in the path's own space; the renderer takes the polygons to
//! pixels and counts the pixels they cover (`raster`).

use std::f32::consts::{PI, TAU};
use std::hash::{Hash, Hasher};

use weft_base::{Point, Radii, Rect, Transform};

/// One step of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    /// Starts a new piece at the point.
    Move(Point),
    /// Draws a straight line to the point.
    Line(Point),
    /// A curve to the second point, pulled toward the first.
    Quad(Point, Point),
    /// A curve to the third point, pulled toward the first two.
    Cubic(Point, Point, Point),
    /// Draws a line back to where the piece began and ends it.
    Close,
}

/// A shape's outline: pieces made of lines and curves, open or closed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    segs: Vec<Seg>,
}

/// Which pixels a fill covers where a path crosses itself or has pieces inside pieces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FillRule {
    /// Inside where the outline winds around the point at all: a star drawn in one stroke is
    /// full.
    #[default]
    NonZero,
    /// Inside where a line out of the point crosses the outline an odd number of times: the
    /// middle of that star is a hole, and so is a piece inside another.
    EvenOdd,
}

/// How a stroke ends where a piece of the path ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cap {
    /// Square at the end point.
    #[default]
    Butt,
    /// A half circle past the end point.
    Round,
    /// Square, half the width past the end point.
    Square,
}

/// How a stroke turns a corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Join {
    /// The outer edges run on to meet in a point, unless that point is too far out (see
    /// `Stroke::miter_limit`), when the corner is cut off as a bevel.
    #[default]
    Miter,
    /// Rounded arc joining the outer edges around the corner.
    Round,
    /// The corner is cut off straight.
    Bevel,
}

/// Dashes: the lengths of what is drawn and what is left, in turn, along each piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Dash {
    /// Lengths of a dash, a gap, a dash, … ; with an odd count the list is run through twice,
    /// so that `[4]` is 4 on and 4 off.
    pub array: Vec<f32>,
    /// How far into the pattern each piece starts.
    pub offset: f32,
}

impl Dash {
    /// Creates a dash pattern from alternating dash/gap lengths with zero offset.
    pub fn new(array: impl Into<Vec<f32>>) -> Dash {
        Dash {
            array: array.into(),
            offset: 0.0,
        }
    }

    /// Sets how far into the dash pattern each contour starts.
    pub fn offset(mut self, offset: f32) -> Dash {
        self.offset = offset;
        self
    }
}

/// The part of a path's length a stroke is drawn on, as fractions of the length of all its
/// pieces together: `0.0..0.25` is the first quarter. A stroke whose `end` is before its `start`
/// wraps: it runs to the end of the length and goes on from the beginning. Moving both along is
/// how a spinner turns; moving `end` is how a ring fills or a check is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trim {
    /// Fractional start along the total path length (`0.0..=1.0`).
    pub start: f32,
    /// Fractional end along the total path length (`0.0..=1.0`).
    pub end: f32,
}

impl Trim {
    /// The entire path (`0.0..=1.0`).
    pub const WHOLE: Trim = Trim {
        start: 0.0,
        end: 1.0,
    };

    /// Creates a trim covering `start` to `end` (wrapping when `end < start`).
    pub fn new(start: f32, end: f32) -> Trim {
        Trim { start, end }
    }

    /// The ranges of 0 to 1 this covers, in order.
    fn ranges(self) -> Vec<(f32, f32)> {
        let (s, e) = (self.start, self.end);
        if !s.is_finite() || !e.is_finite() {
            return Vec::new();
        }
        if e >= s {
            let (s, e) = (s.clamp(0.0, 1.0), e.clamp(0.0, 1.0));
            return if e > s { vec![(s, e)] } else { Vec::new() };
        }
        // Wraps: from `start` to the end, and from the beginning to `end`.
        let (s, e) = (s.clamp(0.0, 1.0), e.clamp(0.0, 1.0));
        let mut out = Vec::new();
        if e > 0.0 {
            out.push((0.0, e));
        }
        if s < 1.0 {
            out.push((s, 1.0));
        }
        out
    }
}

/// How a path is stroked. The width and the dash lengths are in the path's own units, and are
/// scaled with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// Stroke width in path units.
    pub width: f32,
    /// Shape drawn at open endpoints.
    pub cap: Cap,
    /// Shape drawn at corners between segments.
    pub join: Join,
    /// The longest a mitred corner may be, as a multiple of half the width; beyond it the
    /// corner is a bevel.
    pub miter_limit: f32,
    /// Optional dash pattern applied along the path.
    pub dash: Option<Dash>,
    /// Optional fractional subrange of the path length to stroke.
    pub trim: Option<Trim>,
}

impl Stroke {
    /// Creates a solid stroke of `width` with butt caps, miter joins, and a miter limit of `4.0`.
    pub fn new(width: f32) -> Stroke {
        Stroke {
            width,
            cap: Cap::Butt,
            join: Join::Miter,
            miter_limit: 4.0,
            dash: None,
            trim: None,
        }
    }

    /// Sets the endpoint cap style.
    pub fn cap(mut self, cap: Cap) -> Stroke {
        self.cap = cap;
        self
    }

    /// Sets the corner join style.
    pub fn join(mut self, join: Join) -> Stroke {
        self.join = join;
        self
    }

    /// Sets the miter limit ratio.
    pub fn miter_limit(mut self, limit: f32) -> Stroke {
        self.miter_limit = limit;
        self
    }

    /// Applies a dash pattern to the stroke.
    pub fn dash(mut self, dash: Dash) -> Stroke {
        self.dash = Some(dash);
        self
    }

    /// Trims the stroked portion of the path to `start..end`.
    pub fn trim(mut self, start: f32, end: f32) -> Stroke {
        self.trim = Some(Trim::new(start, end));
        self
    }
}

/// A closed outline of straight edges (the last edge runs back to the first point), or, for a
/// piece of a path that is flattened for stroking, a run of points that may be open.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Poly {
    pub pts: Vec<Point>,
    pub closed: bool,
}

fn dist(a: Point, b: Point) -> f32 {
    (b.x - a.x).hypot(b.y - a.y)
}

impl Path {
    /// Creates an empty path.
    pub fn new() -> Path {
        Path::default()
    }

    /// Returns the path's recorded segments.
    pub fn segments(&self) -> &[Seg] {
        &self.segs
    }

    /// Returns `true` if the path has no segments.
    pub fn is_empty(&self) -> bool {
        self.segs.is_empty()
    }

    /// Starts a new subpath at `p`.
    pub fn move_to(&mut self, p: Point) -> &mut Path {
        self.segs.push(Seg::Move(p));
        self
    }

    /// Appends a straight line segment to `p`.
    pub fn line_to(&mut self, p: Point) -> &mut Path {
        self.segs.push(Seg::Line(p));
        self
    }

    /// Appends a quadratic Bézier curve with control point `c` and endpoint `p`.
    pub fn quad_to(&mut self, c: Point, p: Point) -> &mut Path {
        self.segs.push(Seg::Quad(c, p));
        self
    }

    /// Appends a cubic Bézier curve with control points `c1`, `c2` and endpoint `p`.
    pub fn cubic_to(&mut self, c1: Point, c2: Point, p: Point) -> &mut Path {
        self.segs.push(Seg::Cubic(c1, c2, p));
        self
    }

    /// Closes the current subpath with a line back to its starting point.
    pub fn close(&mut self) -> &mut Path {
        self.segs.push(Seg::Close);
        self
    }

    /// Where the pen is: the end of the last step, or where the piece began after a `close`.
    pub fn current(&self) -> Option<Point> {
        let mut start = None;
        let mut at = None;
        for s in &self.segs {
            match *s {
                Seg::Move(p) => {
                    start = Some(p);
                    at = Some(p);
                }
                Seg::Line(p) | Seg::Quad(_, p) | Seg::Cubic(_, _, p) => at = Some(p),
                Seg::Close => at = start,
            }
        }
        at
    }

    /// An arc of the ellipse that has `center` and radii `rx`, `ry`, from the angle `start` and
    /// through `sweep`, both in radians: angles run clockwise on the screen from the
    /// positive x axis, so a positive `sweep` goes clockwise. It is joined to the pen by a line
    /// when the pen is somewhere else, and starts the path when there is none.
    pub fn arc(&mut self, center: Point, rx: f32, ry: f32, start: f32, sweep: f32) -> &mut Path {
        if !(center.x.is_finite()
            && center.y.is_finite()
            && rx.is_finite()
            && ry.is_finite()
            && start.is_finite()
            && sweep.is_finite())
            || rx <= 0.0
            || ry <= 0.0
            || sweep == 0.0
        {
            return self;
        }
        let from = Point::new(center.x + rx * start.cos(), center.y + ry * start.sin());
        if !from.x.is_finite() || !from.y.is_finite() {
            return self;
        }
        match self.current() {
            None => {
                self.move_to(from);
            }
            Some(p) if dist(p, from) > 1e-4 => {
                self.line_to(from);
            }
            _ => {}
        }
        let sweep = sweep.clamp(-TAU, TAU);
        let n = (sweep.abs() / (PI / 2.0)).ceil().max(1.0) as usize;
        let step = sweep / n as f32;
        // Each piece of at most a quarter turn is a cubic with handles of this length.
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let mut a = start;
        for _ in 0..n {
            let b = a + step;
            let (sa, ca) = a.sin_cos();
            let (sb, cb) = b.sin_cos();
            let c1 = Point::new(center.x + rx * (ca - k * sa), center.y + ry * (sa + k * ca));
            let c2 = Point::new(center.x + rx * (cb + k * sb), center.y + ry * (sb - k * cb));
            let to = Point::new(center.x + rx * cb, center.y + ry * sb);
            self.cubic_to(c1, c2, to);
            a = b;
        }
        self
    }

    /// An arc from the pen to `to` along an ellipse of radii `rx`, `ry` turned by `rotation`
    /// radians, as the SVG path command `A` has it: of the four such arcs, `large` takes the one
    /// that is more than half the ellipse, and `sweep` the one that is drawn clockwise. Radii
    /// too small to reach are grown until they do.
    pub fn arc_to(
        &mut self,
        rx: f32,
        ry: f32,
        rotation: f32,
        large: bool,
        sweep: bool,
        to: Point,
    ) -> &mut Path {
        if !(rx.is_finite()
            && ry.is_finite()
            && rotation.is_finite()
            && to.x.is_finite()
            && to.y.is_finite())
        {
            return self;
        }
        let Some(from) = self.current() else {
            return self.move_to(to);
        };
        if !from.x.is_finite() || !from.y.is_finite() {
            return self;
        }
        let (mut rx, mut ry) = (rx.abs(), ry.abs());
        if dist(from, to) < 1e-6 {
            return self;
        }
        if rx < 1e-6 || ry < 1e-6 {
            return self.line_to(to);
        }
        let (s, c) = rotation.sin_cos();
        // The middle of the chord in the ellipse's own axes.
        let (dx, dy) = ((from.x - to.x) * 0.5, (from.y - to.y) * 0.5);
        let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
        let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
        if lambda > 1.0 {
            let k = lambda.sqrt();
            rx *= k;
            ry *= k;
        }
        let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
        let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
        let mut k = if den > 0.0 {
            (num / den).max(0.0).sqrt()
        } else {
            0.0
        };
        if large == sweep {
            k = -k;
        }
        let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
        let center = Point::new(
            c * cx1 - s * cy1 + (from.x + to.x) * 0.5,
            s * cx1 + c * cy1 + (from.y + to.y) * 0.5,
        );
        let angle = |ux: f32, uy: f32| uy.atan2(ux);
        let theta1 = angle((x1 - cx1) / rx, (y1 - cy1) / ry);
        let theta2 = angle((-x1 - cx1) / rx, (-y1 - cy1) / ry);
        let mut delta = theta2 - theta1;
        if sweep && delta < 0.0 {
            delta += TAU;
        } else if !sweep && delta > 0.0 {
            delta -= TAU;
        }
        // The arc of the unrotated ellipse, turned about the centre and put where it belongs.
        if !(rx.is_finite()
            && ry.is_finite()
            && center.x.is_finite()
            && center.y.is_finite()
            && theta1.is_finite()
            && delta.is_finite())
        {
            return self.line_to(to);
        }
        let mut tmp = Path::new();
        tmp.arc(Point::ZERO, rx, ry, theta1, delta);
        let turn = Transform::rotate(rotation).then(&Transform::translate(center.x, center.y));
        let before = self.segs.len();
        for seg in tmp.segs.iter().skip(1) {
            match *seg {
                Seg::Cubic(a, b, p) => {
                    self.cubic_to(turn.apply(a), turn.apply(b), turn.apply(p));
                }
                Seg::Line(p) => {
                    self.line_to(turn.apply(p));
                }
                _ => {}
            }
        }
        // The last point is the one that was asked for, not one reached by rounding.
        if self.segs.len() > before {
            if let Some(Seg::Cubic(_, _, p)) = self.segs.last_mut() {
                *p = to;
            }
        } else {
            self.line_to(to);
        }
        self
    }

    /// A closed rectangle.
    pub fn rect(r: Rect) -> Path {
        let mut p = Path::new();
        p.move_to(Point::new(r.x, r.y))
            .line_to(Point::new(r.right(), r.y))
            .line_to(Point::new(r.right(), r.bottom()))
            .line_to(Point::new(r.x, r.bottom()))
            .close();
        p
    }

    /// A closed rectangle with rounded corners.
    pub fn rounded_rect(r: Rect, radii: Radii) -> Path {
        let q = radii.clamp_to(r.size());
        if q.is_zero() {
            return Path::rect(r);
        }
        let mut p = Path::new();
        p.move_to(Point::new(r.x + q.tl, r.y));
        p.line_to(Point::new(r.right() - q.tr, r.y));
        p.arc(
            Point::new(r.right() - q.tr, r.y + q.tr),
            q.tr,
            q.tr,
            -PI / 2.0,
            PI / 2.0,
        );
        p.line_to(Point::new(r.right(), r.bottom() - q.br));
        p.arc(
            Point::new(r.right() - q.br, r.bottom() - q.br),
            q.br,
            q.br,
            0.0,
            PI / 2.0,
        );
        p.line_to(Point::new(r.x + q.bl, r.bottom()));
        p.arc(
            Point::new(r.x + q.bl, r.bottom() - q.bl),
            q.bl,
            q.bl,
            PI / 2.0,
            PI / 2.0,
        );
        p.line_to(Point::new(r.x, r.y + q.tl));
        p.arc(Point::new(r.x + q.tl, r.y + q.tl), q.tl, q.tl, PI, PI / 2.0);
        p.close();
        p
    }

    /// A closed ellipse in `r`, which starts at its right and runs clockwise.
    pub fn ellipse(r: Rect) -> Path {
        let mut p = Path::new();
        let c = r.center();
        p.arc(c, r.w / 2.0, r.h / 2.0, 0.0, TAU);
        p.close();
        p
    }

    /// A closed circle centered at `center` with `radius`.
    pub fn circle(center: Point, radius: f32) -> Path {
        Path::ellipse(Rect::new(
            center.x - radius,
            center.y - radius,
            2.0 * radius,
            2.0 * radius,
        ))
    }

    /// An open run of straight lines through `points`.
    pub fn polyline(points: &[Point]) -> Path {
        let mut p = Path::new();
        for (i, &pt) in points.iter().enumerate() {
            if i == 0 {
                p.move_to(pt);
            } else {
                p.line_to(pt);
            }
        }
        p
    }

    /// Whether the two paths are made of the same pieces in the same order, so one can morph
    /// into the other ([`Path::lerp`]).
    pub fn same_shape(&self, other: &Path) -> bool {
        self.segs.len() == other.segs.len()
            && self.segs.iter().zip(&other.segs).all(|pair| {
                matches!(
                    pair,
                    (Seg::Move(_), Seg::Move(_))
                        | (Seg::Line(_), Seg::Line(_))
                        | (Seg::Quad(..), Seg::Quad(..))
                        | (Seg::Cubic(..), Seg::Cubic(..))
                        | (Seg::Close, Seg::Close)
                )
            })
    }

    /// The path `t` of the way (`0` to `1`) from this one to `to`, point by point, when the two
    /// are made of the same pieces in the same order (a line whose values changed); `None`
    /// when they are not, which a morph cannot cross.
    pub fn lerp(&self, to: &Path, t: f32) -> Option<Path> {
        if self.segs.len() != to.segs.len() {
            return None;
        }
        let at = |a: Point, b: Point| Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        let segs = self
            .segs
            .iter()
            .zip(&to.segs)
            .map(|pair| match (*pair.0, *pair.1) {
                (Seg::Move(a), Seg::Move(b)) => Some(Seg::Move(at(a, b))),
                (Seg::Line(a), Seg::Line(b)) => Some(Seg::Line(at(a, b))),
                (Seg::Quad(a, p), Seg::Quad(b, q)) => Some(Seg::Quad(at(a, b), at(p, q))),
                (Seg::Cubic(a, c, p), Seg::Cubic(b, d, q)) => {
                    Some(Seg::Cubic(at(a, b), at(c, d), at(p, q)))
                }
                (Seg::Close, Seg::Close) => Some(Seg::Close),
                _ => None,
            })
            .collect::<Option<Vec<Seg>>>()?;
        Some(Path { segs })
    }

    /// The path with every point moved by `xf`.
    pub fn transformed(&self, xf: &Transform) -> Path {
        let segs = self
            .segs
            .iter()
            .map(|s| match *s {
                Seg::Move(p) => Seg::Move(xf.apply(p)),
                Seg::Line(p) => Seg::Line(xf.apply(p)),
                Seg::Quad(a, p) => Seg::Quad(xf.apply(a), xf.apply(p)),
                Seg::Cubic(a, b, p) => Seg::Cubic(xf.apply(a), xf.apply(b), xf.apply(p)),
                Seg::Close => Seg::Close,
            })
            .collect();
        Path { segs }
    }

    /// The box round the points of the path and its control points (a curve stays inside it).
    /// Empty for an empty path.
    pub fn bounds(&self) -> Rect {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        let mut any = false;
        let mut take = |p: Point| {
            if !p.x.is_finite() || !p.y.is_finite() {
                return;
            }
            any = true;
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        };
        for s in &self.segs {
            match *s {
                Seg::Move(p) | Seg::Line(p) => take(p),
                Seg::Quad(a, p) => {
                    take(a);
                    take(p);
                }
                Seg::Cubic(a, b, p) => {
                    take(a);
                    take(b);
                    take(p);
                }
                Seg::Close => {}
            }
        }
        if any {
            let w = x1 - x0;
            let h = y1 - y0;
            if w.is_finite() && h.is_finite() {
                return Rect::new(x0, y0, w, h);
            }
        }
        Rect::ZERO
    }

    /// The length of the path: of every piece, with each curve as close to it as `tolerance`.
    pub fn length(&self, tolerance: f32) -> f32 {
        self.flatten(tolerance.max(1e-4))
            .iter()
            .map(|p| poly_len(&p.pts, p.closed))
            .sum()
    }

    /// The path as straight pieces, each curve within `tol` of what it was.
    pub(crate) fn flatten(&self, tol: f32) -> Vec<Poly> {
        let mut out: Vec<Poly> = Vec::new();
        let mut cur: Vec<Point> = Vec::new();
        let mut start = Point::ZERO;
        let finish = |cur: &mut Vec<Point>, closed: bool, out: &mut Vec<Poly>| {
            if !cur.is_empty() {
                out.push(Poly {
                    pts: std::mem::take(cur),
                    closed,
                });
            }
        };
        for s in &self.segs {
            match *s {
                Seg::Move(p) => {
                    finish(&mut cur, false, &mut out);
                    cur.push(p);
                    start = p;
                }
                Seg::Line(p) => {
                    if cur.is_empty() {
                        cur.push(start);
                    }
                    cur.push(p);
                }
                Seg::Quad(c, p) => {
                    if cur.is_empty() {
                        cur.push(start);
                    }
                    let a = *cur.last().expect("a point");
                    let dd = (a.x - 2.0 * c.x + p.x).hypot(a.y - 2.0 * c.y + p.y);
                    let n = ((dd / (4.0 * tol)).sqrt().ceil() as usize).clamp(1, 400);
                    for i in 1..=n {
                        let t = i as f32 / n as f32;
                        let u = 1.0 - t;
                        cur.push(Point::new(
                            u * u * a.x + 2.0 * u * t * c.x + t * t * p.x,
                            u * u * a.y + 2.0 * u * t * c.y + t * t * p.y,
                        ));
                    }
                }
                Seg::Cubic(c1, c2, p) => {
                    if cur.is_empty() {
                        cur.push(start);
                    }
                    let a = *cur.last().expect("a point");
                    let d1 = (a.x - 2.0 * c1.x + c2.x).hypot(a.y - 2.0 * c1.y + c2.y);
                    let d2 = (c1.x - 2.0 * c2.x + p.x).hypot(c1.y - 2.0 * c2.y + p.y);
                    let dd = d1.max(d2);
                    let n = ((3.0 * dd / (4.0 * tol)).sqrt().ceil() as usize).clamp(1, 400);
                    for i in 1..=n {
                        let t = i as f32 / n as f32;
                        let u = 1.0 - t;
                        let (b0, b1, b2, b3) =
                            (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                        cur.push(Point::new(
                            b0 * a.x + b1 * c1.x + b2 * c2.x + b3 * p.x,
                            b0 * a.y + b1 * c1.y + b2 * c2.y + b3 * p.y,
                        ));
                    }
                }
                Seg::Close => {
                    finish(&mut cur, true, &mut out);
                    // What follows a close with no move of its own begins where the piece did.
                }
            }
        }
        finish(&mut cur, false, &mut out);
        out
    }

    /// The closed polygons a fill covers: every piece, closed.
    pub(crate) fn fill_polys(&self, tol: f32) -> Vec<Vec<Point>> {
        self.flatten(tol)
            .into_iter()
            .filter(|p| p.pts.len() >= 3)
            .map(|p| p.pts)
            .collect()
    }

    /// A hash of the path's points, for caching what is made of it.
    pub(crate) fn hash_into<H: Hasher>(&self, h: &mut H) {
        fn pt<H: Hasher>(h: &mut H, q: Point) {
            q.x.to_bits().hash(h);
            q.y.to_bits().hash(h);
        }
        for s in &self.segs {
            match *s {
                Seg::Move(a) => {
                    0u8.hash(h);
                    pt(h, a);
                }
                Seg::Line(a) => {
                    1u8.hash(h);
                    pt(h, a);
                }
                Seg::Quad(a, b) => {
                    2u8.hash(h);
                    pt(h, a);
                    pt(h, b);
                }
                Seg::Cubic(a, b, c) => {
                    3u8.hash(h);
                    pt(h, a);
                    pt(h, b);
                    pt(h, c);
                }
                Seg::Close => 4u8.hash(h),
            }
        }
    }
}

fn poly_len(pts: &[Point], closed: bool) -> f32 {
    let mut len: f32 = pts.windows(2).map(|w| dist(w[0], w[1])).sum();
    if closed && pts.len() > 1 {
        len += dist(pts[pts.len() - 1], pts[0]);
    }
    len
}

impl Stroke {
    pub(crate) fn hash_into<H: Hasher>(&self, h: &mut H) {
        self.width.to_bits().hash(h);
        self.cap.hash(h);
        self.join.hash(h);
        self.miter_limit.to_bits().hash(h);
        if let Some(d) = &self.dash {
            1u8.hash(h);
            d.offset.to_bits().hash(h);
            for v in &d.array {
                v.to_bits().hash(h);
            }
        }
        if let Some(t) = &self.trim {
            2u8.hash(h);
            t.start.to_bits().hash(h);
            t.end.to_bits().hash(h);
        }
    }
}

// ---- Stroking -----------------------------------------------------------------------------------

/// The lengths along a piece where its dashes are: `(from, to)` pairs in order, within `0..len`.
fn dash_ranges(dash: &Dash, len: f32) -> Option<Vec<(f32, f32)>> {
    if !len.is_finite() || len < 0.0 {
        return None;
    }
    if dash.array.is_empty() || dash.array.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mut pattern: Vec<f32> = dash.array.iter().map(|v| v.max(0.0)).collect();
    if pattern.len() % 2 == 1 {
        pattern.extend_from_within(..);
    }
    let total_f32: f32 = pattern.iter().sum();
    let total: f64 = pattern.iter().map(|&v| f64::from(v)).sum();
    if !total_f32.is_finite() || !total.is_finite() || total <= 1e-6 {
        return None;
    }
    // Where in the pattern the piece starts.
    let offset = if dash.offset.is_finite() {
        f64::from(dash.offset)
    } else {
        0.0
    };
    let mut phase = offset.rem_euclid(total);
    if !phase.is_finite() || phase >= total {
        phase = 0.0;
    }
    let mut i = 0;
    for _ in 0..pattern.len() {
        let seg = f64::from(pattern[i]);
        if phase <= 0.0 || phase < seg {
            break;
        }
        phase -= seg;
        i = (i + 1) % pattern.len();
    }
    let phase = (phase as f32).clamp(0.0, pattern[i]);
    let mut out = Vec::new();
    let mut at = 0.0;
    let mut left = (pattern[i] - phase).max(0.0);
    // A guard against a piece of endless dashes.
    let mut steps = 0usize;
    while at <= len && steps < 100_000 {
        let end = (at + left).min(len);
        // A dash of no length is a dot where the ends are round or square.
        if i % 2 == 0 && (end > at || left == 0.0) {
            out.push((at, end));
        }
        if at + left > len && left > 0.0 {
            break;
        }
        at += left;
        i = (i + 1) % pattern.len();
        left = pattern[i];
        steps += 1;
    }
    Some(out)
}

/// The two lists of ranges, cut to what is in both.
fn intersect_ranges(a: &[(f32, f32)], b: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for &(a0, a1) in a {
        for &(b0, b1) in b {
            let (s, e) = (a0.max(b0), a1.min(b1));
            let dot = a0 == a1 || b0 == b1;
            if e > s || (dot && e >= s) {
                out.push((s, e));
            }
        }
    }
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    out
}

/// The run of points between two lengths along a polyline.
fn slice_poly(pts: &[Point], from: f32, to: f32) -> Vec<Point> {
    let mut out = Vec::new();
    let mut at = 0.0;
    for w in pts.windows(2) {
        let l = dist(w[0], w[1]);
        let (s, e) = (at, at + l);
        at = e;
        let outside = if to > from {
            e <= from || s >= to
        } else {
            e < from || s > to
        };
        if outside || l <= 0.0 || (to <= from && !out.is_empty()) {
            continue;
        }
        let lerp = |t: f32| {
            Point::new(
                w[0].x + (w[1].x - w[0].x) * t,
                w[0].y + (w[1].y - w[0].y) * t,
            )
        };
        let a = ((from - s) / l).max(0.0);
        let b = ((to - s) / l).min(1.0);
        if out.is_empty() {
            out.push(lerp(a));
        }
        out.push(lerp(b));
    }
    out
}

fn dedup(pts: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for &p in pts {
        if !p.x.is_finite() || !p.y.is_finite() {
            continue;
        }
        if out.last().is_none_or(|&q| dist(p, q) > 1e-5) {
            out.push(p);
        }
    }
    out
}

fn orient(mut poly: Vec<Point>) -> Vec<Point> {
    let mut area = 0.0;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        area += a.x * b.y - b.x * a.y;
    }
    if area < 0.0 {
        poly.reverse();
    }
    poly
}

/// Points of the arc about `c`, radius `r`, from the angle `a0` through `delta`; the step is
/// fine enough for `tol`.
fn arc_points(c: Point, r: f32, a0: f32, delta: f32, tol: f32, out: &mut Vec<Point>) {
    let step = 2.0 * (1.0 - (tol / r.max(tol)).min(1.0)).acos().max(0.05);
    let n = ((delta.abs() / step).ceil() as usize).clamp(1, 256);
    for i in 0..=n {
        let a = a0 + delta * i as f32 / n as f32;
        out.push(Point::new(c.x + r * a.cos(), c.y + r * a.sin()));
    }
}

struct Stroker<'a> {
    s: &'a Stroke,
    hw: f32,
    tol: f32,
    out: Vec<Vec<Point>>,
}

impl Stroker<'_> {
    fn push(&mut self, poly: Vec<Point>) {
        self.out.push(orient(poly));
    }

    fn circle(&mut self, c: Point) {
        let mut pts = Vec::new();
        arc_points(c, self.hw, 0.0, TAU, self.tol, &mut pts);
        pts.pop();
        self.push(pts);
    }

    fn cap(&mut self, p: Point, dir: Point) {
        // `dir` is the unit vector pointing out of the piece.
        let n = Point::new(-dir.y, dir.x);
        let hw = self.hw;
        match self.s.cap {
            Cap::Butt => {}
            Cap::Square => self.push(vec![
                Point::new(p.x + n.x * hw, p.y + n.y * hw),
                Point::new(p.x + n.x * hw + dir.x * hw, p.y + n.y * hw + dir.y * hw),
                Point::new(p.x - n.x * hw + dir.x * hw, p.y - n.y * hw + dir.y * hw),
                Point::new(p.x - n.x * hw, p.y - n.y * hw),
            ]),
            Cap::Round => {
                // From one side round the front to the other: `dir` is a quarter turn back
                // from the normal.
                let a0 = n.y.atan2(n.x);
                let mut pts = Vec::new();
                arc_points(p, hw, a0, -PI, self.tol, &mut pts);
                self.push(pts);
            }
        }
    }

    /// The corner at `v` where a segment going `d0` is followed by one going `d1`.
    fn join(&mut self, v: Point, d0: Point, d1: Point) {
        let cross = d0.x * d1.y - d0.y * d1.x;
        let dot = d0.x * d1.x + d0.y * d1.y;
        if cross.abs() < 1e-6 && dot > 0.0 {
            return;
        }
        let hw = self.hw;
        let n0 = Point::new(-d0.y, d0.x);
        let n1 = Point::new(-d1.y, d1.x);
        // The corner is on the side away from the turn.
        let side = if cross > 0.0 { -1.0 } else { 1.0 };
        let a = Point::new(v.x + side * n0.x * hw, v.y + side * n0.y * hw);
        let b = Point::new(v.x + side * n1.x * hw, v.y + side * n1.y * hw);
        match self.s.join {
            Join::Round => {
                if cross.abs() < 1e-6 {
                    self.circle(v);
                    return;
                }
                let a0 = (a.y - v.y).atan2(a.x - v.x);
                let a1 = (b.y - v.y).atan2(b.x - v.x);
                let mut delta = a1 - a0;
                while delta > PI {
                    delta -= TAU;
                }
                while delta < -PI {
                    delta += TAU;
                }
                let mut pts = vec![v];
                arc_points(v, hw, a0, delta, self.tol, &mut pts);
                self.push(pts);
            }
            Join::Bevel => self.push(vec![v, a, b]),
            Join::Miter => {
                let ratio = if dot > -0.9999 {
                    1.0 / ((1.0 + dot) * 0.5).sqrt()
                } else {
                    f32::INFINITY
                };
                if ratio <= self.s.miter_limit.max(1.0) {
                    let k = hw * side / (1.0 + dot);
                    let tip = Point::new(v.x + (n0.x + n1.x) * k, v.y + (n0.y + n1.y) * k);
                    self.push(vec![v, a, tip, b]);
                } else {
                    self.push(vec![v, a, b]);
                }
            }
        }
    }

    /// One run of points, open (`closed` false) or the outline of a closed piece.
    fn run(&mut self, pts: &[Point], closed: bool) {
        let pts = dedup(pts);
        let mut pts = pts;
        if closed && pts.len() > 1 && dist(pts[0], pts[pts.len() - 1]) <= 1e-5 {
            pts.pop();
        }
        let hw = self.hw;
        if pts.len() == 1 {
            // A piece of no length: a dot, if the ends are round or square.
            let p = pts[0];
            match self.s.cap {
                Cap::Butt => {}
                Cap::Round => self.circle(p),
                Cap::Square => self.push(vec![
                    Point::new(p.x - hw, p.y - hw),
                    Point::new(p.x + hw, p.y - hw),
                    Point::new(p.x + hw, p.y + hw),
                    Point::new(p.x - hw, p.y + hw),
                ]),
            }
            return;
        }
        if pts.len() < 2 {
            return;
        }
        let n = pts.len();
        let segs = if closed { n } else { n - 1 };
        let dirs: Vec<Point> = (0..segs)
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                let l = dist(a, b);
                Point::new((b.x - a.x) / l, (b.y - a.y) / l)
            })
            .collect();
        for i in 0..segs {
            let (a, b, d) = (pts[i], pts[(i + 1) % n], dirs[i]);
            let nx = Point::new(-d.y * hw, d.x * hw);
            self.push(vec![
                Point::new(a.x + nx.x, a.y + nx.y),
                Point::new(b.x + nx.x, b.y + nx.y),
                Point::new(b.x - nx.x, b.y - nx.y),
                Point::new(a.x - nx.x, a.y - nx.y),
            ]);
        }
        let corners = if closed { 0..n } else { 1..n - 1 };
        for i in corners {
            let d0 = dirs[(i + segs - 1) % segs];
            let d1 = dirs[i % segs];
            self.join(pts[i], d0, d1);
        }
        if !closed {
            let first = dirs[0];
            self.cap(pts[0], Point::new(-first.x, -first.y));
            self.cap(pts[n - 1], dirs[segs - 1]);
        }
    }
}

impl Path {
    /// The polygons that, filled with the non-zero rule, are the path stroked as `s` says, in
    /// the path's own space; curves are within `tol` of what they should be.
    pub(crate) fn stroke_polys(&self, s: &Stroke, tol: f32) -> Vec<Vec<Point>> {
        if s.width.is_nan() || s.width <= 0.0 || !s.width.is_finite() {
            return Vec::new();
        }
        let polys = self.flatten(tol);
        let mut st = Stroker {
            s,
            hw: s.width * 0.5,
            tol,
            out: Vec::new(),
        };
        let whole = s.trim.is_none() && s.dash.is_none();
        if whole {
            for p in &polys {
                st.run(&p.pts, p.closed);
            }
            return st.out;
        }
        let lens: Vec<f32> = polys.iter().map(|p| poly_len(&p.pts, p.closed)).collect();
        let total: f32 = lens.iter().sum();
        let trims: Vec<(f32, f32)> = match s.trim {
            Some(t) => t
                .ranges()
                .into_iter()
                .map(|(a, b)| (a * total, b * total))
                .collect(),
            None => vec![(0.0, total)],
        };
        let mut base = 0.0;
        for (p, &len) in polys.iter().zip(&lens) {
            let mut pts = p.pts.clone();
            if p.closed && pts.len() > 1 {
                pts.push(pts[0]);
            }
            // What the trim leaves of this piece, as lengths from its own start.
            let local: Vec<(f32, f32)> = trims
                .iter()
                .filter_map(|&(a, b)| {
                    let (a, b) = ((a - base).max(0.0), (b - base).min(len));
                    (b > a).then_some((a, b))
                })
                .collect();
            let local = match s.dash.as_ref().and_then(|d| dash_ranges(d, len)) {
                Some(d) => intersect_ranges(&local, &d),
                None => local,
            };
            // A closed piece that nothing was taken from is stroked as a ring, with its joins.
            if p.closed && local.len() == 1 && local[0].0 <= 0.0 && local[0].1 >= len {
                st.run(&p.pts, true);
            } else {
                for (a, b) in local {
                    let part = slice_poly(&pts, a, b);
                    st.run(&part, false);
                }
            }
            base += len;
        }
        st.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_cubic_is_flattened_to_within_the_tolerance() {
        let mut path = Path::new();
        path.move_to(p(0.0, 0.0))
            .cubic_to(p(0.0, 100.0), p(100.0, 100.0), p(100.0, 0.0));
        let polys = path.flatten(0.1);
        assert_eq!(polys.len(), 1);
        // The curve's middle is at (50, 75): the line is within the tolerance of it.
        let near = polys[0]
            .pts
            .windows(2)
            .map(|w| {
                let (d, l2) = ((w[1].x - w[0].x, w[1].y - w[0].y), dist(w[0], w[1]).powi(2));
                let t = (((50.0 - w[0].x) * d.0 + (75.0 - w[0].y) * d.1) / l2).clamp(0.0, 1.0);
                dist(
                    Point::new(w[0].x + d.0 * t, w[0].y + d.1 * t),
                    p(50.0, 75.0),
                )
            })
            .fold(f32::MAX, f32::min);
        assert!(near < 0.1, "{near}");
        // The chord from the first point to the second is long, so there are many points.
        assert!(polys[0].pts.len() > 20);
    }

    #[test]
    fn a_circle_has_the_length_of_a_circle() {
        let c = Path::circle(p(10.0, 10.0), 10.0);
        let len = c.length(0.01);
        assert!((len - TAU * 10.0).abs() < 0.1, "{len}");
    }

    #[test]
    fn an_arc_to_ends_where_it_is_asked_to_and_stays_on_the_ellipse() {
        let mut path = Path::new();
        path.move_to(p(0.0, 0.0))
            .arc_to(10.0, 10.0, 0.0, false, true, p(20.0, 0.0));
        // A half circle of radius 10 about (10, 0), the way that is clockwise on the screen
        // (through y < 0 first... clockwise from the left goes up).
        assert_eq!(path.current(), Some(p(20.0, 0.0)));
        let polys = path.flatten(0.01);
        for q in &polys[0].pts {
            assert!((dist(*q, p(10.0, 0.0)) - 10.0).abs() < 0.02, "{q:?}");
        }
        assert!(
            polys[0].pts.iter().any(|q| q.y < -9.0),
            "clockwise goes up from the left"
        );
    }

    #[test]
    fn dashes_cut_the_length_and_restart_with_the_offset() {
        let d = Dash::new(vec![4.0, 2.0]);
        assert_eq!(dash_ranges(&d, 12.0), Some(vec![(0.0, 4.0), (6.0, 10.0)]));
        let shifted = Dash::new(vec![4.0, 2.0]).offset(1.0);
        assert_eq!(
            dash_ranges(&shifted, 12.0),
            Some(vec![(0.0, 3.0), (5.0, 9.0), (11.0, 12.0)])
        );
        // An odd list is run twice: 3 on, 3 off.
        let odd = Dash::new(vec![3.0]);
        assert_eq!(dash_ranges(&odd, 10.0), Some(vec![(0.0, 3.0), (6.0, 9.0)]));
    }

    #[test]
    fn a_trim_that_wraps_is_two_ranges() {
        assert_eq!(Trim::new(0.25, 0.75).ranges(), vec![(0.25, 0.75)]);
        assert_eq!(
            Trim::new(0.75, 0.25).ranges(),
            vec![(0.0, 0.25), (0.75, 1.0)]
        );
        assert!(Trim::new(0.5, 0.5).ranges().is_empty());
    }

    use crate::raster::{Coverage, PixelRect, rasterize};

    const WIDE: PixelRect = PixelRect {
        x0: -50,
        y0: -50,
        x1: 150,
        y1: 150,
    };

    fn stroked(path: &Path, s: &Stroke) -> Coverage {
        rasterize(&path.stroke_polys(s, 0.05), FillRule::NonZero, WIDE).expect("pixels")
    }

    fn line(x0: f32, y0: f32, x1: f32, y1: f32) -> Path {
        Path::polyline(&[p(x0, y0), p(x1, y1)])
    }

    /// The pixels of the row `y` that are more than half covered, as runs `(from, to)`.
    fn runs(c: &Coverage, y: i32) -> Vec<(i32, i32)> {
        let mut out: Vec<(i32, i32)> = Vec::new();
        for x in c.rect.x0..c.rect.x1 {
            if c.at(x, y) >= 128 {
                match out.last_mut() {
                    Some(r) if r.1 == x => r.1 = x + 1,
                    _ => out.push((x, x + 1)),
                }
            }
        }
        out
    }

    #[test]
    fn a_stroked_line_covers_its_width_with_soft_edges_where_it_is_off_the_grid() {
        let c = stroked(&line(2.0, 5.5, 12.0, 5.5), &Stroke::new(2.0));
        // y from 4.5 to 6.5: the row 4 and the row 6 are half covered, 5 is whole.
        assert_eq!(c.at(6, 5), 255);
        assert_eq!(c.at(6, 4), 128);
        assert_eq!(c.at(6, 6), 128);
        assert_eq!(c.at(6, 3), 0);
        // A butt cap ends at the point: x from 2 to 12.
        assert_eq!(c.at(2, 5), 255);
        assert_eq!(c.at(1, 5), 0);
        assert_eq!(c.at(11, 5), 255);
        assert_eq!(c.at(12, 5), 0);
    }

    #[test]
    fn caps_end_a_line_as_butt_square_and_round() {
        let l = line(10.0, 10.5, 20.0, 10.5);
        let butt = stroked(&l, &Stroke::new(4.0));
        let square = stroked(&l, &Stroke::new(4.0).cap(Cap::Square));
        let round = stroked(&l, &Stroke::new(4.0).cap(Cap::Round));
        assert_eq!(runs(&butt, 10), [(10, 20)]);
        assert_eq!(runs(&square, 10), [(8, 22)]);
        // The round cap reaches as far on the middle row, and is cut away at the corner of
        // the square it would have been.
        assert_eq!(runs(&round, 10), [(8, 22)]);
        assert_eq!(
            square.at(8, 8),
            128,
            "a corner of the square cap is covered ..."
        );
        assert!(round.at(8, 8) < 20, "... and that of the round cap is not");
    }

    #[test]
    fn joins_turn_a_corner_as_miter_bevel_and_round() {
        // An L: right along y = 20, then down along x = 40, both 8 wide.
        let l = Path::polyline(&[p(10.0, 20.0), p(40.0, 20.0), p(40.0, 50.0)]);
        let miter = stroked(&l, &Stroke::new(8.0));
        let bevel = stroked(&l, &Stroke::new(8.0).join(Join::Bevel));
        let round = stroked(&l, &Stroke::new(8.0).join(Join::Round));
        // The outer corner is (44, 16). A mitre fills it, a bevel cuts it off, a round join
        // rounds it.
        assert_eq!(miter.at(43, 16), 255);
        assert!(bevel.at(43, 16) < 30, "{}", bevel.at(43, 16));
        let r = round.at(43, 16);
        assert!(r < 60, "{r}");
        // The same area is covered inside the corner by all.
        for c in [&miter, &bevel, &round] {
            assert_eq!(c.at(38, 22), 255);
        }
        // A sharp turn goes past the limit: the mitre is a bevel.
        let spike = Path::polyline(&[p(10.0, 30.0), p(60.0, 30.0), p(10.0, 33.0)]);
        let cut = stroked(&spike, &Stroke::new(6.0));
        assert_eq!(cut.at(70, 31), 0, "no spike past the limit");
        let long = stroked(&spike, &Stroke::new(6.0).miter_limit(100.0));
        assert!(long.at(70, 31) > 0, "a high limit lets the spike through");
    }

    #[test]
    fn a_dashed_line_has_the_pattern_it_was_given() {
        let s = Stroke::new(2.0).dash(Dash::new(vec![6.0, 4.0]));
        let c = stroked(&line(0.0, 5.0, 30.0, 5.0), &s);
        assert_eq!(runs(&c, 4), [(0, 6), (10, 16), (20, 26)]);
        // With an offset the pattern starts later.
        let s = Stroke::new(2.0).dash(Dash::new(vec![6.0, 4.0]).offset(2.0));
        let c = stroked(&line(0.0, 5.0, 30.0, 5.0), &s);
        assert_eq!(runs(&c, 4), [(0, 4), (8, 14), (18, 24), (28, 30)]);
    }

    #[test]
    fn dots_are_dashes_of_no_length_with_round_caps() {
        let s = Stroke::new(4.0)
            .cap(Cap::Round)
            .dash(Dash::new(vec![0.0, 10.0]));
        let c = stroked(&line(5.0, 10.0, 35.0, 10.0), &s);
        // A dot at 5, 15, 25, 35: each 4 wide.
        let r = runs(&c, 9);
        assert_eq!(r.len(), 4, "{r:?}");
        assert!(r.iter().all(|&(a, b)| b - a >= 3 && b - a <= 4), "{r:?}");
    }

    #[test]
    fn a_trim_draws_only_the_part_of_the_length_it_names() {
        let l = line(0.0, 5.0, 40.0, 5.0);
        let c = stroked(&l, &Stroke::new(2.0).trim(0.25, 0.75));
        assert_eq!(runs(&c, 4), [(10, 30)]);
        // A trim over a path of two pieces is over their lengths together.
        let mut two = Path::new();
        two.move_to(p(0.0, 5.0)).line_to(p(10.0, 5.0));
        two.move_to(p(0.0, 15.0)).line_to(p(30.0, 15.0));
        let c = stroked(&two, &Stroke::new(2.0).trim(0.0, 0.5));
        // Half of 40 is 20: the whole first piece and 10 of the second.
        assert_eq!(runs(&c, 4), [(0, 10)]);
        assert_eq!(runs(&c, 14), [(0, 10)]);
        // A closed outline that is trimmed is drawn open, from where it began.
        let ring = Path::circle(p(30.0, 30.0), 20.0);
        let half = stroked(&ring, &Stroke::new(2.0).trim(0.0, 0.5));
        // The circle starts at its right and runs clockwise on the screen: half of it is the
        // lower half.
        assert!(half.at(30, 50) > 200, "the bottom is drawn");
        assert_eq!(half.at(30, 9), 0, "the top is not");
    }

    #[test]
    fn a_closed_outline_stroked_has_a_hole_in_it() {
        let ring = stroked(
            &Path::rect(Rect::new(10.0, 10.0, 20.0, 20.0)),
            &Stroke::new(2.0),
        );
        assert_eq!(ring.at(20, 20), 0, "the inside is not covered");
        assert_eq!(ring.at(10, 20), 255, "the line is");
        // The corners are mitred, so the outer corner pixel is covered whole.
        assert_eq!(ring.at(9, 9), 255);
    }

    #[test]
    fn a_curve_is_filled_and_stroked_at_its_edge_to_a_fraction_of_a_pixel() {
        // A disc of radius 20 has the area of pi r squared.
        let c = rasterize(
            &Path::circle(p(30.5, 30.5), 20.0).fill_polys(0.02),
            FillRule::NonZero,
            WIDE,
        )
        .expect("pixels");
        let area: f32 = c.data.iter().map(|&v| f32::from(v)).sum::<f32>() / 255.0;
        assert!((area - PI * 400.0).abs() < 3.0, "{area}");
        // A ring of width 4 on that circle has the area of the two discs' difference.
        let ring = stroked(&Path::circle(p(30.5, 30.5), 20.0), &Stroke::new(4.0));
        let area: f32 = ring.data.iter().map(|&v| f32::from(v)).sum::<f32>() / 255.0;
        assert!(
            (area - PI * (22.0 * 22.0 - 18.0 * 18.0)).abs() < 3.0,
            "{area}"
        );
    }

    #[test]
    fn dash_ranges_handles_overflowing_pattern_and_non_finite_offset() {
        // Repro #297: total overflows f32 to +INF with negative offset; must terminate immediately.
        let overflow = Dash::new(vec![2e38]).offset(-1.0);
        assert_eq!(dash_ranges(&overflow, 100.0), None);
        let polys = line(0.0, 5.0, 20.0, 5.0).stroke_polys(&Stroke::new(2.0).dash(overflow), 0.05);
        assert!(!polys.is_empty());

        // Finite f32 sum where rem_euclid of a negative offset can round to `total`.
        let near_max = Dash::new(vec![1e38]).offset(-1.0);
        assert_eq!(dash_ranges(&near_max, 10.0), Some(vec![(0.0, 10.0)]));

        // Non-finite offset falls back to 0.0 instead of erasing the dashed stroke.
        let expected = dash_ranges(&Dash::new(vec![4.0, 2.0]), 12.0);
        assert_eq!(
            dash_ranges(&Dash::new(vec![4.0, 2.0]).offset(f32::NAN), 12.0),
            expected
        );
        assert_eq!(
            dash_ranges(&Dash::new(vec![4.0, 2.0]).offset(f32::INFINITY), 12.0),
            expected
        );
        assert_eq!(
            dash_ranges(&Dash::new(vec![4.0, 2.0]).offset(f32::NEG_INFINITY), 12.0),
            expected
        );

        let c = stroked(
            &line(0.0, 5.0, 12.0, 5.0),
            &Stroke::new(2.0).dash(Dash::new(vec![4.0, 2.0]).offset(f32::NAN)),
        );
        assert_eq!(runs(&c, 4), [(0, 4), (6, 10)]);
    }

    #[test]
    fn path_arc_and_arc_to_ignore_non_finite_and_invalid_inputs() {
        let mut path = Path::new();
        path.arc(p(f32::NAN, 0.0), 10.0, 10.0, 0.0, PI)
            .arc(p(0.0, 0.0), f32::NAN, 10.0, 0.0, PI)
            .arc(p(0.0, 0.0), 10.0, f32::INFINITY, 0.0, PI)
            .arc(p(0.0, 0.0), 10.0, 10.0, f32::INFINITY, PI)
            .arc(p(0.0, 0.0), 10.0, 10.0, 0.0, f32::NAN)
            .arc(p(0.0, 0.0), 0.0, 10.0, 0.0, PI)
            .arc(p(0.0, 0.0), -5.0, 10.0, 0.0, PI)
            .arc(p(0.0, 0.0), 10.0, 10.0, 0.0, 0.0);
        assert!(
            path.is_empty(),
            "invalid arc must not emit Move/Line: {:?}",
            path.segments()
        );

        // arc_to on empty path with non-finite target or params emits nothing.
        let mut empty = Path::new();
        empty
            .arc_to(10.0, 10.0, 0.0, false, true, p(f32::NAN, 0.0))
            .arc_to(f32::NAN, 10.0, 0.0, false, true, p(10.0, 0.0))
            .arc_to(10.0, f32::INFINITY, 0.0, false, true, p(10.0, 0.0))
            .arc_to(10.0, 10.0, f32::NAN, false, true, p(10.0, 0.0));
        assert!(empty.is_empty(), "{:?}", empty.segments());

        // arc_to from a valid pen ignores non-finite args and leaves pen intact.
        let mut started = Path::new();
        started.move_to(p(1.0, 2.0));
        started
            .arc_to(f32::NAN, 10.0, 0.0, false, true, p(20.0, 2.0))
            .arc_to(10.0, f32::INFINITY, 0.0, false, true, p(20.0, 2.0))
            .arc_to(10.0, 10.0, f32::INFINITY, false, true, p(20.0, 2.0))
            .arc_to(10.0, 10.0, 0.0, false, true, p(f32::INFINITY, 2.0));
        assert_eq!(started.segments(), &[Seg::Move(p(1.0, 2.0))]);

        // arc_to from a non-finite pen is a no-op.
        let mut bad_pen = Path::new();
        bad_pen
            .move_to(p(f32::NAN, 0.0))
            .arc_to(10.0, 10.0, 0.0, false, true, p(20.0, 0.0));
        assert_eq!(bad_pen.segments().len(), 1);
    }

    #[test]
    fn path_bounds_and_dedup_skip_non_finite_points() {
        let mut nan_only = Path::new();
        nan_only
            .move_to(p(f32::NAN, f32::NAN))
            .line_to(p(f32::INFINITY, f32::NEG_INFINITY));
        assert_eq!(nan_only.bounds(), Rect::ZERO);

        let mut mixed = Path::new();
        mixed
            .move_to(p(f32::NAN, 0.0))
            .line_to(p(2.0, 3.0))
            .line_to(p(10.0, 15.0))
            .line_to(p(f32::INFINITY, 5.0));
        assert_eq!(mixed.bounds(), Rect::new(2.0, 3.0, 8.0, 12.0));

        // Width/height overflow to INF returns Rect::ZERO instead of non-finite extents.
        let mut huge = Path::new();
        huge.move_to(p(-3e38, 0.0)).line_to(p(3e38, 0.0));
        assert_eq!(huge.bounds(), Rect::ZERO);

        // Leading NaN must not poison dedup and drop subsequent valid points.
        let pts = [
            p(f32::NAN, f32::NAN),
            p(0.0, 0.0),
            p(0.0, 0.0),
            p(f32::INFINITY, 5.0),
            p(10.0, 0.0),
        ];
        assert_eq!(dedup(&pts), vec![p(0.0, 0.0), p(10.0, 0.0)]);
    }
}
