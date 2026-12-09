//! [`TypeFx`]: a typewriter that types, holds and deletes words in turn.

use weft::motion::{Motion, Transition};
use weft::{Align, Cx, El, Family, Key, Repeat, Role, el, text};

use super::clock::{ClockGet, FxClock, drive, letter_row};
use crate::choice::Tone;
use crate::look::{quick, tone_color, tone_ink};

/// How a [`TypeFx`] puts letters down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TypeMode {
    /// A letter at a time behind a caret, deleted the same way.
    #[default]
    Type,
    /// Each letter fades in where it lands and fades out as it goes (Once UI's former
    /// `FadingLettersFx`).
    Fade,
}

/// The speeds of a [`TypeFx`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TypeTiming {
    /// Letters typed a second.
    pub type_rate: f32,
    /// Letters deleted a second.
    pub delete_rate: f32,
    /// Seconds a typed word stays before it is deleted.
    pub hold: f32,
}

/// What a typewriter shows at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TypeFrame {
    /// The word being typed or deleted.
    pub word: usize,
    /// How many of its letters show.
    pub chars: usize,
    /// It is being deleted.
    pub deleting: bool,
}

impl TypeTiming {
    fn typing(&self, len: usize) -> f32 {
        len as f32 / self.type_rate.max(0.1)
    }

    fn deleting(&self, len: usize) -> f32 {
        len as f32 / self.delete_rate.max(0.1)
    }

    /// Seconds a word takes: typed, held, deleted.
    fn word(&self, len: usize) -> f32 {
        self.typing(len) + self.hold + self.deleting(len)
    }

    /// Seconds the whole run takes; without `looping` the last word is typed and stays.
    pub fn total(&self, lens: &[usize], looping: bool) -> f32 {
        let Some((&last, rest)) = lens.split_last() else {
            return 0.0;
        };
        let head: f32 = rest.iter().map(|&n| self.word(n)).sum();
        if looping {
            head + self.word(last)
        } else {
            head + self.typing(last)
        }
    }

    /// What shows `t` seconds in, for words `lens` letters long.
    pub fn frame(&self, lens: &[usize], t: f32, looping: bool) -> TypeFrame {
        let end = TypeFrame {
            word: lens.len().saturating_sub(1),
            chars: lens.last().copied().unwrap_or(0),
            deleting: false,
        };
        let total = self.total(lens, looping);
        if lens.is_empty() || total <= 0.0 {
            return end;
        }
        let mut t = t.max(0.0);
        if looping {
            t %= total;
        } else if t >= total {
            return end;
        }
        for (word, &len) in lens.iter().enumerate() {
            let typing = self.typing(len);
            if t < typing {
                let chars = ((t * self.type_rate).floor() as usize).min(len);
                return TypeFrame {
                    word,
                    chars,
                    deleting: false,
                };
            }
            t -= typing;
            if t < self.hold {
                return TypeFrame {
                    word,
                    chars: len,
                    deleting: false,
                };
            }
            t -= self.hold;
            let deleting = self.deleting(len);
            if t < deleting {
                let gone = ((t * self.delete_rate).floor() as usize).min(len);
                return TypeFrame {
                    word,
                    chars: len - gone,
                    deleting: true,
                };
            }
            t -= deleting;
        }
        end
    }
}

/// A typewriter (Once UI's `TypeFx`): it types each word a letter at a time, holds it, deletes
/// it and types the next, round and round unless `looping(false)` leaves the last word typed.
/// What is typed is one text, and the caret glides after it, lit while it types and blinking
/// while the word is held. [`TypeMode::Fade`] fades each letter in where it lands instead of
/// showing a caret. It runs on a bound [`FxClock`], starts by itself on its first
/// frame, and its view runs only as often as a letter can come or go.
///
/// Assistive tools read the whole word being typed, never half of it. Under reduced motion, or
/// unbound, it shows the first word (the last when it does not loop) whole and still; once a
/// run that does not loop is over, nothing wakes the window.
pub struct TypeFx<S> {
    key: Key,
    words: Vec<String>,
    mode: TypeMode,
    timing: TypeTiming,
    looping: bool,
    caret: bool,
    font_size: Option<f32>,
    weight: Option<u16>,
    mono: bool,
    tone: Option<Tone>,
    clock: FxClock,
    get: Option<ClockGet<S>>,
}

impl<S: 'static> TypeFx<S> {
    /// Types `words` in turn.
    pub fn new(key: impl Into<Key>, words: impl IntoIterator<Item = impl Into<String>>) -> Self {
        TypeFx {
            key: key.into(),
            words: words.into_iter().map(Into::into).collect(),
            mode: TypeMode::Type,
            timing: TypeTiming {
                type_rate: 18.0,
                delete_rate: 36.0,
                hold: 1.6,
            },
            looping: true,
            caret: true,
            font_size: None,
            weight: None,
            mono: false,
            tone: None,
            clock: FxClock::new(),
            get: None,
        }
    }

    /// How letters are put down (default [`TypeMode::Type`]).
    pub fn mode(mut self, mode: TypeMode) -> Self {
        self.mode = mode;
        self
    }

    /// Letters typed a second (default `18`).
    pub fn speed(mut self, letters_per_second: f32) -> Self {
        self.timing.type_rate = letters_per_second.max(0.5);
        self
    }

    /// Letters deleted a second (default `36`).
    pub fn delete_speed(mut self, letters_per_second: f32) -> Self {
        self.timing.delete_rate = letters_per_second.max(0.5);
        self
    }

    /// Seconds a typed word stays before it is deleted (default `1.6`).
    pub fn hold(mut self, seconds: f32) -> Self {
        self.timing.hold = seconds.max(0.0);
        self
    }

    /// Goes round the words for ever (`true`, the default), or types them once and leaves the
    /// last one.
    pub fn looping(mut self, on: bool) -> Self {
        self.looping = on;
        self
    }

    /// Shows a blinking caret while it types (default `true`; [`TypeMode::Type`] only).
    pub fn caret(mut self, on: bool) -> Self {
        self.caret = on;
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

    /// Uses the theme's monospace face.
    pub fn mono(mut self) -> Self {
        self.mono = true;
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

    /// Builds the typewriter.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let sz = self.font_size.unwrap_or(t.text.lg.size);
        let weight = self.weight.unwrap_or(t.text.weight.semibold);
        let color = self
            .tone
            .map_or(t.colors.text_strong, |tone| tone_ink(t, tone));
        let accent = self
            .tone
            .map_or(t.colors.accent, |tone| tone_color(t, tone));
        let lens: Vec<usize> = self.words.iter().map(|w| w.chars().count()).collect();
        let live = self.get.is_some() && !cx.reduced_motion();
        let frame = if live {
            self.timing.frame(&lens, self.clock.elapsed(), self.looping)
        } else {
            let word = if self.looping {
                0
            } else {
                lens.len().saturating_sub(1)
            };
            TypeFrame {
                word,
                chars: lens.get(word).copied().unwrap_or(0),
                deleting: false,
            }
        };
        let word = self.words.get(frame.word).map_or("", String::as_str);
        let k = self.key.as_str().to_owned();
        let mono = self.mono;
        let letter = |s: String| {
            let e = text(s).font_size(sz).weight(weight).color(color);
            if mono { e.family(Family::Mono) } else { e }
        };
        // The line runs the way the word reads, so the caret follows its last letter.
        let mut line = letter_row(word)
            .key(self.key.clone())
            .role(Role::Text)
            .label(word.to_string())
            .align(Align::Center)
            .h((sz * 1.3).round());
        let typed: String = word.chars().take(frame.chars).collect();
        match self.mode {
            // What is typed is one text, shaped whole; the caret moves after it.
            TypeMode::Type => {
                if !typed.is_empty() {
                    line = line.child(letter(typed));
                }
            }
            // Each letter fades in where it lands and fades out as it goes.
            TypeMode::Fade => {
                let space = (sz * if mono { 0.6 } else { 0.28 }).round();
                for (i, ch) in typed.chars().enumerate() {
                    let id = format!("{k}:{}:{i}", frame.word);
                    line = line.child(if ch.is_whitespace() {
                        el().key(id).w(space)
                    } else {
                        el().key(id)
                            .enter(Transition::fade(Motion::ease(0.45)).offset(0.0, sz * 0.15))
                            .exit(Transition::fade(Motion::ease(0.25)))
                            .child(letter(ch.to_string()))
                    });
                }
            }
        }
        if self.mode == TypeMode::Type && self.caret && live && self.clock.is_running() {
            let bar = el()
                .w(2.0)
                .h((sz * 1.1).round())
                .margin_start(2.0)
                .radius(1.0)
                .fill(accent);
            let held = !frame.deleting && lens.get(frame.word) == Some(&frame.chars);
            line = line.child(if held {
                // Held, it blinks on the renderer's clock; the view does not run for it.
                bar.key(format!("{k}:caret-held-{}", frame.word)).enter(
                    Transition::new(Motion::ease_in_out(0.5).repeat(Repeat::Forever, true))
                        .opacity(0.0),
                )
            } else {
                // Typing or deleting, it stays lit and glides after the last letter.
                bar.key(format!("{k}:caret")).animate(quick(t))
            });
        }
        let end = (!self.looping).then(|| self.timing.total(&lens, false));
        // The view runs as often as a letter can come or go, not every frame.
        let step = 1.0 / self.timing.type_rate.max(self.timing.delete_rate);
        drive(line, cx, &self.clock, self.get, end, true, step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: TypeTiming = TypeTiming {
        type_rate: 10.0,
        delete_rate: 20.0,
        hold: 1.0,
    };

    #[test]
    fn a_word_is_typed_held_and_deleted_at_its_rates() {
        let lens = [5, 3];
        let at = |t: f32| T.frame(&lens, t, true);
        assert_eq!(at(0.0).chars, 0);
        assert_eq!(at(0.25).chars, 2);
        assert_eq!(at(0.45).chars, 4);
        // Typed in 0.5 s, held for 1 s.
        let held = at(1.2);
        assert_eq!((held.word, held.chars, held.deleting), (0, 5, false));
        // Deleted at 20 a second: 2 gone 0.125 s in.
        let del = at(1.625);
        assert_eq!((del.word, del.chars, del.deleting), (0, 3, true));
        // The second word starts after 0.5 + 1 + 0.25 s.
        let next = at(1.75 + 0.25);
        assert_eq!((next.word, next.chars), (1, 2));
    }

    #[test]
    fn a_loop_goes_round_and_a_single_run_keeps_the_last_word() {
        let lens = [5, 3];
        let cycle = T.total(&lens, true);
        assert!((cycle - (1.75 + 0.3 + 1.0 + 0.15)).abs() < 1e-5);
        assert_eq!(T.frame(&lens, cycle + 0.25, true).chars, 2);
        assert_eq!(T.frame(&lens, cycle + 0.25, true).word, 0);
        let once = T.total(&lens, false);
        assert!((once - (1.75 + 0.3)).abs() < 1e-5);
        let end = T.frame(&lens, once + 10.0, false);
        assert_eq!((end.word, end.chars, end.deleting), (1, 3, false));
    }

    #[test]
    fn no_words_show_nothing() {
        let f = T.frame(&[], 3.0, true);
        assert_eq!((f.word, f.chars), (0, 0));
        assert_eq!(T.total(&[], true), 0.0);
    }
}
