//! Anchored floating [`PopupList`] / [`PopupItem`] for command palettes, `@`-mentions, and
//! externally filtered popovers.

use std::rc::Rc;

use weft::{
    Align, Builtin, Cross, Cx, El, Key, Nav, Placement, Role, Side, col, icon, overlay, row, text,
};

use crate::containers::{Keybind, KeybindVariant};
use crate::look::{
    Handler, held, hover, popover_enter, popover_exit, pressable, quick, selected_fill,
};

/// One selectable option inside a [`PopupList`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopupItem {
    /// Stable item identifier.
    pub id: String,
    /// Primary display label.
    pub label: String,
    /// Optional muted secondary description.
    pub description: Option<String>,
    /// Optional leading Solar icon.
    pub icon: Option<Builtin>,
    /// Optional trailing shortcut keycaps.
    pub shortcut: Option<Vec<String>>,
    /// Whether this item is disabled.
    pub disabled: bool,
}

impl PopupItem {
    /// Creates a popup list option with `id` and `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> PopupItem {
        PopupItem {
            id: id.into(),
            label: label.into(),
            description: None,
            icon: None,
            shortcut: None,
            disabled: false,
        }
    }

    /// Sets secondary description text.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Sets a leading icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Sets a trailing keyboard shortcut hint.
    pub fn shortcut(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.shortcut = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    /// Marks the item as disabled.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}

type Callback<S> = Rc<dyn Fn(&mut S)>;

/// Anchored floating listbox for palettes, mentions, and filtered menus.
pub struct PopupList<S> {
    key: Key,
    anchor: Key,
    label: String,
    items: Vec<PopupItem>,
    active: Option<usize>,
    empty_text: String,
    side: Side,
    max_height: f32,
    on_choose: Option<Handler<S, String>>,
    on_dismiss: Option<Callback<S>>,
}

impl<S: 'static> PopupList<S> {
    /// Creates a popup list anchored to `anchor`.
    pub fn new(
        key: impl Into<Key>,
        anchor: impl Into<Key>,
        label: impl Into<String>,
        items: Vec<PopupItem>,
    ) -> PopupList<S> {
        PopupList {
            key: key.into(),
            anchor: anchor.into(),
            label: label.into(),
            items,
            active: Some(0),
            empty_text: "No matches".to_string(),
            side: Side::Bottom,
            max_height: 260.0,
            on_choose: None,
            on_dismiss: None,
        }
    }

    /// Highlights item `index`.
    pub fn active(mut self, index: Option<usize>) -> Self {
        self.active = index;
        self
    }

    /// Sets empty-state text shown when `items` is empty.
    pub fn empty_text(mut self, words: impl Into<String>) -> Self {
        self.empty_text = words.into();
        self
    }

    /// Sets preferred placement side (`Side::Bottom` by default).
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Called with the chosen item's `id`.
    pub fn on_choose(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    /// Called when dismissed via Escape or outside click.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Builds the floating popup list overlay.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let initial_focus = self
            .active
            .and_then(|idx| self.items.get(idx))
            .filter(|item| !item.disabled)
            .or_else(|| self.items.iter().find(|item| !item.disabled))
            .map(|item| format!("{}:{}", self.key, item.id));
        let mut body = col()
            .role(Role::ListBox)
            .label(self.label)
            .arrow_nav(Nav::Vertical)
            .min_w(220.0)
            .max_h(self.max_height)
            .scroll_y()
            .pad(t.spacing.s1)
            .gap(2.0);

        if self.items.is_empty() {
            body = body.child(
                row().pad(t.spacing.s3).center().child(
                    text(self.empty_text)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
            );
        } else {
            for (idx, item) in self.items.into_iter().enumerate() {
                let is_active = self.active == Some(idx);
                let mut text_col = col().grow(1.0).gap(1.0).child(
                    text(item.label.clone())
                        .font_size(t.text.sm.size)
                        .weight(if is_active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(c.text_strong),
                );
                if let Some(desc) = item.description {
                    text_col =
                        text_col.child(text(desc).font_size(t.text.xs.size).color(c.text_muted));
                }

                let mut opt = row()
                    .key(format!("{}:{}", self.key, item.id))
                    .role(Role::Option)
                    .label(item.label)
                    .selected(is_active)
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .pad_xy(t.spacing.s2, t.spacing.s1 + 2.0)
                    .radius(t.radii.small)
                    .fill(if is_active {
                        selected_fill(t)
                    } else {
                        weft::Color::TRANSPARENT
                    })
                    .hover_fill(if is_active {
                        crate::look::hover_selected(t)
                    } else {
                        hover(t)
                    })
                    .pressed_fill(held(t))
                    .animate(quick(t));

                if let Some(g) = item.icon {
                    opt = opt.child(icon(g).size(15.0).color(c.text_muted).el());
                }
                opt = opt.child(text_col);
                if let Some(sc) = item.shortcut {
                    opt = opt.child(Keybind::new(sc).variant(KeybindVariant::Subtle).build(cx));
                }
                if let Some(cb) = &self.on_choose
                    && !item.disabled
                {
                    let cb = Rc::clone(cb);
                    let id = item.id;
                    opt = opt.on_press_with(move |s, a| cb(s, a, id.clone()));
                }
                body = body.child(pressable(t, opt, item.disabled));
            }
        }

        let mut ov = overlay()
            .key(self.key)
            .anchor(self.anchor)
            .placement(
                Placement::default()
                    .side(self.side)
                    .cross(Cross::Start)
                    .gap(4.0),
            )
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
            .child(body);
        if let Some(focus_key) = initial_focus {
            ov = ov.initial_focus(focus_key);
        }
        if let Some(d) = self.on_dismiss {
            ov = ov.on_dismiss(move |s| d(s));
        }
        ov
    }
}
