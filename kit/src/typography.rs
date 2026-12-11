//! Type on the theme's text scale: [`Heading`] and [`Text`]. A part that puts words on the
//! screen with a type style says which step of the scale it wants, not a font size of its own.

use weft::{Cx, El, Family, Role, TextSize, Theme, text};

use crate::choice::Tone;
use crate::look::{tone_color, tone_ink};

/// A step of the theme's text scale (`t.text.xs` to `t.text.xl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TypeSize {
    /// 11 px on the default scale: captions, counts, hints.
    Xs,
    /// 13 px: the body of controls and lists.
    #[default]
    Sm,
    /// 15 px: reading text.
    Md,
    /// 18 px: the title of a section or a card.
    Lg,
    /// 26 px: the title of a page.
    Xl,
}

impl TypeSize {
    /// The size and line height of this step in theme `t`.
    pub fn of(self, t: &Theme) -> TextSize {
        match self {
            TypeSize::Xs => t.text.xs,
            TypeSize::Sm => t.text.sm,
            TypeSize::Md => t.text.md,
            TypeSize::Lg => t.text.lg,
            TypeSize::Xl => t.text.xl,
        }
    }
}

/// How heavy the strokes are, from the theme's weights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TypeWeight {
    /// The regular weight (400).
    #[default]
    Regular,
    /// The medium weight (500).
    Medium,
    /// The semibold weight (600).
    Semibold,
    /// The bold weight (700).
    Bold,
}

impl TypeWeight {
    fn of(self, t: &Theme) -> u16 {
        match self {
            TypeWeight::Regular => t.text.weight.regular,
            TypeWeight::Medium => t.text.weight.medium,
            TypeWeight::Semibold => t.text.weight.semibold,
            TypeWeight::Bold => t.text.weight.bold,
        }
    }
}

/// Which of the theme's text colours the words are drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextInk {
    /// `text_strong`: titles and what is chosen.
    Strong,
    /// `text_body`: reading text.
    #[default]
    Body,
    /// `text_muted`: what is said beside the main thing.
    Muted,
    /// `text_faint`: placeholders and what is out of reach.
    Faint,
    /// `on_accent`: words on an accent fill.
    OnAccent,
}

/// The colour of words: one of the text inks, or a tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    Text(TextInk),
    Tone(Tone),
}

fn ink(t: &Theme, ink: Ink) -> weft::Color {
    let c = &t.colors;
    match ink {
        Ink::Text(TextInk::Strong) => c.text_strong,
        Ink::Text(TextInk::Body) => c.text_body,
        Ink::Text(TextInk::Muted) => c.text_muted,
        Ink::Text(TextInk::Faint) => c.text_faint,
        Ink::Text(TextInk::OnAccent) => c.on_accent,
        Ink::Tone(Tone::Neutral) => tone_color(t, Tone::Neutral),
        Ink::Tone(tone) => tone_ink(t, tone),
    }
}

/// A title: semibold words in the strong ink, on [`TypeSize::Lg`] unless told otherwise, that
/// tools hear as a heading.
pub struct Heading {
    words: String,
    size: TypeSize,
    weight: TypeWeight,
    ink: Ink,
}

impl Heading {
    /// A heading with these words.
    pub fn new(words: impl Into<String>) -> Heading {
        Heading {
            words: words.into(),
            size: TypeSize::Lg,
            weight: TypeWeight::Semibold,
            ink: Ink::Text(TextInk::Strong),
        }
    }

    /// Sets the step of the text scale.
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the weight.
    pub fn weight(mut self, weight: TypeWeight) -> Self {
        self.weight = weight;
        self
    }

    /// Sets the text colour.
    pub fn ink(mut self, ink: TextInk) -> Self {
        self.ink = Ink::Text(ink);
        self
    }

    /// Draws the words in a tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.ink = Ink::Tone(tone);
        self
    }

    /// Builds the heading element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = self.size.of(t);
        text(self.words)
            .role(Role::Heading)
            .font_size(size.size)
            .line_height(size.line)
            .weight(self.weight.of(t))
            .color(ink(t, self.ink))
    }
}

/// Words on the text scale: [`TypeSize::Sm`] in the body ink and the regular weight unless told
/// otherwise.
pub struct Text {
    words: String,
    size: TypeSize,
    weight: TypeWeight,
    ink: Ink,
    mono: bool,
    wrap: bool,
    max_lines: Option<u32>,
}

impl Text {
    /// Text with these words.
    pub fn new(words: impl Into<String>) -> Text {
        Text {
            words: words.into(),
            size: TypeSize::Sm,
            weight: TypeWeight::Regular,
            ink: Ink::Text(TextInk::Body),
            mono: false,
            wrap: true,
            max_lines: None,
        }
    }

    /// Sets the step of the text scale.
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the weight.
    pub fn weight(mut self, weight: TypeWeight) -> Self {
        self.weight = weight;
        self
    }

    /// Sets the text colour.
    pub fn ink(mut self, ink: TextInk) -> Self {
        self.ink = Ink::Text(ink);
        self
    }

    /// Draws the words in a tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.ink = Ink::Tone(tone);
        self
    }

    /// Sets the words in the theme's monospace family (code, numbers that line up).
    pub fn mono(mut self, on: bool) -> Self {
        self.mono = on;
        self
    }

    /// Keeps the words on one line when `false`.
    pub fn wrap(mut self, on: bool) -> Self {
        self.wrap = on;
        self
    }

    /// Cuts the words after this many lines.
    pub fn max_lines(mut self, lines: u32) -> Self {
        self.max_lines = Some(lines);
        self
    }

    /// Builds the text element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = self.size.of(t);
        let mut out = text(self.words)
            .font_size(size.size)
            .line_height(size.line)
            .weight(self.weight.of(t))
            .color(ink(t, self.ink));
        if self.mono {
            out = out.family(Family::Mono);
        }
        if !self.wrap {
            out = out.wrap(false);
        }
        if let Some(n) = self.max_lines {
            out = out.max_lines(n);
        }
        out
    }
}
