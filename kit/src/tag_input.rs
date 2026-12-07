//! Removable [`Chip`] pill and editable multi-tag [`TagInput`] control (`Enter`/`,` adds a tag,
//! `Backspace` on empty input removes the last tag).

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, KeyEvent, Role, el, icon, row, text,
    text_field, wrap_row,
};

use crate::choice::Tone;
use crate::look::{
    Action, Handler, held, hover, hover_surface, pressable, quick, snappy, tone_color, tone_ink,
    tone_tint,
};

/// A compact pill chip with optional leading icon, semantic tone, and removable `×` button.
pub struct Chip<S> {
    key: Option<Key>,
    label: String,
    detail: Option<String>,
    tone: Tone,
    leading: Option<Builtin>,
    press_to_remove: bool,
    on_remove: Option<Action<S>>,
}

impl<S: 'static> Chip<S> {
    /// Creates a chip displaying `label`.
    pub fn new(label: impl Into<String>) -> Chip<S> {
        Chip {
            key: None,
            label: label.into(),
            detail: None,
            tone: Tone::Neutral,
            leading: None,
            press_to_remove: false,
            on_remove: None,
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets optional secondary monospace metadata shown beside the chip label (e.g. token count).
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// Sets the semantic tone (`Neutral`, `Accent`, `Success`, `Warning`, `Danger`).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets a leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// When `true` and [`Self::on_remove`] is set, makes the entire chip a single pressable
    /// remove button carrying the chip's key rather than a nested inner `×` button.
    pub fn press_to_remove(mut self, whole: bool) -> Self {
        self.press_to_remove = whole;
        self
    }

    /// Makes the chip removable with an inline circular `×` button.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Builds the chip element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let ink = tone_ink(t, self.tone);
        let fill = if self.tone == Tone::Neutral {
            c.sunken
        } else {
            tone_tint(t, self.tone)
        };
        let border = if self.tone == Tone::Neutral {
            c.line
        } else {
            tone_color(t, self.tone).with_alpha(if t.scheme.is_dark() { 0.32 } else { 0.22 })
        };

        let mut pill = row()
            .h(24.0)
            .shrink(0.0)
            .align(Align::Center)
            .gap(5.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: if self.on_remove.is_some() && !self.press_to_remove {
                    3.0
                } else {
                    9.0
                },
                bottom: 0.0,
                left: 9.0,
            })
            .radius(t.radii.pill)
            .fill(fill)
            .border(1.0, border);
        if let Some(k) = self.key.clone() {
            pill = pill.key(k);
        }
        if let Some(g) = self.leading {
            pill = pill.child(icon(g).size(12.0).color(ink).el().shrink(0.0));
        }
        pill = pill.child(
            text(self.label.clone())
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(ink),
        );
        if let Some(det) = self.detail {
            pill = pill.child(
                text(det)
                    .family(Family::Mono)
                    .font_size(11.0)
                    .color(c.text_muted),
            );
        }

        if let Some(remove) = self.on_remove {
            if self.press_to_remove {
                pill = pressable(
                    t,
                    pill.role(Role::Button)
                        .pressed_scale(crate::look::PRESS_SCALE)
                        .label(format!("Remove {}", self.label))
                        .hover_fill(hover_surface(t, fill))
                        .pressed_fill(held(t))
                        .animate(quick(t))
                        .child(icon(Builtin::Close).size(11.0).color(c.text_muted).el())
                        .on_press_with(move |s, a| remove(s, a)),
                    false,
                );
            } else {
                let rm_key = self
                    .key
                    .map(|k| format!("{k}:remove"))
                    .unwrap_or_else(|| format!("chip-rm:{}", self.label));
                pill = pill.child(pressable(
                    t,
                    el().key(rm_key)
                        .role(Role::Button)
                        .label(format!("Remove {}", self.label))
                        .size(16.0, 16.0)
                        .shrink(0.0)
                        .center()
                        .radius(8.0)
                        .fill(Color::TRANSPARENT)
                        .hover_fill(hover(t))
                        .pressed_fill(held(t))
                        .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                        .animate(snappy(t))
                        .child(icon(Builtin::Close).size(10.0).color(ink).el())
                        .on_press_with(move |s, a| remove(s, a)),
                    false,
                ));
            }
        }

        pill
    }
}

/// Multi-tag pill input: displays existing tags as removable [`Chip`] pills alongside an inline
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

        let mut inner = wrap_row().w_full().align(Align::Center).gap(6.0);
        for (i, tag) in self.tags.into_iter().enumerate() {
            let mut chip = Chip::new(tag).key(format!("{}:tag:{i}", self.key));
            if !self.disabled
                && let Some(ref on_remove) = self.on_remove
            {
                let f = Rc::clone(on_remove);
                chip = chip.on_remove(move |s, a| f(s, a, i));
            }
            inner = inner.child(chip.build(cx));
        }

        let mut field = text_field(format!("{}:input", self.key))
            .label(self.label)
            .value(&self.draft)
            .placeholder(&self.placeholder)
            .min_w(84.0)
            .grow(1.0)
            .h(24.0)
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

        let mut shell = row()
            .key(self.key)
            .w_full()
            .min_h(38.0)
            .align(Align::Center)
            .pad(6.0)
            .fill(if self.disabled { c.sunken } else { c.raised })
            .border(1.0, if focused { c.accent } else { c.line })
            .radius(t.radii.medium)
            .animate(quick(t))
            .child(inner);
        if self.disabled {
            shell = shell.disabled(true).opacity(0.55);
        }
        shell
    }
}
