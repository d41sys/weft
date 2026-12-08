//! [`CelebrationFx`]: a burst of confetti or a show of fireworks.

use weft::{Color, Cx, El, Key, el};

use super::clock::{ClockGet, FxClock, area_width, drive, over, palette_or, rand_in, stage};

/// What a [`CelebrationFx`] celebrates with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CelebrationKind {
    /// Paper pieces burst up from the bottom, flutter and fall.
    #[default]
    Confetti,
    /// Rockets rise and burst into sparks.
    Fireworks,
}

/// Px a second a second that pulls the pieces down.
const GRAVITY: f32 = 900.0;
/// How quickly the air slows a piece, a second.
const DRAG: f32 = 1.6;
/// Rockets in a show of fireworks.
const ROCKETS: u64 = 5;
/// Sparks in a burst.
const SPARKS: u64 = 36;
/// Seconds a rocket rises.
const RISE: f32 = 0.7;
/// Seconds a spark burns.
const BURN: f32 = 1.3;

/// Where a body thrown at `(vx, vy)` px/s is `t` seconds later, slowed by the air and pulled
/// down by `gravity`, as an offset from where it started.
pub(crate) fn flight(vx: f32, vy: f32, gravity: f32, t: f32) -> (f32, f32) {
    let t = t.max(0.0);
    let slow = (1.0 - (-DRAG * t).exp()) / DRAG;
    let x = vx * slow;
    let y = vy * slow + gravity / DRAG * (t - slow);
    (x, y)
}

/// One piece at a moment: where it is (px from the top left), its size, turn, flutter
/// (horizontal scale) and opacity, and its colour in the palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub turn: f32,
    pub flutter: f32,
    pub alpha: f32,
    pub hue: usize,
}

/// Seconds a celebration of `kind` takes.
pub fn celebration_duration(kind: CelebrationKind) -> f32 {
    match kind {
        CelebrationKind::Confetti => 3.2,
        CelebrationKind::Fireworks => (ROCKETS - 1) as f32 * 0.45 + RISE + BURN,
    }
}

/// The confetti `t` seconds into a burst of `count` pieces over a `w` x `h` box.
pub(crate) fn confetti(count: u64, w: f32, h: f32, t: f32, seed: u64, hues: usize) -> Vec<Piece> {
    let total = celebration_duration(CelebrationKind::Confetti);
    let fade = ((total - t) / (total * 0.25)).clamp(0.0, 1.0);
    let lift = (h * 2.4).sqrt() * 28.0;
    (0..count)
        .map(|i| {
            // Up from the bottom middle, fanned out ±50° from straight up.
            let a = rand_in(seed, i, 1, -50.0, 50.0).to_radians();
            let speed = rand_in(seed, i, 2, 0.7, 1.15) * lift;
            let (dx, dy) = flight(speed * a.sin(), -speed * a.cos(), GRAVITY * 0.55, t);
            let spin = rand_in(seed, i, 3, -540.0, 540.0);
            let wobble = rand_in(seed, i, 4, 6.0, 14.0);
            Piece {
                x: w * rand_in(seed, i, 5, 0.4, 0.6) + dx,
                y: h + 8.0 + dy,
                w: rand_in(seed, i, 6, 6.0, 9.0),
                h: rand_in(seed, i, 7, 9.0, 14.0),
                turn: rand_in(seed, i, 8, 0.0, 360.0) + spin * t,
                flutter: (wobble * t).cos().abs().max(0.15),
                alpha: fade,
                hue: (rand_in(seed, i, 9, 0.0, hues as f32) as usize).min(hues.saturating_sub(1)),
            }
        })
        .collect()
}

/// The rockets and sparks `t` seconds into a show over a `w` x `h` box.
pub(crate) fn fireworks(w: f32, h: f32, t: f32, seed: u64, hues: usize) -> Vec<Piece> {
    let mut out = Vec::new();
    for r in 0..ROCKETS {
        let launch = r as f32 * 0.45;
        let local = t - launch;
        if local < 0.0 {
            continue;
        }
        let x = w * rand_in(seed, r, 31, 0.15, 0.85);
        let apex = h * rand_in(seed, r, 32, 0.18, 0.42);
        let hue = (r as usize) % hues.max(1);
        if local < RISE {
            let k = 1.0 - (1.0 - local / RISE).powi(2);
            out.push(Piece {
                x,
                y: h - (h - apex) * k,
                w: 3.0,
                h: 3.0,
                turn: 0.0,
                flutter: 1.0,
                alpha: 1.0,
                hue,
            });
            continue;
        }
        let burn = local - RISE;
        if burn >= BURN {
            continue;
        }
        let alpha = (1.0 - burn / BURN).powf(1.4);
        for s in 0..SPARKS {
            let a = s as f32 / SPARKS as f32 * std::f32::consts::TAU
                + rand_in(seed, r * SPARKS + s, 33, -0.08, 0.08);
            let speed = rand_in(seed, r * SPARKS + s, 34, 160.0, 260.0) * (h / 300.0).max(0.5);
            let (dx, dy) = flight(speed * a.cos(), speed * a.sin(), 140.0, burn);
            out.push(Piece {
                x: x + dx,
                y: apex + dy,
                w: 3.0,
                h: 3.0,
                turn: 0.0,
                flutter: 1.0,
                alpha,
                hue,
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
/// It asks for frames only while it plays. Under reduced motion, or unbound, it shows nothing.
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
            count: 120,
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

    /// Pieces of confetti (default `120`, up to `400`).
    pub fn count(mut self, n: u64) -> Self {
        self.count = n.min(400);
        self
    }

    /// The colours of the pieces (default the theme's accent and tones).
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
        let colors = palette_or(t, &self.colors);
        let w = area_width(cx, self.width);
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
            for p in pieces {
                if p.alpha <= 0.0 || p.y > h + 40.0 {
                    continue;
                }
                let round = self.kind == CelebrationKind::Fireworks;
                out = out.child(
                    el().absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(p.w, p.h)
                        .radius(if round { p.w / 2.0 } else { 1.0 })
                        .fill(colors[p.hue])
                        .translate(p.x - p.w / 2.0, p.y - p.h / 2.0)
                        .rotate(p.turn)
                        .scale_xy(p.flutter, 1.0)
                        .opacity(p.alpha),
                );
            }
        }
        let end = (!self.looping).then_some(total);
        drive(out, cx, &self.clock, self.get, end, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thrown_body_rises_slows_and_falls() {
        assert_eq!(flight(100.0, -500.0, GRAVITY, 0.0), (0.0, 0.0));
        let (_, y1) = flight(0.0, -500.0, GRAVITY, 0.2);
        let (_, y3) = flight(0.0, -500.0, GRAVITY, 2.0);
        assert!(y1 < 0.0, "it rises first");
        assert!(y3 > y1, "then falls back");
        let (x1, _) = flight(100.0, 0.0, 0.0, 1.0);
        let (x2, _) = flight(100.0, 0.0, 0.0, 10.0);
        assert!(
            x2 < 100.0 / DRAG + 1e-3 && x2 > x1,
            "the air stops it drifting on"
        );
    }

    #[test]
    fn confetti_bursts_up_then_fades_out_by_the_end() {
        let early = confetti(50, 800.0, 300.0, 0.4, 1, 4);
        assert_eq!(early.len(), 50);
        assert!(early.iter().all(|p| p.alpha == 1.0));
        assert!(
            early.iter().any(|p| p.y < 300.0),
            "pieces have risen into view"
        );
        let end = confetti(
            50,
            800.0,
            300.0,
            celebration_duration(CelebrationKind::Confetti),
            1,
            4,
        );
        assert!(end.iter().all(|p| p.alpha == 0.0));
        assert!(early.iter().all(|p| p.hue < 4));
    }

    #[test]
    fn fireworks_launch_in_turn_rise_and_burst() {
        // At first only the first rocket is up.
        assert_eq!(fireworks(800.0, 300.0, 0.1, 1, 4).len(), 1);
        // After its rise it is a burst of sparks; the second rocket is rising.
        let burst = fireworks(800.0, 300.0, RISE + 0.05, 1, 4);
        assert_eq!(burst.len() as u64, SPARKS + 1);
        let total = celebration_duration(CelebrationKind::Fireworks);
        assert!(
            fireworks(800.0, 300.0, total, 1, 4).is_empty(),
            "all burnt out"
        );
    }
}
