//! Dual-pane [`Transfer`] shuttling list for desktop admin consoles:
//! move items between an Available list and a Selected list with per-pane search filtering,
//! multi-selection checkboxes, and `>` / `<` transfer controls.

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, col, row, text_field};

use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::divider::Divider;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{Handler, pressable};
use crate::option_row::OptionRow;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// One item displayed inside a [`Transfer`] control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferItem {
    /// Stable unique identifier.
    pub id: String,
    /// Primary display label.
    pub label: String,
    /// Optional muted detail shown beside the label.
    pub detail: Option<String>,
    /// Disables selection and transfer when `true`.
    pub disabled: bool,
}

impl TransferItem {
    /// Creates a transfer item with `id` and `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> TransferItem {
        TransferItem {
            id: id.into(),
            label: label.into(),
            detail: None,
            disabled: false,
        }
    }

    /// Adds a quiet secondary detail (e.g. role or scope).
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// Marks the item as non-transferable when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Persistent filter and pane-selection state for a [`Transfer`] list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransferModel {
    left_query: String,
    right_query: String,
    left_checked: BTreeSet<String>,
    right_checked: BTreeSet<String>,
}

impl TransferModel {
    /// Creates an empty transfer model.
    pub fn new() -> TransferModel {
        TransferModel::default()
    }

    /// Toggles selection of `id` in the left (available) pane.
    pub fn toggle_left(&mut self, id: &str) {
        if !self.left_checked.remove(id) {
            self.left_checked.insert(id.to_string());
        }
    }

    /// Toggles selection of `id` in the right (selected) pane.
    pub fn toggle_right(&mut self, id: &str) {
        if !self.right_checked.remove(id) {
            self.right_checked.insert(id.to_string());
        }
    }

    /// Moves all checked left-pane items into `target` and clears left checks.
    pub fn move_right(&mut self, target: &[String]) -> Vec<String> {
        let mut next = target.to_vec();
        for id in std::mem::take(&mut self.left_checked) {
            if !next.iter().any(|x| x == &id) {
                next.push(id);
            }
        }
        next
    }

    /// Removes all checked right-pane items from `target` and clears right checks.
    pub fn move_left(&mut self, target: &[String]) -> Vec<String> {
        let drop = std::mem::take(&mut self.right_checked);
        target
            .iter()
            .filter(|id| !drop.contains(id.as_str()))
            .cloned()
            .collect()
    }
}

type TransferGetter<S> = fn(&mut S) -> &mut TransferModel;

/// Dual-pane searchable shuttling list (`Available` ⇄ `Selected`).
pub struct Transfer<S> {
    key: Key,
    titles: [String; 2],
    items: Vec<TransferItem>,
    target: Vec<String>,
    height: f32,
    model: Option<(TransferModel, TransferGetter<S>)>,
    on_change: Option<Handler<S, Vec<String>>>,
}

impl<S: 'static> Transfer<S> {
    /// Creates a transfer control over `items` with currently assigned `target` IDs.
    pub fn new(
        key: impl Into<Key>,
        items: impl IntoIterator<Item = TransferItem>,
        target: impl IntoIterator<Item = impl Into<String>>,
    ) -> Transfer<S> {
        Transfer {
            key: key.into(),
            titles: ["Available".to_string(), "Selected".to_string()],
            items: items.into_iter().collect(),
            target: target.into_iter().map(Into::into).collect(),
            height: 210.0,
            model: None,
            on_change: None,
        }
    }

    /// Customizes the two pane headings (default `["Available", "Selected"]`).
    pub fn titles(mut self, left: impl Into<String>, right: impl Into<String>) -> Self {
        self.titles = [left.into(), right.into()];
        self
    }

    /// Sets the scrollable list body height in logical px (default `210.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(120.0);
        self
    }

    /// Binds pane search and checkbox selection state.
    pub fn bind(mut self, model: &TransferModel, get: TransferGetter<S>) -> Self {
        self.model = Some((model.clone(), get));
        self
    }

    /// Called with the updated list of selected target IDs whenever items move across panes.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Vec<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the dual-pane transfer element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key_str = self.key.as_str().to_string();
        let target_set: BTreeSet<&str> = self.target.iter().map(String::as_str).collect();
        let (m, get) = match self.model {
            Some((m, g)) => (m, Some(g)),
            None => (TransferModel::default(), None),
        };

        let left_items: Vec<&TransferItem> = self
            .items
            .iter()
            .filter(|it| !target_set.contains(it.id.as_str()))
            .collect();
        let right_items: Vec<&TransferItem> = self
            .items
            .iter()
            .filter(|it| target_set.contains(it.id.as_str()))
            .collect();

        let left_pane = build_pane(
            cx,
            &key_str,
            "left",
            &self.titles[0],
            &left_items,
            &m.left_query,
            &m.left_checked,
            self.height,
            get,
            true,
        );
        let right_pane = build_pane(
            cx,
            &key_str,
            "right",
            &self.titles[1],
            &right_items,
            &m.right_query,
            &m.right_checked,
            self.height,
            get,
            false,
        );

        let can_right = !m.left_checked.is_empty();
        let can_left = !m.right_checked.is_empty();

        let mover = |side: &str, label: &str, glyph: Builtin, on: bool| {
            IconButton::new(format!("{key_str}:{side}"), label, glyph)
                .variant(if on {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                })
                .size(ButtonSize::Compact)
                .disabled(!on)
        };
        let mut to_right = mover(
            "to-right",
            "Move selected to right",
            Builtin::ChevronRight,
            can_right,
        );
        let mut to_left = mover(
            "to-left",
            "Move selected to left",
            Builtin::ChevronLeft,
            can_left,
        );

        if let (Some(get), Some(cb)) = (get, self.on_change) {
            let target_r = self.target.clone();
            let cb_r = Rc::clone(&cb);
            to_right = to_right.on_press(move |s, a| {
                let next = get(s).move_right(&target_r);
                cb_r(s, a, next);
            });
            let target_l = self.target;
            to_left = to_left.on_press(move |s, a| {
                let next = get(s).move_left(&target_l);
                cb(s, a, next);
            });
        }

        let controls = col()
            .gap(6.0)
            .align(Align::Center)
            .shrink(0.0)
            .child(to_right.build(cx))
            .child(to_left.build(cx));

        row()
            .key(self.key)
            .role(Role::Group)
            .label("Transfer list")
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(left_pane)
            .child(controls)
            .child(right_pane)
    }
}

#[allow(clippy::too_many_arguments)]
fn build_pane<S: 'static>(
    cx: &Cx,
    root_key: &str,
    side: &str,
    title: &str,
    items: &[&TransferItem],
    query: &str,
    checked: &BTreeSet<String>,
    height: f32,
    get: Option<TransferGetter<S>>,
    is_left: bool,
) -> El<S> {
    let t = cx.theme();
    let q = query.trim().to_ascii_lowercase();
    let filtered: Vec<&&TransferItem> = items
        .iter()
        .filter(|it| q.is_empty() || it.label.to_ascii_lowercase().contains(&q))
        .collect();
    let checked_count = items
        .iter()
        .filter(|it| checked.contains(it.id.as_str()))
        .count();

    let header = row()
        .w_full()
        .h(34.0)
        .pad_xy(t.spacing.s3, 0.0)
        .align(Align::Center)
        .fill(t.colors.sunken)
        .child(
            Text::new(title)
                .size(TypeSize::Xs)
                .weight(TypeWeight::Semibold)
                .build(cx)
                .grow(1.0),
        )
        .child(
            Text::new(format!("{checked_count}/{}", items.len()))
                .size(TypeSize::Xs)
                .ink(TextInk::Muted)
                .build(cx),
        );

    let search_key = format!("{root_key}:{side}:search");
    let search_focused = cx.is_focused(&search_key);
    let mut input = text_field(search_key)
        .label(format!("Filter {title}"))
        .value(query)
        .placeholder("Filter…")
        .font_size(t.text.xs.size)
        .color(t.colors.text_strong)
        .focus_ring(Color::TRANSPARENT)
        .grow(1.0)
        .min_w(0.0);
    if let Some(get) = get {
        input = input.on_change(move |s, _, v: &str| {
            let m = get(s);
            if is_left {
                m.left_query = v.to_string();
            } else {
                m.right_query = v.to_string();
            }
        });
    }
    let search_row = InputShell::new()
        .size(InputSize::Small)
        .focused(search_focused)
        .leading_icon(Builtin::Search)
        .child(input)
        .build(cx)
        .w_full();

    let mut list_col = col()
        .w_full()
        .h(height)
        .scroll_y()
        .hide_bar_y()
        .pad(4.0)
        .gap(2.0);
    if filtered.is_empty() {
        list_col = list_col.child(
            row().w_full().h(height - 16.0).center().child(
                Text::new("No items")
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx),
            ),
        );
    } else {
        for it in filtered {
            let is_on = checked.contains(it.id.as_str());
            let mut item_row =
                OptionRow::new(format!("{root_key}:{side}:{}", it.id), it.label.clone())
                    .role(Role::Checkbox)
                    .check(is_on)
                    .chosen(is_on)
                    .lead_slot(true)
                    .highlighted(is_on)
                    .disabled(it.disabled);
            if let Some(det) = &it.detail {
                item_row = item_row.hint(det.clone());
            }
            if let Some(get) = get {
                let id = it.id.clone();
                item_row = item_row.on_press(move |s, _| {
                    if is_left {
                        get(s).toggle_left(&id);
                    } else {
                        get(s).toggle_right(&id);
                    }
                });
            }
            list_col = list_col.child(pressable(t, item_row.build(cx).checked(is_on), it.disabled));
        }
    }

    card_frame(t, CardStyle::Panel, col())
        .w(0.0)
        .grow(1.0)
        .min_w(140.0)
        .clip()
        .child(header)
        .child(Divider::horizontal().build(cx))
        .child(col().w_full().pad(6.0).child(search_row))
        .child(list_col)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_model_moves_items_between_panes() {
        let mut m = TransferModel::new();
        m.toggle_left("b");
        m.toggle_left("c");
        let right = m.move_right(&["a".into()]);
        assert_eq!(right, vec!["a", "b", "c"]);

        m.toggle_right("b");
        let after = m.move_left(&right);
        assert_eq!(after, vec!["a", "c"]);
    }
}
