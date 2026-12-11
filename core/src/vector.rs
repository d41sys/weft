//! Vector shapes: a path drawn in an element's box, filled and stroked, with dashes, joins,
//! caps and a trimmed length that moves with `animate` (a progress ring that fills, a check that
//! draws itself), and a path that clips an element and what is in it.
//!
//! The path is made in its own units, the view box: the rectangle of those units that is fitted,
//! whole and in proportion, into the content box of the element. Widths and dashes are in the
//! same units and are scaled with it, as an SVG's are. The picture is made by the renderer
//! (`weft_gfx::Cmd::Path`), at the device's resolution, so it is as sharp at any size.

use std::sync::Arc;

use weft_base::{Color, Point, Rect, Transform};
use weft_gfx::{
    Cap, Cmd, Dash, FillRule, Join, Paint, Path, PathFill, PathStroke, Seg, Stroke, Trim,
};

use crate::el::{El, Gradient, Role, el};

/// What a path element draws.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PathSpec {
    pub path: Arc<Path>,
    /// The part of the path's space that fills the content box; the path's own box when `None`.
    pub view: Option<Rect>,
    /// The view is stretched over the whole content box, each axis on its own, and the line
    /// keeps its width in px (`view_box_stretched`).
    pub stretch: bool,
    /// Where two straight lines meet, the corner is cut by a curve this many px either side,
    /// measured on the screen (`path_round_corners`).
    pub round: f32,
    pub fill: Option<PathPaint>,
    pub rule: FillRule,
    pub stroke: Option<StrokeSpec>,
    /// The part of the line's length that is drawn, from 0 to 1 (see `Trim`).
    pub trim: (f32, f32),
    /// Builds with the same token morph from one path to the next (`path_morph`).
    pub morph: Option<u64>,
}

/// What a fill or a line is painted with.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PathPaint {
    Color(Color),
    /// Over the content box, as a box's gradient is.
    Gradient(Gradient),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StrokeSpec {
    pub paint: PathPaint,
    pub width: f32,
    pub cap: Cap,
    pub join: Join,
    pub miter_limit: f32,
    pub dash: Vec<f32>,
    pub dash_offset: f32,
}

/// A clip of an element by a path.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ClipPathSpec {
    pub path: Arc<Path>,
    /// The part of the path's space that fills the element's box; `None` takes the path's units
    /// as px from the box's top left.
    pub view: Option<Rect>,
    pub rule: FillRule,
    pub invert: bool,
}

impl PathSpec {
    fn view(&self) -> Rect {
        self.view.unwrap_or_else(|| self.path.bounds())
    }

    /// How far the drawing may reach past the content box, in px at a box that is `inner`.
    pub(crate) fn reach(&self, inner: Rect) -> f32 {
        let Some(st) = &self.stroke else { return 0.0 };
        let k = if self.stretch {
            1.0
        } else {
            fit(self.view(), inner).map_or(1.0, |(s, _)| s)
        };
        let miter = if st.join == Join::Miter {
            st.miter_limit.max(1.5)
        } else {
            1.5
        };
        st.width * 0.5 * miter * k
    }
}

/// The scale and the offset that put `view` in `inner`, whole and in the middle.
fn fit(view: Rect, inner: Rect) -> Option<(f32, Point)> {
    if view.w <= 0.0 && view.h <= 0.0 {
        return None;
    }
    // A straight line has a view box of no height: only its width fits.
    let sx = if view.w > 0.0 {
        inner.w / view.w
    } else {
        f32::INFINITY
    };
    let sy = if view.h > 0.0 {
        inner.h / view.h
    } else {
        f32::INFINITY
    };
    let s = sx.min(sy);
    if !s.is_finite() || s <= 0.0 {
        return None;
    }
    let at = Point::new(
        inner.x + (inner.w - view.w * s) / 2.0 - view.x * s,
        inner.y + (inner.h - view.h * s) / 2.0 - view.y * s,
    );
    Some((s, at))
}

fn paint_of(p: &PathPaint, inner: Rect) -> Paint {
    match p {
        PathPaint::Color(c) => Paint::Solid(*c),
        PathPaint::Gradient(g) => crate::paint::gradient_paint(g, inner),
    }
}

/// The command that draws the path of `spec` in `inner`, the content box of its element, with
/// `trim` of its line drawn.
pub(crate) fn command(spec: &PathSpec, inner: Rect, trim: (f32, f32)) -> Option<Cmd> {
    // A stretched path is moved into the box point by point, so the line is drawn at its own
    // width in px however far each axis is stretched.
    let (path, transform) = if spec.stretch {
        let xf = stretch(spec.view(), inner)?;
        let moved = spec.path.transformed(&xf);
        let moved = if spec.round > 0.0 {
            rounded(&moved, spec.round)
        } else {
            moved
        };
        (Arc::new(moved), Transform::IDENTITY)
    } else {
        let (s, at) = fit(spec.view(), inner)?;
        let path = if spec.round > 0.0 {
            Arc::new(rounded(&spec.path, spec.round / s))
        } else {
            Arc::clone(&spec.path)
        };
        (
            path,
            Transform::scale(s, s).then(&Transform::translate(at.x, at.y)),
        )
    };
    let fill = spec.fill.as_ref().map(|p| PathFill {
        paint: paint_of(p, inner),
        rule: spec.rule,
    });
    let stroke = spec.stroke.as_ref().map(|st| {
        let mut stroke = Stroke::new(st.width)
            .cap(st.cap)
            .join(st.join)
            .miter_limit(st.miter_limit);
        if !st.dash.is_empty() {
            stroke = stroke.dash(Dash::new(st.dash.clone()).offset(st.dash_offset));
        }
        if trim != (0.0, 1.0) {
            stroke.trim = Some(Trim::new(trim.0, trim.1));
        }
        PathStroke {
            paint: paint_of(&st.paint, inner),
            stroke,
        }
    });
    if fill.is_none() && stroke.is_none() {
        return None;
    }
    Some(Cmd::Path {
        path,
        transform,
        fill,
        stroke,
    })
}

/// The command that starts a clip of the element whose box is `rect`.
pub(crate) fn clip_command(spec: &ClipPathSpec, rect: Rect) -> Cmd {
    let transform = match spec.view.and_then(|v| stretch(v, rect)) {
        Some(t) => t,
        None => Transform::translate(rect.x, rect.y),
    };
    Cmd::PushPathClip {
        path: Arc::clone(&spec.path),
        transform,
        rule: spec.rule,
        invert: spec.invert,
    }
}

/// `view` stretched over all of `rect`.
fn stretch(view: Rect, rect: Rect) -> Option<Transform> {
    if view.w <= 0.0 || view.h <= 0.0 {
        return None;
    }
    let (sx, sy) = (rect.w / view.w, rect.h / view.h);
    Some(
        Transform::translate(-view.x, -view.y)
            .then(&Transform::scale(sx, sy))
            .then(&Transform::translate(rect.x, rect.y)),
    )
}

/// `path` with each corner where two straight lines meet cut by a curve `r` either side (at
/// most half of the shorter line); curves and the corner a piece closes on stay as they are.
fn rounded(path: &Path, r: f32) -> Path {
    let mut out = Path::new();
    let mut run: Vec<Point> = Vec::new();
    let flush = |out: &mut Path, run: &mut Vec<Point>| {
        if run.len() >= 2 {
            for k in 1..run.len() - 1 {
                let (prev, v, next) = (run[k - 1], run[k], run[k + 1]);
                let (in_dx, in_dy) = (v.x - prev.x, v.y - prev.y);
                let (out_dx, out_dy) = (next.x - v.x, next.y - v.y);
                let (in_len, out_len) = (in_dx.hypot(in_dy), out_dx.hypot(out_dy));
                let size = r.min(in_len * 0.5).min(out_len * 0.5);
                if size < 0.25 {
                    out.line_to(v);
                    continue;
                }
                out.line_to(Point::new(
                    v.x - in_dx * size / in_len,
                    v.y - in_dy * size / in_len,
                ));
                out.quad_to(
                    v,
                    Point::new(v.x + out_dx * size / out_len, v.y + out_dy * size / out_len),
                );
            }
            out.line_to(run[run.len() - 1]);
        }
        // The last point carries on as the start of what follows.
        if let Some(&last) = run.last() {
            run.clear();
            run.push(last);
        }
    };
    for seg in path.segments() {
        match *seg {
            Seg::Line(p) => run.push(p),
            Seg::Move(p) => {
                flush(&mut out, &mut run);
                out.move_to(p);
                run.clear();
                run.push(p);
            }
            Seg::Quad(c, p) => {
                flush(&mut out, &mut run);
                out.quad_to(c, p);
                run.clear();
                run.push(p);
            }
            Seg::Cubic(a, b, p) => {
                flush(&mut out, &mut run);
                out.cubic_to(a, b, p);
                run.clear();
                run.push(p);
            }
            Seg::Close => {
                flush(&mut out, &mut run);
                out.close();
                run.clear();
            }
        }
    }
    flush(&mut out, &mut run);
    out
}

/// A shape: the path drawn in the element's box, fitted in proportion into the part of its
/// space that `view_box` names (the path's own box by default), which is also the size the
/// element has until `size` says otherwise. It draws nothing until it is given a `path_fill` or a
/// `path_stroke`. It is an image for assistive tools, with the `label` the element gets, and
/// decoration without one. A path shared by many elements (made once and kept) is given as an
/// `Arc<Path>`, and is not copied.
pub fn path<S>(path: impl Into<Arc<Path>>) -> El<S> {
    let path = path.into();
    let b = path.bounds();
    let mut e = el()
        .role(Role::Image)
        .size(b.w.max(1.0), b.h.max(1.0))
        .shrink(0.0);
    e.raw.props.path = Some(Box::new(PathSpec {
        path,
        view: None,
        fill: None,
        rule: FillRule::NonZero,
        stroke: None,
        trim: (0.0, 1.0),
        stretch: false,
        round: 0.0,
        morph: None,
    }));
    e
}

impl<S> El<S> {
    fn path_spec(&mut self) -> &mut PathSpec {
        self.p()
            .path
            .as_deref_mut()
            .expect("a path builder is called on an element made by `path`")
    }

    /// Morphs the path to its new points, with the element's `animate` motion, when the
    /// element is built again with the same `token` and a path of the same pieces: a line whose
    /// values changed. A new token (the samples in view moved along) draws the new path at once.
    #[track_caller]
    pub fn path_morph(mut self, token: u64) -> Self {
        self.path_spec().morph = Some(token);
        self
    }

    /// Fills the inside of the path with `color`.
    #[track_caller]
    pub fn path_fill(mut self, color: Color) -> Self {
        self.path_spec().fill = Some(PathPaint::Color(color));
        self
    }

    /// Fills the inside of the path with a gradient spread over the element's content box.
    #[track_caller]
    pub fn path_fill_gradient(mut self, gradient: Gradient) -> Self {
        self.path_spec().fill = Some(PathPaint::Gradient(gradient));
        self
    }

    /// Which places a path that crosses itself fills: `FillRule::NonZero` (the default) or
    /// `EvenOdd`.
    #[track_caller]
    pub fn fill_rule(mut self, rule: FillRule) -> Self {
        self.path_spec().rule = rule;
        self
    }

    /// Draws the path as a line of `width` (in the units of the view box) and `color`.
    #[track_caller]
    pub fn path_stroke(mut self, color: Color, width: f32) -> Self {
        let st = self.stroke_spec();
        st.paint = PathPaint::Color(color);
        st.width = width;
        self
    }

    /// The line takes a gradient spread over the element's content box.
    #[track_caller]
    pub fn path_stroke_gradient(mut self, gradient: Gradient, width: f32) -> Self {
        let st = self.stroke_spec();
        st.paint = PathPaint::Gradient(gradient);
        st.width = width;
        self
    }

    fn stroke_spec(&mut self) -> &mut StrokeSpec {
        self.path_spec().stroke.get_or_insert(StrokeSpec {
            paint: PathPaint::Color(Color::BLACK),
            width: 1.0,
            cap: Cap::Butt,
            join: Join::Miter,
            miter_limit: 4.0,
            dash: Vec::new(),
            dash_offset: 0.0,
        })
    }

    /// How the line ends where a piece of the path ends.
    #[track_caller]
    pub fn stroke_cap(mut self, cap: Cap) -> Self {
        self.stroke_spec().cap = cap;
        self
    }

    /// How the line turns a corner.
    #[track_caller]
    pub fn stroke_join(mut self, join: Join) -> Self {
        self.stroke_spec().join = join;
        self
    }

    /// The longest a mitred corner is, as a multiple of half the width; past it the corner is
    /// cut off.
    #[track_caller]
    pub fn stroke_miter_limit(mut self, limit: f32) -> Self {
        self.stroke_spec().miter_limit = limit;
        self
    }

    /// Dashes: the lengths of what is drawn and what is left, in turn (an odd count is run
    /// through twice). Lengths of nothing with round caps are dots.
    #[track_caller]
    pub fn stroke_dash(mut self, lengths: impl Into<Vec<f32>>) -> Self {
        self.stroke_spec().dash = lengths.into();
        self
    }

    /// How far into the dash pattern each piece of the line starts.
    #[track_caller]
    pub fn stroke_dash_offset(mut self, offset: f32) -> Self {
        self.stroke_spec().dash_offset = offset;
        self
    }

    /// Draws only the part of the line's length from `start` to `end`, as fractions of the
    /// length of all the path's pieces together (`trim(0.0, 0.25)` is the first quarter); an
    /// `end` before the `start` wraps round the end of the length. With `animate` the two
    /// move to the new values: a progress ring is a circle whose `end` is the progress, and a
    /// check that draws itself goes from `trim(0.0, 0.0)` to `trim(0.0, 1.0)`.
    #[track_caller]
    pub fn trim(mut self, start: f32, end: f32) -> Self {
        self.path_spec().trim = (start, end);
        self
    }

    /// The part of the path's space that fills the content box, fitted in proportion (it undoes
    /// an earlier `view_box_stretched`).
    #[track_caller]
    pub fn view_box(mut self, view: Rect) -> Self {
        let spec = self.path_spec();
        spec.view = Some(view);
        spec.stretch = false;
        self
    }

    /// The part of the path's space stretched over the whole content box, each axis on its
    /// own, so the element can take any size (`w_full`); the line keeps its width in px. A
    /// chart that fills the width of its card draws its lines this way.
    #[track_caller]
    pub fn view_box_stretched(mut self, view: Rect) -> Self {
        let spec = self.path_spec();
        spec.view = Some(view);
        spec.stretch = true;
        self
    }

    /// Rounds each corner where two straight lines of the path meet by a curve `px` either
    /// side (at most half of the shorter line), measured on the screen once the path is in its
    /// box: a stretched path's corners stay round however far each axis is stretched.
    #[track_caller]
    pub fn path_round_corners(mut self, px: f32) -> Self {
        self.path_spec().round = px.max(0.0);
        self
    }

    /// Cuts the element, and all that is drawn in it (its fill, shadow, text and children), to
    /// `path`, in px from the element's top left corner; the edge is anti-aliased. Where it is
    /// cut away the element is still hit by the pointer.
    #[track_caller]
    pub fn clip_path(mut self, path: Path) -> Self {
        self.p().clip_path = Some(Box::new(ClipPathSpec {
            path: Arc::new(path),
            view: None,
            rule: FillRule::NonZero,
            invert: false,
        }));
        self
    }

    /// `clip_path` with the path in the units of `view`, stretched over the element's whole box.
    #[track_caller]
    pub fn clip_path_in(mut self, path: Path, view: Rect) -> Self {
        self.p().clip_path = Some(Box::new(ClipPathSpec {
            path: Arc::new(path),
            view: Some(view),
            rule: FillRule::NonZero,
            invert: false,
        }));
        self
    }

    /// Keeps what is outside the clip path instead of what is inside it.
    #[track_caller]
    pub fn clip_path_inverted(mut self) -> Self {
        if let Some(c) = self.p().clip_path.as_deref_mut() {
            c.invert = true;
        }
        self
    }

    /// Which places a clip path that crosses itself keeps.
    #[track_caller]
    pub fn clip_path_rule(mut self, rule: FillRule) -> Self {
        if let Some(c) = self.p().clip_path.as_deref_mut() {
            c.rule = rule;
        }
        self
    }
}
