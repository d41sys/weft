//! Searchable categorized keyboard shortcut cheat-sheet [`HotkeySheet`] (inspired by Palantir
//! Blueprint `HotkeysDialog`, Linear, and VS Code).

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, col, el, icon, row, text, text_field};

use crate::containers::{Keybind, KeybindVariant};
use crate::look::Handler;

/// One keyboard shortcut entry inside a [`HotkeyGroup`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyBinding {
    /// Human-readable command description (e.g. `"Open command palette"`).
    pub label: String,
    /// Ordered keycap tokens (e.g. `["⌘", "K"]`).
    pub keys: Vec<String>,
}

impl HotkeyBinding {
    /// Creates a shortcut binding for `label` and `keys`.
    pub fn new(
        label: impl Into<String>,
        keys: impl IntoIterator<Item = impl Into<String>>,
    ) -> HotkeyBinding {
        HotkeyBinding {
            label: label.into(),
            keys: keys.into_iter().map(Into::into).collect(),
        }
    }
}

/// A named category of [`HotkeyBinding`]s inside a [`HotkeySheet`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyGroup {
    /// Category title (e.g. `"Navigation"`, `"Editor"`).
    pub title: String,
    /// Shortcuts in this category.
    pub bindings: Vec<HotkeyBinding>,
}

impl HotkeyGroup {
    /// Creates a shortcut category group.
    pub fn new(
        title: impl Into<String>,
        bindings: impl IntoIterator<Item = HotkeyBinding>,
    ) -> HotkeyGroup {
        HotkeyGroup {
            title: title.into(),
            bindings: bindings.into_iter().collect(),
        }
    }
}

/// Filters `groups` case-insensitively by `query`, dropping groups with zero matches.
pub fn filter_hotkeys(groups: &[HotkeyGroup], query: &str) -> Vec<HotkeyGroup> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return groups.to_vec();
    }
    groups
        .iter()
        .filter_map(|g| {
            let group_hit = g.title.to_ascii_lowercase().contains(&q);
            let bindings: Vec<HotkeyBinding> = g
                .bindings
                .iter()
                .filter(|b| {
                    group_hit
                        || b.label.to_ascii_lowercase().contains(&q)
                        || b.keys.iter().any(|k| k.to_ascii_lowercase().contains(&q))
                })
                .cloned()
                .collect();
            if bindings.is_empty() {
                None
            } else {
                Some(HotkeyGroup {
                    title: g.title.clone(),
                    bindings,
                })
            }
        })
        .collect()
}

/// Searchable categorized keyboard shortcut reference sheet.
pub struct HotkeySheet<S> {
    key: Key,
    query: String,
    groups: Vec<HotkeyGroup>,
    max_height: f32,
    on_filter: Option<Handler<S, String>>,
}

impl<S: 'static> HotkeySheet<S> {
    /// Creates a hotkey sheet showing `groups` filtered by `query`.
    pub fn new(
        key: impl Into<Key>,
        query: impl Into<String>,
        groups: impl IntoIterator<Item = HotkeyGroup>,
    ) -> HotkeySheet<S> {
        HotkeySheet {
            key: key.into(),
            query: query.into(),
            groups: groups.into_iter().collect(),
            max_height: 260.0,
            on_filter: None,
        }
    }

    /// Sets the scrollable body max height in logical px (default `260.0`).
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height = px.max(120.0);
        self
    }

    /// Called whenever the search filter changes.
    pub fn on_filter(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_filter = Some(Rc::new(f));
        self
    }

    /// Builds the hotkey cheat-sheet element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let search_key = format!("{key_str}:search");
        let focused = cx.focus_within(&search_key);

        let mut field = text_field(search_key)
            .label("Filter shortcuts")
            .value(&self.query)
            .placeholder("Filter shortcuts…")
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT)
            .grow(1.0)
            .min_w(0.0);
        if let Some(cb) = self.on_filter {
            field = field.on_change(move |s, a, v: &str| cb(s, a, v.to_string()));
        }

        let search_bar = row()
            .w_full()
            .h(34.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken)
            .border(1.0, if focused { c.accent } else { c.line })
            .radius(t.radii.small)
            .child(icon(Builtin::Search).size(13.0).color(c.text_muted).el())
            .child(field);

        let visible = filter_hotkeys(&self.groups, &self.query);
        let mut list_body = col()
            .w_full()
            .max_h(self.max_height)
            .scroll_y()
            .hide_bar_y()
            .gap(t.spacing.s3);

        if visible.is_empty() {
            list_body = list_body.child(
                row().w_full().h(80.0).center().child(
                    text("No matching shortcuts")
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                ),
            );
        } else {
            for grp in visible {
                let mut g_col = col().w_full().gap(4.0).child(
                    text(grp.title)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_muted),
                );
                for (i, b) in grp.bindings.into_iter().enumerate() {
                    if i > 0 {
                        g_col = g_col.child(el().w_full().h(1.0).fill(c.line.with_alpha(0.55)));
                    }
                    g_col = g_col.child(
                        row()
                            .w_full()
                            .min_h(30.0)
                            .align(Align::Center)
                            .gap(t.spacing.s2)
                            .child(
                                text(b.label)
                                    .font_size(t.text.sm.size)
                                    .color(c.text_body)
                                    .grow(1.0),
                            )
                            .child(
                                Keybind::new(b.keys)
                                    .variant(KeybindVariant::Boxed)
                                    .build(cx),
                            ),
                    );
                }
                list_body = list_body.child(g_col);
            }
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Keyboard shortcuts")
            .w_full()
            .gap(t.spacing.s3)
            .child(search_bar)
            .child(list_body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_hotkeys_matches_labels_keys_and_groups() {
        let groups = vec![
            HotkeyGroup::new(
                "Navigation",
                [
                    HotkeyBinding::new("Command palette", ["⌘", "K"]),
                    HotkeyBinding::new("Quick open", ["⌘", "P"]),
                ],
            ),
            HotkeyGroup::new(
                "Editor",
                [HotkeyBinding::new("Format code", ["⇧", "⌥", "F"])],
            ),
        ];
        assert_eq!(filter_hotkeys(&groups, "").len(), 2);
        let hits = filter_hotkeys(&groups, "palette");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].bindings.len(), 1);
        assert!(filter_hotkeys(&groups, "nonexistent").is_empty());
    }
}
