//! [`TokenInput`]: text with tokens in it, each picked from a list a character opens.

use std::ops::Range;
use std::rc::Rc;

use weft::{Act, Align, Color, Cx, El, Key, Mark, text_field};

use crate::input_shell::InputShell;
use crate::look::{Handler, input_font_size};
use crate::suggest::{Suggest, SuggestEvent, SuggestModel, Suggestion, Trigger};

/// What a [`TokenInput`] needs the app to keep: the text, the tokens in it (marks, by bytes of
/// the text) and the list's own state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TokenInputModel {
    text: String,
    marks: Vec<Mark>,
    suggest: SuggestModel,
}

impl TokenInputModel {
    /// An empty text.
    pub fn new() -> TokenInputModel {
        TokenInputModel::default()
    }

    /// The text, tokens as they are written.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The tokens: their kind, payload and place.
    pub fn tokens(&self) -> &[Mark] {
        &self.marks
    }

    /// Sets the text and its tokens; a token that does not lie in the text is dropped.
    pub fn set(&mut self, text: impl Into<String>, marks: impl IntoIterator<Item = Mark>) {
        self.text = text.into();
        self.marks = marks.into_iter().collect();
        self.prune();
    }

    /// The text with every token replaced by what `value` says of it.
    pub fn filled(&self, value: impl Fn(&Mark) -> String) -> String {
        let mut marks: Vec<&Mark> = self.marks.iter().collect();
        marks.sort_by_key(|m| m.range.start);
        let mut out = String::new();
        let mut at = 0;
        for m in marks {
            if let Some(plain) = self.text.get(at..m.range.start) {
                out.push_str(plain);
                out.push_str(&value(m));
                at = m.range.end;
            }
        }
        out.push_str(self.text.get(at..).unwrap_or(""));
        out
    }

    fn prune(&mut self) {
        let text = &self.text;
        self.marks.retain(|m| text.get(m.range.clone()).is_some());
    }

    /// Words put in the place of `range`; tokens after it move with the text.
    fn replace(&mut self, range: Range<usize>, with: &str) {
        if self.text.get(range.clone()).is_none() {
            return;
        }
        self.text.replace_range(range.clone(), with);
        self.marks.retain_mut(|m| {
            if m.range.start >= range.end {
                let shift = |x: usize| x - range.len() + with.len();
                m.range = shift(m.range.start)..shift(m.range.end);
                true
            } else {
                m.range.end <= range.start
            }
        });
        self.prune();
    }

    fn suggested(&mut self, ev: SuggestEvent) {
        if let SuggestEvent::Replace { range, with } = &ev {
            self.replace(range.clone(), with);
        }
        self.suggest.apply(ev);
    }
}

type Source = Rc<dyn Fn(char) -> Vec<Suggestion>>;

/// A field of one line whose text can hold tokens (variables, mentions): typing a trigger
/// character opens a list at the caret, and the choice goes in as one unit that the caret
/// steps over and Backspace takes whole. Keyed `{key}` and `{key}:input`.
pub struct TokenInput<S> {
    key: Key,
    label: String,
    list_label: String,
    empty: String,
    triggers: Vec<Trigger>,
    source: Source,
    placeholder: String,
    disabled: bool,
    on_change: Option<Handler<S, String>>,
    model: TokenInputModel,
    get: Option<fn(&mut S) -> &mut TokenInputModel>,
}

impl<S: 'static> TokenInput<S> {
    /// A field named `label`; the list is named `list_label` and says `empty` when nothing
    /// fits. `source` gives the choices of each trigger; give them a
    /// [`mark`](Suggestion::mark) to make tokens.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        list_label: impl Into<String>,
        empty: impl Into<String>,
        triggers: impl IntoIterator<Item = Trigger>,
        source: impl Fn(char) -> Vec<Suggestion> + 'static,
    ) -> TokenInput<S> {
        TokenInput {
            key: key.into(),
            label: label.into(),
            list_label: list_label.into(),
            empty: empty.into(),
            triggers: triggers.into_iter().collect(),
            source: Rc::new(source),
            placeholder: String::new(),
            disabled: false,
            on_change: None,
            model: TokenInputModel::default(),
            get: None,
        }
    }

    /// Shown while the field is empty.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// Takes no input when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs with the text after each edit a person makes in the field.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// The field shows and changes the model `get` finds in the state.
    pub fn bind(
        mut self,
        model: &TokenInputModel,
        get: fn(&mut S) -> &mut TokenInputModel,
    ) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Builds the token field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let field_key = format!("{key}:input");
        let focused = !self.disabled && cx.focus_within(&key);
        let mut field = text_field(field_key.clone())
            .label(self.label)
            .value(&self.model.text)
            .marks(&self.model.marks)
            .placeholder(&self.placeholder)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .align(Align::Center)
            .font_size(input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT)
            .disabled(self.disabled);
        if let (Some(get), false) = (self.get, self.disabled) {
            let changed = self.on_change;
            field = field
                .on_change(move |s, a, v: &str| {
                    get(s).text = v.to_string();
                    if let Some(f) = &changed {
                        f(s, a, v.to_string());
                    }
                })
                .on_marks(move |s, _, marks: &[Mark]| {
                    let model = get(s);
                    model.marks = marks.to_vec();
                    model.prune();
                });
            let source = self.source;
            field = Suggest::new(
                field_key,
                self.list_label,
                self.empty,
                self.triggers,
                move |ch| source(ch),
            )
            .text(&self.model.text)
            .marks(&self.model.marks)
            .state(&self.model.suggest)
            .on_event(move |s: &mut S, _, ev| get(s).suggested(ev))
            .wrap(field, cx);
        }
        InputShell::new()
            .key(self.key)
            .focused(focused)
            .disabled(self.disabled)
            .child(field)
            .build(cx)
            .w_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(range: Range<usize>, payload: &str) -> Mark {
        Mark::new(range, "var", payload)
    }

    #[test]
    fn tokens_are_filled_in_and_move_with_replaced_words() {
        let mut m = TokenInputModel::new();
        m.set("Hi {name}, /x", [mark(3..9, "name"), mark(40..42, "gone")]);
        assert_eq!(m.tokens().len(), 1);
        assert_eq!(m.filled(|t| t.payload.to_uppercase()), "Hi NAME, /x");
        m.replace(0..2, "Hello");
        assert_eq!(m.text(), "Hello {name}, /x");
        assert_eq!(m.tokens()[0].range, 6..12);
        m.replace(7..8, "");
        assert!(m.tokens().is_empty(), "a token written over is gone");
    }
}
