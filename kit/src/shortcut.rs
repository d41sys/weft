//! A keyboard-shortcut hint: the keys of a command drawn as keycaps.

use weft::{Align, Cx, El, Role, row, text};

/// The keys of a command, one cap each ("Ctrl", "K"). The names of the keys are the app's, so
/// that a platform writes its own (a symbol, a word, another language); tools are told them in
/// order, and `label` gives them in one phrase when the caps alone would be read badly.
pub struct Shortcut {
    keys: Vec<String>,
    label: Option<String>,
}

impl Shortcut {
    /// Creates a shortcut hint displaying the given keycap labels in order.
    pub fn new(keys: impl IntoIterator<Item = impl Into<String>>) -> Shortcut {
        Shortcut {
            keys: keys.into_iter().map(Into::into).collect(),
            label: None,
        }
    }

    /// The shortcut in words for tools ("Control K").
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Builds the shortcut hint element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let name = self.label.unwrap_or_else(|| self.keys.join(" "));
        let mut caps = row()
            .role(Role::Group)
            .label(name)
            .shrink(0.0)
            .align(Align::Center)
            .gap(2.0);
        for k in self.keys {
            caps = caps.child(
                row()
                    .min_w(20.0)
                    .h(20.0)
                    .pad_xy(t.spacing.s1 + 1.0, 0.0)
                    .radius(t.radii.small)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .center()
                    .child(
                        text(k)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    ),
            );
        }
        caps
    }
}
