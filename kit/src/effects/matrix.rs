//! [`MatrixFx`]: a grid of dots that light up in a wave.

use weft::{BlendMode, Color, ColorExt, Cx, El, Key, Path, Point, Rect, el, path};

use super::clock::{
    ClockGet, FRAME, FxClock, area_width, centred, drive, fill_parent, over, palette_or, rand01,
    stage,
};

/// Where the light of a [`MatrixFx`] starts from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealFrom {
    /// The middle, outward.
    #[default]
    Center,
    /// The top edge, down.
    Top,
    /// The bottom edge, up.
    Bottom,
    /// The leading edge, across.
    Left,
    /// The trailing edge, back.
    Right,
    /// Dot by dot, at random.
    Random,
}

/// What starts a [`MatrixFx`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatrixTrigger {
    /// On its first frame.
    #[default]
    Instant,
    /// When the pointer comes onto it (again, once the last wave is over).
    Hover,
    /// When the app starts the clock.
    Custom,
}

/// When the dot at column `c` of `cols`, row `r` of `rows` lights, as a share `0.0..=1.0` of
/// the wave, for a wave from `from`; a little noise from `seed` breaks the front up.
pub fn matrix_delay(
    c: usize,
    r: usize,
    cols: usize,
    rows: usize,
    from: RevealFrom,
    seed: u64,
) -> f32 {
    let u = (c as f32 + 0.5) / cols.max(1) as f32;
    let v = (r as f32 + 0.5) / rows.max(1) as f32;
    let noise = rand01(seed, (r * cols + c) as u64, 11);
    let d = match from {
        RevealFrom::Center => {
            let (dx, dy) = (u - 0.5, (v - 0.5) * rows as f32 / cols.max(1) as f32);
            ((dx * dx + dy * dy).sqrt() / 0.5).min(1.0)
        }
        RevealFrom::Top => v,
        RevealFrom::Bottom => 1.0 - v,
        RevealFrom::Left => u,
        RevealFrom::Right => 1.0 - u,
        RevealFrom::Random => return noise,
    };
    (d * 0.85 + noise * 0.15).clamp(0.0, 1.0)
}

/// How lit a dot that lights at `delay` is at `progress` of the wave: off before the front
/// reaches it, a flash as it passes, then steady.
pub fn matrix_light(delay: f32, progress: f32) -> f32 {
    // The front crosses the grid over the first 70 % of the wave; a dot takes 30 % to settle.
    let local = (progress - delay * 0.7) / 0.3;
    if local <= 0.0 {
        return 0.0;
    }
    if local >= 1.0 {
        return 0.55;
    }
    // Up to full in the first third, settling to the steady light after.
    if local < 0.33 {
        local / 0.33
    } else {
        1.0 - 0.45 * (local - 0.33) / 0.67
    }
}

/// Seconds between twinkles of a flickering grid.
const TWINKLE: f32 = 0.12;

/// Levels a dot's light is rounded to, so the whole grid is a few paths.
const LEVELS: usize = 6;

/// A grid of dots that light up in a wave (Once UI's `MatrixFx`), from the middle out, from an
/// edge or at random, each dot flashing as the front passes and settling to a steady glow, in
/// the colours of a palette. Unlit dots show faintly. It runs on a bound [`FxClock`] for
/// `duration` seconds and starts on its first frame, on hover or when the app starts it
/// ([`MatrixTrigger`]); with `flicker` lit dots twinkle afterwards on the ambient clock.
///
/// Without flicker nothing wakes the window once the wave is over. Under reduced motion it shows
/// the lit grid at once, still.
pub struct MatrixFx<S> {
    key: Key,
    colors: Vec<Color>,
    width: Option<f32>,
    height: f32,
    radius: Option<f32>,
    spacing: f32,
    dot: f32,
    from: RevealFrom,
    trigger: MatrixTrigger,
    duration: f32,
    flicker: bool,
    seed: u64,
    clock: FxClock,
    get: Option<ClockGet<S>>,
    content: Option<El<S>>,
}

impl<S: 'static> MatrixFx<S> {
    /// A dot matrix in the theme's colours.
    pub fn new(key: impl Into<Key>) -> MatrixFx<S> {
        MatrixFx {
            key: key.into(),
            colors: Vec::new(),
            width: None,
            height: 240.0,
            radius: None,
            spacing: 12.0,
            dot: 3.0,
            from: RevealFrom::Center,
            trigger: MatrixTrigger::Instant,
            duration: 1.8,
            flicker: false,
            seed: 0x6d61_7472,
            clock: FxClock::new(),
            get: None,
            content: None,
        }
    }

    /// The colours the dots light in (default the theme's accent and tones).
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color>) -> Self {
        self.colors = colors.into_iter().collect();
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

    /// Px from one dot to the next (default `12`).
    pub fn spacing(mut self, px: f32) -> Self {
        self.spacing = px.clamp(4.0, 64.0);
        self
    }

    /// The size of a dot in px (default `3`).
    pub fn dot_size(mut self, px: f32) -> Self {
        self.dot = px.clamp(1.0, 32.0);
        self
    }

    /// Where the wave starts (default [`RevealFrom::Center`]).
    pub fn from(mut self, from: RevealFrom) -> Self {
        self.from = from;
        self
    }

    /// What starts it (default [`MatrixTrigger::Instant`]).
    pub fn trigger(mut self, trigger: MatrixTrigger) -> Self {
        self.trigger = trigger;
        self
    }

    /// Seconds the wave takes (default `1.8`).
    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = seconds.clamp(0.1, 20.0);
        self
    }

    /// Whether lit dots twinkle once the wave is over (default `false`).
    pub fn flicker(mut self, on: bool) -> Self {
        self.flicker = on;
        self
    }

    /// Picks other noise.
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Runs on the clock `get` finds in the state. Unbound, the grid shows lit.
    pub fn bind(mut self, clock: &FxClock, get: ClockGet<S>) -> Self {
        self.clock = *clock;
        self.get = Some(get);
        self
    }

    /// Lays `content` over the grid, centred.
    pub fn child(mut self, content: El<S>) -> Self {
        self.content = Some(content);
        self
    }

    /// Builds the grid.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let mut colors = palette_or(t, &self.colors);
        if self.colors.is_empty() {
            // One family of light: the theme's hue and its two neighbours.
            colors.truncate(3);
        }
        let w = area_width(cx, self.width);
        let h = self.height;
        let reduced = cx.reduced_motion();
        let instant = self.trigger == MatrixTrigger::Instant;
        let progress = if self.get.is_none() || reduced {
            1.0
        } else if self.clock.is_idle() && !instant {
            0.0
        } else {
            self.clock.progress(self.duration)
        };
        let twinkle = (self.flicker && progress >= 1.0 && !reduced).then(|| cx.phased(TWINKLE));

        let cols = (w / self.spacing).floor().max(1.0) as usize;
        let rows = (h / self.spacing).floor().max(1.0) as usize;
        let (ox, oy) = (
            (w - (cols - 1) as f32 * self.spacing) / 2.0,
            (h - (rows - 1) as f32 * self.spacing) / 2.0,
        );
        let half = self.dot / 2.0;
        // One path for the unlit dots, and one per colour and level of light.
        let mut unlit = Path::new();
        let mut lit: Vec<Path> = (0..colors.len() * LEVELS).map(|_| Path::new()).collect();
        for r in 0..rows {
            for c in 0..cols {
                let i = (r * cols + c) as u64;
                let mut light = matrix_light(
                    matrix_delay(c, r, cols, rows, self.from, self.seed),
                    progress,
                );
                if let Some(tick) = twinkle.map(|p| p.step)
                    && rand01(self.seed ^ tick, i, 12) < 0.04
                {
                    light = 1.0;
                }
                let (x, y) = (ox + c as f32 * self.spacing, oy + r as f32 * self.spacing);
                let level = (light * LEVELS as f32).round() as usize;
                let into = if level == 0 {
                    &mut unlit
                } else {
                    let hue = (rand01(self.seed, i, 13) * colors.len() as f32) as usize;
                    &mut lit[hue.min(colors.len() - 1) * LEVELS + level.min(LEVELS) - 1]
                };
                into.move_to(Point::new(x - half, y - half))
                    .line_to(Point::new(x + half, y - half))
                    .line_to(Point::new(x + half, y + half))
                    .line_to(Point::new(x - half, y + half))
                    .close();
            }
        }

        let view = Rect::new(0.0, 0.0, w, h);
        let layer = |p: Path, color: Color| {
            path(p)
                .view_box(view)
                .path_fill(color)
                .absolute()
                .left(-w / 2.0)
                .top(0.0)
                .size(w, h)
        };
        let mut out = stage(
            self.key,
            self.width,
            h,
            self.radius.unwrap_or(t.radii.large),
        );
        let mut grid = el();
        if !unlit.is_empty() {
            grid = grid.child(layer(unlit, t.colors.text_faint.with_alpha(0.16)));
        }
        for (n, p) in lit.into_iter().enumerate() {
            if p.is_empty() {
                continue;
            }
            // The front glints toward white; the steady glow keeps its colour.
            let level = (n % LEVELS + 1) as f32 / LEVELS as f32;
            let glint = ((level - 0.7) * 1.6).max(0.0);
            grid = grid.child(layer(
                p,
                colors[n / LEVELS]
                    .mix(Color::WHITE, glint)
                    .with_alpha(level),
            ));
        }
        // The grid falls away toward the edges of the box: a mask takes the dots away, so
        // they fade into whatever surface the box sits on (a layer of their own, an opacity a
        // hair under one, keeps the mask off what is behind).
        out = out.child(
            fill_parent().opacity(0.999).child(centred(grid)).child(
                fill_parent()
                    .radial_gradient([(0.6, Color::WHITE), (1.0, Color::WHITE.with_alpha(0.4))])
                    .blend(BlendMode::DestinationIn),
            ),
        );
        if self.trigger == MatrixTrigger::Hover
            && let Some(get) = self.get
        {
            out = out.on_hover_with(move |s, _, on| {
                let c = get(s);
                if on && !c.is_running() {
                    c.start();
                }
            });
        }
        if let Some(content) = self.content {
            out = out.child(over(content));
        }
        drive(
            out.phased(twinkle),
            cx,
            &self.clock,
            self.get,
            Some(self.duration),
            instant,
            FRAME,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wave_from_the_middle_reaches_the_middle_first() {
        let (cols, rows) = (21, 11);
        let mid = matrix_delay(10, 5, cols, rows, RevealFrom::Center, 0);
        let corner = matrix_delay(0, 0, cols, rows, RevealFrom::Center, 0);
        assert!(mid < 0.2 && corner > 0.7, "mid {mid}, corner {corner}");
        let top = matrix_delay(4, 0, cols, rows, RevealFrom::Top, 0);
        let bottom = matrix_delay(4, 10, cols, rows, RevealFrom::Top, 0);
        assert!(top < bottom);
        let left = matrix_delay(0, 4, cols, rows, RevealFrom::Right, 0);
        assert!(left > 0.7, "from the right, the left lights last");
    }

    #[test]
    fn a_dot_is_off_flashes_and_settles() {
        assert_eq!(matrix_light(0.5, 0.0), 0.0);
        assert_eq!(matrix_light(0.5, 0.3), 0.0, "the front has not reached it");
        let flash = matrix_light(0.0, 0.1);
        assert!(flash > 0.9, "the flash: {flash}");
        assert_eq!(matrix_light(0.0, 0.5), 0.55, "settled");
        // Every dot has settled by the end of the wave.
        for d in [0.0, 0.3, 0.7, 1.0] {
            assert!((matrix_light(d, 1.0) - 0.55).abs() < 1e-3);
        }
    }
}
