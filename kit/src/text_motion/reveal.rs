//! [`TextReveal`]: a line of text that comes in piece by piece.

use std::sync::OnceLock;

use weft::motion::{Motion, Transition};
use weft::{Cx, El, Key, Role, Shader, col, el};

use super::face::{Face, Ink, face_options, letters, words};

/// What a [`TextReveal`] comes in by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextRevealUnit {
    /// A letter at a time; a word still wraps whole.
    Letter,
    /// A word at a time.
    #[default]
    Word,
    /// A line at a time: the lines are those the text has between its newlines.
    Line,
}

/// How each piece of a [`TextReveal`] comes in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextRevealStyle {
    /// Fades in.
    Fade,
    /// Comes into focus out of a blur.
    #[default]
    Blur,
    /// Rises from behind the line below it.
    Rise,
    /// Falls into place with a small bounce.
    Drop,
    /// Turns over to face the reader.
    Flip,
    /// Grows from small.
    Scale,
    /// Slides in from each side in turn.
    Sides,
    /// A bar covers it and then lifts off.
    Redact,
    /// Opens from its middle like a curtain.
    Curtain,
    /// Settles out of a wave.
    Wave,
    /// Soaks in like ink.
    Ink,
}

impl TextRevealStyle {
    /// Every style, for a picker.
    pub const ALL: [TextRevealStyle; 11] = [
        TextRevealStyle::Fade,
        TextRevealStyle::Blur,
        TextRevealStyle::Rise,
        TextRevealStyle::Drop,
        TextRevealStyle::Flip,
        TextRevealStyle::Scale,
        TextRevealStyle::Sides,
        TextRevealStyle::Redact,
        TextRevealStyle::Curtain,
        TextRevealStyle::Wave,
        TextRevealStyle::Ink,
    ];

    /// The number the shader knows the style by, for the styles it draws.
    fn drawn(self) -> Option<f32> {
        match self {
            TextRevealStyle::Flip => Some(0.0),
            TextRevealStyle::Redact => Some(1.0),
            TextRevealStyle::Curtain => Some(2.0),
            TextRevealStyle::Wave => Some(3.0),
            TextRevealStyle::Ink => Some(4.0),
            _ => None,
        }
    }
}

/// The longest the last piece waits after the first, in seconds.
const SPREAD: f32 = 0.25;

/// Seconds between one piece and the next, when there are `count` and `step` was asked for:
/// all of them start within a quarter of a second.
pub fn text_stagger(step: f32, count: usize) -> f32 {
    let step = if step.is_finite() { step.max(0.0) } else { 0.0 };
    step.min(SPREAD / count.saturating_sub(1).max(1) as f32)
}

fn shader() -> &'static Shader {
    static SLOT: OnceLock<Shader> = OnceLock::new();
    SLOT.get_or_init(|| {
        Shader::effect(concat!(
            include_str!("../dissolves/noise.wgsl"),
            include_str!("reveal.wgsl")
        ))
        .expect("the kit's reveal shader compiles")
    })
}

/// A line of text that comes in by letter, word or line, in one of many styles
/// ([`TextRevealStyle`]). A new number given to [`TextReveal::play`] plays it again; like any
/// entrance, it does not play in the window's first frame. However long the text, its last
/// piece starts within a quarter of a second of its first.
///
/// It runs on the renderer's clock, so the view does not run while it plays. Under reduced
/// motion the pieces only fade. Assistive tools read the text once.
pub struct TextReveal {
    key: Key,
    text: String,
    unit: TextRevealUnit,
    style: TextRevealStyle,
    play: u64,
    duration: f32,
    stagger: Option<f32>,
    face: Face,
}

impl TextReveal {
    /// Reveals `text`.
    pub fn new(key: impl Into<Key>, text: impl Into<String>) -> TextReveal {
        TextReveal {
            key: key.into(),
            text: text.into(),
            unit: TextRevealUnit::default(),
            style: TextRevealStyle::default(),
            play: 0,
            duration: 0.34,
            stagger: None,
            face: Face::default(),
        }
    }

    face_options!();

    /// What it comes in by (default [`TextRevealUnit::Word`]).
    pub fn by(mut self, unit: TextRevealUnit) -> Self {
        self.unit = unit;
        self
    }

    /// How each piece comes in (default [`TextRevealStyle::Blur`]).
    pub fn style(mut self, style: TextRevealStyle) -> Self {
        self.style = style;
        self
    }

    /// Plays it again whenever this number changes.
    pub fn play(mut self, number: u64) -> Self {
        self.play = number;
        self
    }

    /// Seconds one piece takes (default `0.34`).
    pub fn duration(mut self, seconds: f32) -> Self {
        if seconds.is_finite() {
            self.duration = seconds.clamp(0.05, 3.0);
        }
        self
    }

    /// Seconds between one piece and the next (default by the unit).
    pub fn stagger(mut self, seconds: f32) -> Self {
        self.stagger = Some(seconds);
        self
    }

    /// Builds the text.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let ink = self.face.ink(cx, cx.theme().text.lg.size);
        let count = match self.unit {
            TextRevealUnit::Letter => self.text.chars().filter(|c| !c.is_whitespace()).count(),
            TextRevealUnit::Word => self.text.split_whitespace().count(),
            TextRevealUnit::Line => self.text.lines().count(),
        };
        let step = text_stagger(
            self.stagger.unwrap_or(match self.unit {
                TextRevealUnit::Letter => 0.02,
                TextRevealUnit::Word => 0.05,
                TextRevealUnit::Line => 0.09,
            }),
            count,
        );
        let mut n = 0;
        let mut piece = |s: String| {
            let out = self.piece(&ink, n, step, s);
            n += 1;
            out
        };
        let mut block = col().key(self.key.clone()).role(Role::Text);
        for line in self.text.lines() {
            block = block.child(match self.unit {
                TextRevealUnit::Line => piece(line.to_string()),
                TextRevealUnit::Word => {
                    let mut flow = words(line).gap(ink.space()).min_h(ink.line());
                    for word in line.split_whitespace() {
                        flow = flow.child(piece(word.to_string()));
                    }
                    flow
                }
                TextRevealUnit::Letter => {
                    let mut flow = words(line).gap(ink.space()).min_h(ink.line());
                    for word in line.split_whitespace() {
                        let mut run = letters(word);
                        for ch in word.chars() {
                            run = run.child(piece(ch.to_string()));
                        }
                        flow = flow.child(run);
                    }
                    flow
                }
            });
        }
        block.label(self.text)
    }

    /// Piece `n`: keyed by the play number, so another number builds it new and it enters.
    fn piece<S: 'static>(&self, ink: &Ink, n: usize, step: f32, s: String) -> El<S> {
        let delay = step * n as f32;
        let ease = Motion::ease(self.duration).delay(delay);
        let key = format!("{}:{}:{n}", self.key, self.play);
        let body = el().key(key.clone()).child(ink.glyphs(s));
        if let Some(way) = self.style.drawn() {
            // A bar and a turn take a little longer to read.
            let slow = Motion::ease(self.duration * 1.5).delay(delay);
            let c = ink.color;
            return body
                .effect(shader())
                .effect_only_away()
                .effect_reach(if self.style == TextRevealStyle::Wave {
                    ink.size * 0.5
                } else {
                    // A bar or a curtain is exactly as large as its piece.
                    0.0
                })
                .shader_values([way, c.r, c.g, c.b])
                .enter(Transition::new(slow).effect(1.0));
        }
        let sz = ink.size;
        let enter = match self.style {
            TextRevealStyle::Blur => Transition::fade(ease).blur(sz * 0.3).offset(0.0, sz * 0.15),
            TextRevealStyle::Rise => Transition::fade(ease).offset(0.0, ink.line()),
            TextRevealStyle::Drop => {
                Transition::fade(Motion::spring_bouncy(self.duration, 0.3).delay(delay))
                    .offset(0.0, -sz * 0.8)
            }
            TextRevealStyle::Scale => Transition::fade(ease).scale(0.3),
            TextRevealStyle::Sides => {
                let side = if n.is_multiple_of(2) { -1.0 } else { 1.0 };
                Transition::fade(ease)
                    .offset(side * sz * 1.5, 0.0)
                    .along_line()
            }
            _ => Transition::fade(ease),
        };
        let body = body.enter(enter);
        match self.style {
            // Hidden until it is above its own line.
            TextRevealStyle::Rise => el().clip().child(body),
            _ => body,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_starts_within_the_spread() {
        assert_eq!(text_stagger(0.05, 1), 0.05);
        assert_eq!(text_stagger(0.05, 3), 0.05);
        assert!((text_stagger(0.05, 101) * 100.0 - SPREAD).abs() < 1e-6);
        assert_eq!(text_stagger(f32::NAN, 4), 0.0);
    }

    #[test]
    fn the_shader_compiles() {
        let _ = shader();
    }
}
