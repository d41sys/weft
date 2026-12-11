//! [`Kbd`]: the one way the kit shows a keyboard shortcut (menus, palettes, tooltips, sheets).

use weft::{Align, Cx, El, Role, row, text};

/// Visual appearance of a [`Kbd`] hint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KbdVariant {
    /// Individual raised keycap pills with a subtle border (default).
    #[default]
    Boxed,
    /// Quiet tinted keycap pills with no border.
    Subtle,
    /// Compact monospace text with no keycap chrome.
    Inline,
}

/// A keyboard shortcut: its keys as keycaps (or as quiet inline text), which tools hear as one
/// group named by its keys or by [`Kbd::label`].
pub struct Kbd {
    keys: Vec<String>,
    variant: KbdVariant,
    label: Option<String>,
}

impl Kbd {
    /// Creates a shortcut from keycap strings (e.g. `["⌘", "K"]`).
    pub fn new(keys: impl IntoIterator<Item = impl Into<String>>) -> Kbd {
        Kbd {
            keys: keys.into_iter().map(Into::into).collect(),
            variant: KbdVariant::Boxed,
            label: None,
        }
    }

    /// Sets the visual variant (`Boxed`, `Subtle`, or `Inline`).
    pub fn variant(mut self, variant: KbdVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the spoken label for assistive tools.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Builds the shortcut element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let a11y = self.label.unwrap_or_else(|| self.keys.join(" "));
        if self.variant == KbdVariant::Inline {
            return text(self.keys.join(" "))
                .role(Role::Group)
                .label(a11y)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(c.text_muted);
        }
        let mut out = row()
            .role(Role::Group)
            .label(a11y)
            .shrink(0.0)
            .align(Align::Center)
            .gap(3.0);
        for k in self.keys {
            let mut cap = row()
                .min_w(20.0)
                .h(20.0)
                .pad_xy(5.0, 0.0)
                .radius(t.radii.small)
                .center()
                .child(
                    text(k)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(if self.variant == KbdVariant::Boxed {
                            c.text_body
                        } else {
                            c.text_muted
                        }),
                );
            cap = match self.variant {
                KbdVariant::Boxed => cap.fill(c.raised).border(1.0, c.line_strong),
                KbdVariant::Subtle => cap.fill(c.sunken),
                KbdVariant::Inline => cap,
            };
            out = out.child(cap);
        }
        out
    }
}
