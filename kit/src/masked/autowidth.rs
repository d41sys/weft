//! [`AutoWidthInput`]: a field as wide as what is in it.

use std::rc::Rc;

use weft::motion::Motion;
use weft::{Act, Align, Color, Cx, El, FIELD_TEXT_INSET, Key, row, text, text_field};

use crate::input_shell::InputShell;
use crate::look::{Action, Handler, input_font_size};

/// A field that is as wide as its text (or, empty, its placeholder), from
/// [`min_width`](AutoWidthInput::min_width) to [`max_width`](AutoWidthInput::max_width); past
/// that the text scrolls. Keyed `{key}` and `{key}:input`.
pub struct AutoWidthInput<S> {
    key: Key,
    label: String,
    value: String,
    placeholder: String,
    min: f32,
    max: f32,
    disabled: bool,
    on_change: Option<Handler<S, String>>,
    on_submit: Option<Action<S>>,
}

impl<S: 'static> AutoWidthInput<S> {
    /// A field named `label` holding `value`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> AutoWidthInput<S> {
        AutoWidthInput {
            key: key.into(),
            label: label.into(),
            value: value.into(),
            placeholder: String::new(),
            min: 24.0,
            max: 320.0,
            disabled: false,
            on_change: None,
            on_submit: None,
        }
    }

    /// Shown while the field is empty, and as wide as the field then is.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// The least width of the text, in px.
    pub fn min_width(mut self, px: f32) -> Self {
        self.min = if px.is_finite() { px.max(0.0) } else { 0.0 };
        self
    }

    /// The most width of the text, in px.
    pub fn max_width(mut self, px: f32) -> Self {
        self.max = if px.is_finite() { px.max(0.0) } else { 320.0 };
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

    /// Runs on Enter.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// Builds the field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let size = input_font_size(t);
        let focused = !self.disabled && cx.focus_within(&key);
        let measured = if self.value.is_empty() {
            &self.placeholder
        } else {
            &self.value
        };
        let mut field = text_field(format!("{key}:input"))
            .label(self.label)
            .value(&self.value)
            .placeholder(&self.placeholder)
            .absolute()
            .left(0.0)
            .right(0.0)
            .top(0.0)
            .bottom(0.0)
            .align(Align::Center)
            .font_size(size)
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT)
            .disabled(self.disabled);
        if let Some(f) = self.on_change {
            field = field.on_change(move |s, a, v: &str| f(s, a, v.to_string()));
        }
        if let Some(f) = self.on_submit {
            field = field.on_submit(move |s, a| f(s, a));
        }
        // The text once more, unseen, gives the box its width; spaces at the end count.
        let sizer = text(measured.replace(' ', "\u{a0}"))
            .font_size(size)
            .color(Color::TRANSPARENT)
            .max_lines(1)
            .min_w(self.min)
            .max_w(self.max.max(self.min))
            .a11y_hidden(true);
        let stack = row()
            .h_full()
            .align(Align::Center)
            // Room for the field's inset at each end and for the caret.
            .pad_xy(FIELD_TEXT_INSET + 1.0, 0.0)
            .child(sizer)
            .child(field);
        InputShell::new()
            .key(self.key)
            .focused(focused)
            .disabled(self.disabled)
            .child(stack)
            .build(cx)
            // The width follows the text at once: typing is never behind an easing box.
            .animate(Motion::ease(0.0))
    }
}
