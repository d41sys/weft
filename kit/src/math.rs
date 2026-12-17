//! [`Math`]: standalone LaTeX math equation primitive backed by [`weft_md::math`].
//!
//! Renders TeX formulas directly into native layout boxes, baselines, stretchy delimiters,
//! fractions, radicals, limits, matrices, `\boxed{...}`, `\color{...}{...}`, and `\tag{...}`
//! without external runtime dependencies.

use weft::{Act, Align, Builtin, Cx, El, Key, col, row};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::look::Handler;

/// Standalone LaTeX formula builder supporting both display equations and inline math.
pub struct Math<S> {
    key: Key,
    source: String,
    display: Option<bool>,
    font_size: Option<f32>,
    equation_tag: Option<String>,
    framed: bool,
    copy_label: Option<String>,
    on_copy: Option<Handler<S, String>>,
}

impl<S: 'static> Math<S> {
    /// Creates a math element from TeX `source`. Outer delimiters (`$$...$$`, `\[...\]`,
    /// `$...$`, `\(...\)`) are stripped automatically and hint display vs inline mode unless
    /// overridden by [`Math::display`] or [`Math::inline`].
    pub fn new(key: impl Into<Key>, source: impl Into<String>) -> Math<S> {
        Math {
            key: key.into(),
            source: source.into(),
            display: None,
            font_size: None,
            equation_tag: None,
            framed: false,
            copy_label: None,
            on_copy: None,
        }
    }

    /// Sets display (`true`) or inline (`false`) layout mode.
    pub fn display(mut self, on: bool) -> Self {
        self.display = Some(on);
        self
    }

    /// Shorthand for inline math mode (`.display(false)`).
    pub fn inline(self) -> Self {
        self.display(false)
    }

    /// Overrides the base math font size in pixels.
    pub fn font_size(mut self, px: f32) -> Self {
        self.font_size = Some(px);
        self
    }

    /// Sets an explicit right-aligned equation tag (e.g. `"(1)"`), overriding any `\tag{...}`.
    pub fn tag(mut self, label: impl Into<String>) -> Self {
        self.equation_tag = Some(label.into());
        self
    }

    /// Wraps a display equation in a subtle card panel frame.
    pub fn framed(mut self, on: bool) -> Self {
        self.framed = on;
        self
    }

    /// Adds a subtle copy-TeX button labelled `label` that copies the raw TeX source and
    /// optionally invokes `on_copy`.
    pub fn copy(
        mut self,
        label: impl Into<String>,
        on_copy: impl Fn(&mut S, &mut Act, String) + 'static,
    ) -> Self {
        self.copy_label = Some(label.into());
        self.on_copy = Some(std::rc::Rc::new(on_copy));
        self
    }

    /// Builds the rendered LaTeX element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (clean, hinted) = weft_md::math::strip_delimiters(&self.source);
        let is_display = self.display.or(hinted).unwrap_or(true);
        let k = self.key.as_str().to_string();

        if !is_display {
            return weft_md::math::render_inline(clean, self.key, self.font_size, cx);
        }

        let formula = weft_md::math::render_display(
            clean,
            format!("{k}:formula"),
            self.font_size,
            self.equation_tag.as_deref(),
            cx,
        );

        let content = if let Some(lbl) = self.copy_label {
            let raw = clean.to_string();
            let mut copy_btn = Button::new(format!("{k}:copy"), lbl)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::XSmall)
                .icon(Builtin::Copy);
            if let Some(cb) = self.on_copy {
                copy_btn = copy_btn.on_press(move |s, a| cb(s, a, raw.clone()));
            }
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(col().grow(1.0).min_w(0.0).child(formula))
                .child(copy_btn.build(cx))
        } else {
            col().w_full().child(formula)
        };

        if self.framed {
            card_frame(t, CardStyle::Panel, content)
                .key(self.key)
                .w_full()
                .pad_xy(t.spacing.s4, t.spacing.s3)
        } else {
            content.key(self.key).w_full()
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn strip_delimiters_hints_display_and_inline() {
        let (a, d) = weft_md::math::strip_delimiters(r"\[E = mc^2\]");
        assert_eq!(a, "E = mc^2");
        assert_eq!(d, Some(true));
        let (b, i) = weft_md::math::strip_delimiters(r"\(\alpha + \beta\)");
        assert_eq!(b, r"\alpha + \beta");
        assert_eq!(i, Some(false));
    }
}
