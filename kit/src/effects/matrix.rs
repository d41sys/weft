//! [`MatrixFx`]: a grid of dots that light up in a wave.

use std::sync::LazyLock;

use weft::{Color, Cx, El, Key, Shader, shader};

use super::clock::{ClockGet, FRAME, FxClock, drive, over, palette_or, stage};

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

/// Seconds between twinkles of a flickering grid.
const TWINKLE: f32 = 0.12;

/// The colours a shader's values have room for.
const COLORS: usize = 13;

static DOTS: LazyLock<Shader> = LazyLock::new(|| {
    Shader::picture(include_str!("matrix.wgsl")).expect("the shader of the dots is right")
});

/// A grid of dots that light up in a wave, from the middle out, from an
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
        // One family of light: the accent, its neighbour and its shade.
        let colors = palette_or(t, &self.colors, 3);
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

        let rgba = |c: Color| [c.r, c.g, c.b, c.a];
        let used = colors.len().min(COLORS);
        // The number of a step or a seed, small enough for its fraction to count.
        let small = |n: u64| (n % 4096) as f32;
        let values = [
            self.spacing,
            self.dot,
            progress,
            small(self.seed) / 4096.0,
            self.from as u8 as f32,
            twinkle.map_or(-1.0, |p| small(p.step)),
            used as f32,
            0.0,
        ]
        .into_iter()
        .chain(rgba(t.colors.text_faint.with_alpha(0.16)))
        .chain(colors.into_iter().take(COLORS).flat_map(rgba));
        let mut out = stage(
            self.key,
            self.width,
            self.height,
            self.radius.unwrap_or(t.radii.large),
        );
        out = out.child(
            shader(&DOTS)
                .shader_values(values)
                .absolute()
                .left(0.0)
                .top(0.0)
                .w_full()
                .h_full()
                .a11y_hidden(true),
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
