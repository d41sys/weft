//! [`Effect`]: one slot for the interchangeable ambient effects.

use weft::{Color, Cx, El, Key};

use super::blob::BlobFx;
use super::clock::{over, stage};
use super::gradient::GradientFx;
use super::matrix::MatrixFx;
use super::particle::ParticleFx;
use super::weather::{WeatherFx, WeatherKind};
use crate::shaders::{ShaderBackdrop, ShaderPreset};

/// Which ambient effect an [`Effect`] shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EffectKind {
    /// None: the content on a plain area.
    #[default]
    None,
    /// [`GradientFx`]: a drifting mesh under grain.
    Gradient,
    /// [`BlobFx`]: wandering blobs.
    Blob,
    /// [`MatrixFx`]: a dot matrix, lit.
    Matrix,
    /// [`ParticleFx`]: drifting, twinkling particles.
    Particles,
    /// [`WeatherFx`] of a kind.
    Weather(WeatherKind),
    /// A [`ShaderBackdrop`] preset.
    Shader(ShaderPreset),
}

impl EffectKind {
    /// Every kind, for a picker (each weather and shader preset once).
    pub fn all() -> Vec<EffectKind> {
        let mut out = vec![
            EffectKind::None,
            EffectKind::Gradient,
            EffectKind::Blob,
            EffectKind::Matrix,
            EffectKind::Particles,
        ];
        out.extend(
            [
                WeatherKind::Rain,
                WeatherKind::Snow,
                WeatherKind::Leaves,
                WeatherKind::Storm,
            ]
            .map(EffectKind::Weather),
        );
        out.extend(ShaderPreset::ALL.map(EffectKind::Shader));
        out
    }

    /// A name for it in a picker, in English.
    pub fn name(self) -> &'static str {
        match self {
            EffectKind::None => "None",
            EffectKind::Gradient => "Gradient",
            EffectKind::Blob => "Blob",
            EffectKind::Matrix => "Matrix",
            EffectKind::Particles => "Particles",
            EffectKind::Weather(WeatherKind::Rain) => "Rain",
            EffectKind::Weather(WeatherKind::Snow) => "Snow",
            EffectKind::Weather(WeatherKind::Leaves) => "Leaves",
            EffectKind::Weather(WeatherKind::Storm) => "Storm",
            EffectKind::Shader(p) => p.name(),
        }
    }
}

/// One slot for the interchangeable ambient effects (Once UI's `Effect`), so the aesthetic of a
/// template is a single setting: the same area, colours and content under whichever
/// [`EffectKind`] it is given. Each kind keeps its own behaviour, including sleeping when
/// `playing(false)` and stilling under reduced motion; for the settings a kind has of its own,
/// use that effect.
pub struct Effect<S> {
    key: Key,
    kind: EffectKind,
    colors: Vec<Color>,
    width: Option<f32>,
    height: f32,
    radius: Option<f32>,
    playing: bool,
    content: Option<El<S>>,
}

impl<S: 'static> Effect<S> {
    /// A slot showing `kind`.
    pub fn new(key: impl Into<Key>, kind: EffectKind) -> Effect<S> {
        Effect {
            key: key.into(),
            kind,
            colors: Vec::new(),
            width: None,
            height: 240.0,
            radius: None,
            playing: true,
            content: None,
        }
    }

    /// The colours of the effects that take a palette (default the theme's).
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

    /// Whether it moves (default `true`).
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Lays `content` over the effect, centred.
    pub fn child(mut self, content: El<S>) -> Self {
        self.content = Some(content);
        self
    }

    /// Builds the slot.
    pub fn build(self, cx: &Cx) -> El<S> {
        let radius = self.radius.unwrap_or(cx.theme().radii.large);
        // Each effect takes the same area and content; this sets them once.
        macro_rules! area {
            ($fx:expr) => {{
                let mut fx = $fx.height(self.height).radius(radius).playing(self.playing);
                if let Some(w) = self.width {
                    fx = fx.width(w);
                }
                if let Some(c) = self.content {
                    fx = fx.child(c);
                }
                fx.build(cx)
            }};
        }
        let colors = self.colors;
        match self.kind {
            EffectKind::None => {
                let mut e = stage(self.key, self.width, self.height, radius);
                if let Some(c) = self.content {
                    e = e.child(over(c));
                }
                e
            }
            EffectKind::Gradient => area!(GradientFx::new(self.key).colors(colors)),
            EffectKind::Blob => area!(BlobFx::new(self.key).colors(colors)),
            EffectKind::Matrix => {
                let mut fx = MatrixFx::new(self.key)
                    .colors(colors)
                    .height(self.height)
                    .radius(radius)
                    .flicker(self.playing);
                if let Some(w) = self.width {
                    fx = fx.width(w);
                }
                if let Some(c) = self.content {
                    fx = fx.child(c);
                }
                fx.build(cx)
            }
            EffectKind::Particles => {
                let mut fx = ParticleFx::new(self.key);
                if let Some(&c) = colors.first() {
                    fx = fx.color(c);
                }
                area!(fx)
            }
            EffectKind::Weather(kind) => {
                let mut fx = WeatherFx::new(self.key, kind);
                if let Some(&c) = colors.first() {
                    fx = fx.color(c);
                }
                area!(fx)
            }
            EffectKind::Shader(preset) => {
                let mut fx = ShaderBackdrop::new(self.key, preset)
                    .height(self.height)
                    .playing(self.playing);
                if let Some(c) = self.content {
                    fx = fx.child(c);
                }
                fx.build(cx)
            }
        }
    }
}
