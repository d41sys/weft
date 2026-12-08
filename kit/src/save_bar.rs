//! Unsaved-changes [`ContextualSaveBar`]:
//! springs into view when a form is dirty, prompting the user to Discard or Save changes.

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Key, KeyEvent, Role, el, row, text};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::choice::Tone;
use crate::look::{Action, reveal_slip};
use crate::status_indicator::StatusIndicator;

/// Contextual unsaved-changes bar with Discard and Save actions.
pub struct ContextualSaveBar<S> {
    key: Key,
    dirty: bool,
    message: String,
    save_label: String,
    discard_label: String,
    saving: bool,
    on_save: Option<Action<S>>,
    on_discard: Option<Action<S>>,
}

impl<S: 'static> ContextualSaveBar<S> {
    /// Creates a save bar that renders when `dirty` is `true` (zero-height when clean).
    pub fn new(key: impl Into<Key>, dirty: bool) -> ContextualSaveBar<S> {
        ContextualSaveBar {
            key: key.into(),
            dirty,
            message: "Unsaved changes".to_string(),
            save_label: "Save changes".to_string(),
            discard_label: "Discard".to_string(),
            saving: false,
            on_save: None,
            on_discard: None,
        }
    }

    /// Customizes the left-hand status message (default `"Unsaved changes"`).
    pub fn message(mut self, words: impl Into<String>) -> Self {
        self.message = words.into();
        self
    }

    /// Sets the primary Save button label.
    pub fn save_label(mut self, label: impl Into<String>) -> Self {
        self.save_label = label.into();
        self
    }

    /// Sets the secondary Discard button label.
    pub fn discard_label(mut self, label: impl Into<String>) -> Self {
        self.discard_label = label.into();
        self
    }

    /// Shows a loading spinner on the Save button while saving.
    pub fn saving(mut self, saving: bool) -> Self {
        self.saving = saving;
        self
    }

    /// Runs when the Save button is pressed.
    pub fn on_save(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_save = Some(Rc::new(f));
        self
    }

    /// Runs when the Discard button is pressed.
    pub fn on_discard(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_discard = Some(Rc::new(f));
        self
    }

    /// Builds the contextual save bar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        if !self.dirty {
            return el().key(self.key).h(0.0);
        }
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();

        let mut discard = Button::new(format!("{key_str}:discard"), self.discard_label)
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Small)
            .disabled(self.saving);
        if let Some(cb) = self.on_discard.as_ref().map(Rc::clone) {
            discard = discard.on_press(move |s, a| cb(s, a));
        }

        let mut save = Button::new(format!("{key_str}:save"), self.save_label)
            .variant(ButtonVariant::Primary)
            .size(ButtonSize::Small)
            .loading(self.saving);
        if let Some(cb) = self.on_save {
            save = save.on_press(move |s, a| cb(s, a));
        }

        let mut bar = row()
            .key(self.key)
            .role(Role::Status)
            .label(self.message.clone())
            .busy(self.saving)
            .w_full()
            .h(46.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 6.0,
                bottom: 0.0,
                left: 12.0,
            })
            .gap(t.spacing.s2)
            .align(Align::Center)
            .fill(c.raised)
            .border(1.0, c.warning.with_alpha(0.55))
            .radius(t.radii.medium)
            .enter(reveal_slip(8.0))
            .child(
                StatusIndicator::tone(Tone::Warning)
                    .dot_only()
                    .build(cx)
                    .a11y_hidden(true),
            )
            .child(
                text(self.message)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong)
                    .grow(1.0),
            )
            .child(discard.build(cx))
            .child(save.build(cx));
        if !self.saving
            && let Some(cb) = self.on_discard
        {
            bar = bar.on_key_with(move |s, a, ev: &KeyEvent| {
                let m = ev.mods;
                if ev.key == "Escape" && !(m.ctrl || m.alt || m.cmd || m.shift) {
                    cb(s, a);
                    return true;
                }
                false
            });
        }
        bar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contextual_save_bar_stores_dirty_and_labels() {
        let bar = ContextualSaveBar::<()>::new("sb", true)
            .message("3 unsaved edits")
            .save_label("Apply");
        assert!(bar.dirty);
        assert_eq!(bar.message, "3 unsaved edits");
        assert_eq!(bar.save_label, "Apply");
    }
}
