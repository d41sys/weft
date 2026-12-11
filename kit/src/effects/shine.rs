//! [`ShineFx`]: a band of light that sweeps across a line of text.

use weft::{Cx, El, Key, Role, row};

use crate::choice::Tone;
use crate::look::{sheen, tone_ink};

/// A line of text with a band of light that sweeps across it now and again: the letters rest
/// faint, and a soft band lights them to their full colour as it passes. The words are drawn
/// once, and the band is the kit's one sheen, measured on the laid-out line. It runs on the
/// renderer's clock: the view does not run for it. Set `playing(false)` while the line is out
/// of view and the window can sleep.
///
/// Paused, and under reduced motion, it is still, in the full colour.
pub struct ShineFx {
    key: Key,
    text: String,
    period: f32,
    band: f32,
    font_size: Option<f32>,
    weight: Option<u16>,
    tone: Option<Tone>,
    rest: f32,
    playing: bool,
}

impl ShineFx {
    /// Shines across `content`.
    pub fn new(key: impl Into<Key>, content: impl Into<String>) -> ShineFx {
        ShineFx {
            key: key.into(),
            text: content.into(),
            period: 3.2,
            band: 4.0,
            font_size: None,
            weight: None,
            tone: None,
            rest: 0.45,
            playing: true,
        }
    }

    /// Seconds from one pass to the next, the rest included (default `3.2`).
    pub fn speed(mut self, seconds: f32) -> Self {
        self.period = seconds.clamp(0.4, 30.0);
        self
    }

    /// How many letters wide the band is (default `4`).
    pub fn band(mut self, letters: f32) -> Self {
        self.band = letters.clamp(0.5, 40.0);
        self
    }

    /// The size of the letters in logical px (default the theme's `lg`).
    pub fn font_size(mut self, px: f32) -> Self {
        self.font_size = Some(px.max(8.0));
        self
    }

    /// The weight of the letters (default semibold).
    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight.clamp(100, 900));
        self
    }

    /// The colour of the letters, from a tone (default the strongest text colour).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// How strong the letters are between passes, from 0 to 1 (default `0.45`).
    pub fn rest(mut self, opacity: f32) -> Self {
        self.rest = opacity.clamp(0.0, 1.0);
        self
    }

    /// Whether it plays (default `true`).
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Builds the line.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = self.font_size.unwrap_or(t.text.lg.size);
        let light = self
            .tone
            .map_or(t.colors.text_strong, |tone| tone_ink(t, tone));
        let line = weft::text(self.text.clone())
            .font_size(size)
            .weight(self.weight.unwrap_or(t.text.weight.semibold))
            .color(light);
        let line = if self.playing && !cx.reduced_motion() {
            sheen(line, self.rest, self.band * size * 0.8, self.period)
        } else {
            line
        };
        row()
            .key(self.key)
            .role(Role::Text)
            .label(self.text)
            .child(line)
    }
}
