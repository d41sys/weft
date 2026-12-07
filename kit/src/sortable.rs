//! Reorderable [`SortableList`] with [`Grip`] drag handles, pointer drag-and-drop via
//! `weft::Reorder`, and keyboard `Alt+Up`/`Alt+Down` item reordering.

use std::rc::Rc;

use weft::{Align, Builtin, Cx, El, Key, KeyEvent, Reorder, Role, col, el, icon, row, text};

use crate::containers::Grip;
use crate::look::{hover, pressable, quick};

type MoveCb<S> = Rc<dyn Fn(&mut S, SortableMove)>;

/// One item in a [`SortableList`].
pub struct SortableItem<S> {
    key: String,
    title: String,
    subtitle: Option<String>,
    trailing: Option<El<S>>,
}

impl<S> SortableItem<S> {
    /// Creates a sortable row with unique `key` and primary `title`.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> SortableItem<S> {
        SortableItem {
            key: key.into(),
            title: title.into(),
            subtitle: None,
            trailing: None,
        }
    }

    /// Sets secondary subtitle text.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// Adds a trailing custom element (such as a badge or action button).
    pub fn trailing(mut self, element: El<S>) -> Self {
        self.trailing = Some(element);
        self
    }
}

/// Move operation reported by a [`SortableList`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortableMove {
    /// Original index.
    pub from: usize,
    /// Target index.
    pub to: usize,
}

/// A clean drag-and-keyboard reorderable list built on `weft::Reorder`.
pub struct SortableList<S> {
    key: Key,
    label: String,
    items: Vec<SortableItem<S>>,
    on_move: Option<MoveCb<S>>,
}

impl<S: 'static> SortableList<S> {
    /// Creates a sortable list with unique `key` and accessible `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> SortableList<S> {
        SortableList {
            key: key.into(),
            label: label.into(),
            items: Vec::new(),
            on_move: None,
        }
    }

    /// Appends one [`SortableItem`].
    pub fn item(mut self, item: SortableItem<S>) -> Self {
        self.items.push(item);
        self
    }

    /// Called when an item is dragged or moved via keyboard (`Alt+Up`/`Alt+Down`) or arrow buttons.
    pub fn on_move(mut self, f: impl Fn(&mut S, SortableMove) + 'static) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }

    /// Builds the sortable list element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let count = self.items.len();
        let reorder = self.on_move.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Reorder::new(self.key.to_string(), count, move |s: &mut S, from, to| {
                cb(s, SortableMove { from, to });
            })
        });

        let mut list = col()
            .key(self.key.clone())
            .role(Role::List)
            .label(self.label)
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip();

        let keys: Vec<String> = self
            .items
            .iter()
            .map(|it| format!("{}:{}", self.key, it.key))
            .collect();

        for (idx, item) in self.items.into_iter().enumerate() {
            if idx > 0 {
                list = list.child(el().w_full().h(1.0).fill(c.line));
            }
            let row_key = keys[idx].clone();
            let nav_keys = keys.clone();

            let mut text_col = col().grow(1.0).gap(2.0).child(
                text(item.title.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
            if let Some(sub) = item.subtitle {
                text_col = text_col.child(text(sub).font_size(t.text.xs.size).color(c.text_muted));
            }

            let mut line = row()
                .key(row_key)
                .role(Role::ListItem)
                .label(item.title)
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .pad_xy(t.spacing.s3, t.spacing.s2 + 2.0)
                .hover_fill(hover(t))
                .animate(quick(t))
                .child(Grip::vertical().build(cx))
                .child(text_col);

            if let Some(trailing) = item.trailing {
                line = line.child(trailing);
            }

            if let Some(cb) = &self.on_move {
                let up_cb = Rc::clone(cb);
                let dn_cb = Rc::clone(cb);
                let key_cb = Rc::clone(cb);
                let can_up = idx > 0;
                let can_dn = idx + 1 < count;

                let mut up_btn = el()
                    .key(format!("{}:{}:up", self.key, item.key))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label("Move up")
                    .size(24.0, 24.0)
                    .radius(t.radii.small)
                    .hover_fill(hover(t))
                    .center()
                    .child(icon(Builtin::ChevronUp).size(13.0).color(c.text_muted).el());
                if can_up {
                    up_btn = up_btn.on_press_with(move |s, _| {
                        up_cb(
                            s,
                            SortableMove {
                                from: idx,
                                to: idx - 1,
                            },
                        );
                    });
                }

                let mut dn_btn = el()
                    .key(format!("{}:{}:down", self.key, item.key))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label("Move down")
                    .size(24.0, 24.0)
                    .radius(t.radii.small)
                    .hover_fill(hover(t))
                    .center()
                    .child(
                        icon(Builtin::ChevronDown)
                            .size(13.0)
                            .color(c.text_muted)
                            .el(),
                    );
                if can_dn {
                    dn_btn = dn_btn.on_press_with(move |s, _| {
                        dn_cb(
                            s,
                            SortableMove {
                                from: idx,
                                to: idx + 1,
                            },
                        );
                    });
                }

                line = line
                    .child(
                        row()
                            .gap(2.0)
                            .child(pressable(t, up_btn, !can_up))
                            .child(pressable(t, dn_btn, !can_dn)),
                    )
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        if ev.mods.alt {
                            match ev.key.as_str() {
                                "ArrowUp" if idx > 0 => {
                                    key_cb(
                                        s,
                                        SortableMove {
                                            from: idx,
                                            to: idx - 1,
                                        },
                                    );
                                    return true;
                                }
                                "ArrowDown" if idx + 1 < count => {
                                    key_cb(
                                        s,
                                        SortableMove {
                                            from: idx,
                                            to: idx + 1,
                                        },
                                    );
                                    return true;
                                }
                                _ => {}
                            }
                        }
                        match ev.key.as_str() {
                            "ArrowDown" => {
                                a.focus(nav_keys[(idx + 1) % count].clone());
                                true
                            }
                            "ArrowUp" => {
                                a.focus(nav_keys[(idx + count - 1) % count].clone());
                                true
                            }
                            _ => false,
                        }
                    });
            }

            let mut row_el = pressable(t, line, false);
            if let Some(ref r) = reorder {
                row_el = r.item(cx, idx, format!("{}:{}:drag", self.key, item.key), row_el);
            }
            list = list.child(row_el);
        }
        list
    }
}
