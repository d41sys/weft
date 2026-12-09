//! [`CelebrationFx`]: a burst of confetti or a show of fireworks.

use weft::{Color, ColorExt, Cx, El, Key, el};

use super::clock::{
    ClockGet, FRAME, FxClock, centred, compose_width, drive, over, palette_or, rand_in, rand01,
    stage,
};

/// What a [`CelebrationFx`] celebrates with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CelebrationKind {
    /// Paper pieces fired from both lower corners in staggered volleys: they climb, slow in
    /// the air, then tumble and sway down.
    #[default]
    Confetti,
    /// Rockets rise on a fading trail and burst into streaking sparks.
    Fireworks,
}

/// Px a second a second that pulls the paper down.
const GRAVITY: f32 = 520.0;
/// Px a second a second that pulls a spark down.
const SPARK_GRAVITY: f32 = 150.0;
/// Seconds a confetti burst takes.
const CONFETTI: f32 = 3.6;
/// Volleys a confetti cannon fires, and the seconds between them.
const VOLLEYS: u64 = 3;
const VOLLEY_GAP: f32 = 0.16;
/// Rockets in a show of fireworks, and the seconds between launches.
const ROCKETS: u64 = 5;
const LAUNCH_GAP: f32 = 0.42;
/// Sparks in a burst.
const SPARKS: u64 = 56;
/// Seconds a rocket rises.
const RISE: f32 = 0.75;
/// Seconds a spark burns.
const BURN: f32 = 1.4;

/// Where a body thrown at `(vx, vy)` px/s is `t` seconds later, as an offset from where it
/// started: the air slows it by `drag` a second (in proportion to its speed, so it falls at
/// `gravity / drag` at most), and `gravity` pulls it down.
pub(crate) fn flight(vx: f32, vy: f32, gravity: f32, drag: f32, t: f32) -> (f32, f32) {
    let t = t.max(0.0);
    let slow = (1.0 - (-drag * t).exp()) / drag;
    (vx * slow, vy * slow + gravity / drag * (t - slow))
}

/// The shape of a piece of confetti.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A paper rectangle.
    Slip,
    /// A small square.
    Square,
    /// A round dot.
    Dot,
    /// A long thin ribbon.
    Ribbon,
}

/// One piece at a moment: where its middle is (px from the middle of the top edge of the
/// burst), its size, turn, the side it shows (`face`, `-1.0..=1.0`: the cosine of its tumble,
/// negative for its back) and opacity, its colour in the palette and its shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub turn: f32,
    pub face: f32,
    pub alpha: f32,
    pub hue: usize,
    pub shape: Shape,
}

/// Seconds a celebration of `kind` takes.
pub fn celebration_duration(kind: CelebrationKind) -> f32 {
    match kind {
        CelebrationKind::Confetti => CONFETTI,
        CelebrationKind::Fireworks => (ROCKETS - 1) as f32 * LAUNCH_GAP + RISE + BURN,
    }
}

fn hue_of(seed: u64, i: u64, salt: u64, hues: usize) -> usize {
    ((rand01(seed, i, salt) * hues as f32) as usize).min(hues.saturating_sub(1))
}

/// The confetti `t` seconds into a burst of `count` pieces over a `w` x `h` box. Half fire
/// from each lower corner, up and in, in [`VOLLEYS`] volleys; each piece has a drag of its
/// own (a ribbon falls slower than a dot), tumbles about its long side and sways more as it
/// slows.
pub(crate) fn confetti(count: u64, w: f32, h: f32, t: f32, seed: u64, hues: usize) -> Vec<Piece> {
    (0..count)
        .filter_map(|i| {
            let volley = i % VOLLEYS;
            let launch = volley as f32 * VOLLEY_GAP + rand_in(seed, i, 1, 0.0, 0.05);
            let age = t - launch;
            if age <= 0.0 {
                return None;
            }
            let left = i % 2 == 0;
            let shape = match rand01(seed, i, 2) {
                v if v < 0.42 => Shape::Slip,
                v if v < 0.64 => Shape::Square,
                v if v < 0.82 => Shape::Dot,
                _ => Shape::Ribbon,
            };
            // Nearer pieces are bigger and brighter.
            let depth = rand_in(seed, i, 3, 0.7, 1.25);
            // Paper meets more air falling flat than flying edge-on: the throw across slows
            // gently, the fall is held to a flutter of `GRAVITY / drag`.
            let (pw, ph, drag) = match shape {
                Shape::Slip => (8.0, 5.0, rand_in(seed, i, 4, 3.6, 4.4)),
                Shape::Square => (6.5, 6.5, rand_in(seed, i, 4, 3.8, 4.6)),
                Shape::Dot => (5.5, 5.5, rand_in(seed, i, 4, 3.0, 3.6)),
                Shape::Ribbon => (3.0, 15.0, rand_in(seed, i, 4, 4.4, 5.2)),
            };
            let across_drag = drag * 0.45;
            // Up and in from a corner, the later volleys a little lower and shorter: the
            // highest peak at about two thirds of the box, so none leaves its top.
            let weaker = 1.0 - volley as f32 * 0.1;
            let up = rand_in(seed, i, 6, 0.5, 0.95) * h * drag * 1.1 * weaker;
            let across = rand_in(seed, i, 5, 0.25, 1.0) * w * 0.5 * across_drag * weaker;
            let dir = if left { 1.0 } else { -1.0 };
            let (dx, _) = flight(dir * across, 0.0, 0.0, across_drag, age);
            let (_, dy) = flight(0.0, -up, GRAVITY, drag, age);
            // Sway grows as the piece loses the speed of its throw.
            let calm = 1.0 - (-drag * age).exp();
            let sway_f = rand_in(seed, i, 7, 2.2, 4.4);
            let phase = rand_in(seed, i, 8, 0.0, std::f32::consts::TAU);
            let sway = (sway_f * age + phase).sin() * rand_in(seed, i, 9, 10.0, 24.0) * calm;
            let tumble = rand_in(seed, i, 10, 5.0, 12.0)
                * if rand01(seed, i, 11) < 0.5 { -1.0 } else { 1.0 };
            let spin = rand_in(seed, i, 12, -1100.0, 1100.0);
            let x0 = if left { 0.0 } else { w } + rand_in(seed, i, 13, -10.0, 10.0);
            let fade = ((CONFETTI - t) / 0.7).clamp(0.0, 1.0);
            Some(Piece {
                x: x0 + dx + sway,
                y: h + 6.0 + dy,
                w: pw * depth,
                h: ph * depth,
                // The turn follows the throw, then the sway rocks it.
                turn: rand_in(seed, i, 14, 0.0, 360.0)
                    + spin * calm / drag
                    + (sway_f * age + phase).cos() * 22.0 * calm,
                face: (tumble * age + phase).cos(),
                alpha: fade * (0.55 + 0.45 * depth.min(1.0)),
                hue: hue_of(seed, i, 15, hues),
                shape,
            })
        })
        .collect()
}

/// The rockets and sparks `t` seconds into a show over a `w` x `h` box: a rocket is a head
/// and a fading trail, a burst a flash and sparks drawn as streaks along their flight (`turn`
/// the direction they fly, `h` their length).
pub(crate) fn fireworks(w: f32, h: f32, t: f32, seed: u64, hues: usize) -> Vec<Piece> {
    let mut out = Vec::new();
    let dot = |x: f32, y: f32, size: f32, alpha: f32, hue: usize| Piece {
        x,
        y,
        w: size,
        h: size,
        turn: 0.0,
        face: 1.0,
        alpha,
        hue,
        shape: Shape::Dot,
    };
    for r in 0..ROCKETS {
        let local = t - r as f32 * LAUNCH_GAP;
        if local < 0.0 {
            continue;
        }
        let x = w * rand_in(seed, r, 31, 0.18, 0.82);
        let apex = h * rand_in(seed, r, 32, 0.2, 0.42);
        let hue = hue_of(seed, r, 30, hues);
        let height_at =
            |s: f32| h - (h - apex) * (1.0 - (1.0 - (s / RISE).clamp(0.0, 1.0)).powi(3));
        if local < RISE {
            // The head, and a trail of where it was a moment ago.
            for n in 0..5 {
                let back = local - n as f32 * 0.03;
                if back < 0.0 {
                    break;
                }
                let k = 1.0 - n as f32 / 5.0;
                out.push(dot(x, height_at(back), 3.2 * k + 0.8, 0.9 * k, hue));
            }
            continue;
        }
        let burn = local - RISE;
        if burn >= BURN {
            continue;
        }
        let life = burn / BURN;
        // The flash of the burst, gone in a fifth of a second.
        if burn < 0.2 {
            out.push(Piece {
                shape: Shape::Square,
                ..dot(x, apex, 150.0 * (0.5 + burn * 2.5), 1.0 - burn / 0.2, hue)
            });
        }
        let alpha = (1.0 - life).powf(1.3);
        for s in 0..SPARKS {
            let n = r * SPARKS + s;
            let a =
                s as f32 / SPARKS as f32 * std::f32::consts::TAU + rand_in(seed, n, 33, -0.1, 0.1);
            // A sphere seen from the front: sparks thrown toward the eye travel less far
            // across it, so the burst fills in instead of drawing a ring.
            let toward = rand01(seed, n, 34);
            let speed = (1.0 - toward * toward).sqrt() * 340.0 * (h / 300.0).max(0.6);
            let drag = 1.8;
            let (dx, dy) = flight(speed * a.cos(), speed * a.sin(), SPARK_GRAVITY, drag, burn);
            // Its velocity now: the streak lies along it and shortens as it slows.
            let k = (-drag * burn).exp();
            let (vx, vy) = (
                speed * a.cos() * k,
                speed * a.sin() * k + SPARK_GRAVITY / drag * (1.0 - k),
            );
            let v = (vx * vx + vy * vy).sqrt();
            // The last of the burn twinkles out.
            let flick = if life > 0.6 && rand01(seed ^ (burn * 30.0) as u64, n, 35) < 0.35 {
                0.3
            } else {
                1.0
            };
            out.push(Piece {
                x: x + dx,
                y: apex + dy,
                w: 2.2,
                h: (v * 0.045).clamp(2.2, 14.0),
                turn: vy.atan2(vx).to_degrees() - 90.0,
                face: 1.0,
                alpha: alpha * flick,
                hue,
                shape: Shape::Ribbon,
            });
        }
    }
    out
}

/// A burst of confetti or a show of fireworks over an area (Once UI's `CelebrationFx`). It plays
/// once each time the app starts its bound [`FxClock`] (a press: `s.party.start()`), or round
/// and round with `looping(true)`, drawn by weft frame by frame. Lay it over what it celebrates
/// with `child`; the pieces fly over it.
///
/// Confetti fires from both lower corners in staggered volleys of slips, squares, dots and
/// ribbons: each climbs, is slowed by the air, then tumbles (its back a shade darker) and sways
/// down. Fireworks rise on a fading trail and burst in a flash into streaking sparks that
/// twinkle out. The colours are one family grown from the theme's accent.
///
/// It asks for frames only while it plays, and builds only the pieces in the air. Under
/// reduced motion, or unbound, it shows nothing.
pub struct CelebrationFx<S> {
    key: Key,
    kind: CelebrationKind,
    count: u64,
    colors: Vec<Color>,
    width: Option<f32>,
    height: f32,
    looping: bool,
    seed: u64,
    clock: FxClock,
    get: Option<ClockGet<S>>,
    content: Option<El<S>>,
}

impl<S: 'static> CelebrationFx<S> {
    /// A celebration of `kind`.
    pub fn new(key: impl Into<Key>, kind: CelebrationKind) -> CelebrationFx<S> {
        CelebrationFx {
            key: key.into(),
            kind,
            count: 140,
            colors: Vec::new(),
            width: None,
            height: 320.0,
            looping: false,
            seed: 0x0070_6172_7479,
            clock: FxClock::new(),
            get: None,
            content: None,
        }
    }

    /// Pieces of confetti (default `140`, up to `400`).
    pub fn count(mut self, n: u64) -> Self {
        self.count = n.min(400);
        self
    }

    /// The colours of the pieces (default a family grown from the theme's accent).
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// The width in logical px (default the parent's).
    pub fn width(mut self, px: f32) -> Self {
        self.width = Some(px.max(1.0));
        self
    }

    /// The height in logical px (default `320`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(1.0);
        self
    }

    /// Plays round and round once started (default `false`).
    pub fn looping(mut self, on: bool) -> Self {
        self.looping = on;
        self
    }

    /// Picks another burst.
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Plays on the clock `get` finds in the state.
    pub fn bind(mut self, clock: &FxClock, get: ClockGet<S>) -> Self {
        self.clock = *clock;
        self.get = Some(get);
        self
    }

    /// Lays `content` under the celebration, centred.
    pub fn child(mut self, content: El<S>) -> Self {
        self.content = Some(content);
        self
    }

    /// Builds the celebration.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let colors = palette_or(t, &self.colors, 4);
        let w = compose_width(cx, self.width);
        let h = self.height;
        let total = celebration_duration(self.kind);
        let mut out = stage(self.key, self.width, h, 0.0);
        if let Some(content) = self.content {
            out = out.child(over(content));
        }
        let playing = self.get.is_some() && self.clock.is_running() && !cx.reduced_motion();
        if playing {
            let at = if self.looping {
                self.clock.elapsed() % total
            } else {
                self.clock.elapsed()
            };
            let pieces = match self.kind {
                CelebrationKind::Confetti => {
                    confetti(self.count, w, h, at, self.seed, colors.len())
                }
                CelebrationKind::Fireworks => fireworks(w, h, at, self.seed, colors.len()),
            };
            // The back of a piece is a shade darker in the light, lighter in the dark.
            let shade = if cx.is_dark() {
                Color::BLACK
            } else {
                Color::WHITE
            };
            let mut layer = el();
            for p in pieces {
                if p.alpha <= 0.01 || p.y > h + 40.0 || p.y < -60.0 {
                    continue;
                }
                let base = colors[p.hue];
                let piece = match (self.kind, p.shape) {
                    (CelebrationKind::Fireworks, Shape::Square) => {
                        // The flash: a glow of the rocket's colour.
                        el().radial_gradient([
                            (0.0, Color::WHITE.mix(base, 0.4).with_alpha(0.55 * p.alpha)),
                            (0.3, base.with_alpha(0.22 * p.alpha)),
                            (0.7, Color::TRANSPARENT),
                        ])
                    }
                    (CelebrationKind::Fireworks, _) => el()
                        .radius(p.w / 2.0)
                        .fill(Color::WHITE.mix(base, 0.55).with_alpha(p.alpha)),
                    (_, shape) => {
                        let side = p.face.abs();
                        let color = base.mix(
                            shade,
                            (1.0 - side) * 0.3 + if p.face < 0.0 { 0.12 } else { 0.0 },
                        );
                        el().radius(match shape {
                            Shape::Dot => p.w / 2.0,
                            Shape::Ribbon => 1.2,
                            _ => 1.0,
                        })
                        .fill(color.with_alpha(p.alpha))
                        .scale_xy(side.max(0.12), 1.0)
                    }
                };
                layer = layer.child(
                    piece
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(p.w, p.h)
                        .translate(p.x - w / 2.0 - p.w / 2.0, p.y - p.h / 2.0)
                        .rotate(p.turn),
                );
            }
            out = out.child(centred(layer));
        }
        let end = (!self.looping).then_some(total);
        drive(out, cx, &self.clock, self.get, end, false, FRAME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thrown_body_rises_slows_and_falls_no_faster_than_the_air_lets_it() {
        assert_eq!(flight(100.0, -500.0, GRAVITY, 2.0, 0.0), (0.0, 0.0));
        let (_, y1) = flight(0.0, -500.0, GRAVITY, 2.0, 0.2);
        let (_, y3) = flight(0.0, -500.0, GRAVITY, 2.0, 2.0);
        assert!(y1 < 0.0, "it rises first");
        assert!(y3 > y1, "then falls back");
        let (_, a) = flight(0.0, 0.0, GRAVITY, 2.0, 9.0);
        let (_, b) = flight(0.0, 0.0, GRAVITY, 2.0, 10.0);
        assert!(
            (b - a - GRAVITY / 2.0).abs() < 1.0,
            "it falls at gravity / drag"
        );
    }

    #[test]
    fn confetti_fires_in_volleys_from_both_corners_and_fades_by_the_end() {
        assert!(confetti(60, 800.0, 300.0, 0.0, 1, 4).is_empty());
        let first = confetti(60, 800.0, 300.0, 0.1, 1, 4);
        assert_eq!(first.len(), 20, "only the first volley is out");
        assert!(first.iter().any(|p| p.x < 400.0) && first.iter().any(|p| p.x > 400.0));
        let all = confetti(60, 800.0, 300.0, 0.6, 1, 4);
        assert_eq!(all.len(), 60);
        assert!(
            all.iter().any(|p| p.y < 300.0),
            "pieces have risen into view"
        );
        assert!(
            all.iter()
                .all(|p| p.hue < 4 && (-1.0..=1.0).contains(&p.face))
        );
        let end = confetti(60, 800.0, 300.0, CONFETTI, 1, 4);
        assert!(end.iter().all(|p| p.alpha == 0.0));
    }

    #[test]
    fn fireworks_launch_in_turn_rise_and_burst() {
        // At first only the first rocket is up, a head with a trail.
        let first = fireworks(800.0, 300.0, 0.1, 1, 4);
        assert!(!first.is_empty() && first.len() <= 5);
        // After its rise it is a flash and a burst of sparks; the second rocket is rising.
        let burst = fireworks(800.0, 300.0, RISE + 0.05, 1, 4);
        assert!(burst.len() as u64 > SPARKS);
        let total = celebration_duration(CelebrationKind::Fireworks);
        assert!(
            fireworks(800.0, 300.0, total, 1, 4).is_empty(),
            "all burnt out"
        );
    }
}
