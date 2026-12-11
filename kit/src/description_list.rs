//! Structured key-value metadata panel: [`DescriptionList`] and [`DescriptionRow`].

use weft::{Align, Cx, El, Family, Key, Role, col, row, text};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::tag::Tag;

/// One key-value metadata row inside a [`DescriptionList`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DescriptionRow {
    /// Muted metadata key label.
    pub label: String,
    /// Primary value text.
    pub value: String,
    /// Uses monospace typography for the value when `true`.
    pub mono: bool,
    /// Renders the value as a semantic [`Tag`](crate::Tag) pill when set.
    pub badge_tone: Option<Tone>,
}

impl DescriptionRow {
    /// Creates a key-value row.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> DescriptionRow {
        DescriptionRow {
            label: label.into(),
            value: value.into(),
            mono: false,
            badge_tone: None,
        }
    }

    /// Formats the value in monospace (for commits, IDs, timings, URLs).
    pub fn mono(mut self, on: bool) -> Self {
        self.mono = on;
        self
    }

    /// Displays the value inside a semantic [`Tag`](crate::Tag) pill.
    pub fn badge(mut self, tone: Tone) -> Self {
        self.badge_tone = Some(tone);
        self
    }
}

/// A bordered structured key-value inspector list with aligned label column and 1 px hairlines.
pub struct DescriptionList {
    key: Option<Key>,
    label_width: f32,
    rows: Vec<DescriptionRow>,
}

impl DescriptionList {
    /// Creates a description list from `rows`.
    pub fn new(rows: impl IntoIterator<Item = DescriptionRow>) -> DescriptionList {
        DescriptionList {
            key: None,
            label_width: 120.0,
            rows: rows.into_iter().collect(),
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the fixed width of the muted key label column (default `120.0`, clamped to at least
    /// `64.0`; non-finite values are ignored).
    pub fn label_width(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.label_width = px.max(64.0);
        }
        self
    }

    /// Builds the description list element.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut list = card_frame(t, CardStyle::Panel, col())
            .w_full()
            .role(Role::List)
            .clip();
        if let Some(k) = self.key {
            list = list.key(k);
        }

        for (i, item) in self.rows.into_iter().enumerate() {
            if i > 0 {
                list = list.child(Divider::horizontal().build(cx));
            }
            let val_el: El<S> = if let Some(tone) = item.badge_tone {
                Tag::new(item.value).tone(tone).build(cx)
            } else {
                let mut v = text(item.value)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong);
                if item.mono {
                    v = v.family(Family::Mono);
                }
                v
            };

            list = list.child(
                row()
                    .w_full()
                    .role(Role::ListItem)
                    .align(Align::Center)
                    .gap(12.0)
                    .pad_xy(12.0, 9.0)
                    .child(
                        text(item.label)
                            .w(self.label_width)
                            .shrink(0.0)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(row().grow(1.0).align(Align::Center).child(val_el)),
            );
        }

        list
    }
}
