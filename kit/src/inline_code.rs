//! [`InlineCode`]: a piece of code set in a run of words.

use weft::{Cx, El, Family, Role, el, text};

/// Code inside a sentence (Once UI's `InlineCode`): the monospace face on the theme's code
/// surface, with the prose's code padding and a small radius, at the size of the words around
/// it. It never breaks across lines; put it in a `wrap_row` with the words for a sentence that
/// wraps.
pub struct InlineCode {
    code: String,
    size: Option<f32>,
}

impl InlineCode {
    /// The code `code`.
    pub fn new(code: impl Into<String>) -> InlineCode {
        InlineCode {
            code: code.into(),
            size: None,
        }
    }

    /// The size of the letters, px (the theme's small text by default, a step under reading
    /// text as code usually is).
    pub fn size(mut self, px: f32) -> Self {
        self.size = Some(px.max(6.0));
        self
    }

    /// Builds the code.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let p = &t.prose;
        let size = self.size.unwrap_or(t.text.sm.size);
        el().role(Role::Text)
            .label(self.code.clone())
            .pad_xy(p.code_pad_x, p.code_pad_y)
            .radius(t.radii.small)
            .fill(t.code.surface)
            .border(1.0, t.colors.line)
            .shrink(0.0)
            .child(
                text(self.code)
                    .family(Family::Mono)
                    .font_size(size)
                    .color(t.code.plain)
                    .wrap(false),
            )
    }
}
