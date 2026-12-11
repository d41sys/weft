//! Lightweight inline confirmation popover [`Popconfirm`]: anchors
//! right next to a trigger without dimming the whole window, with tonal icon, message, Cancel, and
//! Confirm buttons.

use std::rc::Rc;

use weft::{Act, Cross, Cx, El, Key, Side};

use crate::button::{Button, ButtonVariant};
use crate::choice::Tone;
use crate::look::{Action, action_row, tone_ink};
use crate::popover::Popover;
use crate::surface::{tone_glyph, tone_mark};

/// A compact confirmation popover anchored to an element (`anchor`), ideal for lightweight
/// destructive or irreversible confirmations without a full-screen modal scrim.
pub struct Popconfirm<S> {
    key: Key,
    anchor: Key,
    title: String,
    description: Option<String>,
    confirm_label: String,
    cancel_label: String,
    danger: bool,
    side: Side,
    on_confirm: Option<Action<S>>,
    on_cancel: Option<Action<S>>,
}

impl<S: 'static> Popconfirm<S> {
    /// Creates a popconfirm anchored to `anchor` with prompt `title`.
    pub fn new(
        key: impl Into<Key>,
        anchor: impl Into<Key>,
        title: impl Into<String>,
    ) -> Popconfirm<S> {
        Popconfirm {
            key: key.into(),
            anchor: anchor.into(),
            title: title.into(),
            description: None,
            confirm_label: "Confirm".to_string(),
            cancel_label: "Cancel".to_string(),
            danger: true,
            side: Side::Top,
            on_confirm: None,
            on_cancel: None,
        }
    }

    /// Optional short description below the title.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Sets the confirm button label (default `"Confirm"`).
    pub fn confirm_label(mut self, label: impl Into<String>) -> Self {
        self.confirm_label = label.into();
        self
    }

    /// Sets the cancel button label (default `"Cancel"`).
    pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_label = label.into();
        self
    }

    /// Styles the icon and confirm button in the danger tone when `true` (default `true`).
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// Sets the preferred placement side relative to `anchor` (default `Side::Top`).
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Runs when the confirm button is pressed.
    pub fn on_confirm(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }

    /// Runs when Cancel is pressed, Escape is pressed, or a press lands outside.
    pub fn on_cancel(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }

    /// Builds the popconfirm overlay element: a [`Popover`] framed as a raised card, with the
    /// tone's mark on the title's line and the actions of a card's body at the end of the row.
    /// It lines up with the anchor's start edge, so it never reaches back past the anchor.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key_str = self.key.as_str().to_string();
        let tone = if self.danger {
            Tone::Warning
        } else {
            Tone::Accent
        };

        let mut cancel_btn = Button::new(format!("{key_str}:cancel"), self.cancel_label)
            .variant(ButtonVariant::Outline);
        if let Some(cb) = self.on_cancel.clone() {
            cancel_btn = cancel_btn.on_press(move |s, a| cb(s, a));
        }

        let mut ok_btn = Button::new(format!("{key_str}:confirm"), self.confirm_label)
            .variant(ButtonVariant::Primary)
            .danger(self.danger);
        if let Some(cb) = self.on_confirm {
            ok_btn = ok_btn.on_press(move |s, a| cb(s, a));
        }

        let mut pop = Popover::new(self.key, self.anchor, self.title)
            .framed_as_card()
            .placement(self.side, Cross::Start)
            .leading(tone_mark(tone_glyph(tone), tone_ink(t, tone)).key(format!("{key_str}:icon")))
            .initial_focus(format!("{key_str}:cancel"))
            .child(action_row(t, [cancel_btn.build(cx), ok_btn.build(cx)]));
        if let Some(desc) = self.description {
            pop = pop.description(desc);
        }
        if let Some(dismiss) = self.on_cancel {
            pop = pop.on_dismiss(move |s, a| dismiss(s, a));
        }
        pop.build(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popconfirm_defaults_to_top_danger_prompt() {
        let p = Popconfirm::<()>::new("pc", "btn", "Delete token?")
            .description("This cannot be undone.")
            .confirm_label("Delete");
        assert!(p.danger);
        assert_eq!(p.side, Side::Top);
        assert_eq!(p.confirm_label, "Delete");
        assert_eq!(p.cancel_label, "Cancel");
    }
}
