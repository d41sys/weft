//! [`ShineFx`]: a band of light that sweeps across a line of text.

use weft::{Color, Cx, El, Key, Role, col, rich, span};

use super::clock::{ambient_phase, ease_in_out};
use crate::choice::Tone;
use crate::look::tone_ink;

/// How lit the letter at `index` of `count` is, `0.0..=1.0`, when the sweep is at `phase`
/// (`0.0..1.0` of a pass) and the band is `band` letters wide. The band starts before the first
/// letter and ends past the last, so every pass begins and ends dark; the share of a pass after
/// `sweep` is a rest.
pub fn shine_light(index: usize, count: usize, phase: f32, band: f32, sweep: f32) -> f32 {
    if count == 0 || !phase.is_finite() {
        return 0.0;
    }
    let sweep = sweep.clamp(0.05, 1.0);
    let p = phase.rem_euclid(1.0) / sweep;
    if p >= 1.0 {
        return 0.0;
    }
    let band = band.max(0.5);
    let center = -band + ease_in_out(p) * (count as f32 + 2.0 * band);
    let d = ((index as f32 + 0.5) - center).abs() / band;
    (1.0 - d).clamp(0.0, 1.0).powf(1.5)
}

/// A line of text with a band of light that sweeps across it now and again (Once UI's
/// `ShineFx`): the letters rest in a muted colour and light up to the full one as it passes.
/// It plays on the ambient clock while `playing` (the default); set it `false` while the line is
/// out of view and the window can sleep.
///
/// Under reduced motion it is still, in the full colour.
pub struct ShineFx {
    key: Key,
    text: String,
    period: f32,
    band: f32,
    font_size: Option<f32>,
    weight: Option<u16>,
    tone: Option<Tone>,
    base: Option<Color>,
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
            base: None,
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

    /// The colour of the light, from a tone (default the strongest text colour).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The colour the letters rest in (default the muted text colour).
    pub fn base(mut self, color: Color) -> Self {
        self.base = Some(color);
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
        let sz = self.font_size.unwrap_or(t.text.lg.size);
        let weight = self.weight.unwrap_or(t.text.weight.semibold);
        let light = self
            .tone
            .map_or(t.colors.text_strong, |tone| tone_ink(t, tone));
        let base = self.base.unwrap_or(t.colors.text_muted);
        let playing = self.playing && !cx.reduced_motion();
        // A pass is five steps: the sweep takes the first three, the rest two. While it rests
        // only the coarse step is asked, so the view runs five times a pass and not each frame.
        let rest = playing.then(|| cx.phased(self.period / 5.0));
        let out = col()
            .key(self.key)
            .role(Role::Text)
            .label(self.text.clone())
            .phased(rest);
        let plain = |color: Color| {
            weft::text(self.text.clone())
                .font_size(sz)
                .weight(weight)
                .color(color)
        };
        let Some(rest) = rest else {
            return out.child(plain(light));
        };
        if rest.step % 5 >= 3 {
            return out.child(plain(base));
        }
        let (phase, frame) = ambient_phase(cx, self.period);
        let count = self.text.chars().count();
        let spans = self.text.chars().enumerate().map(|(i, ch)| {
            let lit = shine_light(i, count, phase, self.band, 0.6);
            span(ch.to_string())
                .weight(weight)
                .color(base.lerp(light, lit))
        });
        out.child(rich(spans.collect::<Vec<_>>()).font_size(sz).phased(frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_sweeps_left_to_right_then_rests() {
        let n = 20;
        let peak = |phase: f32| {
            (0..n)
                .max_by(|&a, &b| {
                    shine_light(a, n, phase, 3.0, 0.6)
                        .total_cmp(&shine_light(b, n, phase, 3.0, 0.6))
                })
                .unwrap()
        };
        assert!(
            peak(0.2) < peak(0.3) && peak(0.3) < peak(0.4),
            "it moves right"
        );
        assert_eq!(shine_light(0, n, 0.0, 3.0, 0.6), 0.0, "a pass begins dark");
        for i in 0..n {
            assert_eq!(shine_light(i, n, 0.8, 3.0, 0.6), 0.0, "the rest is dark");
        }
        assert_eq!(
            shine_light(3, n, 1.3, 3.0, 0.6),
            shine_light(3, n, 0.3, 3.0, 0.6)
        );
    }

    #[test]
    fn light_stays_in_range() {
        for i in 0..10 {
            for k in 0..50 {
                let v = shine_light(i, 10, k as f32 / 50.0, 2.0, 0.7);
                assert!((0.0..=1.0).contains(&v));
            }
        }
        assert_eq!(shine_light(0, 0, 0.3, 2.0, 0.7), 0.0);
    }
}
