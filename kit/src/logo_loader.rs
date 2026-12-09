//! [`LogoLoader`]: a brand's mark that shows something is loading.

use weft::{Color, Cx, El, Key, Role, el};

use crate::choice::Tone;
use crate::look::tone_color;

/// How long one step of the loader lasts, in seconds.
const STEP: f32 = 0.15;

/// How lit the mark of the app is at each of the eight steps of a breath.
const BREATH: [f32; 8] = [0.35, 0.5, 0.7, 0.9, 1.0, 0.9, 0.7, 0.5];

/// A mark that loads (Once UI's `LogoLoader` and `LogoSpinner`): four tiles in a square that
/// light one after another round it and go out in the same order, or the app's own mark
/// ([`LogoLoader::mark`]) breathing in and out. While it is loading tools hear a busy progress
/// bar named `label`; when it is not, a picture named `label`, drawn still, and the view is not
/// run again for it. Reduced motion draws it still, every tile lit, and it is still busy.
pub struct LogoLoader<S> {
    key: Key,
    label: String,
    mark: Option<El<S>>,
    size: f32,
    tone: Tone,
    ink: Option<Color>,
    loading: bool,
}

impl<S: 'static> LogoLoader<S> {
    /// A 32 px loader of four tiles in the accent, loading.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Self {
        LogoLoader {
            key: key.into(),
            label: label.into(),
            mark: None,
            size: 32.0,
            tone: Tone::Accent,
            ink: None,
            loading: true,
        }
    }

    /// The app's own mark in place of the tiles, drawn as it is and breathing while loading.
    pub fn mark(mut self, mark: El<S>) -> Self {
        self.mark = Some(mark);
        self
    }

    /// The side of the square of tiles, in px (at least 8).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(8.0);
        self
    }

    /// The tone of the tiles (the accent unless told otherwise).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Draws the tiles in this colour instead of a tone's.
    pub fn ink(mut self, ink: Color) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Whether it is loading (`true` unless told otherwise).
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }

    /// Builds the loader.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        // The step of the run; none when nothing moves, so no frame is asked for.
        let step = (self.loading && !cx.reduced_motion()).then(|| (cx.phased(STEP) % 8) as usize);
        let mut out = el()
            .key(self.key)
            .label(self.label)
            .shrink(0.0)
            .phased(STEP);
        out = if self.loading {
            out.role(Role::ProgressBar).busy(true)
        } else {
            out.role(Role::Image)
        };
        if let Some(mark) = self.mark {
            let lit = step.map_or(1.0, |k| BREATH[k]);
            return out.child(mark.opacity(lit).a11y_hidden(true));
        }
        let color = self.ink.unwrap_or_else(|| tone_color(t, self.tone));
        let gap = (self.size / 10.0).round().max(1.0);
        let tile = (self.size - gap) / 2.0;
        let radius = (tile / 4.0).min(t.radii.small);
        // Round the square: top left, top right, bottom right, bottom left.
        let places = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        out = out.size(self.size, self.size);
        for (i, (x, y)) in places.into_iter().enumerate() {
            // Each tile is lit for four steps of eight, one step after the one before it.
            let lit = step.is_none_or(|k| (k + 8 - i) % 8 < 4);
            out = out.child(
                el().key(format!("{key}:tile:{i}"))
                    .absolute()
                    .left(x * (tile + gap))
                    .top(y * (tile + gap))
                    .size(tile, tile)
                    .radius(radius)
                    .fill(color)
                    .opacity(if lit { 1.0 } else { 0.2 }),
            );
        }
        out
    }
}
