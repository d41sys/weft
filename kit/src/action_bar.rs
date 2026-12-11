//! Floating bulk-selection [`ActionBar`]: appears when one or
//! more rows are selected, showing the selection count, contextual action buttons, and a clear
//! button.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, KeyEvent, Nav, Role, el, row};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{Action, Inset, overlay_border, reveal_slip};
use crate::tag::{Tag, TagSize};

/// One action button inside an [`ActionBar`].
pub struct ActionBarItem<S> {
    id: String,
    label: String,
    icon: Option<Builtin>,
    danger: bool,
    disabled: bool,
    on_press: Option<Action<S>>,
}

impl<S: 'static> ActionBarItem<S> {
    /// Creates an action button with `id` and `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> ActionBarItem<S> {
        ActionBarItem {
            id: id.into(),
            label: label.into(),
            icon: None,
            danger: false,
            disabled: false,
            on_press: None,
        }
    }

    /// Adds a leading icon to the action button.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Styles the action in the theme's danger color.
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// Disables the action button when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs when the action is pressed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }
}

/// Floating contextual bulk-selection command bar (`"3 selected | Archive · Delete | ×"`).
pub struct ActionBar<S> {
    key: Key,
    count: usize,
    count_label: Option<String>,
    items: Vec<ActionBarItem<S>>,
    on_clear: Option<Action<S>>,
}

impl<S: 'static> ActionBar<S> {
    /// Creates an action bar for `count` selected items. When `count == 0`, [`ActionBar::build`]
    /// returns an empty zero-height element.
    pub fn new(key: impl Into<Key>, count: usize) -> ActionBar<S> {
        ActionBar {
            key: key.into(),
            count,
            count_label: None,
            items: Vec::new(),
            on_clear: None,
        }
    }

    /// Overrides the default `"{count} selected"` pill copy.
    pub fn count_label(mut self, label: impl Into<String>) -> Self {
        self.count_label = Some(label.into());
        self
    }

    /// Appends one contextual action button.
    pub fn action(mut self, item: ActionBarItem<S>) -> Self {
        self.items.push(item);
        self
    }

    /// Appends multiple contextual action buttons.
    pub fn actions(mut self, items: impl IntoIterator<Item = ActionBarItem<S>>) -> Self {
        self.items.extend(items);
        self
    }

    /// Runs when the trailing clear (`×`) button is clicked or `Escape` is pressed.
    pub fn on_clear(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f));
        self
    }

    /// Builds the action bar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        if self.count == 0 {
            return el().key(self.key).h(0.0);
        }
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let summary = self
            .count_label
            .unwrap_or_else(|| format!("{} selected", self.count));

        // A pill bar whose count, actions and close button are pills at the kit's one inset
        // from its edge on every side, so their round ends are concentric with the bar's.
        let item_h = ButtonSize::Compact.height();
        let nest = Inset::around(item_h / 2.0);
        let bar_h = nest.frame(item_h);
        let badge = Tag::new(summary.clone())
            .size(TagSize::Large)
            .build(cx)
            .radius(nest.radius);

        let mut bar = row()
            .key(self.key)
            .role(Role::Toolbar)
            .label(format!("Selection actions: {summary}"))
            .h(bar_h)
            .pad_xy(nest.pad(1.0), 0.0)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .radius(nest.outer())
            .fill(c.raised)
            .border(1.0, overlay_border(t))
            .enter(reveal_slip(8.0))
            .arrow_nav(Nav::Horizontal)
            .child(badge)
            .child(Divider::vertical().inset(12.0).build(cx));

        for item in self.items {
            let mut btn = Button::new(format!("{key_str}:act:{}", item.id), item.label)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Compact)
                .danger(item.danger)
                .disabled(item.disabled);
            if let Some(g) = item.icon {
                btn = btn.icon(g);
            }
            if let Some(cb) = item.on_press {
                btn = btn.on_press(move |s, a| cb(s, a));
            }
            bar = bar.child(btn.build(cx).radius(nest.radius));
        }

        if let Some(clear_cb) = self.on_clear {
            let esc_cb = Rc::clone(&clear_cb);
            let clear = IconButton::new(
                format!("{key_str}:clear"),
                "Clear selection",
                Builtin::Close,
            )
            .size(ButtonSize::Compact)
            .tone(Tone::Neutral)
            .on_press(move |s, a| clear_cb(s, a))
            .build(cx)
            .radius(nest.radius);
            bar = bar
                .child(Divider::vertical().inset(12.0).build(cx))
                .child(clear)
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let m = ev.mods;
                    if ev.key == "Escape" && !(m.ctrl || m.alt || m.cmd || m.shift) {
                        esc_cb(s, a);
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
    fn action_bar_tracks_count_and_actions() {
        let bar = ActionBar::<()>::new("ab", 3)
            .count_label("3 files selected")
            .action(ActionBarItem::new("archive", "Archive").icon(Builtin::Inbox))
            .action(ActionBarItem::new("delete", "Delete").danger(true));
        assert_eq!(bar.count, 3);
        assert_eq!(bar.items.len(), 2);
        assert!(bar.items[1].danger);
    }
}
