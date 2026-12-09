//! [`LetterFx`]: random characters that settle, left to right, into the text.

use weft::motion::{Motion, Transition};
use weft::{Cx, El, Family, Key, Role, col, el, text};

use super::clock::{ClockGet, FRAME, FxClock, drive, letter_row, mix, word_flow};
use crate::choice::Tone;
use crate::look::{quick, tone_color, tone_ink};

/// The characters the unsettled letters are drawn from by default.
pub const LETTER_CHARSET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789#@%&*+=-/";

/// Seconds a cycling letter shows one character before the next.
const CYCLE: f32 = 0.05;

/// Seconds a freshly settled letter takes to cool from the accent to the colour of the text.
const SETTLE: f32 = 0.35;

/// What starts a [`LetterFx`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LetterTrigger {
    /// On its first frame.
    #[default]
    Instant,
    /// When the pointer comes onto it (again, once the last run is over).
    Hover,
    /// When the app starts the clock.
    Custom,
}

/// How fast a [`LetterFx`] settles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LetterSpeed {
    /// About 30 ms a letter.
    Fast,
    /// About 50 ms a letter.
    #[default]
    Medium,
    /// About 90 ms a letter.
    Slow,
}

impl LetterSpeed {
    fn per_letter(self) -> f32 {
        match self {
            LetterSpeed::Fast => 0.03,
            LetterSpeed::Medium => 0.05,
            LetterSpeed::Slow => 0.09,
        }
    }
}

/// `input` with the letters after the settled share of `progress` (`0.0..=1.0`) swapped for
/// characters from `charset`, which change with `tick` and are the same for the same `seed`.
/// Whitespace stays, so the text wraps and measures the same; a progress of 1 or one that is
/// not a number gives `input`.
pub fn letter_scramble(input: &str, progress: f32, tick: u64, charset: &str, seed: u64) -> String {
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let glyphs: Vec<char> = charset.chars().collect();
    if p >= 1.0 || input.is_empty() || glyphs.is_empty() {
        return input.to_string();
    }
    let settled = settled_count(input.chars().count(), p);
    input
        .chars()
        .enumerate()
        .map(|(i, ch)| {
            if i < settled || ch.is_whitespace() {
                ch
            } else {
                let h = mix(seed
                    .wrapping_add((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                    .wrapping_add(tick.wrapping_mul(0xBF58_476D_1CE4_E5B9)));
                glyphs[(h % glyphs.len() as u64) as usize]
            }
        })
        .collect()
}

/// How many of `total` letters have settled at `progress`.
fn settled_count(total: usize, progress: f32) -> usize {
    ((total as f32) * progress).floor().max(0.0) as usize
}

/// Text that cycles through random characters before each letter settles into place, in the
/// order the text reads (Once UI's `LetterFx`): each letter eases into place lit in the accent
/// and cools to the colour of the text, and the next to settle is the brightest of the noise.
/// It starts on its first frame, when the pointer comes onto it, or when the app starts its
/// bound [`FxClock`] ([`LetterTrigger`]).
///
/// Assistive tools read the text, never the noise. Under reduced motion, unbound, waiting for
/// its trigger and once it has settled, it is one text that wraps; then nothing wakes the
/// window.
pub struct LetterFx<S> {
    key: Key,
    text: String,
    trigger: LetterTrigger,
    speed: LetterSpeed,
    charset: String,
    seed: u64,
    font_size: Option<f32>,
    weight: Option<u16>,
    mono: bool,
    tone: Option<Tone>,
    clock: FxClock,
    get: Option<ClockGet<S>>,
}

impl<S: 'static> LetterFx<S> {
    /// Settles into `content`.
    pub fn new(key: impl Into<Key>, content: impl Into<String>) -> LetterFx<S> {
        LetterFx {
            key: key.into(),
            text: content.into(),
            trigger: LetterTrigger::Instant,
            speed: LetterSpeed::Medium,
            charset: LETTER_CHARSET.to_string(),
            seed: 0x5745_4654,
            font_size: None,
            weight: None,
            mono: true,
            tone: None,
            clock: FxClock::new(),
            get: None,
        }
    }

    /// What starts it (default [`LetterTrigger::Instant`]).
    pub fn trigger(mut self, trigger: LetterTrigger) -> Self {
        self.trigger = trigger;
        self
    }

    /// How fast it settles (default [`LetterSpeed::Medium`]).
    pub fn speed(mut self, speed: LetterSpeed) -> Self {
        self.speed = speed;
        self
    }

    /// The characters the noise is drawn from (default [`LETTER_CHARSET`]).
    pub fn charset(mut self, charset: impl Into<String>) -> Self {
        self.charset = charset.into();
        self
    }

    /// Picks other noise.
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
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

    /// Uses the monospace face so the line keeps its width while it cycles (`true`, the
    /// default), or the text face.
    pub fn mono(mut self, on: bool) -> Self {
        self.mono = on;
        self
    }

    /// Colours the letters with a tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Runs on the clock `get` finds in the state.
    pub fn bind(mut self, clock: &FxClock, get: ClockGet<S>) -> Self {
        self.clock = *clock;
        self.get = Some(get);
        self
    }

    fn duration(&self) -> f32 {
        self.text.chars().count() as f32 * self.speed.per_letter() + 0.2
    }

    /// Builds the text.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let sz = self.font_size.unwrap_or(t.text.lg.size);
        let weight = self.weight.unwrap_or(t.text.weight.semibold);
        let color = self.tone.map_or(c.text_strong, |tone| tone_ink(t, tone));
        let lit = self.tone.map_or(c.accent, |tone| tone_color(t, tone));
        let noise = self.tone.map_or(c.text_muted, |_| lit.with_alpha(0.75));
        let duration = self.duration();
        // The clock runs on past the last letter for as long as it takes to ease in and cool,
        // so the settled row is drawn whole before the line becomes one text.
        let end = duration + t.motion.fast + SETTLE;
        let instant = self.trigger == LetterTrigger::Instant;
        let mono = self.mono;
        let face = |e: El<S>| if mono { e.family(Family::Mono) } else { e };
        // Unbound, still, waiting for its trigger or settled: the text as it is, one text that
        // is shaped whole and wraps.
        let rest = self.get.is_none()
            || cx.reduced_motion()
            || (self.clock.is_idle() && !instant)
            || self.clock.is_done();
        let mut out = if rest {
            col()
        } else {
            // A letter to an element while it cycles, the words wrapping in the order the
            // text reads.
            word_flow(&self.text).gap((sz * if mono { 0.6 } else { 0.28 }).round())
        }
        .key(self.key.clone())
        .role(Role::Text)
        .label(self.text.clone());
        if rest {
            out = out.child(face(
                text(self.text.clone())
                    .font_size(sz)
                    .weight(weight)
                    .color(color),
            ));
        } else {
            // Every letter cycles for the first sixth of the run before the first one settles.
            let progress = (self.clock.progress(duration) * 1.2 - 0.2).max(0.0);
            let tick = (self.clock.elapsed() / CYCLE) as u64;
            let shown = letter_scramble(&self.text, progress, tick, &self.charset, self.seed);
            let count = self.text.chars().count();
            let settled = if progress >= 1.0 {
                count
            } else {
                settled_count(count, progress)
            };
            // The letters that settled in about the last tenth of a second are still lit.
            let fresh = (0.12 / self.speed.per_letter()).ceil() as usize;
            let k = self.key.as_str().to_owned();
            let mut word: Option<El<S>> = None;
            for (i, ((at, src), ch)) in self.text.char_indices().zip(shown.chars()).enumerate() {
                if src.is_whitespace() {
                    if let Some(w) = word.take() {
                        out = out.child(w);
                    }
                    continue;
                }
                let glyph = text(ch.to_string()).font_size(sz).weight(weight);
                let piece = if i < settled {
                    // A settled letter eases down into its place, lit, and cools to the
                    // colour of the text: no overshoot.
                    let ink = if i + fresh >= settled && progress < 1.0 {
                        lit
                    } else {
                        color
                    };
                    el().key(format!("{k}:set-{i}"))
                        .enter(Transition::fade(quick(t)).offset(0.0, -sz * 0.18))
                        .child(face(glyph.color(ink).animate(Motion::ease(SETTLE))))
                } else {
                    // The letter about to settle is the brightest of the noise.
                    let ink = if i == settled {
                        lit.with_alpha(0.85)
                    } else {
                        noise
                    };
                    el().key(format!("{k}:noise-{i}"))
                        .opacity(if i == settled { 1.0 } else { 0.7 })
                        .child(face(glyph.color(ink)))
                };
                // The letters of a word run the way the word reads.
                let run = word.take().unwrap_or_else(|| {
                    let tail = &self.text[at..];
                    letter_row(&tail[..tail.find(char::is_whitespace).unwrap_or(tail.len())])
                });
                word = Some(run.child(piece));
            }
            if let Some(w) = word {
                out = out.child(w);
            }
        }
        if self.trigger == LetterTrigger::Hover
            && let Some(get) = self.get
        {
            out = out.on_hover_with(move |s, _, on| {
                let c = get(s);
                if on && !c.is_running() {
                    c.start();
                }
            });
        }
        drive(out, cx, &self.clock, self.get, Some(end), instant, FRAME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scramble_is_deterministic_keeps_whitespace_and_settles_left_to_right() {
        let src = "Zero idle wakeups";
        let a = letter_scramble(src, 0.4, 3, LETTER_CHARSET, 42);
        assert_eq!(a, letter_scramble(src, 0.4, 3, LETTER_CHARSET, 42));
        assert_eq!(a.chars().count(), src.chars().count());
        for (sc, oc) in a.chars().zip(src.chars()) {
            if oc.is_whitespace() {
                assert_eq!(sc, oc);
            }
        }
        assert!(
            a.starts_with("Zero i"),
            "the settled share is the text: {a}"
        );
        assert_eq!(letter_scramble(src, 1.0, 3, LETTER_CHARSET, 42), src);
        assert_eq!(letter_scramble(src, f32::NAN, 3, LETTER_CHARSET, 42), src);
    }

    #[test]
    fn the_noise_changes_with_the_tick_and_comes_from_the_charset() {
        let src = "ABCDEFGHIJ";
        let a = letter_scramble(src, 0.0, 1, "xyz", 9);
        let b = letter_scramble(src, 0.0, 2, "xyz", 9);
        assert!(a.chars().all(|c| "xyz".contains(c)));
        assert_ne!(a, b, "the letters cycle");
        assert_eq!(
            letter_scramble(src, 0.0, 1, "", 9),
            src,
            "no charset, no noise"
        );
    }

    #[test]
    fn utf8_letters_are_counted_as_letters() {
        let src = "héllo ✨ wörld";
        let s = letter_scramble(src, 0.5, 0, LETTER_CHARSET, 1);
        assert_eq!(s.chars().count(), src.chars().count());
        assert!(s.starts_with("héllo "));
    }
}
