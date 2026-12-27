//! How things are going: progress bars, circular progress rings, spinners, and skeletons.

use std::cell::RefCell;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::{Arc, OnceLock};

use weft::motion::{Motion, Repeat, Transition};
use weft::{
    Align, Cap, Color, ColorExt, Cx, El, Gradient, GradientStop, Justify, Key, Path, Point, Rect,
    Role, Shader, Theme, col, el, path, row, shader, text,
};

mod solid;

use crate::choice::Tone;
use crate::look::{gentle, quick, tone_color};

/// Steps of the moving part of a bar with no end, and of the clock of a spinner and a logo
/// loader, in seconds. The view is built again at each step and at no other time: between two
/// steps a spinner's parts [`glide`] on the renderer alone.
const BAR_STEP: f32 = 0.05;
pub(crate) const SPIN_STEP: f32 = 0.1;
const ARC_STEP: f32 = 0.08;
const PULSE_STEP: f32 = 0.12;

/// Steps in one pass of the bar, and the share of the bar's width that moves.
const BAR_PASS: u64 = 36;
const BAR_PART: f32 = 0.35;

/// A progress bar. With a value (0 to 1) it fills that much, as `range` for assistive tools;
/// with none it is busy with no end in sight, and a short part runs back and forth, a few
/// times a second (reduced motion: it rests in the middle). The name is `label`, the value in
/// words (`value_text`) the app's.
pub struct ProgressBar {
    key: Key,
    label: String,
    value: Option<f64>,
    value_text: Option<String>,
    tone: Tone,
}

impl ProgressBar {
    /// Creates a determinate progress bar starting at 0% with accessible `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> ProgressBar {
        ProgressBar {
            key: key.into(),
            label: label.into(),
            value: Some(0.0),
            value_text: None,
            tone: Tone::Accent,
        }
    }

    /// How far it has got, 0 to 1; `None` for a bar with no end.
    pub fn value(mut self, value: Option<f64>) -> Self {
        self.value = value;
        self
    }

    /// Sets a human-readable value description for assistive tools.
    pub fn value_text(mut self, words: impl Into<String>) -> Self {
        self.value_text = Some(words.into());
        self
    }

    /// Sets the semantic tone of the progress fill.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Builds the progress bar element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let color = tone_color(t, self.tone);
        let track = color.with_alpha(if t.scheme.is_dark() { 0.20 } else { 0.14 });
        let mut bar = row()
            .key(self.key.clone())
            .role(Role::ProgressBar)
            .label(self.label)
            .h(8.0)
            .min_w(48.0)
            .radius(t.radii.pill)
            .fill(track)
            .clip();
        if let Some(words) = self.value_text {
            bar = bar.value_text(words);
        }
        match self.value {
            Some(v) => {
                let v = if v.is_finite() {
                    v.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                bar.range(v * 100.0, 0.0, 100.0, 1.0)
                    .child(
                        el().key(format!("{}:fill", self.key))
                            .grow(v as f32)
                            .radius(t.radii.pill)
                            .fill(color)
                            // Back to nothing for a new run is at once: it does not drain.
                            .animate(if v > 0.0 {
                                gentle(t)
                            } else {
                                Motion::ease(0.0)
                            }),
                    )
                    .child(el().grow(1.0 - v as f32))
            }
            None => {
                // Where the moving part is: a pass there and a pass back.
                let ask = (!cx.reduced_motion()).then(|| cx.phased(BAR_STEP));
                let at = ask.map_or(0.5, |p| {
                    let step = p.step % (2 * BAR_PASS);
                    let along = if step < BAR_PASS {
                        step
                    } else {
                        2 * BAR_PASS - step
                    };
                    along as f32 / BAR_PASS as f32
                });
                let left = at * (1.0 - BAR_PART);
                bar.busy(true)
                    .phased(ask)
                    .child(el().grow(left))
                    .child(
                        el().key(format!("{}:run", self.key))
                            .grow(BAR_PART)
                            .radius(t.radii.pill)
                            .fill(color),
                    )
                    .child(el().grow(1.0 - BAR_PART - left))
            }
        }
    }
}

/// Visual style of a [`Spinner`]. Most are a handful of elements moved by their transform and
/// opacity: the view is built again once per step of the spinner's clock (ten times a second),
/// and between two steps the parts glide on the renderer alone. The ones made of dots (`Pixel…`,
/// `Swarm`, `Vortex`) are drawn by the GPU on its own clock, and the view does not run for them.
/// Reduced motion draws each one still.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpinnerVariant {
    /// Eight dots arranged around a ring, lit in turn (default).
    #[default]
    Ring,
    /// Minimal three-dot pulsing horizontal loader for inline or compact busy states.
    Dots,
    /// A faint ring with an arc running round it, its tail fading away behind its head.
    Arc,
    /// Five bars rising and falling in a wave from left to right.
    Bars,
    /// A three-by-three grid of squares pulsing in a wave from one corner to the other.
    Grid,
    /// Three dots on orbits tilted round a core, each nearer and brighter as it swings to the
    /// front and smaller and dimmer behind: a little atom in three dimensions.
    Orbit,
    /// A thinking orb, for a model at work: a disc of the colour and its neighbouring hues
    /// turning slowly, breathing inside a soft halo.
    Thinking,
    /// Three dots for a model at work: a wave runs through them as the colour and its
    /// neighbouring hues shimmer across them.
    Shimmer,
    /// Twelve short ticks round a ring, lit in turn with a fading tail.
    Segments,
    /// A square that turns and softens into a circle and back.
    Morph,
    /// Two strands of dots twisting round each other, nearer and brighter in front.
    Helix,
    /// Rings that spread out from the middle and fade, one after another.
    Ripple,
    /// An arc turning round, from a faint tail to a bright round head.
    Comet,
    /// Two arcs on two rings, the outer turning one way and the inner the other, slower.
    Duo,
    /// A clock face whose long hand sweeps round once a second and whose short hand creeps after it.
    Clock,
    /// A short line running round a faint figure of eight.
    Infinity,
    /// A rounded square that flips over, on one axis and then the other, fainter as it turns
    /// edge on (an edge of it always stays); still, it is held part way over.
    Flip,
    /// A short pill gliding back and forth in a faint slot: a loader for a line or a button.
    Track,
    /// Three rings one inside another, each turning in space about an axis of its own, round a
    /// still core: a gyroscope.
    Gyro,
    /// A ball of points that turns, the near side bright and the far side showing through.
    Globe,
    /// A solid cube turning on its base, seen from above, its faces lit from one side.
    Cube,
    /// A coin spinning on its edge.
    Coin,
    /// Three slabs one over another, rising and sinking in a wave.
    Layers,
    /// A planet with a ring, and a moon that goes round it, behind it and before it.
    Planet,
    /// A five by five board of dots that light up here and there: something being worked out.
    PixelTwinkle,
    /// A board of dots with a bright column that sweeps over it and back: reading, translating.
    PixelScan,
    /// Two lights running after each other round the edge of a board of dots: syncing.
    PixelChase,
    /// An arrow of dots that climbs out of the top of its board and in again: uploading.
    PixelRise,
    /// Rings of dots going out from the middle of a board: searching, listening.
    PixelRipple,
    /// A turning ball of points with a swell running through it.
    Swarm,
    /// Points streaming round a ball from one pole to the other.
    Vortex,
}

impl SpinnerVariant {
    /// Which of the pictures of `dots.wgsl` it is.
    fn dotted(self) -> Option<f32> {
        Some(match self {
            SpinnerVariant::PixelTwinkle => 0.0,
            SpinnerVariant::PixelScan => 1.0,
            SpinnerVariant::PixelChase => 2.0,
            SpinnerVariant::PixelRise => 3.0,
            SpinnerVariant::PixelRipple => 4.0,
            SpinnerVariant::Swarm => 5.0,
            SpinnerVariant::Vortex => 6.0,
            _ => return None,
        })
    }
}

fn dotted_shader() -> &'static Shader {
    static SHADER: OnceLock<Shader> = OnceLock::new();
    SHADER.get_or_init(|| {
        Shader::picture(include_str!("progress/dots.wgsl")).expect("the kit's own shader")
    })
}

/// A spinner in one of the [`SpinnerVariant`] styles: eight dots round a ring by default, or
/// three pulsing inline dots ([`Spinner::dots`]). Reduced motion draws it still. Tools are told
/// it is busy, by `label`.
pub struct Spinner {
    key: Key,
    label: String,
    variant: SpinnerVariant,
    size: f32,
    tone: Tone,
    ink: Option<Color>,
}

impl Spinner {
    /// Creates a ring spinner with the given key and accessible label.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Spinner {
        Spinner {
            key: key.into(),
            label: label.into(),
            variant: SpinnerVariant::Ring,
            size: 20.0,
            tone: Tone::Accent,
            ink: None,
        }
    }

    /// Creates a three-dot pulsing inline spinner with accessible `label`.
    pub fn dots(key: impl Into<Key>, label: impl Into<String>) -> Spinner {
        Spinner {
            key: key.into(),
            label: label.into(),
            variant: SpinnerVariant::Dots,
            size: 6.0,
            tone: Tone::Accent,
            ink: None,
        }
    }

    /// Sets the spinner visual variant.
    pub fn variant(mut self, variant: SpinnerVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the size in px: the diameter of a dot for [`SpinnerVariant::Dots`] (at least 3),
    /// the side of the square it fills for every other style (at least 8).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(3.0);
        self
    }

    /// Sets the semantic tone of the spinner.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Draws it in this colour instead of a tone's (on a fill that no tone reads on).
    pub fn ink(mut self, ink: Color) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Builds the spinner element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let color = self.ink.unwrap_or_else(|| tone_color(t, self.tone));
        // The step of the spinner's clock, asked for by the spinner it draws, so a spinner off
        // screen asks for no frame; none when nothing moves, so no frame is asked for.
        let period = if self.variant == SpinnerVariant::Dots {
            DOTS_STEP
        } else {
            SPIN_STEP
        };
        let dotted = self.variant.dotted();
        let ask = (dotted.is_none() && !cx.reduced_motion()).then(|| cx.phased(period));
        let step = ask.map(|p| p.step);
        let key = self.key.as_str().to_string();
        let s = if self.variant == SpinnerVariant::Dots {
            self.size.max(3.0)
        } else {
            self.size.max(8.0)
        };
        // The styles laid out in a line are rows; the others place their parts themselves.
        let frame = match self.variant {
            SpinnerVariant::Dots | SpinnerVariant::Bars | SpinnerVariant::Shimmer => row(),
            _ => match dotted {
                Some(which) => shader(dotted_shader())
                    .shader_values([which, color.r, color.g, color.b, color.a])
                    .shader_plays(!cx.reduced_motion()),
                None => el(),
            },
        };
        let root = frame
            .key(self.key)
            .role(Role::ProgressBar)
            .label(self.label)
            .busy(true)
            .shrink(0.0)
            .phased(ask)
            .enter(Transition::fade(quick(t)).scale(0.8))
            .exit(Transition::fade(Motion::ease(t.motion.fast * 0.75)).scale(0.8));
        match self.variant {
            SpinnerVariant::Ring => ring_spinner(root, s, color, step),
            SpinnerVariant::Dots => dots_spinner(root, s, color, step),
            SpinnerVariant::Arc => arc_spinner(root, &key, s, color, step),
            SpinnerVariant::Bars => bars_spinner(root, s, color, step),
            SpinnerVariant::Grid => grid_spinner(root, t, s, color, step),
            SpinnerVariant::Orbit => orbit_spinner(root, &key, s, color, step),
            SpinnerVariant::Thinking => thinking_spinner(root, &key, s, ai_hues(t, color), step),
            SpinnerVariant::Shimmer => shimmer_spinner(root, s, ai_hues(t, color), step),
            SpinnerVariant::Segments => segments_spinner(root, s, color, step),
            SpinnerVariant::Morph => morph_spinner(root, &key, s, color, step),
            SpinnerVariant::Helix => helix_spinner(root, &key, s, color, step),
            SpinnerVariant::Ripple => ripple_spinner(root, &key, s, color, step),
            SpinnerVariant::Comet => comet_spinner(root, &key, s, color, step),
            SpinnerVariant::Duo => duo_spinner(root, &key, s, color, step),
            SpinnerVariant::Clock => clock_spinner(root, &key, s, color, step),
            SpinnerVariant::Infinity => infinity_spinner(root, &key, s, color, step),
            SpinnerVariant::Flip => flip_spinner(root, t, &key, s, color, step),
            SpinnerVariant::Track => track_spinner(root, &key, s, color, step),
            SpinnerVariant::Gyro => solid::gyro(root, &key, s, color, step),
            SpinnerVariant::Globe => solid::globe(root, s, color, step),
            SpinnerVariant::Cube => solid::cube(root, &key, s, color, step),
            SpinnerVariant::Coin => solid::coin(root, &key, s, color, step),
            SpinnerVariant::Layers => solid::layers(root, s, color, step),
            SpinnerVariant::Planet => solid::planet(root, &key, s, color, step),
            SpinnerVariant::PixelTwinkle
            | SpinnerVariant::PixelScan
            | SpinnerVariant::PixelChase
            | SpinnerVariant::PixelRise
            | SpinnerVariant::PixelRipple
            | SpinnerVariant::Swarm
            | SpinnerVariant::Vortex => root.size(s, s),
        }
    }
}

/// How a part of a spinner moves to where the next step of its clock puts it: at an even speed,
/// over two steps. Each step sets the next target half way through the run, which carries on
/// from where the part is, so the steps join into one motion at the clock's own speed, a step
/// behind it. The run is said to repeat for ever, which it never gets to (a new target comes
/// first): it is a motion that never ends, as a spinner is, and a script's `settle` does not
/// wait for it.
pub(crate) fn glide() -> Motion {
    Motion::linear(SPIN_STEP * 2.0).repeat(Repeat::Forever, false)
}

/// A part of a spinner that [`glide`]s while the spinner's clock runs, and holds still, with no
/// motion at all, when it does not (reduced motion), so nothing is left half way.
trait Glides {
    fn glide_on(self, step: Option<u64>) -> Self;
}

impl<S> Glides for El<S> {
    fn glide_on(self, step: Option<u64>) -> Self {
        match step {
            Some(_) => self.animate(glide()),
            None => self,
        }
    }
}

/// How long one step of the three dots of [`SpinnerVariant::Dots`] lasts, in seconds.
const DOTS_STEP: f32 = 0.18;

/// Where a wave of `steps` steps a turn is at `step`, `lag` steps behind its start: 0 at its
/// lowest, 1 at its highest, eased in and out. Still (`None`), it is half way.
fn wave(step: Option<u64>, lag: u64, steps: u64) -> f32 {
    step.map_or(0.5, |k| {
        let x = ((k + steps * 64 - lag % steps) % steps) as f32 / steps as f32;
        0.5 - 0.5 * (x * TAU).cos()
    })
}

/// How far a part that turns has turned at `step`, `per_step` degrees a step, and the run it is
/// in: the turn starts again from nought every `TURN_RUN` steps, on a part keyed by the run, so
/// that it never grows past what an `f32` holds exactly and never turns back to nought.
fn turn(step: Option<u64>, per_step: f32) -> (f32, u64) {
    step.map_or((0.0, 0), |k| {
        ((k % TURN_RUN) as f32 * per_step, k / TURN_RUN)
    })
}

/// Steps of the clock before a part that turns starts again from nought: a whole number of
/// turns of every style (10 steps a turn for Arc, 40 for Thinking, 100 for the short hand of Clock).
const TURN_RUN: u64 = 1000;

/// Three hues for the model-at-work styles: `color` and its neighbours on the colour wheel
/// either side. A colour with little colour in it (a grey accent) takes the chart's later hues
/// instead (the first of the accent, success, warning and danger with colour in it, turned by
/// the golden angle as `data_theme::series_color` turns it), so the styles are never grey.
fn ai_hues(t: &Theme, color: Color) -> [Color; 3] {
    if saturation(color) >= 0.2 {
        return [color, hue_turn(color, 48.0), hue_turn(color, -42.0)];
    }
    let c = &t.colors;
    let Some(seed) = [c.accent, c.success, c.warning, c.danger]
        .into_iter()
        .find(|b| saturation(*b) >= 0.2)
    else {
        return [color; 3];
    };
    std::array::from_fn(|i| hue_turn(seed, 137.508 * (i + 1) as f32 + 22.0))
}

/// How much colour `color` has: 0 for a grey, 1 for a pure hue (HSV saturation).
fn saturation(color: Color) -> f32 {
    let hi = color.r.max(color.g).max(color.b);
    let lo = color.r.min(color.g).min(color.b);
    if hi > 0.0 { (hi - lo) / hi } else { 0.0 }
}

/// `color` turned `degrees` round the colour wheel, at the same brightness (in YIQ).
fn hue_turn(color: Color, degrees: f32) -> Color {
    let Color { r, g, b, a } = color;
    let y = 0.299 * r + 0.587 * g + 0.114 * b;
    let i = 0.596 * r - 0.274 * g - 0.322 * b;
    let q = 0.211 * r - 0.523 * g + 0.312 * b;
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (i, q) = (i * cos - q * sin, i * sin + q * cos);
    Color::new(
        (y + 0.956 * i + 0.621 * q).clamp(0.0, 1.0),
        (y - 0.272 * i - 0.647 * q).clamp(0.0, 1.0),
        (y - 1.106 * i + 1.703 * q).clamp(0.0, 1.0),
        a,
    )
}

/// A box of side `s` holding a part placed at `(x, y)` from its top left.
fn at<S>(part: El<S>, x: f32, y: f32) -> El<S> {
    part.absolute().left(x).top(y)
}

fn ring_spinner<S>(root: El<S>, s: f32, color: Color, step: Option<u64>) -> El<S> {
    let lit = step.map_or(0, |k| (k % 8) as usize);
    let dot = (s / 5.0).max(2.0);
    let ring = (s - dot) / 2.0;
    let mut out = root.size(s, s);
    for i in 0..8usize {
        let angle = i as f32 * std::f32::consts::FRAC_PI_4;
        // Eight steps of fading behind the lit one.
        let age = (lit + 8 - i) % 8;
        out = out.child(
            at(el(), ring + ring * angle.sin(), ring - ring * angle.cos())
                .size(dot, dot)
                .radius(dot / 2.0)
                .fill(color)
                .opacity(1.0 - age as f32 * 0.11),
        );
    }
    out
}

fn dots_spinner<S>(root: El<S>, d: f32, color: Color, step: Option<u64>) -> El<S> {
    let mut out = root.align(Align::Center).gap((d * 0.7).max(3.0));
    for i in 0..3u64 {
        // Each dot is lit for two of six steps, one after another; still, they are all half lit.
        let opacity = match step {
            None => 0.6,
            Some(k) if (k % 6) / 2 == i => 1.0,
            Some(_) => 0.28,
        };
        out = out.child(el().size(d, d).radius(d * 0.5).fill(color).opacity(opacity));
    }
    out
}

fn arc_spinner<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    let sw = (s / 9.0).clamp(1.5, 4.0);
    let r = (s - sw) * 0.5;
    let view = Rect::new(0.0, 0.0, s, s);
    let mut circle = Path::new();
    circle.arc(Point::new(s * 0.5, s * 0.5), r, r, -FRAC_PI_2, TAU);
    // The arc turns at an even speed while its length swings between a short dash and most of
    // the ring, a little out of time with the turn so that no two turns look the same.
    let len = 0.12 + 0.6 * wave(step, 0, 14);
    let (deg, run) = turn(step, 36.0);
    root.size(s, s)
        .child(
            at(path(circle.clone()), 0.0, 0.0)
                .view_box(view)
                .size(s, s)
                .path_stroke(color.with_alpha(0.14), sw),
        )
        .child(
            at(path(circle), 0.0, 0.0)
                .key(format!("{key}:arc:{run}"))
                .view_box(view)
                .size(s, s)
                .path_stroke(color, sw)
                .stroke_cap(Cap::Round)
                .trim(0.0, len)
                .rotate(deg)
                .glide_on(step),
        )
}

fn bars_spinner<S>(root: El<S>, s: f32, color: Color, step: Option<u64>) -> El<S> {
    let bw = (s / 8.0).max(2.0);
    let mut out = root
        .size(s, s)
        .align(Align::Center)
        .justify(Justify::SpaceBetween);
    for i in 0..5u64 {
        let v = wave(step, i * 2, 12);
        out = out.child(
            el().w(bw)
                .h(s * 0.9)
                .radius(bw / 2.0)
                .fill(color)
                .scale_xy(1.0, 0.35 + 0.65 * v)
                .opacity(0.45 + 0.55 * v)
                .glide_on(step),
        );
    }
    out
}

fn grid_spinner<S>(root: El<S>, t: &Theme, s: f32, color: Color, step: Option<u64>) -> El<S> {
    let cell = s / 3.6;
    let gap = (s - cell * 3.0) / 2.0;
    let radius = (cell / 3.0).min(t.radii.small);
    let mut out = root.size(s, s);
    for row_at in 0..3u64 {
        for col_at in 0..3u64 {
            let v = wave(step, (row_at + col_at) * 2, 14);
            out = out.child(
                at(
                    el(),
                    col_at as f32 * (cell + gap),
                    row_at as f32 * (cell + gap),
                )
                .size(cell, cell)
                .radius(radius)
                .fill(color)
                .scale(0.55 + 0.45 * v)
                .opacity(0.25 + 0.75 * v)
                .glide_on(step),
            );
        }
    }
    out
}

fn orbit_spinner<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    /// Steps of one turn of an orbit.
    const TURN: u64 = 16;
    let dot = (s / 7.0).max(2.5);
    let rx = (s - dot) * 0.5;
    let ry = rx * 0.34;
    let mid = s * 0.5;
    let view = Rect::new(0.0, 0.0, s, s);
    let mut out = root.size(s, s);
    let tilts = [-30.0_f32, 30.0, 90.0];
    for tilt in tilts {
        out = out.child(
            at(
                path(Path::ellipse(Rect::new(
                    mid - rx,
                    mid - ry,
                    rx * 2.0,
                    ry * 2.0,
                ))),
                0.0,
                0.0,
            )
            .view_box(view)
            .size(s, s)
            .path_stroke(color.with_alpha(0.16), 1.0)
            .rotate(tilt),
        );
    }
    let at_step = step.map_or(0.0, |k| (k % TURN) as f32 / TURN as f32);
    let mut behind = Vec::new();
    let mut before = Vec::new();
    for (i, tilt) in tilts.into_iter().enumerate() {
        let a = (at_step + i as f32 / 3.0) * TAU;
        let (sin, cos) = a.sin_cos();
        let (ts, tc) = tilt.to_radians().sin_cos();
        let (x, y) = (rx * cos, ry * sin);
        // Nearer (`sin` up to 1) is bigger and brighter; farther is behind the core.
        let near = 0.5 + 0.5 * sin;
        let electron = at(el(), mid - dot * 0.5, mid - dot * 0.5)
            .key(format!("{key}:e{i}"))
            .size(dot, dot)
            .radius(dot * 0.5)
            .fill(color)
            .translate(x * tc - y * ts, x * ts + y * tc)
            .scale(0.6 + 0.5 * near)
            .opacity(0.3 + 0.7 * near)
            .glide_on(step);
        if sin < 0.0 {
            behind.push(electron);
        } else {
            before.push(electron);
        }
    }
    let core = dot * 1.35;
    out.children(behind)
        .child(
            at(el(), mid - core * 0.5, mid - core * 0.5)
                .size(core, core)
                .radius(core * 0.5)
                .fill(color),
        )
        .children(before)
}

fn thinking_spinner<S>(
    root: El<S>,
    key: &str,
    s: f32,
    hues: [Color; 3],
    step: Option<u64>,
) -> El<S> {
    let [a, b, c] = hues;
    let breath = || Motion::ease(1.1).repeat(Repeat::Forever, true);
    let d = s * 0.7;
    let inset = (s - d) * 0.5;
    let (deg, run) = turn(step, 9.0);
    root.size(s, s)
        // The halo breathes out as the orb breathes in.
        .child(
            at(el(), 0.0, 0.0)
                .key(format!("{key}:halo"))
                .size(s, s)
                .radius(s * 0.5)
                .fill(b.with_alpha(0.2))
                .enter(Transition::new(breath()).scale(0.7).opacity(0.4)),
        )
        .child(
            at(el(), inset, inset)
                .key(format!("{key}:orb"))
                .size(d, d)
                .enter(Transition::new(breath()).scale(0.88))
                .child(
                    el().key(format!("{key}:orb:{run}"))
                        .size(d, d)
                        .radius(d * 0.5)
                        .conic_gradient([(0.0, a), (0.35, b.with_alpha(0.6)), (0.7, c), (1.0, a)])
                        .rotate(deg)
                        .glide_on(step),
                )
                // A still sheen on the turning colours, lit from the top left.
                .child(
                    at(el(), 0.0, 0.0)
                        .size(d, d)
                        .radius(d * 0.5)
                        .radial_gradient_at(
                            0.35,
                            0.3,
                            [
                                (0.0, Color::WHITE.with_alpha(0.5)),
                                (0.55, Color::WHITE.with_alpha(0.0)),
                            ],
                        ),
                ),
        )
}

fn shimmer_spinner<S>(root: El<S>, s: f32, hues: [Color; 3], step: Option<u64>) -> El<S> {
    let d = (s / 4.0).max(3.0);
    let mut out = root.h(s).align(Align::Center).gap(d * 0.6);
    for i in 0..3u64 {
        let v = wave(step, i * 2, 10);
        // The hues walk across the dots, one hue every three steps, blended step by step so the
        // colour changes on every step (a held colour would replay its glide).
        let p = (step.unwrap_or(0) + 9 - 3 * i) % 9;
        let (from, f) = ((p / 3) as usize, (p % 3) as f32 / 3.0);
        let hue = hues[from].lerp(hues[(from + 1) % 3], f);
        out = out.child(
            el().size(d, d)
                .radius(d * 0.5)
                .fill(hue)
                .opacity(0.35 + 0.65 * v)
                .scale(0.7 + 0.3 * v)
                .translate(0.0, -d * 0.35 * v)
                .glide_on(step),
        );
    }
    out
}

fn segments_spinner<S>(root: El<S>, s: f32, color: Color, step: Option<u64>) -> El<S> {
    const TICKS: u64 = 12;
    let lit = step.map_or(0, |k| k % TICKS);
    let (tw, tl) = ((s / 12.0).max(1.5), s * 0.26);
    let (mid, reach) = (s * 0.5, (s - tl) * 0.5);
    let mut out = root.size(s, s);
    for i in 0..TICKS {
        let deg = i as f32 * 360.0 / TICKS as f32;
        let (sin, cos) = deg.to_radians().sin_cos();
        // Still, every tick is at the same middle strength.
        let opacity = match step {
            None => 0.55,
            Some(_) => 1.0 - ((lit + TICKS - i) % TICKS) as f32 * 0.07,
        };
        out = out.child(
            at(
                el(),
                mid + reach * sin - tw * 0.5,
                mid - reach * cos - tl * 0.5,
            )
            .size(tw, tl)
            .radius(tw * 0.5)
            .fill(color)
            .rotate(deg)
            .opacity(opacity),
        );
    }
    out
}

fn morph_spinner<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    let d = s * 0.6;
    let inset = (s - d) * 0.5;
    // Round at the top of the wave, square at the bottom (its radius glides between the two),
    // once every 20 steps; it turns a quarter in that time, a whole number of quarters a run.
    let v = wave(step, 0, 20);
    let (deg, run) = turn(step, 4.5);
    root.size(s, s).child(
        at(el(), inset, inset)
            .key(format!("{key}:morph:{run}"))
            .size(d, d)
            .radius(d * (0.16 + 0.34 * v))
            .fill(color)
            .rotate(deg)
            .scale(0.86 + 0.14 * v)
            .glide_on(step),
    )
}

fn helix_spinner<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    /// Steps of one twist, and dots on a strand.
    const TWIST: u64 = 16;
    const DOTS: u64 = 5;
    let dot = (s / 7.0).max(2.5);
    let (gap, amp) = ((s - dot) / (DOTS - 1) as f32, (s - dot) * 0.32);
    let at_step = step.map_or(0.0, |k| (k % TWIST) as f32 / TWIST as f32);
    let mut behind = Vec::new();
    let mut before = Vec::new();
    for i in 0..DOTS {
        for strand in 0..2u64 {
            let a = (at_step + i as f32 / 8.0 + strand as f32 * 0.5) * TAU;
            let (sin, cos) = a.sin_cos();
            // Nearer (`cos` up to 1) is bigger and brighter, and drawn over the other strand.
            let near = 0.5 + 0.5 * cos;
            // Keyed, so a dot that moves between the front and the back stays itself.
            let part = at(el(), i as f32 * gap, (s - dot) * 0.5)
                .key(format!("{key}:helix:{i}:{strand}"))
                .size(dot, dot)
                .radius(dot * 0.5)
                .fill(color)
                .translate(0.0, amp * sin)
                .scale(0.55 + 0.45 * near)
                .opacity(0.3 + 0.7 * near)
                .glide_on(step);
            if cos < 0.0 {
                behind.push(part);
            } else {
                before.push(part);
            }
        }
    }
    root.size(s, s).children(behind).children(before)
}

fn ripple_spinner<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    /// Steps a ring takes to spread out, and rings at once.
    const SPREAD: u64 = 18;
    const RINGS: u64 = 3;
    let sw = (s / 16.0).max(1.0);
    let core = s * 0.2;
    let mut out = root.size(s, s);
    for i in 0..RINGS {
        // Each ring is a new part from where it starts, so it never glides back in.
        let (p, run) = match step {
            Some(k) => {
                let k = k + i * SPREAD / RINGS;
                ((k % SPREAD) as f32 / SPREAD as f32, k / SPREAD)
            }
            None => ((i + 1) as f32 / (RINGS + 1) as f32, 0),
        };
        out = out.child(
            at(el(), 0.0, 0.0)
                .key(format!("{key}:ring{i}:{run}"))
                .size(s, s)
                .radius(s * 0.5)
                .border(sw, color)
                .scale(0.2 + 0.8 * p)
                .opacity(0.85 * (1.0 - p))
                .glide_on(step),
        );
    }
    out.child(
        at(el(), (s - core) * 0.5, (s - core) * 0.5)
            .size(core, core)
            .radius(core * 0.5)
            .fill(color),
    )
}

fn comet_spinner<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    /// How much of the ring the comet covers.
    const LENGTH: f32 = 0.7;
    let sw = (s / 9.0).clamp(1.5, 4.0);
    let r = (s - sw) * 0.5;
    let mid = s * 0.5;
    let mut circle = Path::new();
    circle.arc(Point::new(mid, mid), r, r, -FRAC_PI_2, TAU);
    let (deg, run) = turn(step, 36.0);
    // The tail grows from clear at the top to the full colour at the head, clockwise.
    let tail = Gradient::Conic {
        center: Point::new(0.5, 0.5),
        angle: 0.0,
        stops: Arc::from([
            GradientStop {
                offset: 0.0,
                color: color.with_alpha(0.0),
            },
            GradientStop {
                offset: LENGTH * 0.5,
                color: color.with_alpha(0.25),
            },
            GradientStop {
                offset: LENGTH,
                color,
            },
        ]),
    };
    let (sin, cos) = (LENGTH * TAU).sin_cos();
    root.size(s, s).child(
        at(el(), 0.0, 0.0)
            .key(format!("{key}:comet:{run}"))
            .size(s, s)
            .rotate(deg)
            .glide_on(step)
            .child(
                at(path(circle), 0.0, 0.0)
                    .view_box(Rect::new(0.0, 0.0, s, s))
                    .size(s, s)
                    .path_stroke_gradient(tail, sw)
                    .trim(0.0, LENGTH),
            )
            .child(
                at(el(), mid + r * sin - sw * 0.5, mid - r * cos - sw * 0.5)
                    .size(sw, sw)
                    .radius(sw * 0.5)
                    .fill(color),
            ),
    )
}

fn duo_spinner<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    let sw = (s / 11.0).clamp(1.5, 3.0);
    let mid = s * 0.5;
    let view = Rect::new(0.0, 0.0, s, s);
    // The outer arc turns a whole turn a second; the inner one, the other way, three quarters.
    // Still, they face each other across the middle.
    let (outer, run) = turn(step, 36.0);
    let (inner, _) = turn(step, 27.0);
    let arc = |name: &str, r: f32, deg: f32, ink: Color| {
        let mut ring = Path::new();
        ring.arc(Point::new(mid, mid), r, r, -FRAC_PI_2, TAU);
        at(path(ring), 0.0, 0.0)
            .key(format!("{key}:{name}:{run}"))
            .view_box(view)
            .size(s, s)
            .path_stroke(ink, sw)
            .stroke_cap(Cap::Round)
            .trim(0.0, 0.3)
            .rotate(deg)
            .glide_on(step)
    };
    root.size(s, s)
        .child(arc("outer", (s - sw) * 0.5, outer, color))
        .child(arc(
            "inner",
            (s - sw) * 0.5 - sw * 2.2,
            180.0 - inner,
            color.with_alpha(0.55),
        ))
}

fn clock_spinner<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    let sw = (s / 14.0).clamp(1.25, 2.5);
    let mid = s * 0.5;
    let mut face = Path::new();
    face.arc(
        Point::new(mid, mid),
        mid - sw * 0.5,
        mid - sw * 0.5,
        -FRAC_PI_2,
        TAU,
    );
    // The long hand a turn a second, the short one a turn in ten; still, it is ten o'clock.
    let (long, run) = turn(step, 36.0);
    let (short, _) = turn(step, 3.6);
    let short = if step.is_some() { short } else { 300.0 };
    // A hand is a bar up from the middle of a box the size of the face, which turns about it.
    let hand = |name: &str, reach: f32, deg: f32| {
        at(el(), 0.0, 0.0)
            .key(format!("{key}:{name}:{run}"))
            .size(s, s)
            .rotate(deg)
            .glide_on(step)
            .child(
                at(el(), mid - sw * 0.5, mid - reach)
                    .size(sw, reach + sw * 0.5)
                    .radius(sw * 0.5)
                    .fill(color),
            )
    };
    root.size(s, s)
        .child(
            at(path(face), 0.0, 0.0)
                .key(format!("{key}:face"))
                .view_box(Rect::new(0.0, 0.0, s, s))
                .size(s, s)
                .path_stroke(color.with_alpha(0.3), sw),
        )
        .child(hand("short", s * 0.22, short))
        .child(hand("long", s * 0.34, long))
}

fn infinity_spinner<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    /// Steps of one run round the figure, and the share of it the line covers.
    const RUN: u64 = 20;
    const LENGTH: f32 = 0.3;
    let sw = (s / 10.0).clamp(1.5, 4.0);
    let (a, mid) = ((s - sw) * 0.5, s * 0.5);
    // The line runs round a figure gone round as many times as it runs round between two keys
    // (and once more, for it to run on into), so it starts again as a part of its own only
    // where every turning style does; the faint figure under it goes round once.
    const ROUNDS: u64 = TURN_RUN / RUN + 1;
    let share = 1.0 / ROUNDS as f32;
    let (from, run) = step.map_or((0.0, 0), |k| {
        ((k % TURN_RUN) as f32 / RUN as f32 * share, k / TURN_RUN)
    });
    let line = |name: String, ink: Color, rounds: u64| {
        at(path(lemniscate(s, a, mid, rounds)), 0.0, 0.0)
            .key(name)
            .view_box(Rect::new(0.0, 0.0, s, s))
            .size(s, s)
            .path_stroke(ink, sw)
            .stroke_cap(Cap::Round)
            .stroke_join(weft::Join::Round)
    };
    root.size(s, s)
        .child(line(format!("{key}:figure"), color.with_alpha(0.16), 1))
        .child(
            line(format!("{key}:run:{run}"), color, ROUNDS)
                .trim(from, from + LENGTH * share)
                .glide_on(step),
        )
}

/// A lemniscate of Bernoulli `a` from its middle at (`mid`, `mid`), gone round `rounds` times,
/// for a spinner `side` px square. Made once for each size (to a quarter px) and kept, the last
/// eight used: the spinner asks for it at every step.
fn lemniscate(side: f32, a: f32, mid: f32, rounds: u64) -> Arc<Path> {
    const POINTS: u64 = 48;
    /// The figures kept: a spinner whose size keeps changing does not keep one for each.
    const KEPT: usize = 8;
    thread_local! {
        static MADE: RefCell<Vec<(u32, u64, Arc<Path>)>> = const { RefCell::new(Vec::new()) };
    }
    // Sizes a quarter px apart share a figure.
    let size = (side * 4.0).round() as u32;
    MADE.with_borrow_mut(|made| {
        if let Some(at) = made.iter().position(|(s, r, _)| *s == size && *r == rounds) {
            // The last used goes to the end, so the one let go is the longest unused.
            let kept = made.remove(at);
            let figure = Arc::clone(&kept.2);
            made.push(kept);
            return figure;
        }
        let mut figure = Path::new();
        for i in 0..=POINTS * rounds {
            let p = (i % POINTS) as f32 / POINTS as f32 * TAU;
            let (sin, cos) = p.sin_cos();
            let d = 1.0 + sin * sin;
            let at = Point::new(mid + a * cos / d, mid + a * sin * cos / d);
            if i == 0 {
                figure.move_to(at);
            } else {
                figure.line_to(at);
            }
        }
        let figure = Arc::new(figure);
        if made.len() == KEPT {
            made.remove(0);
        }
        made.push((size, rounds, Arc::clone(&figure)));
        figure
    })
}

fn flip_spinner<S>(
    root: El<S>,
    t: &Theme,
    key: &str,
    s: f32,
    color: Color,
    step: Option<u64>,
) -> El<S> {
    /// Steps of one flip; a flip down and one across make a round.
    const FLIP: u64 = 8;
    let d = s * 0.62;
    let inset = (s - d) * 0.5;
    // Each flip turns one axis over, as the cosine of a half turn seen from the front: the axes
    // take turns, so every step joins on.
    // It never goes quite edge on, so an edge of it stays; still, it is held part way over.
    let (sx, sy) = step.map_or((1.0, 0.6), |k| {
        let k = k % (FLIP * 2);
        let c = ((k % FLIP) as f32 / FLIP as f32 * std::f32::consts::PI)
            .cos()
            .abs()
            .max(0.08);
        if k < FLIP { (1.0, c) } else { (c, 1.0) }
    });
    // Edge on, the square is in shade.
    let face = sx.min(sy);
    root.size(s, s).child(
        at(el(), inset, inset)
            .key(format!("{key}:flip"))
            .size(d, d)
            .radius((d * 0.22).min(t.radii.medium))
            .fill(color)
            .scale_xy(sx, sy)
            .opacity(0.45 + 0.55 * face)
            .glide_on(step),
    )
}

fn track_spinner<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    let h = (s / 6.0).max(3.0);
    let pill = s * 0.42;
    let top = (s - h) * 0.5;
    // Back and forth once in 16 steps, eased at the ends, a little longer in the middle where
    // it runs fastest; still, in the middle.
    let v = wave(step, 0, 16);
    let speed = if step.is_some() {
        4.0 * v * (1.0 - v)
    } else {
        0.0
    };
    root.size(s, s)
        .child(
            at(el(), 0.0, top)
                .key(format!("{key}:slot"))
                .size(s, h)
                .radius(h * 0.5)
                .fill(color.with_alpha(0.16)),
        )
        .child(
            at(el(), 0.0, top)
                .key(format!("{key}:pill"))
                .size(pill, h)
                .radius(h * 0.5)
                .fill(color)
                .translate((s - pill) * v, 0.0)
                .scale_xy(1.0 + 0.25 * speed, 1.0)
                .glide_on(step),
        )
}

/// A circular vector progress ring (`0.0..=1.0` determinate, or `None` for an indeterminate arc).
///
/// Drawn with `weft::path` stroke trimming so updates animate smoothly with Weft's gentle spring.
pub struct ProgressCircle {
    key: Key,
    label: String,
    value: Option<f64>,
    size: f32,
    stroke: f32,
    tone: Tone,
    show_value: bool,
}

impl ProgressCircle {
    /// Creates a circular progress indicator with accessible `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> ProgressCircle {
        ProgressCircle {
            key: key.into(),
            label: label.into(),
            value: Some(0.0),
            size: 32.0,
            stroke: 3.0,
            tone: Tone::Accent,
            show_value: false,
        }
    }

    /// Sets progress in `0.0..=1.0`, or `None` for an indeterminate spinning arc.
    pub fn value(mut self, value: Option<f64>) -> Self {
        self.value = value;
        self
    }

    /// Sets the outer diameter in logical px (minimum `16.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(16.0);
        self
    }

    /// Sets the ring stroke thickness in logical px.
    pub fn stroke(mut self, px: f32) -> Self {
        self.stroke = px.clamp(1.5, 10.0);
        self
    }

    /// Sets the semantic tone of the active arc.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Shows the rounded percentage label in the center when determinate.
    pub fn show_value(mut self, on: bool) -> Self {
        self.show_value = on;
        self
    }

    /// Builds the circular progress indicator element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let color = tone_color(t, self.tone);
        let s = self.size;
        let sw = self.stroke.min(s * 0.25);
        let r = (s - sw) * 0.5;
        let view = Rect::new(0.0, 0.0, s, s);

        // Start the circle at 12 o'clock (top) going clockwise.
        let mut ring = Path::new();
        ring.arc(
            Point::new(s * 0.5, s * 0.5),
            r,
            r,
            -std::f32::consts::FRAC_PI_2,
            std::f32::consts::TAU,
        );

        let track = path(ring.clone())
            .view_box(view)
            .size(s, s)
            .path_stroke(t.colors.line, sw);

        let arc_ask = (self.value.is_none() && !cx.reduced_motion()).then(|| cx.phased(ARC_STEP));
        let (start, end, busy) = match self.value {
            Some(v) => {
                let v = if v.is_finite() {
                    v.clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                (0.0, v, false)
            }
            None => {
                let step = arc_ask.map_or(0.0, |p| (p.step % 24) as f32 / 24.0);
                (step, (step + 0.30) % 1.0, true)
            }
        };

        let mut arc = path(ring)
            .key(format!("{}:arc", self.key))
            .view_box(view)
            .size(s, s)
            .absolute()
            .left(0.0)
            .top(0.0)
            .path_stroke(color, sw)
            .stroke_cap(Cap::Round)
            .trim(start, end);
        if !busy {
            arc = arc.animate(gentle(t));
        }

        let mut root = el()
            .key(self.key)
            .role(Role::ProgressBar)
            .label(self.label)
            .size(s, s)
            .shrink(0.0)
            .child(track)
            .child(arc);

        if busy {
            root = root.busy(true).phased(arc_ask);
        } else if let Some(v) = self.value {
            let clean = if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pct = (clean * 100.0).round() + 0.0;
            let pct_text = format!("{pct:.0}%");
            root = root
                .range(pct, 0.0, 100.0, 1.0)
                .value_text(pct_text.clone());
            if self.show_value && s >= 28.0 {
                root = root.child(
                    el().absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(s, s)
                        .center()
                        .child(
                            text(pct_text)
                                .font_size((s * 0.25).clamp(11.0, t.text.sm.size))
                                .weight(t.text.weight.semibold)
                                .color(t.colors.text_strong),
                        ),
                );
            }
        }
        root
    }
}

/// Shape of a [`Skeleton`] loading placeholder.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SkeletonKind {
    Rect {
        w: Option<f32>,
        h: f32,
        radius: Option<f32>,
    },
    Circle(f32),
    Lines {
        count: usize,
        line_h: f32,
    },
}

/// A calm pulsing placeholder shown while content is loading.
///
/// Respects `reduced_motion`: renders a steady surface tint with no animation.
pub struct Skeleton {
    kind: SkeletonKind,
    label: Option<String>,
}

impl Skeleton {
    /// A rectangular skeleton block (`h` px tall, full width unless `.w(...)` is called).
    pub fn rect(h: f32) -> Skeleton {
        Skeleton {
            kind: SkeletonKind::Rect {
                w: None,
                h: h.max(4.0),
                radius: None,
            },
            label: None,
        }
    }

    /// A circular skeleton placeholder (e.g. for an avatar).
    pub fn circle(diameter: f32) -> Skeleton {
        Skeleton {
            kind: SkeletonKind::Circle(diameter.max(8.0)),
            label: None,
        }
    }

    /// A stacked block of `count` text-line skeletons (last line shorter for natural rhythm).
    pub fn text(count: usize) -> Skeleton {
        Skeleton {
            kind: SkeletonKind::Lines {
                count: count.max(1),
                line_h: 11.0,
            },
            label: None,
        }
    }

    /// Sets an explicit width in logical px (applies to `Skeleton::rect`).
    pub fn w(mut self, px: f32) -> Self {
        if let SkeletonKind::Rect { w, .. } = &mut self.kind {
            *w = Some(px.max(4.0));
        }
        self
    }

    /// Sets an explicit corner radius in logical px (applies to `Skeleton::rect`).
    pub fn radius(mut self, px: f32) -> Self {
        if let SkeletonKind::Rect { radius, .. } = &mut self.kind {
            *radius = Some(px.max(0.0));
        }
        self
    }

    /// Sets an accessible label for assistive tools (default is decorative).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Builds the skeleton element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let ask = (!cx.reduced_motion()).then(|| cx.phased(PULSE_STEP));
        let pulse = ask.map_or(0.5, |a| {
            let p = (a.step % 16) as f32 / 16.0;
            0.5 - 0.5 * (p * std::f32::consts::TAU).cos()
        });
        let fill = t.colors.sunken.mix(t.colors.line, 0.35 + pulse * 0.45);
        let mut out = match self.kind {
            SkeletonKind::Rect { w, h, radius } => {
                let mut e = el()
                    .h(h)
                    .radius(radius.unwrap_or(t.radii.medium))
                    .fill(fill);
                if let Some(w) = w {
                    e = e.w(w).shrink(0.0);
                } else {
                    e = e.w_full();
                }
                e
            }
            SkeletonKind::Circle(d) => el().size(d, d).shrink(0.0).radius(d * 0.5).fill(fill),
            SkeletonKind::Lines { count, line_h } => {
                let mut stack = col().w_full().gap(t.spacing.s2);
                for i in 0..count {
                    let is_last = count > 1 && i + 1 == count;
                    let mut line = el().h(line_h).radius(t.radii.small).fill(fill);
                    if is_last {
                        line = row().w_full().child(line.grow(0.68)).child(el().grow(0.32));
                    } else {
                        line = line.w_full();
                    }
                    stack = stack.child(line);
                }
                stack
            }
        };
        if let Some(label) = self.label {
            out = out.role(Role::ProgressBar).label(label).busy(true);
        }
        out.phased(ask)
    }
}
