//! What an SVG takes to draw at a size, from the same walk the rasteriser makes: the time, the
//! pictures held at once, and how far out it reaches.

use resvg::tiny_skia::{PathSegment, Point, Rect, Transform};
use resvg::usvg::{
    self,
    filter::{EdgeMode, Kind},
};

/// How long a drawing may take, in nanoseconds by the estimates here: some one or two seconds.
const MAX_TIME: f64 = 1e9;
/// Most bytes of pictures held at once: one for each group drawn apart, clip, mask, tile of a
/// pattern and step of a filter.
const MAX_HELD: f64 = (512 << 20) as f64;
/// How many of those may be inside one another, whatever their size.
const MAX_LAYERS: usize = 12;
/// How many nodes may be drawn, those of a clip, a mask or a pattern once for every use of it.
const MAX_DRAWN_NODES: usize = 16_384;
/// How far from the origin anything drawn may be, in longest sides of the view. Much further out
/// (some 500,000) the rasteriser's fixed point fails, and it panics in a release build too.
const MAX_REACH: f32 = 4_096.0;
/// How wide and how high one tile of a pattern may be drawn, in longest sides of the view. Each is
/// a picture of its own: a tile of a million sides asks for petabytes, and that ends the process.
const MAX_TILE: f32 = 4.0;
/// How many times the side of the drawing a layer can have: the library cuts it there.
const MAX_LAYER: f32 = 5.0;

/// An error when `tree`, drawn with its longest side as `px` pixels, takes too much.
pub(super) fn check(tree: &usvg::Tree, px: f32) -> Result<(), &'static str> {
    let size = tree.size();
    let scale = px / size.width().max(size.height());
    // It may be drawn in the middle of a square, and nothing keeps it to its own view there.
    let canvas = Area { w: px, h: px };
    let mut cost = Cost {
        px,
        most: px * MAX_LAYER,
        nodes: MAX_DRAWN_NODES,
        layers: 0,
        held: 0.0,
        time: 0.0,
    };
    cost.group(
        tree.root(),
        Transform::from_scale(scale, scale),
        canvas,
        false,
    )
}

/// A size in device pixels.
#[derive(Clone, Copy)]
struct Area {
    w: f32,
    h: f32,
}

impl Area {
    fn of(r: Rect) -> Area {
        Area {
            w: r.width(),
            h: r.height(),
        }
    }

    fn within(self, other: Area) -> Area {
        Area {
            w: self.w.min(other.w),
            h: self.h.min(other.h),
        }
    }

    fn px(self) -> f64 {
        f64::from(self.w.ceil()) * f64::from(self.h.ceil())
    }
}

struct Cost {
    /// The longest side of the drawing.
    px: f32,
    /// The longest side a layer can have where it is now.
    most: f32,
    /// How many more nodes may be drawn.
    nodes: usize,
    /// How many pictures are held where it is now, and their bytes.
    layers: usize,
    held: f64,
    /// The estimate so far, in nanoseconds.
    time: f64,
}

type Checked = Result<(), &'static str>;

impl Cost {
    fn spend(&mut self, nanoseconds: f64) -> Checked {
        self.time += nanoseconds;
        // Not `>`: what is not a number is refused too.
        if self.time <= MAX_TIME {
            Ok(())
        } else {
            Err("the SVG takes too long to draw")
        }
    }

    /// Does `inside` while `pictures` more of `area` are held.
    fn holding(
        &mut self,
        pictures: usize,
        area: Area,
        inside: impl FnOnce(&mut Self) -> Checked,
    ) -> Checked {
        let bytes = area.px() * 4.0 * pictures as f64;
        self.layers += pictures;
        self.held += bytes;
        if self.layers > MAX_LAYERS || self.held > MAX_HELD {
            return Err("the SVG puts too many layers inside one another");
        }
        inside(self)?;
        self.layers -= pictures;
        self.held -= bytes;
        Ok(())
    }

    /// What `group` holds, drawn `at` on a picture of the size `on`. The transforms are put
    /// together as the rasteriser does it: the absolute ones of the parser leave out how a pattern
    /// is fitted to its tile. In a clip (`clips`) a group that is clipped is as large as `on`.
    fn group(&mut self, group: &usvg::Group, at: Transform, on: Area, clips: bool) -> Checked {
        for node in group.children() {
            self.nodes = self
                .nodes
                .checked_sub(1)
                .ok_or("the SVG draws its clips, masks and patterns too many times")?;
            match node {
                usvg::Node::Group(g) => {
                    let at = at.pre_concat(g.transform());
                    if !g.should_isolate() {
                        self.group(g, at, on, clips)?;
                        continue;
                    }
                    let most = self.most;
                    let (layer, at) = if clips {
                        (on, at)
                    } else {
                        match self.layer(g, at) {
                            Some(layer) => layer,
                            // Nothing of it is in sight.
                            None => continue,
                        }
                    };
                    self.spend(1_000.0 + layer.px() * 10.0)?;
                    self.holding(1, layer, |s| {
                        s.group(g, at, layer, clips)?;
                        s.around(g, at, layer)
                    })?;
                    self.most = most;
                }
                usvg::Node::Path(p) => self.path(p, at, on)?,
                usvg::Node::Image(_) | usvg::Node::Text(_) => {}
            }
        }
        Ok(())
    }

    /// How large the picture of a group drawn apart is, and how the group is drawn on it: one with
    /// filters upright, whichever way it is turned or slanted on the page. What it is cut to is
    /// then as large as the slant makes the page.
    fn layer(&mut self, group: &usvg::Group, at: Transform) -> Option<(Area, Transform)> {
        let mut at = at;
        if !group.filters().is_empty() {
            let (sx, sy) = (at.sx.hypot(at.ky), at.kx.hypot(at.sy));
            let upright =
                Transform::from_row(at.sx / sx, at.ky / sx, at.kx / sy, at.sy / sy, 0.0, 0.0)
                    .invert()?;
            let wide = upright.sx.abs() + upright.kx.abs();
            let high = upright.ky.abs() + upright.sy.abs();
            self.most *= wide.max(high).max(1.0);
            at = upright.pre_concat(at);
        }
        let most = Area {
            w: self.most,
            h: self.most,
        };
        let bounds = group.layer_bounding_box()?.to_rect().transform(at)?;
        let layer = Area {
            w: bounds.width() + 4.0,
            h: bounds.height() + 4.0,
        };
        Some((layer.within(most), at))
    }

    /// What clips, masks and filters `group`, whose own content is drawn `at` on a layer `on`.
    fn around(&mut self, group: &usvg::Group, at: Transform, on: Area) -> Checked {
        for filter in group.filters() {
            self.filter(filter, at, on)?;
        }
        // One that is clipped or masked itself is held while the next is drawn.
        let mut held = 0;
        let mut clip = group.clip_path();
        while let Some(c) = clip {
            held += 1;
            let at = at.pre_concat(c.transform());
            self.spend(1_000.0 + on.px() * 6.0)?;
            self.holding(held, on, |s| s.group(c.root(), at, on, true))?;
            clip = c.clip_path();
        }
        held = 0;
        let mut mask = group.mask();
        while let Some(m) = mask {
            held += 1;
            self.reach(Some(m.rect().to_rect()), at)?;
            self.spend(1_000.0 + on.px() * 10.0)?;
            self.holding(held, on, |s| s.group(m.root(), at, on, false))?;
            mask = m.mask();
        }
        Ok(())
    }

    /// The steps of a filter on a layer `on`. The picture each of them makes is kept to the end.
    fn filter(&mut self, filter: &usvg::filter::Filter, at: Transform, on: Area) -> Checked {
        let (sx, sy) = at.get_scale();
        let px = on.px();
        let before = self.held;
        self.reach(Some(filter.rect().to_rect()), at)?;
        for step in filter.primitives() {
            self.reach(Some(step.rect().to_rect()), at)?;
            // How far it takes a pixel.
            let far = |x: f32, y: f32| (x.abs() * sx).max(y.abs() * sy);
            let way = match step.kind() {
                Kind::GaussianBlur(b) => far(b.std_dev_x().get(), b.std_dev_y().get()),
                Kind::DropShadow(s) => {
                    far(s.std_dev_x().get(), s.std_dev_y().get()).max(far(s.dx(), s.dy()))
                }
                Kind::Offset(o) => far(o.dx(), o.dy()),
                Kind::Turbulence(t) if t.num_octaves() > 30 || t.seed() < -i32::MAX => {
                    return Err("the noise of a filter is out of range");
                }
                _ => 0.0,
            };
            if way > self.px * MAX_REACH {
                return Err("a step of a filter reaches too far");
            }
            // Nanoseconds for one pixel, over the copies and the colour spaces of every step.
            let each = match step.kind() {
                Kind::GaussianBlur(_) | Kind::DropShadow(_) => 120.0,
                Kind::Morphology(m) => {
                    let side = |radius: f32, side: f32| {
                        f64::from((radius.round() * 2.0 + 1.0).min(side.ceil()))
                    };
                    side(m.radius_x().get() * sx, on.w) * side(m.radius_y().get() * sy, on.h) * 2.0
                }
                Kind::Turbulence(t) => 150.0 * f64::from(t.num_octaves()),
                Kind::ConvolveMatrix(c) => {
                    let (columns, rows) = (c.matrix().columns(), c.matrix().rows());
                    // It goes back from the far side one width at a time.
                    let turns = match c.edge_mode() {
                        EdgeMode::Wrap => {
                            f64::from(columns) / f64::from(on.w.max(1.0))
                                + f64::from(rows) / f64::from(on.h.max(1.0))
                        }
                        _ => 0.0,
                    };
                    f64::from(columns) * f64::from(rows) * (6.0 + turns)
                }
                Kind::DiffuseLighting(_) | Kind::SpecularLighting(_) => 200.0,
                Kind::Merge(m) => 30.0 * m.inputs().len() as f64,
                _ => 10.0,
            };
            self.spend(1_000.0 + px * (20.0 + each))?;
            self.held += px * 4.0;
            // Two inputs and the outcome, beside what is kept.
            if self.held + px * 12.0 > MAX_HELD {
                return Err("the steps of a filter hold too many pictures");
            }
            if let Kind::Image(image) = step.kind() {
                self.group(image.root(), at, on, false)?;
            }
        }
        self.held = before;
        Ok(())
    }

    fn path(&mut self, path: &usvg::Path, at: Transform, on: Area) -> Checked {
        let bounds = path.stroke_bounding_box();
        self.reach(bounds, at)?;
        if !path.is_visible() {
            return Ok(());
        }
        let area = bounds
            .and_then(|b| b.transform(at))
            .map_or(on, |b| Area::of(b).within(on));
        // Each edge is followed down the rows it crosses, four times a row.
        let edges = |count: f64| count * (200.0 + f64::from(area.h.ceil()) * 12.0);
        let segments = path.data().len() as f64;
        if let Some(fill) = path.fill() {
            self.spend(edges(segments))?;
            self.paint(fill.paint(), at, area)?;
        }
        if let Some(stroke) = path.stroke() {
            let pieces = match stroke.dasharray() {
                Some(dashes) => segments + dashed(path, dashes),
                None => segments,
            };
            // The two sides of a stroke, with its joins and caps. A dash is as high as it is long,
            // so all of them cross no more rows than the whole would.
            self.spend(pieces * 2_000.0 + edges(segments * 8.0))?;
            self.paint(stroke.paint(), at, area)?;
        }
        Ok(())
    }

    fn paint(&mut self, paint: &usvg::Paint, at: Transform, area: Area) -> Checked {
        let gradient = |stops: usize| 8.0 + stops as f64;
        let each = match paint {
            usvg::Paint::Color(_) => 1.0,
            usvg::Paint::LinearGradient(g) => gradient(g.stops().len()),
            usvg::Paint::RadialGradient(g) => gradient(g.stops().len()),
            usvg::Paint::Pattern(pattern) => {
                self.pattern(pattern, at)?;
                40.0
            }
        };
        self.spend(area.px() * each)
    }

    fn pattern(&mut self, pattern: &usvg::Pattern, at: Transform) -> Checked {
        let (sx, sy) = at.pre_concat(pattern.transform()).get_scale();
        let tile = Area {
            w: pattern.rect().width() * sx,
            h: pattern.rect().height() * sy,
        };
        let most = self.px * MAX_TILE;
        // Not `>`: what is not a number is refused too.
        if !(tile.w <= most && tile.h <= most) {
            return Err("a tile of a pattern is too large");
        }
        self.spend(1_000.0 + tile.px())?;
        self.holding(1, tile, |s| {
            s.group(pattern.root(), Transform::from_scale(sx, sy), tile, false)
        })
    }

    fn reach(&self, drawn: Option<Rect>, at: Transform) -> Checked {
        let most = self.px * MAX_REACH;
        drawn
            .and_then(|b| b.transform(at))
            .filter(|b| {
                [b.left(), b.top(), b.right(), b.bottom()]
                    .iter()
                    .all(|v| v.abs() <= most)
            })
            .map(|_| ())
            .ok_or("the SVG draws too far outside its view")
    }
}

/// How many dashes the outline of `path` is cut into, at most.
fn dashed(path: &usvg::Path, dashes: &[f32]) -> f64 {
    let whole: f64 = dashes.iter().map(|d| f64::from(*d)).sum();
    let between = |a: Point, b: Point| f64::from(a.x - b.x).hypot(f64::from(a.y - b.y));
    let (mut start, mut at) = (Point::zero(), Point::zero());
    let mut length = 0.0;
    for segment in path.data().segments() {
        // A curve is no longer than the lines through its control points.
        let to = match segment {
            PathSegment::MoveTo(p) => {
                start = p;
                at = p;
                continue;
            }
            PathSegment::LineTo(p) => p,
            PathSegment::QuadTo(a, p) => {
                length += between(at, a);
                at = a;
                p
            }
            PathSegment::CubicTo(a, b, p) => {
                length += between(at, a) + between(a, b);
                at = b;
                p
            }
            PathSegment::Close => start,
        };
        length += between(at, to);
        at = to;
    }
    let dashes = length / whole * (dashes.len() as f64 / 2.0);
    // The library gives up past a million.
    if dashes.is_finite() {
        dashes.min(1e6)
    } else {
        1e6
    }
}
