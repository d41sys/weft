//! [`Divider`]: the one hairline between things (Once UI's `Line`).

use weft::{Align, Cx, El, el, row, text};

/// A 1 px hairline in the theme's line colour, horizontal (the default) or vertical, with room
/// cut off its ends ([`Divider::inset`]) and quiet words in its middle ([`Divider::label`]).
/// Tools do not hear it.
pub struct Divider {
    vertical: bool,
    inset: f32,
    label: Option<String>,
}

impl Divider {
    /// A horizontal hairline as wide as what it sits in.
    pub fn horizontal() -> Divider {
        Divider {
            vertical: false,
            inset: 0.0,
            label: None,
        }
    }

    /// A vertical hairline as high as what it sits in (16 px at least).
    pub fn vertical() -> Divider {
        Divider {
            vertical: true,
            inset: 0.0,
            label: None,
        }
    }

    /// Room in px left empty at both ends of the line (a menu's separator, a list's rule that
    /// starts after the icons).
    pub fn inset(mut self, px: f32) -> Self {
        self.inset = if px.is_finite() { px.max(0.0) } else { 0.0 };
        self
    }

    /// Quiet words in the middle of a horizontal line ("or", "Today").
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Builds the divider element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let line_color = t.colors.line;
        if self.vertical {
            let mut line = el()
                .w(1.0)
                .h_full()
                .min_h(16.0)
                .shrink(0.0)
                .fill(line_color);
            if self.inset > 0.0 {
                line = line.margin_xy(0.0, self.inset);
            }
            return line;
        }
        let out = match self.label {
            Some(words) => row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(el().h(1.0).grow(1.0).fill(line_color))
                .child(
                    text(words)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(t.colors.text_muted),
                )
                .child(el().h(1.0).grow(1.0).fill(line_color)),
            None => el().w_full().h(1.0).shrink(0.0).fill(line_color),
        };
        if self.inset > 0.0 {
            out.margin_xy(self.inset, 0.0)
        } else {
            out
        }
    }
}
