//! What the shaped fields share: the refusal a model keeps, the field that reshapes what is
//! typed, the ghost of its placeholder, and the words under a refused one.

use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Align, Builtin, Color, Cx, El, FIELD_TEXT_INSET, KeyEvent, Role, col, icon, row, text,
    text_field,
};

use crate::input_shell::InputSize;
use crate::look::{Action, Handler, expand_spring, quick};
use crate::masked::mask::InputMask;

/// Whether the last submit of a field was refused, and how many have been (each one shakes the
/// field once).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub attempts: u64,
    pub on: bool,
}

impl Refusal {
    pub(crate) fn refuse(&mut self) {
        self.attempts = self.attempts.wrapping_add(1);
        self.on = true;
    }
}

/// The text of a shaped field and whether it was refused: what [`MaskedInput`], [`IbanField`]
/// and [`AddressField`] need the app to keep.
///
/// [`MaskedInput`]: crate::MaskedInput
/// [`IbanField`]: crate::IbanField
/// [`AddressField`]: crate::AddressField
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MaskedModel {
    text: String,
    refusal: Refusal,
}

impl MaskedModel {
    /// A model that starts with `text`.
    pub fn new(text: impl Into<String>) -> MaskedModel {
        MaskedModel {
            text: text.into(),
            refusal: Refusal::default(),
        }
    }

    /// The text in the field, literals and all.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Sets the text, which takes the refusal away.
    pub fn set(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.refusal.on = false;
    }

    /// The answer is not accepted: the field shakes and shows why, until something is typed.
    pub fn refuse(&mut self) {
        self.refusal.refuse();
    }

    /// Refuses unless `ok`; gives `ok` back, for a submit.
    pub fn require(&mut self, ok: bool) -> bool {
        if !ok {
            self.refuse();
        }
        ok
    }

    /// Whether the field shows its refusal.
    pub fn refused(&self) -> bool {
        self.refusal.on
    }

    pub(crate) fn refusal(&self) -> Refusal {
        self.refusal
    }
}

/// `control` with the words that say why it was refused under it, and the shake of each refusal.
pub(crate) fn with_words<S: 'static>(
    cx: &Cx,
    key: &str,
    control: El<S>,
    words: Option<&str>,
    attempts: u64,
) -> El<S> {
    let t = cx.theme();
    let mut out = col()
        .key(format!("{key}:box"))
        .w_full()
        .gap(t.spacing.s1)
        .child(control.shake(attempts));
    if let Some(words) = words.filter(|w| !w.is_empty()) {
        out = out.child(
            row()
                .key(format!("{key}:error"))
                .role(Role::Alert)
                .label(words)
                .gap(t.spacing.s1)
                .align(Align::Center)
                .enter(
                    Transition::fade(expand_spring())
                        .offset(0.0, -5.0)
                        .blur(2.0),
                )
                .exit(Transition::fade(quick(t)).offset(0.0, -3.0))
                .child(
                    icon(Builtin::CircleAlert)
                        .size(13.0)
                        .color(t.colors.danger)
                        .el()
                        .shrink(0.0),
                )
                .child(
                    text(words)
                        .font_size(t.text.xs.size)
                        .color(t.colors.danger)
                        .shrink(1.0),
                ),
        );
    }
    out
}

/// What a shaped field is told about an edit before the mask is: `true` when the app's model
/// has taken it in its own way.
pub(crate) type Intercept<S> = Rc<dyn Fn(&mut S, &mut Act, &str, &str) -> bool>;

/// One text field that keeps what is typed in the shape of a mask.
pub(crate) struct Shaped<S> {
    pub key: String,
    pub label: String,
    pub mask: InputMask,
    /// The text to show, already in the shape of the mask.
    pub text: String,
    /// What is shown where nothing is typed yet, character for character.
    pub template: String,
    pub size: InputSize,
    pub disabled: bool,
    pub invalid: bool,
    pub ink: Option<Color>,
    pub describe: Option<String>,
    pub on_edit: Option<Handler<S, String>>,
    pub intercept: Option<Intercept<S>>,
    pub on_submit: Option<Action<S>>,
    /// Backspace with nothing left to delete.
    pub on_empty_back: Option<Action<S>>,
}

impl<S: 'static> Shaped<S> {
    pub(crate) fn new(key: String, label: String, mask: InputMask, text: &str) -> Shaped<S> {
        let text = mask.apply(text);
        Shaped {
            key,
            label,
            mask,
            text,
            template: String::new(),
            size: InputSize::Medium,
            disabled: false,
            invalid: false,
            ink: None,
            describe: None,
            on_edit: None,
            intercept: None,
            on_submit: None,
            on_empty_back: None,
        }
    }

    /// The field over the ghost of its template.
    pub(crate) fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = self.size.text_size(t);
        let mut stack = row()
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .align(Align::Center)
            .clip();
        let typed = self.text.chars().count();
        let rest: String = self.template.chars().skip(typed).collect();
        if !rest.is_empty() {
            let part = |words: &str, color: Color| {
                text(words)
                    .font_size(size)
                    .tabular_nums()
                    .color(color)
                    .max_lines(1)
                    .shrink(0.0)
            };
            stack = stack.child(
                row()
                    .absolute()
                    .left(FIELD_TEXT_INSET)
                    .top(0.0)
                    .bottom(0.0)
                    .align(Align::Center)
                    .a11y_hidden(true)
                    .child(part(&self.text, Color::TRANSPARENT))
                    .child(part(&rest, c.text_faint)),
            );
        }
        let mut field = text_field(self.key.clone())
            .label(self.label)
            .value(&self.text)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .align(Align::Center)
            .font_size(size)
            .tabular_nums()
            .color(self.ink.unwrap_or(c.text_strong))
            .focus_ring(Color::TRANSPARENT)
            .invalid(self.invalid)
            .disabled(self.disabled);
        if let Some(words) = self.describe {
            field = field.describe(words);
        }
        if let Some(f) = self.on_submit {
            field = field.on_submit(move |s, a| f(s, a));
        }
        if let Some(f) = self.on_empty_back.filter(|_| self.text.is_empty()) {
            field = field.on_key_with(move |s, a, ev: &KeyEvent| {
                let back = ev.key.as_str() == "Backspace";
                if back {
                    f(s, a);
                }
                back
            });
        }
        if !self.disabled {
            let (old, mask, key) = (self.text, self.mask, self.key);
            let selection = cx.selection(&key).map(|s| (s.anchor, s.head));
            let (edit, intercept) = (self.on_edit, self.intercept);
            field = field.on_change(move |s, a, typed: &str| {
                if intercept.as_ref().is_some_and(|f| f(s, a, &old, typed)) {
                    return;
                }
                let (next, caret) = mask.edit(&old, selection, typed);
                a.set_caret(key.as_str(), caret);
                if let Some(f) = &edit {
                    f(s, a, next);
                }
            });
        }
        stack.child(field)
    }
}
