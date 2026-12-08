//! [`RevealFx`]: content, or the words of a line, that slide in as they come into view.

use weft::motion::{Motion, Transition};
use weft::{Cx, El, Family, Key, Role, el, text, wrap_row};

use crate::choice::Tone;
use crate::look::tone_ink;

/// How a [`RevealFx`] comes in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealStyle {
    /// Fades in rising from below its place; the words of a line rise out of a mask at their
    /// baseline.
    #[default]
    Slide,
    /// Fades in growing into focus, with a slight lift.
    Focus,
}

/// Seconds the word at `index` takes to come in, so the words of a line arrive one after
/// another: each takes a little longer than the one before, up to ten words.
pub fn reveal_stagger(base: f32, index: usize) -> f32 {
    base + (index.min(10) as f32) * 0.045
}

/// What a [`RevealFx`] reveals.
enum Body<S> {
    Content(Box<El<S>>),
    Words(String),
}

/// Content that comes in as it comes into view (Once UI's `RevealFx`): it fades in from
/// `offset` px below its place ([`RevealStyle::Slide`]) or grows into focus
/// ([`RevealStyle::Focus`]). [`RevealFx::text`] reveals a line word by word. It plays when the
/// element enters the tree: in a `list`, as its row scrolls into view; a new `replay` number
/// plays it again.
///
/// It is the renderer's own enter transition, so the view does not run while it plays and
/// nothing is left running after it. Under reduced motion it only fades.
pub struct RevealFx<S> {
    key: Key,
    body: Body<S>,
    style: RevealStyle,
    offset: f32,
    duration: f32,
    replay: u64,
    font_size: Option<f32>,
    weight: Option<u16>,
    mono: bool,
    tone: Option<Tone>,
}

impl<S: 'static> RevealFx<S> {
    /// Reveals `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> RevealFx<S> {
        RevealFx::of(key.into(), Body::Content(Box::new(content)))
    }

    /// Reveals the words of `line` one after another.
    pub fn text(key: impl Into<Key>, line: impl Into<String>) -> RevealFx<S> {
        RevealFx::of(key.into(), Body::Words(line.into()))
    }

    fn of(key: Key, body: Body<S>) -> RevealFx<S> {
        RevealFx {
            key,
            body,
            style: RevealStyle::Slide,
            offset: 16.0,
            duration: 0.6,
            replay: 0,
            font_size: None,
            weight: None,
            mono: false,
            tone: None,
        }
    }

    /// How it comes in (default [`RevealStyle::Slide`]).
    pub fn style(mut self, style: RevealStyle) -> Self {
        self.style = style;
        self
    }

    /// How far below its place it starts, in logical px (default `16`; for words, a share of
    /// the type size).
    pub fn offset(mut self, px: f32) -> Self {
        self.offset = px.max(0.0);
        self
    }

    /// Seconds it takes (default `0.6`).
    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = seconds.clamp(0.05, 5.0);
        self
    }

    /// Plays it again whenever this number changes.
    pub fn replay(mut self, generation: u64) -> Self {
        self.replay = generation;
        self
    }

    /// The size of the words of [`RevealFx::text`] in logical px (default the theme's `lg`).
    pub fn font_size(mut self, px: f32) -> Self {
        self.font_size = Some(px.max(8.0));
        self
    }

    /// The weight of the words of [`RevealFx::text`] (default semibold).
    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight.clamp(100, 900));
        self
    }

    /// Sets the words of [`RevealFx::text`] in the monospace face.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    /// Colours the words of [`RevealFx::text`] with a tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Builds the reveal.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let k = self.key.as_str().to_owned();
        let generation = self.replay;
        let style = self.style;
        match self.body {
            Body::Content(content) => el().key(self.key).child(
                el().key(format!("{k}:{generation}"))
                    .enter(enter_of(style, self.duration, self.offset))
                    .child(*content),
            ),
            Body::Words(line) => {
                let sz = self.font_size.unwrap_or(t.text.lg.size);
                let weight = self.weight.unwrap_or(t.text.weight.semibold);
                let color = self
                    .tone
                    .map_or(t.colors.text_strong, |tone| tone_ink(t, tone));
                let lift = (sz * 0.72).round().max(self.offset.min(sz));
                let mut flow = wrap_row()
                    .key(self.key)
                    .role(Role::Text)
                    .gap((sz * 0.28).round());
                for (i, word) in line.split_whitespace().enumerate() {
                    let enter = enter_of(style, reveal_stagger(self.duration * 0.5, i), lift);
                    let mut glyphs = text(word.to_string())
                        .font_size(sz)
                        .weight(weight)
                        .color(color);
                    if self.mono {
                        glyphs = glyphs.family(Family::Mono);
                    }
                    let piece = el()
                        .key(format!("{k}:{generation}:{i}"))
                        .enter(enter)
                        .child(glyphs);
                    flow = flow.child(match style {
                        // The word rises out of a mask at its own baseline.
                        RevealStyle::Slide => el().clip().child(piece),
                        RevealStyle::Focus => piece,
                    });
                }
                flow.label(line)
            }
        }
    }
}

/// How an element of `style` comes in over `seconds` from `offset` px below.
fn enter_of(style: RevealStyle, seconds: f32, offset: f32) -> Transition {
    match style {
        RevealStyle::Slide => {
            Transition::fade(Motion::spring_bouncy(seconds, 0.04)).offset(0.0, offset)
        }
        RevealStyle::Focus => Transition::fade(Motion::ease(seconds))
            .scale(0.94)
            .offset(0.0, offset * 0.25),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_words_take_longer_up_to_ten() {
        assert_eq!(reveal_stagger(0.3, 0), 0.3);
        assert!(reveal_stagger(0.3, 3) > reveal_stagger(0.3, 2));
        assert_eq!(reveal_stagger(0.3, 10), reveal_stagger(0.3, 40));
    }
}
