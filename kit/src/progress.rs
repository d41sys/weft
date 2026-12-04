//! How things are going: a progress bar, with an end or without, and a spinner.

use weft::{Color, Cx, El, Key, Role, el, row};

use crate::choice::Tone;
use crate::look::{gentle, tone_color};

/// Steps of the moving part of a bar with no end, and of the spokes of a spinner, in seconds.
/// The window wakes at each and at no other time: a spinner does not draw at the display's
/// rate.
const BAR_STEP: f32 = 0.05;
const SPIN_STEP: f32 = 0.1;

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
        let mut bar = row()
            .key(self.key.clone())
            .role(Role::ProgressBar)
            .label(self.label)
            .h(6.0)
            .min_w(48.0)
            .radius(t.radii.pill)
            .fill(t.colors.line)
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
                            .animate(gentle(t)),
                    )
                    .child(el().grow(1.0 - v as f32))
            }
            None => {
                // Where the moving part is: a pass there and a pass back.
                let at = if cx.reduced_motion() {
                    0.5
                } else {
                    let step = cx.phase(BAR_STEP) % (2 * BAR_PASS);
                    let along = if step < BAR_PASS {
                        step
                    } else {
                        2 * BAR_PASS - step
                    };
                    along as f32 / BAR_PASS as f32
                };
                let left = at * (1.0 - BAR_PART);
                bar.busy(true)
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

/// A spinner: eight dots round a ring, lit in turn, ten steps a second. Reduced motion draws it
/// still. Tools are told it is busy, by `label`.
pub struct Spinner {
    key: Key,
    label: String,
    size: f32,
    tone: Tone,
    ink: Option<Color>,
}

impl Spinner {
    /// Creates a spinner with the given key and accessible label.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Spinner {
        Spinner {
            key: key.into(),
            label: label.into(),
            size: 20.0,
            tone: Tone::Accent,
            ink: None,
        }
    }

    /// Sets the spinner diameter in pixels (clamped to at least 8).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(8.0);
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
        let lit = if cx.reduced_motion() {
            0
        } else {
            (cx.phase(SPIN_STEP) % 8) as usize
        };
        let dot = (self.size / 5.0).max(2.0);
        let ring = (self.size - dot) / 2.0;
        let mut spinner = el()
            .key(self.key)
            .role(Role::ProgressBar)
            .label(self.label)
            .busy(true)
            .size(self.size, self.size)
            .shrink(0.0);
        for i in 0..8usize {
            let angle = i as f32 * std::f32::consts::FRAC_PI_4;
            // Eight steps of fading behind the lit one.
            let age = (lit + 8 - i) % 8;
            spinner = spinner.child(
                el().absolute()
                    .left(ring + ring * angle.sin())
                    .top(ring - ring * angle.cos())
                    .size(dot, dot)
                    .radius(dot / 2.0)
                    .fill(color)
                    .opacity(1.0 - age as f32 * 0.11),
            );
        }
        spinner
    }
}
