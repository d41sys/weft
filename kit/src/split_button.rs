//! Split button: a primary action joined with an attached dropdown menu trigger in one control.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Popup, Role, el, row};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton, Joined, skin};
use crate::context_menu::{MenuOption, dropdown_menu};
use crate::look::Action;

type OpenHandler<S> = Rc<dyn Fn(&mut S, bool)>;

/// A button split into a primary action on the left and a chevron dropdown menu trigger on the
/// right (e.g. `Merge pull request | ▾`).
pub struct SplitButton<S> {
    key: Key,
    label: String,
    menu_label: String,
    variant: ButtonVariant,
    size: ButtonSize,
    glyph: Option<Builtin>,
    danger: bool,
    disabled: bool,
    open: bool,
    items: Vec<MenuOption<S>>,
    on_press: Option<Action<S>>,
    on_open: Option<OpenHandler<S>>,
}

impl<S: 'static> SplitButton<S> {
    /// Creates a split button with accessible primary `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> SplitButton<S> {
        SplitButton {
            key: key.into(),
            label: label.into(),
            menu_label: "More options".to_string(),
            variant: ButtonVariant::Primary,
            size: ButtonSize::Medium,
            glyph: None,
            danger: false,
            disabled: false,
            open: false,
            items: Vec::new(),
            on_press: None,
            on_open: None,
        }
    }

    /// Sets the visual variant (`Primary`, `Secondary`, `Outline`, `Ghost`).
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the button height and spacing scale.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Adds a leading icon before the primary label.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Uses the danger colour in place of the accent when `true`.
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// Disables both halves of the split button when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the accessible label of the dropdown trigger button.
    pub fn menu_label(mut self, label: impl Into<String>) -> Self {
        self.menu_label = label.into();
        self
    }

    /// Controls whether the attached dropdown menu is currently open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Sets the menu items shown when the dropdown trigger is opened.
    pub fn items(mut self, items: Vec<MenuOption<S>>) -> Self {
        self.items = items;
        self
    }

    /// Runs when the primary action half is pressed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Called with `true` to open and `false` to dismiss the attached menu.
    pub fn on_open(mut self, f: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Builds the split button element (and its anchored dropdown menu overlay when open).
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();

        let mut primary = Button::new(self.key.clone(), self.label)
            .variant(self.variant)
            .size(self.size)
            .danger(self.danger)
            .disabled(self.disabled)
            .joined(Joined::First);
        if let Some(g) = self.glyph {
            primary = primary.icon(g);
        }
        if let Some(f) = self.on_press {
            primary = primary.on_press(move |s, a| f(s, a));
        }

        let is_open = self.open;
        let mut trigger = IconButton::new(
            format!("{key_str}:trigger"),
            self.menu_label,
            Builtin::ChevronDown,
        )
        .variant(self.variant)
        .size(self.size)
        .danger(self.danger)
        .disabled(self.disabled)
        .joined(Joined::Last);
        if let Some(on_open) = &self.on_open {
            let cb = Rc::clone(on_open);
            trigger = trigger.on_press(move |s, _| cb(s, !is_open));
        }

        // One line round the group and one between the halves; the halves draw none of their
        // own and are round only on the group's outer side.
        let sk = skin(t, self.variant, self.danger);
        let seam = match self.variant {
            ButtonVariant::Primary => sk.ink.with_alpha(0.22),
            _ => c.line,
        };
        let focused = cx.focus_within(&format!("{key_str}:group"));
        let mut group = row()
            .key(format!("{key_str}:group"))
            .role(Role::Group)
            .h(self.size.height())
            .shrink(0.0)
            .radius(self.size.radius(t))
            .clip()
            .align(Align::Center)
            .child(primary.build(cx))
            .child(
                el().w(1.0)
                    .h_full()
                    .shrink(0.0)
                    .fill(seam)
                    .a11y_hidden(true),
            )
            .child(trigger.build(cx).has_popup(Popup::Menu).expanded(is_open));
        if let Some(line) = sk.border {
            group = group.border(1.0, if focused { c.focus_ring } else { line });
        } else if focused {
            group = group.border(1.0, c.focus_ring);
        }

        let mut wrap = row().align(Align::Center).child(group);
        if self.open && !self.disabled && !self.items.is_empty() {
            let on_open = self.on_open;
            let close: Action<S> = Rc::new(move |s, _| {
                if let Some(cb) = &on_open {
                    cb(s, false);
                }
            });
            wrap = wrap.child(dropdown_menu(
                cx,
                &format!("{key_str}:menu"),
                &format!("{key_str}:group"),
                self.items,
                close,
            ));
        }
        wrap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_button_defaults_are_sensible() {
        let sb = SplitButton::<()>::new("sb", "Merge")
            .variant(ButtonVariant::Secondary)
            .size(ButtonSize::Small)
            .icon(Builtin::Check)
            .menu_label("Merge options");
        assert_eq!(sb.label, "Merge");
        assert_eq!(sb.menu_label, "Merge options");
        assert_eq!(sb.variant, ButtonVariant::Secondary);
        assert_eq!(sb.size, ButtonSize::Small);
        assert!(!sb.open);
        assert!(!sb.disabled);
    }
}
