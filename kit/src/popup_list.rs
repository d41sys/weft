//! Anchored floating [`PopupList`] / [`PopupItem`] for command palettes, `@`-mentions, and
//! externally filtered popovers.

use std::rc::Rc;

use weft::{
    Builtin, Cross, Cx, El, Key, Nav, Placement, Role, SelectOption, Side, col, options_with,
    overlay, row, text,
};

use crate::look::Handler;
use crate::option_row::menu_surface;
use crate::popup_look::KitLook;

/// One selectable option inside a [`PopupList`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopupItem {
    /// Stable item identifier.
    pub id: String,
    /// Primary display label.
    pub label: String,
    /// Optional muted secondary description.
    pub description: Option<String>,
    /// Optional leading vector icon.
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

    fn option(self) -> SelectOption {
        let mut option = SelectOption::new(self.label)
            .id(self.id)
            .keys(self.shortcut.unwrap_or_default())
            .disabled(self.disabled);
        if let Some(glyph) = self.icon {
            option = option.icon(glyph);
        }
        if let Some(words) = self.description {
            option = option.description(words);
        }
        option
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
            .max_h(self.max_height)
            .scroll_y();

        if self.items.is_empty() {
            body = body.child(
                row().pad(t.spacing.s3).center().child(
                    text(self.empty_text)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
            );
        } else {
            let ids: Vec<String> = self.items.iter().map(|item| item.id.clone()).collect();
            let options = self.items.into_iter().map(PopupItem::option).collect();
            let choose = self.on_choose;
            body = body.children(options_with(
                cx,
                &KitLook,
                self.key.as_str(),
                options,
                self.active,
                false,
                move |s, a, i| {
                    if let Some(f) = &choose {
                        f(s, a, ids[i].clone());
                    }
                },
            ));
        }

        let mut ov = menu_surface(t, overlay())
            .hover_group()
            .min_w(220.0)
            .key(self.key)
            .anchor(self.anchor)
            .placement(
                Placement::default()
                    .side(self.side)
                    .cross(Cross::Start)
                    .gap(4.0),
            )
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
