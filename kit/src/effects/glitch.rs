//! [`GlitchFx`]: content that breaks up in short bursts of digital noise.

use weft::{BlendMode, Color, Cx, El, Key, Role, el, text};

use super::clock::{fill_parent, rand_in, rand01};
use crate::choice::Tone;
use crate::look::tone_ink;

/// Seconds a frame of a burst holds: the noise jumps at 30 a second.
const GLITCH_FRAME: f32 = 1.0 / 30.0;

/// Whether the glitch is in a burst at coarse step `step`, where a burst lasts one step and
/// comes every `every` steps.
pub fn glitch_burst(step: u64, every: u64) -> bool {
    step.is_multiple_of(every.max(1))
}

/// One frame of a burst: how far the content is thrown sideways, and the bands of noise
/// across it (`(top, height)` as shares of the box, and how far each is thrown).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GlitchFrame {
    pub shift: f32,
    pub split: f32,
    pub bands: Vec<(f32, f32, f32)>,
}

/// The frame of a burst for noise `seed`, `intensity` 1 for the default strength.
pub(crate) fn glitch_frame(seed: u64, intensity: f32) -> GlitchFrame {
    let k = intensity.clamp(0.0, 3.0);
    let n = 1 + (rand01(seed, 0, 1) * 3.0) as u64;
    GlitchFrame {
        shift: rand_in(seed, 0, 2, -4.0, 4.0) * k,
        split: rand_in(seed, 0, 3, 1.0, 4.0) * k,
        bands: (0..n)
            .map(|i| {
                (
                    rand01(seed, i, 4),
                    rand_in(seed, i, 5, 0.03, 0.14),
                    rand_in(seed, i, 6, -14.0, 14.0) * k,
                )
            })
            .collect(),
    }
}

/// What a [`GlitchFx`] breaks up.
enum Body<S> {
    Content(Box<El<S>>),
    Text {
        line: String,
        size: Option<f32>,
        tone: Option<Tone>,
    },
}

/// Content that breaks up now and again (Once UI's `GlitchFx`): for a moment it jumps sideways,
/// bands of it tear and shift, and [`GlitchFx::text`] splits into red and cyan ghosts. Between
/// bursts it is still: the view runs a few times a second to find the next burst, and every frame
/// only during one. Set `playing(false)` when it is out of view and the window sleeps.
///
/// Under reduced motion it never glitches.
pub struct GlitchFx<S> {
    key: Key,
    body: Body<S>,
    every: f32,
    burst: f32,
    intensity: f32,
    playing: bool,
}

impl<S: 'static> GlitchFx<S> {
    /// Glitches `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> GlitchFx<S> {
        GlitchFx::of(key.into(), Body::Content(Box::new(content)))
    }

    /// Glitches a line of text, with colour ghosts.
    pub fn text(key: impl Into<Key>, line: impl Into<String>) -> GlitchFx<S> {
        GlitchFx::of(
            key.into(),
            Body::Text {
                line: line.into(),
                size: None,
                tone: None,
            },
        )
    }

    fn of(key: Key, body: Body<S>) -> GlitchFx<S> {
        GlitchFx {
            key,
            body,
            every: 2.4,
            burst: 0.3,
            intensity: 1.0,
            playing: true,
        }
    }

    /// Seconds from one burst to the next (default `2.4`).
    pub fn interval(mut self, seconds: f32) -> Self {
        self.every = seconds.clamp(0.3, 60.0);
        self
    }

    /// Seconds a burst lasts (default `0.3`).
    pub fn burst(mut self, seconds: f32) -> Self {
        self.burst = seconds.clamp(0.05, 2.0);
        self
    }

    /// How hard it breaks up, 1 by default (`0.0..=3.0`).
    pub fn intensity(mut self, v: f32) -> Self {
        self.intensity = v.clamp(0.0, 3.0);
        self
    }

    /// The size of the line of [`GlitchFx::text`] in logical px (default the theme's `xl`).
    pub fn font_size(mut self, px: f32) -> Self {
        if let Body::Text { size, .. } = &mut self.body {
            *size = Some(px.max(8.0));
        }
        self
    }

    /// Colours the line of [`GlitchFx::text`] with a tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        if let Body::Text { tone: t, .. } = &mut self.body {
            *t = Some(tone);
        }
        self
    }

    /// Whether it plays (default `true`).
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Builds the content.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let k = self.key.as_str().to_owned();
        let frame = if self.playing && !cx.reduced_motion() {
            let every = (self.every / self.burst).round().max(2.0) as u64;
            let step = cx.phased(self.burst);
            // The frame inside a burst is asked only during one.
            glitch_burst(step, every).then(|| glitch_frame(cx.phased(GLITCH_FRAME), self.intensity))
        } else {
            None
        };
        let shift = frame.as_ref().map_or(0.0, |f| f.shift);

        let mut out = el().key(self.key).phased(self.burst);
        match self.body {
            Body::Content(content) => {
                out = out.child(
                    el().translate(shift, 0.0)
                        .phased(GLITCH_FRAME)
                        .child(*content),
                );
            }
            Body::Text { line, size, tone } => {
                let sz = size.unwrap_or(t.text.xl.size);
                let color = tone.map_or(t.colors.text_strong, |tone| tone_ink(t, tone));
                let glyphs = |c: Color| {
                    text(line.clone())
                        .font_size(sz)
                        .weight(t.text.weight.bold)
                        .color(c)
                };
                out = out.role(Role::Text).label(line.clone());
                if let Some(f) = &frame {
                    for (dx, ghost) in [
                        (-f.split, Color::rgba8(255, 48, 96, 200)),
                        (f.split, Color::rgba8(48, 220, 255, 200)),
                    ] {
                        out = out.child(
                            el().absolute()
                                .left(0.0)
                                .top(0.0)
                                .translate(shift + dx, 0.0)
                                .blend(BlendMode::Screen)
                                .child(glyphs(ghost)),
                        );
                    }
                }
                out = out.child(
                    el().translate(shift, 0.0)
                        .phased(GLITCH_FRAME)
                        .child(glyphs(color)),
                );
            }
        }
        if let Some(f) = frame {
            let noise = t.colors.accent;
            for (i, (top, h, dx)) in f.bands.into_iter().enumerate() {
                out = out.child(
                    fill_parent().key(format!("{k}:band-{i}")).clip().child(
                        fill_parent()
                            .translate(dx, 0.0)
                            .blend(BlendMode::Screen)
                            .linear_gradient(
                                180.0,
                                [
                                    (top, Color::TRANSPARENT),
                                    (top, noise.with_alpha(0.35)),
                                    ((top + h).min(1.0), noise.with_alpha(0.35)),
                                    ((top + h).min(1.0), Color::TRANSPARENT),
                                ],
                            ),
                    ),
                );
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bursts_come_once_every_so_many_steps() {
        let bursts: Vec<u64> = (0..20).filter(|&s| glitch_burst(s, 8)).collect();
        assert_eq!(bursts, vec![0, 8, 16]);
        assert!(glitch_burst(5, 0), "an interval of nothing is every step");
    }

    #[test]
    fn a_frame_is_the_same_for_its_seed_and_bounded_by_its_intensity() {
        let a = glitch_frame(11, 1.0);
        assert_eq!(a, glitch_frame(11, 1.0));
        assert!((1..=3).contains(&a.bands.len()));
        assert!(a.shift.abs() <= 4.0);
        for (top, h, dx) in &a.bands {
            assert!((0.0..1.0).contains(top) && *h > 0.0 && dx.abs() <= 14.0);
        }
        let still = glitch_frame(11, 0.0);
        assert_eq!(still.shift, 0.0);
        assert!(still.bands.iter().all(|b| b.2 == 0.0));
    }
}
