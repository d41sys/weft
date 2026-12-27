//! [`LimitedTextArea`]: a text area that counts towards a limit and never stops the typing.

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Key, Role, col, row, text};

use crate::choice::Tone;
use crate::look::{Handler, Travel, quick, switch_in, tone_color};
use crate::text_input::Textarea;

/// The words of a [`LimitedTextArea`]; `{n}` is replaced by the number.
#[derive(Clone, Debug)]
pub struct LimitLabels {
    /// Said near the limit, with the characters left (`"{n} left"`).
    pub near: String,
    /// Said past the limit, with the characters too many (`"{n} too many"`).
    pub over: String,
}

/// A [`Textarea`] with a count against a limit: quiet at first, a warning with the characters
/// left near the limit, and past it the danger colour with how many are too many. What is typed
/// or pasted always goes in; the app refuses it on submit. Keyed `{key}`; the area is
/// `{key}:area`, the count `{key}:count`.
pub struct LimitedTextArea<S> {
    key: Key,
    label: String,
    value: String,
    limit: usize,
    warn_at: f32,
    labels: LimitLabels,
    placeholder: String,
    min_height: f32,
    disabled: bool,
    on_change: Option<Handler<S, String>>,
}

impl<S: 'static> LimitedTextArea<S> {
    /// An area named `label` holding `value`, meant to hold at most `limit` characters.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        value: impl Into<String>,
        limit: usize,
        labels: LimitLabels,
    ) -> LimitedTextArea<S> {
        LimitedTextArea {
            key: key.into(),
            label: label.into(),
            value: value.into(),
            limit,
            warn_at: 0.9,
            labels,
            placeholder: String::new(),
            min_height: 84.0,
            disabled: false,
            on_change: None,
        }
    }

    /// The share of the limit from which it warns (`0.9` unless told otherwise).
    pub fn warn_at(mut self, share: f32) -> Self {
        if share.is_finite() {
            self.warn_at = share.clamp(0.0, 1.0);
        }
        self
    }

    /// Shown while the area is empty.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// The least height of the area, in px.
    pub fn min_height(mut self, px: f32) -> Self {
        self.min_height = px;
        self
    }

    /// Takes no input when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs with the text after each edit.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the text area element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let used = self.value.chars().count();
        let over = used > self.limit;
        let near = !over && used as f64 >= self.limit as f64 * f64::from(self.warn_at);
        let ink = if over {
            c.danger
        } else if near {
            tone_color(t, Tone::Warning)
        } else {
            c.text_muted
        };
        let mut area = Textarea::new(self.key, self.label, self.value)
            .placeholder(self.placeholder)
            .min_height(self.min_height)
            .invalid(over)
            .disabled(self.disabled);
        if let Some(f) = self.on_change {
            area = area.on_change(move |s, a, v| f(s, a, v));
        }

        // The line under the area keeps its height, so nothing moves when the words come.
        let mut said = row().grow(1.0).min_w(0.0);
        if near || over {
            let (words, n, state) = if over {
                (&self.labels.over, used - self.limit, "over")
            } else {
                (&self.labels.near, self.limit - used, "near")
            };
            let words = words.replace("{n}", &n.to_string());
            said = said.child(switch_in(
                format!("{key}:words:{state}"),
                Travel::Swap,
                t,
                text(words.clone())
                    .role(Role::Status)
                    .label(words)
                    .font_size(t.text.xs.size)
                    .tabular_nums()
                    .color(ink),
            ));
        }
        col()
            .key(format!("{key}:limited"))
            .w_full()
            .gap(t.spacing.s1)
            .child(area.build(cx))
            .child(
                row()
                    .w_full()
                    .h(t.text.xs.line)
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(said)
                    .child(
                        text(format!("{used} / {}", self.limit))
                            .key(format!("{key}:count"))
                            .font_size(t.text.xs.size)
                            .tabular_nums()
                            .animate(quick(t))
                            .color(ink),
                    ),
            )
    }
}
