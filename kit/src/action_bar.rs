//! Floating bulk-selection [`ActionBar`]: appears when one or
//! more rows are selected, showing the selection count, contextual action buttons, and a clear
//! button.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, KeyEvent, Nav, Role, el, icon, row, text};

use crate::look::{Action, held, hover, pressable, quick, reveal_slip};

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

        let badge = row()
            .h(28.0)
            .pad_xy(t.spacing.s2 + 2.0, 0.0)
            .radius(t.radii.pill)
            .fill(c.sunken)
            .border(1.0, c.line)
            .align(Align::Center)
            .child(
                text(summary.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .wrap(false),
            );

        let mut bar = row()
            .key(self.key)
            .role(Role::Toolbar)
            .label(format!("Selection actions: {summary}"))
            .h(42.0)
            .pad_xy(6.0, 0.0)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .radius(t.radii.large)
            .fill(c.raised)
            .border(
                1.0,
                if t.scheme.is_dark() {
                    c.line_strong
                } else {
                    c.line
                },
            )
            .enter(reveal_slip(8.0))
            .arrow_nav(Nav::Horizontal)
            .child(badge)
            .child(
                el().w(1.0)
                    .h(18.0)
                    .fill(c.line)
                    .shrink(0.0)
                    .a11y_hidden(true),
            );

        for item in self.items {
            let ink = if item.danger { c.danger } else { c.text_strong };
            let hover_bg = if item.danger {
                c.danger
                    .with_alpha(if t.scheme.is_dark() { 0.16 } else { 0.08 })
            } else {
                hover(t)
            };
            let pressed_bg = if item.danger {
                c.danger
                    .with_alpha(if t.scheme.is_dark() { 0.24 } else { 0.14 })
            } else {
                held(t)
            };
            let mut btn = row()
                .key(format!("{key_str}:act:{}", item.id))
                .role(Role::Button)
                .label(item.label.clone())
                .h(28.0)
                .pad_xy(t.spacing.s2 + 2.0, 0.0)
                .gap(6.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .fill(Color::TRANSPARENT)
                .hover_fill(hover_bg)
                .pressed_fill(pressed_bg)
                .pressed_scale(crate::look::PRESS_SCALE)
                .animate(quick(t));
            if let Some(g) = item.icon {
                btn = btn.child(icon(g).size(14.0).color(ink).el().shrink(0.0));
            }
            btn = btn.child(
                text(item.label)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(ink)
                    .wrap(false),
            );
            if !item.disabled
                && let Some(cb) = item.on_press
            {
                btn = btn.on_press_with(move |s, a| cb(s, a));
            }
            bar = bar.child(pressable(t, btn, item.disabled));
        }

        if let Some(clear_cb) = self.on_clear {
            let esc_cb = Rc::clone(&clear_cb);
            let clear = row()
                .key(format!("{key_str}:clear"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label("Clear selection")
                .size(28.0, 28.0)
                .shrink(0.0)
                .radius(t.radii.small)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .animate(quick(t))
                .center()
                .child(icon(Builtin::Close).size(13.0).color(c.text_muted).el())
                .on_press_with(move |s, a| clear_cb(s, a));
            bar = bar
                .child(
                    el().w(1.0)
                        .h(18.0)
                        .fill(c.line)
                        .shrink(0.0)
                        .a11y_hidden(true),
                )
                .child(pressable(t, clear, false))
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
