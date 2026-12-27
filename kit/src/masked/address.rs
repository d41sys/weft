//! [`AddressField`]: a network address, with or without a prefix length.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, row, text, text_field};

use crate::input_shell::InputShell;
use crate::look::{Action, Handler, Travel, switch_in};
use crate::masked::checks::{AddressKind, address_char, address_version};
use crate::masked::mask::kept;
use crate::masked::shaped::{MaskedModel, Refusal, with_words};

/// A field for an address of a network: it takes only the characters an address has, says which
/// version it has once it is whole (`v4`, `v6`), and can take a prefix length (`/24`). Check it
/// with [`address_version`] on submit ([`MaskedModel::require`]). Keyed `{key}` and
/// `{key}:input`.
pub struct AddressField<S> {
    key: Key,
    label: String,
    kind: AddressKind,
    prefix: bool,
    value: String,
    placeholder: String,
    words: Option<String>,
    refusal: Refusal,
    disabled: bool,
    versions: Option<[String; 2]>,
    on_change: Option<Handler<S, String>>,
    on_submit: Option<Action<S>>,
}

impl<S: 'static> AddressField<S> {
    /// A field named `label` for either version of address, without a prefix.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> AddressField<S> {
        AddressField {
            key: key.into(),
            label: label.into(),
            kind: AddressKind::Any,
            prefix: false,
            value: String::new(),
            placeholder: String::new(),
            words: None,
            refusal: Refusal::default(),
            disabled: false,
            versions: None,
            on_change: None,
            on_submit: None,
        }
    }

    /// Which version of address the field takes.
    pub fn kind(mut self, kind: AddressKind) -> Self {
        self.kind = kind;
        self
    }

    /// What is said at the end of the field once the address is whole, for each version
    /// (`"v4"`, `"v6"`).
    pub fn versions(mut self, four: impl Into<String>, six: impl Into<String>) -> Self {
        self.versions = Some([four.into(), six.into()]);
        self
    }

    /// A prefix length may follow the address.
    pub fn prefix(mut self, on: bool) -> Self {
        self.prefix = on;
        self
    }

    /// The text of the field.
    pub fn value(mut self, value: &str) -> Self {
        self.value = value.to_string();
        self
    }

    /// An example shown while the field is empty.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// Why the address is not accepted, shown while the model is refused.
    pub fn error(mut self, words: impl Into<String>) -> Self {
        self.words = Some(words.into());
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
        let field_key = format!("{key}:input");
        let (kind, prefix) = (self.kind, self.prefix);
        let version = address_version(&self.value, kind, prefix);
        let words = self.words.filter(|_| self.refusal.on);
        let focused = !self.disabled && cx.focus_within(&key);

        let mut field = text_field(field_key.clone())
            .label(self.label)
            .value(&self.value)
            .placeholder(&self.placeholder)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .align(Align::Center)
            .font_size(crate::look::input_font_size(t))
            .tabular_nums()
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT)
            .invalid(self.refusal.on)
            .disabled(self.disabled);
        if let Some(words) = &words {
            field = field.describe(words.clone());
        }
        if let Some(f) = self.on_submit {
            field = field.on_submit(move |s, a| f(s, a));
        }
        if !self.disabled {
            let old = self.value;
            let selection = cx.selection(&field_key).map(|s| (s.anchor, s.head));
            let edit = self.on_change;
            field = field.on_change(move |s, a, typed: &str| {
                let (next, caret) =
                    kept(&old, selection, typed, |ch| address_char(ch, kind, prefix));
                a.set_caret(field_key.as_str(), caret);
                if let Some(f) = &edit {
                    f(s, a, next);
                }
            });
        }

        let mut shell = InputShell::new()
            .key(self.key)
            .focused(focused)
            .invalid(self.refusal.on)
            .disabled(self.disabled)
            .leading_icon(Builtin::Globe)
            .child(field);
        if let Some([four, six]) = self.versions {
            // The slot keeps its width, so the address does not move when the badge comes.
            let mut badge = row().w(crate::look::scaled(t, 18.0)).shrink(0.0).center();
            if let Some(v) = version {
                badge = badge.child(switch_in(
                    format!("{key}:version:{v}"),
                    Travel::Swap,
                    t,
                    text(if v == 4 { four } else { six })
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ));
            }
            shell = shell.child(badge);
        }
        let shell = shell.build(cx).w_full();
        with_words(cx, &key, shell, words.as_deref(), self.refusal.attempts)
    }
}
