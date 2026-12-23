//! Editable multi-tag [`TagInput`] control (`Enter`/`,` adds a tag,
//! `Backspace` on empty input removes the last tag).

use std::rc::Rc;

use weft::motion::Transition;
use weft::{Act, Align, Color, Cx, El, Key, KeyEvent, el, text_field, wrap_row};

use crate::input_shell::InputShell;
use crate::look::{Handler, Inset, expand_spring, pop_spring, quick};
use crate::tag::{Tag, TagSize};

/// Multi-tag pill input: displays existing tags as removable [`Tag`](crate::Tag) pills alongside an inline
/// input field. Pressing `Enter` or `,` commits a new tag; pressing `Backspace` on an empty draft
/// removes the last tag.
pub struct TagInput<S> {
    key: Key,
    label: String,
    tags: Vec<String>,
    draft: String,
    placeholder: String,
    disabled: bool,
    on_draft: Option<Handler<S, String>>,
    on_add: Option<Handler<S, String>>,
    on_remove: Option<Handler<S, usize>>,
}

impl<S: 'static> TagInput<S> {
    /// Creates a tag input displaying `tags` and the current uncommitted `draft`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        tags: impl IntoIterator<Item = impl Into<String>>,
        draft: impl Into<String>,
    ) -> TagInput<S> {
        TagInput {
            key: key.into(),
            label: label.into(),
            tags: tags.into_iter().map(Into::into).collect(),
            draft: draft.into(),
            placeholder: "Add tag…".to_string(),
            disabled: false,
            on_draft: None,
            on_add: None,
            on_remove: None,
        }
    }

    /// Sets the inline input placeholder text.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Called whenever the uncommitted draft text changes.
    pub fn on_draft(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_draft = Some(Rc::new(f));
        self
    }

    /// Called when a new trimmed non-empty tag is committed via `Enter` or `,`.
    pub fn on_add(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_add = Some(Rc::new(f));
        self
    }

    /// Called with the index of a tag removed via its `×` button or `Backspace`.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Builds the tag input element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let focused = !self.disabled && cx.focus_within(self.key.as_str());
        let tag_count = self.tags.len();

        // The tags sit as far in from the frame as a field's buttons, on every side, their
        // corners concentric with it, and as far apart as from its line.
        let nest = Inset::of(t);
        let apart = nest.pad(1.0);
        let chip_h = TagSize::Large.height();
        let mut inner = wrap_row().w_full().align(Align::Center).gap(apart);
        // A chip is known by its words, so the one removed is the one that leaves and the
        // others glide into the room it gave up.
        let mut seen: Vec<String> = Vec::with_capacity(tag_count);
        for (i, tag) in self.tags.into_iter().enumerate() {
            let again = seen.iter().filter(|w| **w == tag).count();
            let chip_key = format!("{}:chip:{again}:{tag}", self.key);
            seen.push(tag.clone());
            let mut chip = Tag::new(tag)
                .size(TagSize::Large)
                .radius(nest.radius)
                .key(format!("{}:tag:{i}", self.key));
            if !self.disabled
                && let Some(on_remove) = &self.on_remove
            {
                let f = Rc::clone(on_remove);
                chip = chip.on_remove(move |s, a| f(s, a, i));
            }
            inner = inner.child(
                el().key(chip_key)
                    .shrink(0.0)
                    .animate(expand_spring())
                    .enter(Transition::fade(pop_spring()).scale(0.9).blur(2.0))
                    .exit(Transition::fade(quick(t)).scale(0.9).blur(2.0))
                    .child(chip.build(cx)),
            );
        }

        let mut field = text_field(format!("{}:input", self.key))
            .label(self.label)
            .value(&self.draft)
            .placeholder(&self.placeholder)
            .min_w(84.0)
            .grow(1.0)
            // It glides along with the chips before it, so none is drawn over the words.
            .animate(expand_spring())
            .h(chip_h)
            .pad_xy(t.spacing.s2 - apart, 0.0)
            .align(Align::Center)
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT)
            .disabled(self.disabled);

        if !self.disabled {
            let on_draft_c = self.on_draft.clone();
            let on_add_c = self.on_add.clone();
            field = field.on_change(move |s, a, next| {
                if let Some(stripped) = next.strip_suffix(',') {
                    let trimmed = stripped.trim();
                    if !trimmed.is_empty()
                        && let Some(ref f) = on_add_c
                    {
                        f(s, a, trimmed.to_string());
                    }
                    if let Some(ref fd) = on_draft_c {
                        fd(s, a, String::new());
                    }
                } else if let Some(ref fd) = on_draft_c {
                    fd(s, a, next.to_string());
                }
            });

            let draft_now = self.draft.clone();
            let on_add_k = self.on_add;
            let on_draft_k = self.on_draft;
            let on_remove_k = self.on_remove;
            field = field.on_key_with(move |s, a, ev: &KeyEvent| match ev.key.as_str() {
                "Enter" => {
                    let trimmed = draft_now.trim();
                    if !trimmed.is_empty() {
                        if let Some(ref f) = on_add_k {
                            f(s, a, trimmed.to_string());
                        }
                        if let Some(ref fd) = on_draft_k {
                            fd(s, a, String::new());
                        }
                        true
                    } else {
                        false
                    }
                }
                "Backspace" if draft_now.is_empty() && tag_count > 0 => {
                    if let Some(ref f) = on_remove_k {
                        f(s, a, tag_count - 1);
                    }
                    true
                }
                _ => false,
            });
        }

        inner = inner.child(field);

        InputShell::new()
            .key(self.key)
            .multiline(true)
            .focused(focused)
            .disabled(self.disabled)
            .pad_x(nest.pad(1.0), nest.pad(1.0))
            .pad_y(nest.pad(1.0))
            .child(inner)
            .build(cx)
            .w_full()
    }
}
