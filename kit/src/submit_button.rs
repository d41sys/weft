//! [`SubmitButton`]: the button that sends a form. It knows when its form is sending, shows the
//! spinner (and the pending words, if any) while it is, and ignores presses until it is done, so
//! a double press never sends twice.

use std::rc::Rc;

use weft::{Act, Builtin, Cx, El, Key};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::form::FormModel;
use crate::look::Action;

/// The button that sends a form: a [`Button`] (primary by default) bound to the form's
/// [`FormModel`]. While the form is pending it shows its spinner and, if given, the
/// [`SubmitButton::pending_label`], says it is busy, keeps its place in the focus order and does
/// nothing when pressed. Inside a [`Form`](crate::Form) it is bound and pressed for you; on its own,
/// bind it with [`SubmitButton::bind`] and give it [`SubmitButton::on_press`].
pub struct SubmitButton<S> {
    pub(crate) key: Key,
    label: String,
    pending_label: Option<String>,
    pending: bool,
    variant: ButtonVariant,
    size: ButtonSize,
    icon: Option<Builtin>,
    disabled: bool,
    get: Option<fn(&mut S) -> &mut FormModel>,
    pub(crate) on_press: Option<Action<S>>,
}

impl<S: 'static> SubmitButton<S> {
    /// A submit button keyed `key` with these words.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> SubmitButton<S> {
        SubmitButton {
            key: key.into(),
            label: label.into(),
            pending_label: None,
            pending: false,
            variant: ButtonVariant::Primary,
            size: ButtonSize::Medium,
            icon: None,
            disabled: false,
            get: None,
            on_press: None,
        }
    }

    /// The words while the form is sending (the usual words by default).
    pub fn pending_label(mut self, words: impl Into<String>) -> Self {
        self.pending_label = Some(words.into());
        self
    }

    /// Shows it as sending whatever the model says, for a send the form does not track.
    pub fn pending(mut self, on: bool) -> Self {
        self.pending |= on;
        self
    }

    /// Sets the button's variant (primary by default).
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the button's size (medium by default).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// A picture before the words.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Dims it and takes no presses.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Follows the form model `get` finds in the state: pending while it is, and a press while
    /// it is pending does nothing. Outside a [`Form`](crate::Form) the app starts a send with
    /// [`FormModel::begin`].
    pub fn bind(mut self, model: &FormModel, get: fn(&mut S) -> &mut FormModel) -> Self {
        self.pending |= model.is_pending();
        self.get = Some(get);
        self
    }

    /// Ignores presses while the model `get` finds is pending (the [`Form`](crate::Form) has
    /// already taken the model's state).
    pub(crate) fn bind_get(mut self, get: fn(&mut S) -> &mut FormModel) -> Self {
        self.get = Some(get);
        self
    }

    /// Runs when it is pressed while its form is not sending.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let words = match (&self.pending_label, self.pending) {
            (Some(w), true) => w.clone(),
            _ => self.label.clone(),
        };
        let both = self.pending_label.map(|w| (self.label, w));
        let mut b = Button::new(self.key, words)
            .busy_words(both)
            .variant(self.variant)
            .size(self.size)
            .loading(self.pending)
            .disabled(self.disabled);
        if let Some(g) = self.icon {
            b = b.icon(g);
        }
        if let Some(f) = self.on_press {
            let get = self.get;
            b = b.on_press(move |s, a| {
                if get.is_some_and(|g| g(s).is_pending()) {
                    return;
                }
                f(s, a);
            });
        }
        b.build(cx)
    }
}
