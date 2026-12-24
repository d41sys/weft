//! [`MaskedInput`]: a field with a pattern of the app's own.

use std::rc::Rc;

use weft::{Act, Builtin, Cx, El, Key};

use crate::input_shell::{InputShell, InputSize};
use crate::look::{Action, Handler};
use crate::masked::mask::InputMask;
use crate::masked::shaped::{MaskedModel, Refusal, Shaped, with_words};

/// A field that keeps what is typed in the shape of an [`InputMask`]: the literals are written
/// for the person, the caret stays where the edit was, and the placeholder fills in. Keyed
/// `{key}` (the frame) and `{key}:input`.
pub struct MaskedInput<S> {
    key: Key,
    label: String,
    mask: InputMask,
    value: String,
    template: Option<String>,
    words: Option<String>,
    refusal: Refusal,
    size: InputSize,
    leading: Option<Builtin>,
    disabled: bool,
    on_change: Option<Handler<S, String>>,
    on_submit: Option<Action<S>>,
}

impl<S: 'static> MaskedInput<S> {
    /// A field named `label` for tools that takes what `mask` takes.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, mask: InputMask) -> MaskedInput<S> {
        MaskedInput {
            key: key.into(),
            label: label.into(),
            mask,
            value: String::new(),
            template: None,
            words: None,
            refusal: Refusal::default(),
            size: InputSize::Medium,
            leading: None,
            disabled: false,
            on_change: None,
            on_submit: None,
        }
    }

    /// The text of the field; it is put in the shape of the mask.
    pub fn value(mut self, value: &str) -> Self {
        self.value = value.to_string();
        self
    }

    /// The placeholder that fills in, one character for each of the mask's places and literals
    /// (`"DD/MM/YYYY"`). By default the literals with `_` in the places.
    pub fn template(mut self, words: impl Into<String>) -> Self {
        self.template = Some(words.into());
        self
    }

    /// Why the answer is not accepted, shown under the field while the model is refused.
    pub fn error(mut self, words: impl Into<String>) -> Self {
        self.words = Some(words.into());
        self
    }

    /// Sets the height ([`InputSize::Medium`] unless told otherwise).
    pub fn size(mut self, size: InputSize) -> Self {
        self.size = size;
        self
    }

    /// Adds a muted picture before the text.
    pub fn leading_icon(mut self, glyph: Builtin) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// Takes no input when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs with the shaped text after each edit.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Runs on Enter.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// The field shows and changes the model `get` finds in the state; `on_change`, when given
    /// before, hears each new text as well.
    pub fn bind(mut self, model: &MaskedModel, get: fn(&mut S) -> &mut MaskedModel) -> Self {
        self.value = model.text().to_string();
        self.refusal = model.refusal();
        let then = self.on_change.take();
        self.on_change = Some(Rc::new(move |s, a, next: String| {
            get(s).set(next.clone());
            if let Some(f) = &then {
                f(s, a, next);
            }
        }));
        self
    }

    /// Builds the field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let key = self.key.as_str().to_string();
        let field_key = format!("{key}:input");
        let words = self.words.filter(|_| self.refusal.on);
        let template = self.template.unwrap_or_else(|| self.mask.template('_'));
        let focused = !self.disabled && cx.focus_within(&key);
        let mut field = Shaped::new(field_key, self.label, self.mask, &self.value);
        field.template = template;
        field.size = self.size;
        field.disabled = self.disabled;
        field.invalid = self.refusal.on;
        field.describe = words.clone();
        field.on_edit = self.on_change;
        field.on_submit = self.on_submit;
        let mut shell = InputShell::new()
            .key(self.key)
            .size(self.size)
            .focused(focused)
            .invalid(self.refusal.on)
            .disabled(self.disabled);
        if let Some(glyph) = self.leading {
            shell = shell.leading_icon(glyph);
        }
        let shell = shell.child(field.build(cx)).build(cx).w_full();
        with_words(cx, &key, shell, words.as_deref(), self.refusal.attempts)
    }
}
