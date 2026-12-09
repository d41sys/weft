//! [`WeatherFx`]: rain, snow, falling leaves and lightning over an area.

use weft::motion::{Motion, Transition};
use weft::{Color, ColorExt, Cx, El, Key, Path, Point, Repeat, el, path};

use super::clock::{area_width, centred, fill_parent, over, rand_in, rand01, stage};

/// The weather of a [`WeatherFx`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeatherKind {
    /// Thin streaks falling fast, slanted by the wind.
    #[default]
    Rain,
    /// Flakes drifting down, swaying.
    Snow,
    /// Leaves tumbling down in autumn colours.
    Leaves,
    /// Rain with flashes of lightning.
    Storm,
}

/// One falling piece: where it starts (px, above the box), how far it falls and drifts, the
/// seconds a fall takes, its size and turn, and its sway.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drop {
    pub x: f32,
    pub y: f32,
    pub fall: f32,
    pub drift: f32,
    pub seconds: f32,
    pub size: f32,
    pub turn: f32,
    pub sway: f32,
    pub sway_seconds: f32,
    pub alpha: f32,
    /// How near it is, `0.35..=1.0`: a near piece is bigger, brighter and falls faster.
    pub depth: f32,
}

impl WeatherKind {
    /// Pieces at an intensity of 1 over a box 800 px wide.
    fn base_count(self) -> f32 {
        match self {
            WeatherKind::Rain | WeatherKind::Storm => 90.0,
            WeatherKind::Snow => 70.0,
            WeatherKind::Leaves => 18.0,
        }
    }

    /// Seconds a fall through 240 px takes, slowest and fastest.
    fn fall_seconds(self) -> (f32, f32) {
        match self {
            WeatherKind::Rain | WeatherKind::Storm => (0.45, 0.7),
            WeatherKind::Snow => (5.0, 9.0),
            WeatherKind::Leaves => (6.0, 10.0),
        }
    }
}

/// The pieces of `kind` over a `w` x `h` box: about `intensity` times the usual number, the
/// wind blowing them `wind` degrees from straight down (positive to the right), each fall a
/// little different so they never fall in step.
pub(crate) fn weather_drops(
    kind: WeatherKind,
    w: f32,
    h: f32,
    intensity: f32,
    wind: f32,
    speed: f32,
    seed: u64,
) -> Vec<Drop> {
    let n = (kind.base_count() * intensity.clamp(0.0, 4.0) * (w / 800.0).max(0.25)).round() as u64;
    let slant = wind.clamp(-60.0, 60.0).to_radians().tan();
    let (slow, fast) = kind.fall_seconds();
    let margin = 24.0;
    let fall = h + 2.0 * margin;
    let scale = fall / 240.0 / speed.clamp(0.1, 5.0);
    let drift = slant * fall;
    (0..n)
        .map(|i| {
            let depth = rand_in(seed, i, 10, 0.35, 1.0);
            let (size, sway, alpha) = match kind {
                WeatherKind::Rain | WeatherKind::Storm => (
                    rand_in(seed, i, 1, 10.0, 22.0) * depth,
                    0.0,
                    rand_in(seed, i, 2, 0.35, 0.7) * depth,
                ),
                WeatherKind::Snow => (
                    rand_in(seed, i, 1, 2.5, 4.5) * (0.6 + depth * 1.4),
                    rand_in(seed, i, 3, 6.0, 16.0) * depth,
                    rand_in(seed, i, 2, 0.55, 0.95) * (0.4 + 0.6 * depth),
                ),
                WeatherKind::Leaves => (
                    rand_in(seed, i, 1, 9.0, 15.0) * (0.6 + 0.5 * depth),
                    rand_in(seed, i, 3, 18.0, 40.0),
                    rand_in(seed, i, 2, 0.75, 1.0) * (0.55 + 0.45 * depth),
                ),
            };
            // Each starts at its own height above the box, so the first fall is not a sheet,
            // and falls past the bottom at the speed of its kind.
            let y = -margin - rand01(seed, i, 5) * fall;
            let travel = h + margin - y;
            Drop {
                // Spread wide enough that the wind blows pieces across the whole box.
                x: rand_in(seed, i, 4, -drift.max(0.0), w - drift.min(0.0)),
                y,
                fall: travel,
                drift: slant * travel,
                seconds: rand_in(seed, i, 6, slow, fast) * scale * travel
                    / fall
                    / (0.55 + 0.45 * depth),
                size,
                turn: match kind {
                    WeatherKind::Leaves => rand_in(seed, i, 7, -180.0, 180.0),
                    _ => -wind,
                },
                sway,
                sway_seconds: rand_in(seed, i, 8, 1.6, 3.6),
                alpha,
                depth,
            }
        })
        .collect()
}

/// The brightness of a storm's flash at coarse step `step` of the lightning clock, `0.0..=1.0`.
/// A storm flashes about every `every` steps, at a moment of each span its noise picks, in a
/// double flash.
pub fn lightning_flash(step: u64, every: u64, seed: u64) -> f32 {
    let every = every.max(4);
    let span = step / every;
    let at = (rand01(seed, span, 21) * (every - 3) as f32) as u64;
    match (step % every).checked_sub(at) {
        Some(0) => 0.9,
        Some(1) => 0.25,
        Some(2) => 0.6,
        _ => 0.0,
    }
}

/// Seconds a step of the lightning clock lasts.
const FLASH_STEP: f32 = 0.08;

/// A leaf: two curves from stem to tip, 1 px long, pointing right.
fn leaf() -> Path {
    let mut p = Path::new();
    p.move_to(Point::new(0.0, 0.5))
        .quad_to(Point::new(0.5, -0.05), Point::new(1.0, 0.5))
        .quad_to(Point::new(0.5, 1.05), Point::new(0.0, 0.5))
        .close();
    p
}

/// A forked bolt from the top of a `w` x `h` box down, for flash `span`.
fn bolt(w: f32, h: f32, seed: u64, span: u64) -> Path {
    let mut p = Path::new();
    let mut x = w * rand_in(seed, span, 22, 0.2, 0.8);
    let mut y = 0.0;
    p.move_to(Point::new(x, y));
    let mut i = 0;
    while y < h * 0.8 {
        x += rand_in(seed, span * 31 + i, 23, -26.0, 26.0);
        y += rand_in(seed, span * 31 + i, 24, 14.0, 30.0);
        p.line_to(Point::new(x, y));
        i += 1;
    }
    p
}

/// Rain, snow, falling leaves or a storm over an area (Once UI's `WeatherFx`). Every piece
/// falls on the renderer's own clock, so the view does not run while it plays; a storm's
/// lightning asks for a view about twelve times a second. Set `playing(false)` when it is out of
/// view and the window sleeps.
///
/// Under reduced motion, or paused, the pieces hang still where they are and lightning never
/// flashes.
pub struct WeatherFx<S> {
    key: Key,
    kind: WeatherKind,
    width: Option<f32>,
    height: f32,
    radius: Option<f32>,
    intensity: f32,
    wind: f32,
    speed: f32,
    color: Option<Color>,
    seed: u64,
    playing: bool,
    content: Option<El<S>>,
}

impl<S: 'static> WeatherFx<S> {
    /// Weather of `kind`.
    pub fn new(key: impl Into<Key>, kind: WeatherKind) -> WeatherFx<S> {
        WeatherFx {
            key: key.into(),
            kind,
            width: None,
            height: 240.0,
            radius: None,
            intensity: 1.0,
            wind: 10.0,
            speed: 1.0,
            color: None,
            seed: 0x7765_6174,
            playing: true,
            content: None,
        }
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

    /// How many pieces fall, 1 by default (`0.0..=4.0`).
    pub fn intensity(mut self, v: f32) -> Self {
        self.intensity = v.clamp(0.0, 4.0);
        self
    }

    /// Degrees the wind slants the fall from straight down, positive to the right (default
    /// `10`).
    pub fn wind(mut self, degrees: f32) -> Self {
        self.wind = degrees.clamp(-60.0, 60.0);
        self
    }

    /// How fast they fall, 1 by default.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed.clamp(0.1, 5.0);
        self
    }

    /// The colour of rain and snow (default from the theme).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Picks another fall.
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Whether it falls (default `true`).
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Lays `content` over the weather, centred.
    pub fn child(mut self, content: El<S>) -> Self {
        self.content = Some(content);
        self
    }

    /// Builds the weather.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let w = area_width(cx, self.width);
        let h = self.height;
        let k = self.key.as_str().to_owned();
        let moving = self.playing && !cx.reduced_motion();
        let tint = self.color.unwrap_or(match self.kind {
            WeatherKind::Snow => Color::WHITE,
            _ => t.colors.text_body,
        });
        // Autumn, from deep rust to olive.
        let leaves = [
            Color::rgba8(214, 104, 44, 255),
            Color::rgba8(229, 162, 58, 255),
            Color::rgba8(168, 66, 46, 255),
            Color::rgba8(146, 150, 66, 255),
            Color::rgba8(196, 128, 52, 255),
        ];
        let mut out = stage(
            self.key,
            self.width,
            h,
            self.radius.unwrap_or(t.radii.large),
        );
        // The air: a sky a shade deeper at the top, for rain and a storm.
        if matches!(self.kind, WeatherKind::Rain | WeatherKind::Storm) {
            out = out.child(fill_parent().linear_gradient(
                180.0,
                [(0.0, tint.with_alpha(0.07)), (0.6, tint.with_alpha(0.0))],
            ));
        }
        let mut field = el();
        let run = u8::from(moving);
        let drops = weather_drops(
            self.kind,
            w,
            h,
            self.intensity,
            self.wind,
            self.speed,
            self.seed,
        );
        for (i, d) in drops.into_iter().enumerate() {
            let piece: El<S> = match self.kind {
                // A streak that fades in from its tail, as rain looks in motion.
                WeatherKind::Rain | WeatherKind::Storm => el()
                    .w(0.8 + 0.9 * d.depth)
                    .h(d.size)
                    .radius(1.0)
                    .linear_gradient(
                        180.0,
                        [(0.0, tint.with_alpha(0.0)), (1.0, tint.with_alpha(d.alpha))],
                    )
                    .rotate(d.turn),
                // A soft flake, the nearer the softer, as a lens sees it.
                WeatherKind::Snow => el()
                    .size(d.size, d.size)
                    .radius(d.size / 2.0)
                    .radial_gradient([
                        (0.0, tint.with_alpha(d.alpha)),
                        (
                            0.35 + 0.25 * (1.0 - d.depth),
                            tint.with_alpha(d.alpha * 0.8),
                        ),
                        (0.72, tint.with_alpha(0.0)),
                    ]),
                WeatherKind::Leaves => path(leaf())
                    .size(d.size, d.size * 0.6)
                    .path_fill(leaves[i % leaves.len()].with_alpha(d.alpha))
                    .rotate(d.turn),
            };
            // The sway runs inside the fall, on its own period.
            let mut sway = el().child(piece);
            if moving && d.sway > 0.0 {
                sway = sway.key(format!("{k}:sway-{i}-{run}")).enter(
                    Transition::new(
                        Motion::ease_in_out(d.sway_seconds).repeat(Repeat::Forever, true),
                    )
                    .offset(d.sway, 0.0),
                );
            }
            let mut fall = el().absolute().child(sway);
            fall = if moving {
                // Rest at the bottom; each play starts again from its place above the box.
                fall.key(format!("{k}:drop-{i}-{run}"))
                    .left(d.x + d.drift)
                    .top(d.y + d.fall)
                    .enter(
                        Transition::new(Motion::linear(d.seconds).repeat(Repeat::Forever, false))
                            .offset(-d.drift, -d.fall),
                    )
            } else {
                // Still: scattered over the box.
                let at = rand01(self.seed, i as u64, 9);
                fall.left(d.x + d.drift * at).top(at * h - d.size / 2.0)
            };
            field = field.child(fall);
        }
        out = out.child(centred(field.translate(-w / 2.0, 0.0)));

        if self.kind == WeatherKind::Storm && moving {
            let ask = cx.phased(FLASH_STEP);
            let step = ask.step;
            out = out.phased(ask);
            let every = (4.5 / FLASH_STEP) as u64;
            let flash = lightning_flash(step, every, self.seed);
            if flash > 0.0 {
                // The sky lights from the top; the bolt glows round a white core.
                let bolt_path = bolt(w, h, self.seed, step / every);
                let glow = t.colors.accent.mix(Color::WHITE, 0.6);
                let strand = |p: Path, color: Color, width: f32| {
                    path(p)
                        .view_box(weft::Rect::new(0.0, 0.0, w, h))
                        .path_stroke(color, width)
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(w, h)
                };
                let sky = fill_parent().linear_gradient(
                    180.0,
                    [
                        (0.0, Color::WHITE.with_alpha(0.42 * flash)),
                        (1.0, Color::WHITE.with_alpha(0.08 * flash)),
                    ],
                );
                let bolts = el()
                    .child(strand(
                        bolt_path.clone(),
                        glow.with_alpha(0.28 * flash),
                        7.0,
                    ))
                    .child(strand(bolt_path, Color::WHITE.with_alpha(flash), 1.6))
                    .translate(-w / 2.0, 0.0);
                out = out.child(sky).child(centred(bolts));
            }
        }
        if let Some(content) = self.content {
            out = out.child(over(content));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_start_above_the_box_and_fall_past_it_out_of_step() {
        let drops = weather_drops(WeatherKind::Rain, 800.0, 240.0, 1.0, 0.0, 1.0, 3);
        assert_eq!(drops.len(), 90);
        for d in &drops {
            assert!(d.y < 0.0, "starts above");
            assert!(d.y + d.fall > 240.0, "ends below");
            assert!((0.0..=800.0).contains(&d.x));
        }
        let first = drops[0].seconds;
        assert!(
            drops.iter().any(|d| (d.seconds - first).abs() > 0.01),
            "not in step"
        );
    }

    #[test]
    fn intensity_width_and_kind_set_how_many_fall_and_how_fast() {
        let n = |kind, w, i| weather_drops(kind, w, 240.0, i, 0.0, 1.0, 3).len();
        assert_eq!(n(WeatherKind::Rain, 800.0, 2.0), 180);
        assert_eq!(n(WeatherKind::Rain, 1600.0, 1.0), 180);
        assert_eq!(n(WeatherKind::Rain, 800.0, 0.0), 0);
        let rain = weather_drops(WeatherKind::Rain, 800.0, 240.0, 1.0, 0.0, 1.0, 3);
        let snow = weather_drops(WeatherKind::Snow, 800.0, 240.0, 1.0, 0.0, 1.0, 3);
        assert!(
            snow[0].seconds > rain[0].seconds * 5.0,
            "snow drifts down slowly"
        );
        assert!(snow.iter().all(|d| d.sway > 0.0) && rain.iter().all(|d| d.sway == 0.0));
    }

    #[test]
    fn wind_carries_the_fall_sideways() {
        let right = weather_drops(WeatherKind::Rain, 800.0, 240.0, 1.0, 30.0, 1.0, 3);
        assert!(right.iter().all(|d| d.drift > 0.0));
        let left = weather_drops(WeatherKind::Rain, 800.0, 240.0, 1.0, -30.0, 1.0, 3);
        assert!(left.iter().all(|d| d.drift < 0.0));
    }

    #[test]
    fn a_storm_flashes_twice_in_each_span_and_is_dark_otherwise() {
        let every = 56;
        for span in 0..5u64 {
            let lit: Vec<f32> = (span * every..(span + 1) * every)
                .map(|s| lightning_flash(s, every, 9))
                .filter(|&f| f > 0.0)
                .collect();
            assert_eq!(lit.len(), 3, "a flash, a dip and a second flash");
            assert!(lit[0] > lit[1] && lit[2] > lit[1]);
        }
    }
}
