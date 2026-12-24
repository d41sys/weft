//! How the letters of a part look, and the rows they are set in.

use weft::{Color, Cx, Direction, El, Family, el, first_strong, row, text, wrap_row};

/// The size, weight, colour and family a part's text is set in; what is not set comes from the
/// theme.
#[derive(Clone, Copy, Default)]
pub(crate) struct Face {
    pub size: Option<f32>,
    pub weight: Option<u16>,
    pub color: Option<Color>,
    pub family: Family,
}

/// A [`Face`] with the theme's values filled in.
#[derive(Clone, Copy)]
pub(crate) struct Ink {
    pub size: f32,
    pub weight: u16,
    pub color: Color,
    pub family: Family,
}

impl Face {
    /// The look, with `size` px for a size that was not set.
    pub fn ink(&self, cx: &Cx, size: f32) -> Ink {
        let t = cx.theme();
        Ink {
            size: self.size.unwrap_or(size),
            weight: self.weight.unwrap_or(t.text.weight.semibold),
            color: self.color.unwrap_or(t.colors.text_strong),
            family: self.family,
        }
    }
}

impl Ink {
    /// Text in this look. It is part of a picture: the part says the words.
    pub fn glyphs<S>(&self, s: impl Into<String>) -> El<S> {
        text(s)
            .font_size(self.size)
            .weight(self.weight)
            .color(self.color)
            .family(self.family)
            .a11y_hidden(true)
    }

    /// One letter; a space is a gap of its own, which a text of one space would not keep.
    pub fn letter<S>(&self, ch: char) -> El<S> {
        if ch.is_whitespace() {
            el().w(self.space()).h(self.line()).a11y_hidden(true)
        } else {
            self.glyphs(ch.to_string()).wrap(false)
        }
    }

    /// The room between two words.
    pub fn space(&self) -> f32 {
        (self.size * 0.27).round()
    }

    /// The height of a line of it.
    pub fn line(&self) -> f32 {
        (self.size * 1.3).round()
    }
}

/// The way `source` reads: that of its first strong letter, or left to right for figures and
/// symbols.
fn reading_dir(source: &str) -> Direction {
    first_strong(source).unwrap_or(Direction::Ltr)
}

/// A row for the letters of `source`, in the order it reads in any window.
pub(crate) fn letters<S>(source: &str) -> El<S> {
    row().dir(reading_dir(source))
}

/// A wrapping row for the words of `source`, in the order it reads in any window.
pub(crate) fn words<S>(source: &str) -> El<S> {
    wrap_row().dir(reading_dir(source))
}

/// The builder methods for a part with a `face: Face` field.
macro_rules! face_options {
    () => {
        /// The size of the letters in logical px.
        pub fn font_size(mut self, px: f32) -> Self {
            if px.is_finite() {
                self.face.size = Some(px.clamp(8.0, 400.0));
            }
            self
        }

        face_options!(no_size);
    };
    (no_size) => {
        /// The weight of the letters, 100 to 900.
        pub fn weight(mut self, weight: u16) -> Self {
            self.face.weight = Some(weight.clamp(100, 900));
            self
        }

        /// The colour of the letters.
        pub fn color(mut self, color: weft::Color) -> Self {
            self.face.color = Some(color);
            self
        }

        /// The family the letters are set in.
        pub fn family(mut self, family: weft::Family) -> Self {
            self.face.family = family;
            self
        }
    };
}

pub(crate) use face_options;
