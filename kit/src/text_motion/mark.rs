//! [`TextMark`]: a line drawn under, over or around a phrase.

use weft::motion::{Motion, Transition};
use weft::{Cap, Color, Cx, El, Join, Key, Path, Point, Rect, Role, el, path};

use super::face::{Face, Ink, face_options, words};
use crate::effects::rand01;

/// What a [`TextMark`] draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextMarkKind {
    /// A line under the phrase.
    #[default]
    Underline,
    /// Two lines under it.
    Double,
    /// A wavy line under it.
    Wavy,
    /// A marker stroke behind it.
    Highlight,
    /// A line through it.
    Strike,
    /// A loop round it.
    Circle,
    /// A frame round it.
    Box,
    /// A bracket at each end.
    Bracket,
    /// Two strokes across it.
    Cross,
}

impl TextMarkKind {
    /// Every kind, for a picker.
    pub const ALL: [TextMarkKind; 9] = [
        TextMarkKind::Underline,
        TextMarkKind::Double,
        TextMarkKind::Wavy,
        TextMarkKind::Highlight,
        TextMarkKind::Strike,
        TextMarkKind::Circle,
        TextMarkKind::Box,
        TextMarkKind::Bracket,
        TextMarkKind::Cross,
    ];

    /// Whether it goes along the line of the text, so that it can follow a phrase that wraps,
    /// word by word. The others go round the phrase, which then stays on one line.
    fn follows_lines(self) -> bool {
        matches!(
            self,
            TextMarkKind::Underline
                | TextMarkKind::Double
                | TextMarkKind::Wavy
                | TextMarkKind::Highlight
                | TextMarkKind::Strike
        )
    }

    /// How far the drawing's box reaches past the letters: across, up and down, px.
    fn reach(self, size: f32) -> (f32, f32, f32) {
        match self {
            TextMarkKind::Circle => (size * 0.55, size * 0.3, size * 0.3),
            TextMarkKind::Box => (size * 0.25, size * 0.1, size * 0.1),
            TextMarkKind::Bracket => (size * 0.35, size * 0.05, size * 0.05),
            TextMarkKind::Cross => (size * 0.05, 0.0, 0.0),
            TextMarkKind::Double | TextMarkKind::Wavy => (0.0, 0.0, size * 0.22),
            _ => (0.0, 0.0, 0.0),
        }
    }
}

/// The strokes of `kind` in a 100 by 100 box stretched over the drawing's box. A `seed` draws
/// them by hand: each point a little off. `chars` is how long the piece is, for the waves.
fn strokes(kind: TextMarkKind, seed: Option<u64>, chars: usize) -> Path {
    let mut n = 0;
    let mut off = |amount: f32| {
        n += 1;
        seed.map_or(0.0, |s| (rand01(s, n, 7) - 0.5) * 2.0 * amount)
    };
    let mut out = Path::new();
    let mut line = |out: &mut Path, from: (f32, f32), to: (f32, f32), steps: usize, dx, dy| {
        for i in 0..=steps {
            let k = i as f32 / steps as f32;
            let end = i == 0 || i == steps;
            let p = Point::new(
                from.0 + (to.0 - from.0) * k + off(if end { 0.0 } else { dx }),
                from.1 + (to.1 - from.1) * k + off(dy),
            );
            if i == 0 {
                out.move_to(p);
            } else {
                out.line_to(p);
            }
        }
    };
    match kind {
        TextMarkKind::Underline => line(&mut out, (0.0, 93.0), (100.0, 91.0), 6, 1.0, 2.5),
        TextMarkKind::Double => {
            line(&mut out, (0.0, 81.0), (100.0, 80.0), 6, 1.0, 1.5);
            line(&mut out, (0.0, 93.0), (100.0, 92.0), 6, 1.0, 1.5);
        }
        TextMarkKind::Wavy => {
            let waves = chars.clamp(2, 40);
            let steps = waves * 8;
            for i in 0..=steps {
                let k = i as f32 / steps as f32;
                let a = k * waves as f32 * std::f32::consts::TAU / 2.0;
                let p = Point::new(k * 100.0, 85.0 + a.sin() * 4.0 + off(0.6));
                if i == 0 {
                    out.move_to(p);
                } else {
                    out.line_to(p);
                }
            }
        }
        TextMarkKind::Highlight => line(&mut out, (0.0, 54.0), (100.0, 52.0), 5, 1.0, 2.5),
        TextMarkKind::Strike => line(&mut out, (0.0, 56.0), (100.0, 53.0), 6, 1.0, 2.5),
        TextMarkKind::Circle => {
            // By hand the loop starts before the top and passes its own start.
            let (turns, steps) = if seed.is_some() {
                (1.12, 56)
            } else {
                (1.0, 48)
            };
            for i in 0..=steps {
                let k = i as f32 / steps as f32 * turns;
                let a = k * std::f32::consts::TAU - 2.3;
                let grow = 1.0
                    + off(0.012)
                    + if seed.is_some() {
                        (k - 0.5) * 0.07
                    } else {
                        0.0
                    };
                let p = Point::new(50.0 + 47.0 * grow * a.cos(), 50.0 + 45.0 * grow * a.sin());
                if i == 0 {
                    out.move_to(p);
                } else {
                    out.line_to(p);
                }
            }
        }
        TextMarkKind::Box => {
            line(&mut out, (1.0, 6.0), (99.0, 5.0), 4, 0.6, 3.0);
            line(&mut out, (99.0, 5.0), (98.5, 95.0), 3, 0.6, 2.0);
            line(&mut out, (98.5, 95.0), (1.5, 94.0), 4, 0.6, 3.0);
            line(&mut out, (1.5, 94.0), (1.0, 6.0), 3, 0.6, 2.0);
        }
        TextMarkKind::Bracket => {
            for (side, tip) in [(1.0, 7.0), (99.0, 93.0)] {
                line(&mut out, (tip, 6.0), (side, 6.0), 2, 0.4, 1.5);
                line(&mut out, (side, 6.0), (side, 94.0), 4, 0.4, 1.0);
                line(&mut out, (side, 94.0), (tip, 94.0), 2, 0.4, 1.5);
            }
        }
        TextMarkKind::Cross => {
            line(&mut out, (2.0, 14.0), (98.0, 86.0), 6, 0.8, 3.0);
            line(&mut out, (98.0, 12.0), (2.0, 88.0), 6, 0.8, 3.0);
        }
    }
    out
}

/// A phrase with a mark drawn on it: underline, double or wavy line, highlighter, strike, loop,
/// frame, brackets or a cross, clean or by hand ([`TextMark::hand`]). The mark draws itself in
/// when it is new, and again when [`TextMark::play`] is given another number; in the window's
/// first frame it is simply there.
///
/// Put the phrase in a sentence with [`TextMark::around`]. The marks that run along a line
/// (underline, double, wavy, highlight, strike) follow a phrase that wraps; the others keep it
/// on one line. Assistive tools read the sentence; the drawing is decoration.
pub struct TextMark {
    key: Key,
    phrase: String,
    before: String,
    after: String,
    kind: TextMarkKind,
    seed: Option<u64>,
    stroke: Option<Color>,
    thickness: Option<f32>,
    play: u64,
    face: Face,
}

impl TextMark {
    /// Marks `phrase`.
    pub fn new(key: impl Into<Key>, phrase: impl Into<String>) -> TextMark {
        TextMark {
            key: key.into(),
            phrase: phrase.into(),
            before: String::new(),
            after: String::new(),
            kind: TextMarkKind::default(),
            seed: None,
            stroke: None,
            thickness: None,
            play: 0,
            face: Face::default(),
        }
    }

    face_options!();

    /// What is drawn (default [`TextMarkKind::Underline`]).
    pub fn kind(mut self, kind: TextMarkKind) -> Self {
        self.kind = kind;
        self
    }

    /// Draws it by hand; another `seed` is another hand.
    pub fn hand(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// The colour of the mark (default the accent; the highlighter the warning colour, thinned).
    pub fn stroke(mut self, color: Color) -> Self {
        self.stroke = Some(color);
        self
    }

    /// The thickness of the line in px (the highlighter is as thick as the letters are tall).
    pub fn thickness(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.thickness = Some(px.clamp(0.5, 40.0));
        }
        self
    }

    /// Draws it in again whenever this number changes.
    pub fn play(mut self, number: u64) -> Self {
        self.play = number;
        self
    }

    /// The words before and after the phrase in its sentence, which wraps.
    pub fn around(mut self, before: impl Into<String>, after: impl Into<String>) -> Self {
        self.before = before.into();
        self.after = after.into();
        self
    }

    /// Builds the phrase, or the sentence with it.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let mut ink = self.face.ink(cx, cx.theme().text.lg.size);
        let sentence = [&self.before, &self.phrase, &self.after]
            .map(|s| s.trim())
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let marked: Vec<String> = if self.kind.follows_lines() {
            self.phrase.split_whitespace().map(str::to_owned).collect()
        } else if self.phrase.trim().is_empty() {
            Vec::new()
        } else {
            vec![self.phrase.trim().to_owned()]
        };
        let (ix, top, bottom) = self.kind.reach(ink.size);
        // Words carry half a space on each side, so the pieces of a line mark meet.
        let half = ink.space() / 2.0;
        // A loop or a frame keeps the other words clear of it.
        let pad = if self.kind.follows_lines() {
            half
        } else {
            half.max(ix + 2.0)
        };
        let mut flow = words(&sentence)
            .line_gap((ink.size * 0.25).round() + top + bottom)
            .pad_xy(0.0, top.max(bottom));
        let plain_weight = if self.face.weight.is_some() {
            ink.weight
        } else {
            cx.theme().text.weight.regular
        };
        let word = |s: &str, ink: &Ink| {
            el().pad_xy(half, 0.0)
                .child(ink.glyphs(s.to_owned()).wrap(false))
        };
        let strong = ink.weight;
        ink.weight = plain_weight;
        for w in self.before.split_whitespace() {
            flow = flow.child(word(w, &ink));
        }
        ink.weight = strong;
        let count = marked.len().max(1) as f32;
        let each = (0.5 / count).max(0.1);
        for (i, piece) in marked.iter().enumerate() {
            let first = i == 0;
            let last = i + 1 == marked.len();
            // Between two words the mark crosses the space; at the ends it stops at the letters.
            let start = if first { pad - ix } else { 0.0 };
            let end = if last { pad - ix } else { 0.0 };
            let layer = self.layer(cx, &ink, piece, i, each);
            let layer = el()
                .absolute()
                .start(start)
                .end(end)
                .top(-top)
                .bottom(-bottom)
                .ignore_pointer()
                .child(layer);
            let text = ink.glyphs(piece.clone()).wrap(false);
            let unit = el().pad_xy(pad, 0.0);
            flow = flow.child(if self.kind == TextMarkKind::Highlight {
                unit.child(layer).child(text)
            } else {
                unit.child(text).child(layer)
            });
        }
        ink.weight = plain_weight;
        for w in self.after.split_whitespace() {
            flow = flow.child(word(w, &ink));
        }
        flow.key(self.key).role(Role::Text).label(sentence)
    }

    fn layer<S: 'static>(&self, cx: &Cx, ink: &Ink, piece: &str, i: usize, each: f32) -> El<S> {
        let c = &cx.theme().colors;
        let highlight = self.kind == TextMarkKind::Highlight;
        let color = self.stroke.unwrap_or(if highlight {
            c.warning.with_alpha(0.32)
        } else {
            c.accent
        });
        let width = self.thickness.unwrap_or(if highlight {
            (ink.size * 0.85).round()
        } else {
            (ink.size / 11.0).max(1.5)
        });
        let drawing = strokes(
            self.kind,
            self.seed.map(|s| s.wrapping_add(i as u64 * 977)),
            piece.chars().count(),
        );
        let motion = Motion::ease_in_out(each).delay(i as f32 * each);
        path(drawing)
            .view_box_stretched(Rect::new(0.0, 0.0, 100.0, 100.0))
            .path_stroke(color, width)
            .stroke_cap(if highlight { Cap::Butt } else { Cap::Round })
            .stroke_join(Join::Round)
            .key(format!("{}:mark:{}:{i}", self.key, self.play))
            .w_full()
            .h_full()
            .enter(Transition::new(motion).draw(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_draws_the_same_hand_and_another_seed_another() {
        for kind in TextMarkKind::ALL {
            let a = strokes(kind, Some(3), 8);
            assert_eq!(a, strokes(kind, Some(3), 8));
            assert_ne!(a, strokes(kind, Some(4), 8), "{kind:?}");
            assert!(!strokes(kind, None, 0).is_empty());
        }
    }
}
