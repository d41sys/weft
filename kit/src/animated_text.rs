//! Expressive text-reveal primitives: [`AnimatedText`] with [`TextEffect::BlurIn`],
//! [`TextEffect::WordSplit`], [`TextEffect::Typewriter`], and [`TextEffect::Scramble`].
//!
//! Strictly `0 Hz` idle once settled (zero unconditional background timers or `cx.phase` loops)
//! and fully compliant with `reduced_motion` (no spatial sliding, scaling, or cipher flicker).

use weft::motion::{Motion, Transition};
use weft::{Align, Cx, El, Family, Key, Role, col, el, rich, row, span, text, wrap_row};

use crate::choice::Tone;
use crate::look::{quick, snappy, tone_color, tone_ink};

/// Reveal animation style for [`AnimatedText`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextEffect {
    /// Soft focus-in reveal: words fade and scale cleanly into focus with subtle upward lift.
    #[default]
    BlurIn,
    /// Staggered word-split reveal: each word glides upward out of a clipped baseline mask.
    WordSplit,
    /// Deterministic character-by-character typewriter reveal with an optional trailing caret.
    Typewriter,
    /// Deterministic cipher-decode scramble that resolves characters left-to-right into plaintext.
    Scramble,
}

const SCRAMBLE_GLYPHS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789#@%&*+=-/";

/// Returns the UTF-8 prefix of `input` revealed at `progress` (`0.0..=1.0`).
///
/// Non-finite values default to `1.0` (fully revealed).
pub fn typewriter_slice(input: &str, progress: f32) -> &str {
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    if p <= 0.0 || input.is_empty() {
        return "";
    }
    if p >= 1.0 {
        return input;
    }
    let total = input.chars().count();
    let keep = ((total as f32) * p).round() as usize;
    if keep >= total {
        return input;
    }
    match input.char_indices().nth(keep) {
        Some((byte_idx, _)) => &input[..byte_idx],
        None => input,
    }
}

/// Deterministically scrambles the unresolved suffix of `input` for `progress` (`0.0..=1.0`).
///
/// Characters in the resolved prefix match `input` verbatim; whitespace is always preserved so
/// line wrapping and width stay stable. Returns `input` unchanged when `progress >= 1.0` or
/// non-finite.
pub fn scramble_text(input: &str, progress: f32, seed: u64) -> String {
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    if p >= 1.0 || input.is_empty() {
        return input.to_string();
    }
    let total = input.chars().count();
    let locked = ((total as f32) * p).floor().max(0.0) as usize;
    let frame_bucket = (p * 24.0).floor() as u64;
    let mut out = String::with_capacity(input.len());
    for (idx, ch) in input.chars().enumerate() {
        if idx < locked || ch.is_whitespace() {
            out.push(ch);
        } else {
            let mut h = seed
                .wrapping_add((idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                .wrapping_add(frame_bucket.wrapping_mul(0xBF58_476D_1CE4_E5B9));
            h ^= h >> 30;
            h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            h ^= h >> 27;
            h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
            h ^= h >> 31;
            let glyph = SCRAMBLE_GLYPHS[(h as usize) % SCRAMBLE_GLYPHS.len()] as char;
            out.push(glyph);
        }
    }
    out
}

/// Reusable animated text reveal primitive supporting [`TextEffect::BlurIn`],
/// [`TextEffect::WordSplit`], [`TextEffect::Typewriter`], and [`TextEffect::Scramble`].
///
/// Uses one-shot transitions and deterministic `progress` (`0.0..=1.0`) so settled frames run
/// strictly at `0 Hz` idle. Respects `cx.reduced_motion()` by suppressing spatial movement and
/// cipher flicker while keeping full AccessKit text semantics (`Role::Text`).
pub struct AnimatedText {
    key: Key,
    text: String,
    effect: TextEffect,
    progress: f32,
    trigger: u64,
    font_size: Option<f32>,
    weight: Option<u16>,
    mono: bool,
    tone: Option<Tone>,
    show_caret: bool,
    seed: u64,
}

impl AnimatedText {
    /// Creates an animated text display for `content`.
    pub fn new(key: impl Into<Key>, content: impl Into<String>) -> AnimatedText {
        AnimatedText {
            key: key.into(),
            text: content.into(),
            effect: TextEffect::BlurIn,
            progress: 1.0,
            trigger: 0,
            font_size: None,
            weight: None,
            mono: false,
            tone: None,
            show_caret: true,
            seed: 0x5745_4654,
        }
    }

    /// Chooses the reveal effect (default [`TextEffect::BlurIn`]).
    pub fn effect(mut self, effect: TextEffect) -> Self {
        self.effect = effect;
        self
    }

    /// Sets deterministic reveal progress in `0.0..=1.0` (default `1.0`, fully settled).
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    /// Increments or sets the replay generation key to re-trigger one-shot entrance transitions.
    pub fn trigger(mut self, generation: u64) -> Self {
        self.trigger = generation;
        self
    }

    /// Overrides the font size in logical px (defaults to `theme.text.lg.size`).
    pub fn font_size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.font_size = Some(px.clamp(10.0, 72.0));
        }
        self
    }

    /// Renders text in semibold weight.
    pub fn bold(mut self) -> Self {
        self.weight = Some(600);
        self
    }

    /// Sets an explicit font weight (`100..=900`).
    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight.clamp(100, 900));
        self
    }

    /// Uses the theme's monospace font family.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    /// Tints the revealed text with a semantic [`Tone`].
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Controls whether [`TextEffect::Typewriter`] shows a trailing caret while `progress < 1.0`.
    pub fn show_caret(mut self, on: bool) -> Self {
        self.show_caret = on;
        self
    }

    /// Sets the deterministic seed used by [`TextEffect::Scramble`].
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Builds the animated text element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let sz = self.font_size.unwrap_or(t.text.lg.size);
        let weight = self.weight.unwrap_or(t.text.weight.semibold);
        let color = self.tone.map_or(c.text_strong, |tone| tone_ink(t, tone));
        let accent = self.tone.map_or(c.accent, |tone| tone_color(t, tone));
        let p = self.progress;
        let reduced = cx.reduced_motion();
        let use_mono = self.mono || self.effect == TextEffect::Scramble;
        let apply_family = |el: El<S>| -> El<S> {
            if use_mono {
                el.family(Family::Mono)
            } else {
                el
            }
        };

        if self.text.is_empty() {
            return el().key(self.key).role(Role::Text).label("");
        }

        // Reduced motion: never slide, scale, or flash cipher noise.
        if reduced {
            let shown = match self.effect {
                TextEffect::BlurIn | TextEffect::WordSplit => self.text.clone(),
                TextEffect::Typewriter | TextEffect::Scramble => {
                    typewriter_slice(&self.text, p).to_string()
                }
            };
            let op = match self.effect {
                TextEffect::BlurIn | TextEffect::WordSplit if p < 1.0 => p.max(0.25),
                _ => 1.0,
            };
            return col()
                .key(self.key)
                .role(Role::Text)
                .label(self.text)
                .child(apply_family(
                    text(shown)
                        .font_size(sz)
                        .weight(weight)
                        .color(color)
                        .opacity(op),
                ));
        }

        let k = self.key.as_str().to_owned();
        let trig = self.trigger;

        match self.effect {
            TextEffect::BlurIn => {
                let words: Vec<&str> = self.text.split_whitespace().collect();
                let n = words.len().max(1);
                let mut flow = wrap_row()
                    .key(self.key)
                    .role(Role::Text)
                    .label(self.text.clone())
                    .gap((sz * 0.28).round());
                for (i, word) in words.into_iter().enumerate() {
                    let word_p = if p >= 1.0 {
                        1.0
                    } else {
                        ((p * (n as f32 + 1.4)) - (i as f32) * 0.55).clamp(0.0, 1.0)
                    };
                    let dur = (t.motion.normal + (i.min(10) as f32) * 0.035).min(0.60);
                    let enter = Transition::fade(Motion::ease(dur))
                        .scale(0.94)
                        .offset(0.0, 4.0);
                    let scale = 0.94 + 0.06 * word_p;
                    let dy = (1.0 - word_p) * 4.0;
                    flow = flow.child(
                        el().key(format!("{k}:blur:{trig}:{i}"))
                            .enter(enter)
                            .opacity(word_p)
                            .scale(scale)
                            .translate(0.0, dy)
                            .animate(quick(t))
                            .child(apply_family(
                                text(word.to_string())
                                    .font_size(sz)
                                    .weight(weight)
                                    .color(color),
                            )),
                    );
                }
                flow
            }
            TextEffect::WordSplit => {
                let words: Vec<&str> = self.text.split_whitespace().collect();
                let n = words.len().max(1);
                let lift = (sz * 0.72).round();
                let mut flow = wrap_row()
                    .key(self.key)
                    .role(Role::Text)
                    .label(self.text.clone())
                    .gap((sz * 0.28).round());
                for (i, word) in words.into_iter().enumerate() {
                    let word_p = if p >= 1.0 {
                        1.0
                    } else {
                        ((p * (n as f32 + 1.2)) - (i as f32) * 0.65).clamp(0.0, 1.0)
                    };
                    let dur = (0.22 + (i.min(10) as f32) * 0.03).min(0.54);
                    let enter =
                        Transition::fade(Motion::spring_bouncy(dur, 0.06)).offset(0.0, lift);
                    let dy = (1.0 - word_p) * lift;
                    let inner = el()
                        .key(format!("{k}:word:{trig}:{i}"))
                        .enter(enter)
                        .opacity(word_p)
                        .translate(0.0, dy)
                        .animate(snappy(t))
                        .child(apply_family(
                            text(word.to_string())
                                .font_size(sz)
                                .weight(weight)
                                .color(color),
                        ));
                    flow = flow.child(el().clip().child(inner));
                }
                flow
            }
            TextEffect::Typewriter => {
                let visible = typewriter_slice(&self.text, p).to_string();
                let mut r = row()
                    .key(self.key)
                    .role(Role::Text)
                    .label(self.text.clone())
                    .align(Align::Center)
                    .gap(2.0)
                    .child(apply_family(
                        text(visible).font_size(sz).weight(weight).color(color),
                    ));
                if self.show_caret && p < 1.0 {
                    r = r.child(
                        el().key(format!("{k}:caret"))
                            .w(2.0)
                            .h((sz * 1.15).round())
                            .shrink(0.0)
                            .radius(1.0)
                            .fill(accent)
                            .animate(quick(t)),
                    );
                }
                r
            }
            TextEffect::Scramble => {
                let scrambled = scramble_text(&self.text, p, self.seed);
                let total = self.text.chars().count();
                let locked = if p >= 1.0 {
                    total
                } else {
                    ((total as f32) * p).floor().max(0.0) as usize
                };
                let split_byte = scrambled
                    .char_indices()
                    .nth(locked)
                    .map_or(scrambled.len(), |(b, _)| b);
                let (resolved, cipher) = scrambled.split_at(split_byte);
                let cipher_color = self
                    .tone
                    .map_or(c.text_muted, |tone| tone_color(t, tone).with_alpha(0.75));
                let body = if cipher.is_empty() {
                    apply_family(
                        text(resolved.to_string())
                            .font_size(sz)
                            .weight(weight)
                            .color(color),
                    )
                } else {
                    apply_family(
                        rich([
                            span(resolved.to_string()).weight(weight).color(color),
                            span(cipher.to_string()).weight(weight).color(cipher_color),
                        ])
                        .font_size(sz),
                    )
                };
                col()
                    .key(self.key)
                    .role(Role::Text)
                    .label(self.text)
                    .child(body)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typewriter_slice_respects_utf8_and_bounds() {
        assert_eq!(typewriter_slice("Weft ✨ UI", 0.0), "");
        assert_eq!(typewriter_slice("Weft ✨ UI", 1.0), "Weft ✨ UI");
        assert_eq!(typewriter_slice("Weft ✨ UI", f32::NAN), "Weft ✨ UI");
        let mid = typewriter_slice("Weft ✨ UI", 0.5);
        assert!(mid.len() < "Weft ✨ UI".len());
        assert!("Weft ✨ UI".starts_with(mid));
    }

    #[test]
    fn scramble_text_is_deterministic_preserves_whitespace_and_resolves() {
        let src = "Zero idle wakeups";
        let a = scramble_text(src, 0.4, 42);
        let b = scramble_text(src, 0.4, 42);
        assert_eq!(a, b);
        assert_eq!(a.chars().count(), src.chars().count());
        for (sc, oc) in a.chars().zip(src.chars()) {
            if oc.is_whitespace() {
                assert_eq!(sc, oc);
            }
        }
        assert!(a.starts_with("Zero i"));
        assert_eq!(scramble_text(src, 1.0, 42), src);
        assert_eq!(scramble_text(src, f32::NAN, 42), src);
    }
}
