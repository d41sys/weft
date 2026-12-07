//! Click-to-edit inline text control (`InlineEdit`): displays text with a quiet edit affordance,
//! switches to an inline single-line text field on press or F2, commits on Enter, and cancels on
//! Escape.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, KeyEvent, Role, icon, row, text, text_field};

use crate::look::{Handler, held, hover, pressable, quick};

/// Persistent editing state for an [`InlineEdit`] control.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InlineEditModel {
    editing: bool,
    draft: String,
}

impl InlineEditModel {
    /// Creates a model in display mode.
    pub fn new() -> InlineEditModel {
        InlineEditModel::default()
    }

    /// Whether the inline editor is currently active.
    pub fn is_editing(&self) -> bool {
        self.editing
    }

    /// Current draft string while editing.
    pub fn draft(&self) -> &str {
        &self.draft
    }

    /// Enters edit mode seeded with `current`.
    pub fn begin(&mut self, current: &str) {
        self.draft = current.to_string();
        self.editing = true;
    }

    /// Updates the in-progress draft text.
    pub fn set_draft(&mut self, next: impl Into<String>) {
        self.draft = next.into();
    }

    /// Commits the draft and exits edit mode. Returns `None` if `allow_empty` is `false` and the
    /// trimmed draft is empty.
    pub fn commit(&mut self, allow_empty: bool) -> Option<String> {
        let trimmed = self.draft.trim().to_string();
        self.editing = false;
        if !allow_empty && trimmed.is_empty() {
            return None;
        }
        Some(trimmed)
    }

    /// Discards the draft and returns to display mode.
    pub fn cancel(&mut self) {
        self.editing = false;
    }
}

/// Click-to-edit inline text or heading control.
pub struct InlineEdit<S> {
    key: Key,
    label: String,
    value: String,
    placeholder: String,
    font_size: Option<f32>,
    allow_empty: bool,
    disabled: bool,
    editing: bool,
    draft: String,
    get: Option<fn(&mut S) -> &mut InlineEditModel>,
    on_commit: Option<Handler<S, String>>,
}

impl<S: 'static> InlineEdit<S> {
    /// Creates an inline editable text control bound to `model`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        value: impl Into<String>,
        model: &InlineEditModel,
        get: fn(&mut S) -> &mut InlineEditModel,
    ) -> InlineEdit<S> {
        InlineEdit {
            key: key.into(),
            label: label.into(),
            value: value.into(),
            placeholder: "Click to edit".to_string(),
            font_size: None,
            allow_empty: false,
            disabled: false,
            editing: model.editing,
            draft: model.draft.clone(),
            get: Some(get),
            on_commit: None,
        }
    }

    /// Placeholder shown when the value is empty.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// Overrides the text font size in logical px (e.g. for editable page titles).
    pub fn font_size(mut self, px: f32) -> Self {
        self.font_size = Some(px);
        self
    }

    /// Allows committing an empty value when `true` (default `false`).
    pub fn allow_empty(mut self, allow: bool) -> Self {
        self.allow_empty = allow;
        self
    }

    /// Disables editing when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs with the committed text when the user presses Enter or clicks Confirm.
    pub fn on_commit(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_commit = Some(Rc::new(f));
        self
    }

    /// Builds the inline edit element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = self.font_size.unwrap_or(t.text.md.size);
        let key_str = self.key.as_str().to_string();
        let input_key = format!("{key_str}:input");
        let get = self.get;
        let allow_empty = self.allow_empty;
        let on_commit = self.on_commit;

        if self.editing && !self.disabled {
            let input_focused = cx.is_focused(&input_key);
            let mut field = text_field(input_key.clone())
                .label(self.label.clone())
                .value(&self.draft)
                .placeholder(&self.placeholder)
                .font_size(size)
                .color(c.text_strong)
                .focus_ring(Color::TRANSPARENT)
                .grow(1.0)
                .min_w(80.0)
                .pad_xy(t.spacing.s2, 4.0);
            if let Some(get) = get {
                let commit_cb = on_commit.clone();
                let focus_back = self.key.clone();
                let esc_back = self.key.clone();
                field = field
                    .on_change(move |s, _, v: &str| get(s).set_draft(v))
                    .on_submit(move |s, a| {
                        if let Some(next) = get(s).commit(allow_empty)
                            && let Some(cb) = &commit_cb
                        {
                            cb(s, a, next);
                        }
                        a.focus(focus_back.clone());
                    })
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        if ev.key == "Escape" {
                            get(s).cancel();
                            a.focus(esc_back.clone());
                            return true;
                        }
                        false
                    });
            }

            let confirm_cb = on_commit;
            let focus_ok = self.key.clone();
            let focus_no = self.key.clone();
            let mut ok_btn = row()
                .key(format!("{key_str}:confirm"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label("Save")
                .size(24.0, 24.0)
                .shrink(0.0)
                .radius(t.radii.small)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .animate(quick(t))
                .center()
                .child(icon(Builtin::Check).size(13.0).color(c.success).el());
            let mut cancel_btn = row()
                .key(format!("{key_str}:cancel"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label("Cancel")
                .size(24.0, 24.0)
                .shrink(0.0)
                .radius(t.radii.small)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .animate(quick(t))
                .center()
                .child(icon(Builtin::Close).size(12.0).color(c.text_muted).el());
            if let Some(get) = get {
                ok_btn = ok_btn.on_press_with(move |s, a| {
                    if let Some(next) = get(s).commit(allow_empty)
                        && let Some(cb) = &confirm_cb
                    {
                        cb(s, a, next);
                    }
                    a.focus(focus_ok.clone());
                });
                cancel_btn = cancel_btn.on_press_with(move |s, a| {
                    get(s).cancel();
                    a.focus(focus_no.clone());
                });
            }

            return row()
                .key(format!("{key_str}:box"))
                .w_full()
                .min_h((size + 18.0).max(34.0))
                .pad_xy(4.0, 2.0)
                .gap(4.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .fill(c.raised)
                .border(1.0, if input_focused { c.accent } else { c.line })
                .animate(quick(t))
                .child(field)
                .child(pressable(t, ok_btn, false))
                .child(pressable(t, cancel_btn, false));
        }

        let shown = if self.value.is_empty() {
            self.placeholder.clone()
        } else {
            self.value.clone()
        };
        let mut display = row()
            .key(self.key.clone())
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(format!("{}: {}", self.label, shown))
            .w_full()
            .min_h((size + 18.0).max(34.0))
            .pad_xy(t.spacing.s2, 4.0)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .radius(t.radii.small)
            .fill(Color::TRANSPARENT)
            .border(1.0, Color::TRANSPARENT)
            .hover_fill(hover(t))
            .hover_border(c.line)
            .pressed_fill(held(t))
            .animate(quick(t))
            .child(
                text(shown)
                    .font_size(size)
                    .weight(if size >= t.text.lg.size {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.medium
                    })
                    .color(if self.value.is_empty() {
                        c.text_muted
                    } else {
                        c.text_strong
                    })
                    .grow(1.0),
            )
            .child(
                icon(Builtin::Pencil)
                    .size(12.0)
                    .color(c.text_muted)
                    .el()
                    .shrink(0.0),
            );
        if !self.disabled
            && let Some(get) = get
        {
            let current = self.value.clone();
            let focus_in = input_key.clone();
            let current_key = self.value;
            let focus_in_key = input_key;
            display = display
                .on_press_with(move |s, a| {
                    get(s).begin(&current);
                    a.focus(focus_in.clone());
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    if ev.key == "F2" {
                        get(s).begin(&current_key);
                        a.focus(focus_in_key.clone());
                        return true;
                    }
                    false
                });
        }
        pressable(t, display, self.disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_edit_model_begins_commits_and_cancels() {
        let mut m = InlineEditModel::new();
        assert!(!m.is_editing());
        m.begin("Release v1.0");
        assert!(m.is_editing());
        assert_eq!(m.draft(), "Release v1.0");

        m.set_draft("  Release v2.0  ");
        assert_eq!(m.commit(false), Some("Release v2.0".to_string()));
        assert!(!m.is_editing());

        m.begin("Release v2.0");
        m.set_draft("   ");
        assert_eq!(m.commit(false), None);
        assert!(!m.is_editing());

        m.begin("Release v2.0");
        m.set_draft("Discarded");
        m.cancel();
        assert!(!m.is_editing());
    }
}
