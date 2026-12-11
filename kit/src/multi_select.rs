//! Searchable [`MultiSelect`] dropdown displaying selected choices as removable [`Tag`](crate::Tag) pills.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cross, Cx, El, FIELD_TEXT_INSET, Key, KeyEvent, Placement, Role,
    Side, col, el, overlay, row, text, text_field, wrap_row,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::divider::Divider;
use crate::input_shell::{InputShell, InputSize, content_gap};
use crate::look::{Handler, Inset, pressable, quick};
use crate::option_row::{OptionRow, menu_row_radius, menu_surface};
use crate::search::fuzzy_match;
use crate::tag::{Tag, TagSize};
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// Open and search-filter state for a [`MultiSelect`] stored in application state `S`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MultiSelectModel {
    open: bool,
    query: String,
    highlighted: usize,
}

impl MultiSelectModel {
    /// Creates a closed multi-select model.
    pub fn new() -> MultiSelectModel {
        MultiSelectModel::default()
    }

    /// Returns `true` while the options popover is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the popover and resets the highlight cursor.
    pub fn open(&mut self) {
        self.open = true;
        self.highlighted = 0;
    }

    /// Closes the popover and clears the search query.
    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.highlighted = 0;
    }

    /// Toggles the popover open or closed.
    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    /// Updates the filter query and resets the highlighted row.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
        self.highlighted = 0;
    }

    /// Moves the highlighted row by `delta` within `count` visible items.
    pub fn step(&mut self, delta: isize, count: usize) {
        if count == 0 {
            self.highlighted = 0;
            return;
        }
        let next = (self.highlighted as isize + delta).rem_euclid(count as isize);
        self.highlighted = next as usize;
    }
}

/// One selectable option inside a [`MultiSelect`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiSelectOption {
    /// Stable option value identifier.
    pub value: String,
    /// Human-readable display label.
    pub label: String,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
}

impl MultiSelectOption {
    /// Creates an option with `value` and `label`.
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> MultiSelectOption {
        MultiSelectOption {
            value: value.into(),
            label: label.into(),
            icon: None,
        }
    }

    /// Sets an optional leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }
}

type MultiSelectGetter<S> = fn(&mut S) -> &mut MultiSelectModel;

/// The words a [`MultiSelect`] says, which the app gives (the kit has none of its own).
#[derive(Clone)]
pub struct MultiSelectLabels {
    /// The control's name for tools ("Tags").
    pub name: String,
    /// What the trigger says with nothing chosen ("Select options…").
    pub placeholder: String,
    /// The filter field's name ("Filter options").
    pub filter: String,
    /// What the empty filter field says ("Filter…").
    pub filter_placeholder: String,
    /// What the list says when the filter matches nothing ("No matches").
    pub no_matches: String,
    /// The footer for this many chosen options ("3 selected").
    pub selected: Rc<dyn Fn(usize) -> String>,
    /// The button that clears the choice ("Clear").
    pub clear: String,
    /// The same button's name for tools ("Clear all").
    pub clear_all: String,
}

impl Default for MultiSelectLabels {
    /// No words; the footer is the bare count.
    fn default() -> MultiSelectLabels {
        MultiSelectLabels {
            name: String::new(),
            placeholder: String::new(),
            filter: String::new(),
            filter_placeholder: String::new(),
            no_matches: String::new(),
            selected: Rc::new(|n| n.to_string()),
            clear: String::new(),
            clear_all: String::new(),
        }
    }
}

/// A searchable multi-select control showing selected options as removable chips inside a clean
/// single-border trigger shell, with a filterable popover list and clear-all action.
pub struct MultiSelect<S> {
    key: Key,
    labels: MultiSelectLabels,
    options: Vec<MultiSelectOption>,
    selected: Vec<String>,
    max_chips: usize,
    model: MultiSelectModel,
    get: Option<MultiSelectGetter<S>>,
    on_change: Option<Handler<S, Vec<String>>>,
}

impl<S: 'static> MultiSelect<S> {
    /// Creates a multi-select saying `labels`, with `options` and currently `selected` option
    /// values.
    pub fn new(
        key: impl Into<Key>,
        labels: MultiSelectLabels,
        options: impl IntoIterator<Item = MultiSelectOption>,
        selected: impl IntoIterator<Item = impl Into<String>>,
    ) -> MultiSelect<S> {
        MultiSelect {
            key: key.into(),
            labels,
            options: options.into_iter().collect(),
            selected: selected.into_iter().map(Into::into).collect(),
            max_chips: 4,
            model: MultiSelectModel::new(),
            get: None,
            on_change: None,
        }
    }

    /// Caps the number of visible chips in the trigger before collapsing into a `+N` counter.
    pub fn max_chips(mut self, max: usize) -> Self {
        self.max_chips = max.max(1);
        self
    }

    /// Binds open/filter state to a [`MultiSelectModel`] stored in state `S`.
    pub fn bind(mut self, model: &MultiSelectModel, get: MultiSelectGetter<S>) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Called with the updated list of selected values whenever an option is toggled or removed.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Vec<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the multi-select element (and its floating options popover when open).
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let anchor_key = format!("{}:trigger", self.key);
        let focused = self.model.open || cx.focus_within(self.key.as_str());

        // The chips sit in the field as a TagInput's tags do: at the field's inset on every
        // side, concentric with it, and as far apart as from its line. What the field holds is
        // centred on its height, level with the chevron.
        let nest = Inset::of(t);
        let mut chips = wrap_row()
            .grow(1.0)
            .align_self(Align::Center)
            .align(Align::Center)
            .gap(nest.pad(1.0));
        if self.selected.is_empty() {
            chips = chips.child(
                text(self.labels.placeholder.clone())
                    .font_size(crate::look::input_font_size(t))
                    .color(c.text_muted),
            );
        } else {
            let shown_len = self.selected.len().min(self.max_chips);
            for val in self.selected.iter().take(shown_len) {
                let display = self
                    .options
                    .iter()
                    .find(|o| &o.value == val)
                    .map(|o| o.label.clone())
                    .unwrap_or_else(|| val.clone());
                let mut chip = Tag::new(display)
                    .size(TagSize::Large)
                    .radius(nest.radius)
                    .key(format!("{}:chip:{val}", self.key));
                if let Some(on_change) = &self.on_change {
                    let f = Rc::clone(on_change);
                    let next_list: Vec<String> = self
                        .selected
                        .iter()
                        .filter(|v| *v != val)
                        .cloned()
                        .collect();
                    chip = chip.on_remove(move |s, a| f(s, a, next_list.clone()));
                }
                chips = chips.child(chip.build(cx));
            }
            if self.selected.len() > shown_len {
                chips = chips.child(
                    Text::new(format!("+{}", self.selected.len() - shown_len))
                        .size(TypeSize::Xs)
                        .weight(TypeWeight::Medium)
                        .ink(TextInk::Muted)
                        .build(cx),
                );
            }
        }

        let mut trig = InputShell::new()
            .key(anchor_key.clone())
            .role(Role::ComboBox)
            .label(self.labels.name.clone())
            .focused(focused)
            .multiline(true)
            .text_inset(0.0)
            .pad_y(nest.pad(1.0));
        // Chips sit at the inset, like nested boxes; the placeholder where typed text starts.
        if !self.selected.is_empty() {
            trig = trig.pad_x(nest.pad(1.0), nest.pad(1.0));
        }
        let mut trig = trig
            .child(chips)
            .chevron()
            .build(cx)
            .w_full()
            .expanded(self.model.open);

        if let Some(get) = self.get {
            trig = trig.on_press_with(move |s, _| get(s).toggle());
        }
        let trig = pressable(t, trig, false);

        if !self.model.open {
            return el().key(self.key).w_full().child(trig);
        }

        let filtered: Vec<&MultiSelectOption> = self
            .options
            .iter()
            .filter(|o| fuzzy_match(&self.model.query, &o.label, false).is_some())
            .collect();
        let count = filtered.len();
        let active = if count == 0 {
            0
        } else {
            self.model.highlighted.min(count - 1)
        };

        let search_key = format!("{}:search", self.key);
        let search_focused = cx.is_focused(&search_key);
        let mut search = text_field(search_key)
            .label(self.labels.filter.clone())
            .value(&self.model.query)
            .placeholder(&self.labels.filter_placeholder)
            .w_full()
            .h(30.0)
            .align(Align::Center)
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);

        if let Some(get) = self.get {
            search = search.on_change(move |s, _, q| get(s).set_query(q));
            let active_val = filtered.get(active).map(|o| o.value.clone());
            let selected_now = self.selected.clone();
            let on_change = self.on_change.clone();
            search = search.on_key_with(move |s, a, ev: &KeyEvent| match ev.key.as_str() {
                "ArrowDown" => {
                    get(s).step(1, count);
                    true
                }
                "ArrowUp" => {
                    get(s).step(-1, count);
                    true
                }
                "Enter" => {
                    if let Some(ref val) = active_val
                        && let Some(ref f) = on_change
                    {
                        f(s, a, toggle_value(&selected_now, val));
                    }
                    true
                }
                "Escape" => {
                    get(s).close();
                    true
                }
                _ => false,
            });
        }

        let mut list = col().w_full().max_h(210.0).scroll_y().hover_group();
        if filtered.is_empty() {
            list = list.child(
                row().w_full().pad(10.0).center().child(
                    Text::new(self.labels.no_matches.clone())
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .build(cx),
                ),
            );
        } else {
            for (idx, opt) in filtered.iter().enumerate() {
                let checked = self.selected.iter().any(|v| v == &opt.value);
                let mut item =
                    OptionRow::new(format!("{}:opt:{}", self.key, opt.value), opt.label.clone())
                        .selected(checked)
                        .check(checked)
                        .highlighted(idx == active)
                        .lead_slot(true)
                        .in_menu(true);
                if let Some(g) = opt.icon {
                    item = item.icon(g);
                }
                if let Some(on_change) = &self.on_change {
                    let f = Rc::clone(on_change);
                    let next = toggle_value(&self.selected, &opt.value);
                    item = item.on_press(move |s, a| f(s, a, next.clone()));
                }
                list = list.child(pressable(t, item.build(cx), false));
            }
        }

        let mut footer = row()
            .w_full()
            .align(Align::Center)
            .pad_xy(8.0, 6.0)
            .gap(8.0)
            .child(
                Text::new((self.labels.selected)(self.selected.len()))
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx)
                    .grow(1.0),
            );
        if !self.selected.is_empty()
            && let Some(ref on_change) = self.on_change
        {
            let f = Rc::clone(on_change);
            footer = footer.child(
                Button::new(format!("{}:clear", self.key), self.labels.clear.clone())
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| f(s, a, Vec::new()))
                    .build(cx)
                    .label(self.labels.clear_all.clone()),
            );
        }

        let panel = col()
            .min_w(260.0)
            .child(
                row()
                    .key(format!("{}:search-box", self.key))
                    .w_full()
                    .align(Align::Center)
                    // The field's rule: the picture at the inset, the text as far from it.
                    .gap(content_gap(FIELD_TEXT_INSET))
                    .pad_xy(0.0, 4.0)
                    .pad_start(Inset::GAP - 1.0)
                    .pad_end(Inset::GAP - 1.0)
                    // At the panel's inset, like its rows, so concentric with it.
                    .radius(menu_row_radius(t))
                    .border(
                        1.0,
                        if search_focused {
                            c.accent
                        } else {
                            Color::TRANSPARENT
                        },
                    )
                    .animate(quick(t))
                    .child(
                        InputSize::Small
                            .adornment(Builtin::Search, c.text_muted)
                            .key(format!("{}:search-icon", self.key)),
                    )
                    .child(search),
            )
            .child(Divider::horizontal().build(cx))
            .child(list)
            .child(Divider::horizontal().build(cx))
            .child(footer);

        // The overlay carries the surface and its enter and exit, so the panel stays while it
        // fades out.
        let mut ov = menu_surface(t, overlay())
            .key(format!("{}:ov", self.key))
            .clip()
            .anchor(anchor_key)
            .match_anchor_width()
            .placement(
                Placement::default()
                    .side(Side::Bottom)
                    .cross(Cross::Start)
                    .gap(4.0),
            )
            .child(panel);
        if let Some(get) = self.get {
            ov = ov.on_dismiss(move |s| get(s).close());
        }

        el().key(self.key).w_full().child(trig).child(ov)
    }
}

/// Returns a new selection list with `value` toggled on or off.
pub fn toggle_value(selected: &[String], value: &str) -> Vec<String> {
    if selected.iter().any(|v| v == value) {
        selected
            .iter()
            .filter(|v| v.as_str() != value)
            .cloned()
            .collect()
    } else {
        let mut next = selected.to_vec();
        next.push(value.to_string());
        next
    }
}

#[cfg(test)]
mod tests {
    use super::{MultiSelectModel, toggle_value};

    #[test]
    fn toggle_value_adds_and_removes_cleanly() {
        let a = toggle_value(&[], "rust");
        assert_eq!(a, vec!["rust"]);
        let b = toggle_value(&a, "metal");
        assert_eq!(b, vec!["rust", "metal"]);
        let c = toggle_value(&b, "rust");
        assert_eq!(c, vec!["metal"]);
    }

    #[test]
    fn model_steps_and_clears_query_on_close() {
        let mut m = MultiSelectModel::new();
        m.open();
        m.set_query("me");
        m.step(1, 3);
        m.step(-2, 3);
        assert_eq!(m.highlighted, 2);
        m.close();
        assert!(!m.is_open());
        assert!(m.query.is_empty());
    }
}
