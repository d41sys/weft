//! [`ParticleFx`]: drifting, twinkling particles that can gather into a mark.

use weft::motion::{Motion, Transition};
use weft::{Color, Cx, El, Key, Path, Point, Repeat, Seg, el};

use super::clock::{
    FxPointer, PointerGet, area_width, centred, compose_width, over, pointer_zones, rand_in, stage,
};
use crate::look::gentle;

/// `count` points along the outline of `shape`, spaced evenly by length and scaled into
/// `0.0..=1.0` of its bounds (the longer side spans 0 to 1, the shorter is centred), for
/// [`ParticleFx::mark`].
pub fn mark_points(shape: &Path, count: usize) -> Vec<Point> {
    // Flatten the outline into lines.
    let mut lines: Vec<(Point, Point)> = Vec::new();
    let (mut at, mut start) = (Point::new(0.0, 0.0), Point::new(0.0, 0.0));
    let lerp =
        |a: Point, b: Point, t: f32| Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
    for seg in shape.segments() {
        match *seg {
            Seg::Move(p) => {
                at = p;
                start = p;
            }
            Seg::Line(p) => {
                lines.push((at, p));
                at = p;
            }
            Seg::Quad(c, p) => {
                let mut prev = at;
                for i in 1..=12 {
                    let t = i as f32 / 12.0;
                    let q = lerp(lerp(at, c, t), lerp(c, p, t), t);
                    lines.push((prev, q));
                    prev = q;
                }
                at = p;
            }
            Seg::Cubic(c1, c2, p) => {
                let mut prev = at;
                for i in 1..=16 {
                    let t = i as f32 / 16.0;
                    let a = lerp(lerp(at, c1, t), lerp(c1, c2, t), t);
                    let b = lerp(lerp(c1, c2, t), lerp(c2, p, t), t);
                    let q = lerp(a, b, t);
                    lines.push((prev, q));
                    prev = q;
                }
                at = p;
            }
            Seg::Close => {
                lines.push((at, start));
                at = start;
            }
        }
    }
    let len = |(a, b): &(Point, Point)| ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
    let total: f32 = lines.iter().map(len).sum();
    if count == 0 || total <= 0.0 {
        return Vec::new();
    }
    let b = shape.bounds();
    let side = b.w.max(b.h).max(f32::EPSILON);
    let (ox, oy) = ((side - b.w) / 2.0, (side - b.h) / 2.0);
    let step = total / count as f32;
    let mut out = Vec::with_capacity(count);
    let (mut seg, mut walked) = (0, 0.0);
    for i in 0..count {
        let want = (i as f32 + 0.5) * step;
        while seg < lines.len() - 1 && walked + len(&lines[seg]) < want {
            walked += len(&lines[seg]);
            seg += 1;
        }
        let (a, b2) = lines[seg];
        let l = len(&lines[seg]);
        let p = if l > 0.0 {
            lerp(a, b2, ((want - walked) / l).clamp(0.0, 1.0))
        } else {
            a
        };
        out.push(Point::new((p.x - b.x + ox) / side, (p.y - b.y + oy) / side));
    }
    out
}

/// How far a particle at `p` is pushed from a pointer at `pointer` (both px), when the pointer
/// pushes within `reach` px: away from it, up to `reach / 2` px when it is right on top.
pub fn particle_push(p: Point, pointer: Option<Point>, reach: f32) -> (f32, f32) {
    let Some(q) = pointer else {
        return (0.0, 0.0);
    };
    let (dx, dy) = (p.x - q.x, p.y - q.y);
    let d = (dx * dx + dy * dy).sqrt();
    if d >= reach || reach <= 0.0 {
        return (0.0, 0.0);
    }
    let force = (1.0 - d / reach) * reach * 0.5;
    if d < 0.001 {
        return (0.0, -force);
    }
    (dx / d * force, dy / d * force)
}

/// Particles that drift and twinkle over an area (Once UI's `ParticleFx`). Given a `mark` and
/// `gathered(true)`, they fly together into its outline, and back out when it is `false`; bound
/// to an [`FxPointer`], those near the pointer move out of its way. Drift and twinkle run on the
/// renderer's own clock and the flights on the theme's spring, so the view runs only when the
/// mark or the pointer's zone changes. Set `playing(false)` when it is out of view and the window
/// sleeps.
///
/// The pointer zones lie under the content laid over it, so content keeps its own pointer.
/// Under reduced motion the particles neither drift nor twinkle, and gather without flying.
pub struct ParticleFx<S> {
    key: Key,
    count: usize,
    color: Option<Color>,
    size: (f32, f32),
    width: Option<f32>,
    height: f32,
    radius: Option<f32>,
    drift: f32,
    twinkle: bool,
    mark: Vec<Point>,
    gathered: bool,
    pointer: FxPointer,
    get: Option<PointerGet<S>>,
    seed: u64,
    playing: bool,
    content: Option<El<S>>,
}

impl<S: 'static> ParticleFx<S> {
    /// Particles in the accent colour.
    pub fn new(key: impl Into<Key>) -> ParticleFx<S> {
        ParticleFx {
            key: key.into(),
            count: 80,
            color: None,
            size: (1.5, 3.5),
            width: None,
            height: 240.0,
            radius: None,
            drift: 14.0,
            twinkle: true,
            mark: Vec::new(),
            gathered: false,
            pointer: FxPointer::new(),
            get: None,
            seed: 0x7061_7274,
            playing: true,
            content: None,
        }
    }

    /// How many particles (default `80`, up to `600`).
    pub fn count(mut self, n: usize) -> Self {
        self.count = n.min(600);
        self
    }

    /// Their colour (default the theme's accent).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// The smallest and largest size of a particle in px (default `1.5` to `3.5`).
    pub fn size(mut self, min: f32, max: f32) -> Self {
        let lo = min.clamp(0.5, 32.0);
        self.size = (lo, max.clamp(lo, 32.0));
        self
    }

    /// The width in logical px (default the parent's).
    pub fn width(mut self, px: f32) -> Self {
        self.width = Some(px.max(1.0));
        self
    }

    /// The height in logical px (default `240`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(1.0);
        self
    }

    /// The corner radius (default the theme's large radius).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = Some(px.max(0.0));
        self
    }

    /// How far each drifts from its place in px (default `14`).
    pub fn drift(mut self, px: f32) -> Self {
        self.drift = px.clamp(0.0, 200.0);
        self
    }

    /// Whether they twinkle (default `true`).
    pub fn twinkle(mut self, on: bool) -> Self {
        self.twinkle = on;
        self
    }

    /// The mark they gather into: points in `0.0..=1.0` of a square centred in the area
    /// ([`mark_points`] makes them from a path).
    pub fn mark(mut self, points: impl IntoIterator<Item = Point>) -> Self {
        self.mark = points.into_iter().collect();
        self
    }

    /// Whether they are gathered into the mark (default `false`).
    pub fn gathered(mut self, on: bool) -> Self {
        self.gathered = on;
        self
    }

    /// Makes way for the pointer `get` finds in the state.
    pub fn bind(mut self, pointer: &FxPointer, get: PointerGet<S>) -> Self {
        self.pointer = *pointer;
        self.get = Some(get);
        self
    }

    /// Picks another scatter.
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Whether they drift and twinkle (default `true`).
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Lays `content` over the particles, centred.
    pub fn child(mut self, content: El<S>) -> Self {
        self.content = Some(content);
        self
    }

    /// Builds the particles.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let w = area_width(cx, self.width);
        let h = self.height;
        let k = self.key.as_str().to_owned();
        let color = self.color.unwrap_or(t.colors.accent);
        let moving = self.playing && !cx.reduced_motion();
        let run = u8::from(moving);
        // The mark sits in a centred square of 70 % of the shorter side of the composition;
        // the scatter covers the widest the box can be, laid out from its middle.
        let cw = compose_width(cx, self.width);
        let side = cw.min(h) * 0.7;
        let (mx, my) = ((w - side) / 2.0, (h - side) / 2.0);
        let gather = self.gathered && !self.mark.is_empty();
        let pointer = self
            .pointer
            .at()
            .map(|(x, y)| Point::new(w / 2.0 + (x - 0.5) * cw, y * h));
        let reach = cw.min(h) * 0.25;
        // A flight into the mark or out of it runs as a wave from the middle; the pointer is
        // answered at once.
        let wave = pointer.is_none() && !self.mark.is_empty();

        let mut out = stage(
            self.key,
            self.width,
            h,
            self.radius.unwrap_or(t.radii.large),
        );
        if let Some(get) = self.get {
            out = out.child(pointer_zones(&k, get, None));
        }
        let mut field = el();
        for i in 0..self.count as u64 {
            // Near particles are bigger, brighter and drift further: a field with depth.
            let depth = rand_in(self.seed, i, 9, 0.3, 1.0);
            let home = if gather {
                let m = self.mark[i as usize % self.mark.len()];
                Point::new(mx + m.x * side, my + m.y * side)
            } else {
                Point::new(
                    rand_in(self.seed, i, 1, 0.0, w),
                    rand_in(self.seed, i, 2, 0.0, h),
                )
            };
            let (px, py) = particle_push(home, pointer, reach);
            let size = rand_in(self.seed, i, 3, self.size.0, self.size.1) * (0.6 + 0.5 * depth);
            let alpha = rand_in(self.seed, i, 4, 0.5, 1.0) * (0.35 + 0.65 * depth);
            let mut dot = el()
                .size(size, size)
                .radius(size / 2.0)
                .fill(color.with_alpha(alpha));
            if depth > 0.8 {
                // The nearest glow.
                let halo = size * 4.0;
                dot = dot.child(
                    el().absolute()
                        .left((size - halo) / 2.0)
                        .top((size - halo) / 2.0)
                        .size(halo, halo)
                        .radial_gradient([
                            (0.0, color.with_alpha(alpha * 0.35)),
                            (0.6, color.with_alpha(0.0)),
                        ]),
                );
            }
            if moving && self.twinkle {
                dot = dot.key(format!("{k}:tw-{i}-{run}")).enter(
                    Transition::new(
                        Motion::ease_in_out(rand_in(self.seed, i, 5, 1.2, 3.2))
                            .repeat(Repeat::Forever, true),
                    )
                    .opacity(0.15),
                );
            }
            let mut wander = el().child(dot);
            if moving && self.drift > 0.0 {
                // Gathered, they hold the mark's shape with only a tremble.
                let d = if gather {
                    self.drift * 0.15
                } else {
                    self.drift * (0.4 + 0.6 * depth)
                };
                wander = wander.key(format!("{k}:dr-{i}-{run}")).enter(
                    Transition::new(
                        Motion::ease_in_out(rand_in(self.seed, i, 6, 3.0, 7.0))
                            .repeat(Repeat::Forever, true),
                    )
                    .offset(
                        rand_in(self.seed, i, 7, -d, d),
                        rand_in(self.seed, i, 8, -d, d),
                    ),
                );
            }
            let mut motion = Motion::from(gentle(t));
            if wave {
                let from_middle = ((home.x - w / 2.0).abs() / cw.max(1.0)).min(0.5);
                motion = motion.delay(from_middle * 0.5 + rand_in(self.seed, i, 10, 0.0, 0.08));
            }
            field = field.child(
                el().key(format!("{k}:p-{i}"))
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .translate(home.x + px - size / 2.0, home.y + py - size / 2.0)
                    .animate(motion)
                    .child(wander),
            );
        }
        out = out.child(centred(field.translate(-w / 2.0, 0.0)));
        if let Some(content) = self.content {
            out = out.child(over(content));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weft::Rect;

    #[test]
    fn mark_points_walk_the_outline_evenly_in_unit_space() {
        let square = Path::rect(Rect::new(10.0, 10.0, 100.0, 100.0));
        let pts = mark_points(&square, 8);
        assert_eq!(pts.len(), 8);
        for p in &pts {
            let on_edge = p.x.abs() < 1e-3
                || (p.x - 1.0).abs() < 1e-3
                || p.y.abs() < 1e-3
                || (p.y - 1.0).abs() < 1e-3;
            assert!(on_edge, "{p:?} on the outline");
            assert!((0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y));
        }
        // Two to a side of the square.
        assert_eq!(pts.iter().filter(|p| p.y.abs() < 1e-3).count(), 2);
        assert!(mark_points(&square, 0).is_empty());
        assert!(mark_points(&Path::new(), 5).is_empty());
    }

    #[test]
    fn a_wide_mark_is_centred_in_its_square() {
        let bar = Path::rect(Rect::new(0.0, 0.0, 200.0, 50.0));
        let pts = mark_points(&bar, 40);
        let (lo, hi) = pts
            .iter()
            .fold((1.0f32, 0.0f32), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
        assert!((lo - 0.375).abs() < 1e-3 && (hi - 0.625).abs() < 1e-3);
    }

    #[test]
    fn the_pointer_pushes_near_particles_away_and_leaves_far_ones() {
        let p = Point::new(100.0, 100.0);
        assert_eq!(particle_push(p, None, 50.0), (0.0, 0.0));
        assert_eq!(
            particle_push(p, Some(Point::new(300.0, 100.0)), 50.0),
            (0.0, 0.0)
        );
        let (dx, dy) = particle_push(p, Some(Point::new(90.0, 100.0)), 50.0);
        assert!(
            dx > 0.0 && dy.abs() < 1e-5,
            "pushed right, away from the pointer"
        );
        let (near, _) = particle_push(p, Some(Point::new(95.0, 100.0)), 50.0);
        assert!(near > dx, "nearer pushes harder");
    }
}
