//! Split button: a primary action joined with an attached dropdown menu trigger in one control.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, MenuItem, Popup, Role, el, icon, menu, row, text,
};

use crate::button::{ButtonSize, ButtonVariant, skin};
use crate::look::{Action, popover_enter, popover_exit, pressable, quick};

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
    items: Vec<MenuItem<S>>,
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
    pub fn items(mut self, items: Vec<MenuItem<S>>) -> Self {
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
        let sk = skin(t, self.variant, self.danger);
        let h = self.size.height();
        let rad = self.size.radius(t);
        let key_str = self.key.as_str().to_string();

        let mut primary = row()
            .key(self.key.clone())
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(self.label.clone())
            .h_full()
            .pad_xy(self.size.pad(t), 0.0)
            .gap(if self.size == ButtonSize::Small {
                6.0
            } else {
                t.spacing.s2
            })
            .align(Align::Center)
            .fill(sk.fill)
            .animate(quick(t));
        if !self.disabled {
            primary = primary.hover_fill(sk.hover).pressed_fill(sk.pressed);
            if let Some(f) = self.on_press {
                primary = primary.on_press_with(move |s, a| f(s, a));
            }
        }
        if let Some(g) = self.glyph {
            primary = primary.child(
                icon(g)
                    .size(self.size.glyph())
                    .color(sk.ink)
                    .el()
                    .shrink(0.0),
            );
        }
        primary = primary.child(
            text(self.label)
                .font_size(self.size.text(t))
                .weight(t.text.weight.medium)
                .color(sk.ink)
                .wrap(false),
        );

        let sep_color = match self.variant {
            ButtonVariant::Primary => sk.ink.with_alpha(0.22),
            ButtonVariant::Secondary | ButtonVariant::Outline | ButtonVariant::Ghost => c.line,
        };
        let sep = el()
            .w(1.0)
            .h_full()
            .shrink(0.0)
            .fill(sep_color)
            .a11y_hidden(true);

        let is_open = self.open;
        let mut trigger = row()
            .key(format!("{key_str}:trigger"))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(self.menu_label)
            .has_popup(Popup::Menu)
            .expanded(is_open)
            .w((h - 4.0).max(28.0))
            .h_full()
            .shrink(0.0)
            .center()
            .fill(if is_open { sk.hover } else { sk.fill })
            .animate(quick(t))
            .child(icon(Builtin::ChevronDown).size(13.0).color(sk.ink).el());
        if !self.disabled {
            trigger = trigger.hover_fill(sk.hover).pressed_fill(sk.pressed);
            if let Some(on_open) = &self.on_open {
                let cb = Rc::clone(on_open);
                trigger = trigger.on_press_with(move |s, _| cb(s, !is_open));
            }
        }

        let focused = cx.focus_within(&format!("{key_str}:group"));
        let mut group = row()
            .key(format!("{key_str}:group"))
            .role(Role::Group)
            .h(h)
            .shrink(0.0)
            .radius(rad)
            .clip()
            .align(Align::Center)
            .child(pressable(t, primary, self.disabled).focus_ring(Color::TRANSPARENT))
            .child(sep)
            .child(pressable(t, trigger, self.disabled).focus_ring(Color::TRANSPARENT));

        if let Some(line) = sk.border {
            group = group.border(1.0, if focused { c.accent } else { line });
        } else if focused {
            group = group.border(1.0, c.focus_ring);
        }

        let mut wrap = row().align(Align::Center).child(group);
        if self.open && !self.disabled && !self.items.is_empty() {
            let on_open = self.on_open;
            let anchor_key = format!("{key_str}:group");
            wrap = wrap.child(
                menu(
                    cx,
                    format!("{key_str}:menu"),
                    anchor_key,
                    self.items,
                    move |s: &mut S| {
                        if let Some(cb) = &on_open {
                            cb(s, false);
                        }
                    },
                )
                .enter(popover_enter(t))
                .exit(popover_exit(t)),
            );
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
