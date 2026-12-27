//! [`IbanField`]: an international bank account number.

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Key, row, text};

use crate::input_shell::{InputShell, InputSize};
use crate::look::{Action, Handler};
use crate::masked::checks::{IBAN_LENGTHS, iban_ok};
use crate::masked::mask::InputMask;
use crate::masked::shaped::{MaskedModel, Refusal, Shaped, with_words};

/// A field for an international bank account number: upper case, in groups of four, as long as
/// its country says, with how far it is at the end. Check it with [`iban_ok`] on submit
/// ([`MaskedModel::require`]). Keyed `{key}` and `{key}:input`.
pub struct IbanField<S> {
    key: Key,
    label: String,
    lengths: Vec<(String, usize)>,
    value: String,
    template: Option<String>,
    words: Option<String>,
    refusal: Refusal,
    disabled: bool,
    on_change: Option<Handler<S, String>>,
    on_submit: Option<Action<S>>,
}

impl<S: 'static> IbanField<S> {
    /// A field named `label` with the lengths of [`IBAN_LENGTHS`].
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> IbanField<S> {
        IbanField {
            key: key.into(),
            label: label.into(),
            lengths: IBAN_LENGTHS
                .iter()
                .map(|(c, n)| (c.to_string(), *n))
                .collect(),
            value: String::new(),
            template: None,
            words: None,
            refusal: Refusal::default(),
            disabled: false,
            on_change: None,
            on_submit: None,
        }
    }

    /// The length of each country's numbers, instead of [`IBAN_LENGTHS`].
    pub fn lengths(mut self, lengths: impl IntoIterator<Item = (String, usize)>) -> Self {
        self.lengths = lengths.into_iter().collect();
        self
    }

    /// The text of the field.
    pub fn value(mut self, value: &str) -> Self {
        self.value = value.to_string();
        self
    }

    /// What is shown before anything is typed, filling in as it is (`"GB00 BANK 0000"`).
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.template = Some(words.into());
        self
    }

    /// Why the number is not accepted, shown while the model is refused.
    pub fn error(mut self, words: impl Into<String>) -> Self {
        self.words = Some(words.into());
        self
    }

    /// Takes no input when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs with the grouped text after each edit.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Runs on Enter.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// The field shows and changes the model `get` finds in the state.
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
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let country: String = self
            .value
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .take(2)
            .map(|ch| ch.to_ascii_uppercase())
            .collect();
        let length = self
            .lengths
            .iter()
            .find(|(c, _)| *c == country)
            .map(|(_, n)| (*n).clamp(5, 34));
        let mask = iban_mask(length.unwrap_or(34));
        let typed = mask.strip(&self.value).chars().count();
        let good = iban_ok(&self.value, &self.lengths);
        let words = self.words.filter(|_| self.refusal.on);
        let focused = !self.disabled && cx.focus_within(&key);

        let mut field = Shaped::new(format!("{key}:input"), self.label, mask, &self.value);
        field.template = self.template.unwrap_or_default();
        field.disabled = self.disabled;
        field.invalid = self.refusal.on;
        field.describe = words.clone();
        field.on_edit = self.on_change;
        field.on_submit = self.on_submit;

        let mut shell = InputShell::new()
            .key(self.key)
            .size(InputSize::Medium)
            .focused(focused)
            .invalid(self.refusal.on)
            .disabled(self.disabled)
            .child(field.build(cx));
        if let Some(n) = length {
            shell = shell.child(
                row().shrink(0.0).align(Align::Center).child(
                    text(format!("{typed}/{n}"))
                        .key(format!("{key}:count"))
                        .font_size(t.text.xs.size)
                        .tabular_nums()
                        .color(if good { c.success } else { c.text_muted }),
                ),
            );
        }
        let shell = shell.build(cx).w_full();
        with_words(cx, &key, shell, words.as_deref(), self.refusal.attempts)
    }
}

/// Groups of four: two letters, two digits, then letters and digits up to `length`.
fn iban_mask(length: usize) -> InputMask {
    let mut pattern = String::new();
    for i in 0..length {
        if i > 0 && i % 4 == 0 {
            pattern.push(' ');
        }
        pattern.push(match i {
            0 | 1 => 'a',
            2 | 3 => '9',
            _ => '*',
        });
    }
    InputMask::new(&pattern).uppercase()
}
