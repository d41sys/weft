//! Lightweight inline confirmation popover [`Popconfirm`] (inspired by Ant Design 5): anchors
//! right next to a trigger without dimming the whole window, with tonal icon, message, Cancel, and
//! Confirm buttons.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cross, Cx, El, Justify, Key, Placement, Role, Side, col, icon, overlay,
    row, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::choice::Tone;
use crate::look::{Action, popover_enter, popover_exit, tone_color};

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

    /// Builds the popconfirm overlay element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let icon_col = if self.danger {
            tone_color(t, Tone::Warning)
        } else {
            c.accent
        };

        let mut text_col = col().grow(1.0).gap(3.0).child(
            text(self.title.clone())
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
        let described = self.description.clone();
        if let Some(desc) = self.description {
            text_col = text_col.child(text(desc).font_size(t.text.xs.size).color(c.text_muted));
        }

        let header = row()
            .w_full()
            .align(Align::Start)
            .gap(10.0)
            .child(
                weft::el().size(18.0, 18.0).shrink(0.0).center().child(
                    icon(if self.danger {
                        Builtin::Warning
                    } else {
                        Builtin::CircleAlert
                    })
                    .size(16.0)
                    .color(icon_col)
                    .el(),
                ),
            )
            .child(text_col);

        let cancel_cb = self.on_cancel.clone();
        let mut cancel_btn = Button::new(format!("{key_str}:cancel"), self.cancel_label)
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Small);
        if let Some(cb) = cancel_cb {
            cancel_btn = cancel_btn.on_press(move |s, a| cb(s, a));
        }

        let mut ok_btn = Button::new(format!("{key_str}:confirm"), self.confirm_label)
            .variant(ButtonVariant::Primary)
            .danger(self.danger)
            .size(ButtonSize::Small);
        if let Some(cb) = self.on_confirm {
            ok_btn = ok_btn.on_press(move |s, a| cb(s, a));
        }

        let footer = row()
            .w_full()
            .justify(Justify::End)
            .gap(6.0)
            .child(cancel_btn.build(cx))
            .child(ok_btn.build(cx));

        let mut panel = overlay()
            .key(self.key)
            .role(Role::Dialog)
            .label(self.title)
            .anchor(self.anchor)
            .placement(
                Placement::default()
                    .side(self.side)
                    .cross(Cross::Center)
                    .gap(6.0),
            )
            .w(280.0)
            .pad(t.spacing.s4)
            .fill(c.raised)
            .border(
                1.0,
                if t.scheme.is_dark() {
                    c.line_strong
                } else {
                    c.line
                },
            )
            .radius(t.radii.medium)
            .enter(popover_enter(t))
            .exit(popover_exit(t))
            .initial_focus(format!("{key_str}:cancel"))
            .child(col().w_full().gap(t.spacing.s3).child(header).child(footer));

        if let Some(d) = described {
            panel = panel.describe(d);
        }
        if let Some(dismiss) = self.on_cancel {
            panel = panel.on_dismiss_with(move |s, a| dismiss(s, a));
        }
        panel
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
