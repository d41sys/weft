//! Searchable [`MultiSelect`] dropdown displaying selected choices as removable [`Tag`](crate::Tag) pills.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cross, Cx, El, Key, KeyEvent, Placement, Role, Side, col, el, icon,
    overlay, row, text, text_field, wrap_row,
};

use crate::look::{
    Handler, held, hover, hover_selected, popover_enter, popover_exit, pressable, quick,
    selected_fill,
};
use crate::search::fuzzy_match;
use crate::tag::{Tag, TagSize};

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

/// A searchable multi-select control showing selected options as removable chips inside a clean
/// single-border trigger shell, with a filterable popover list and clear-all action.
pub struct MultiSelect<S> {
    key: Key,
    label: String,
    placeholder: String,
    options: Vec<MultiSelectOption>,
    selected: Vec<String>,
    max_chips: usize,
    model: MultiSelectModel,
    get: Option<MultiSelectGetter<S>>,
    on_change: Option<Handler<S, Vec<String>>>,
}

impl<S: 'static> MultiSelect<S> {
    /// Creates a multi-select with `options` and currently `selected` option values.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        options: impl IntoIterator<Item = MultiSelectOption>,
        selected: impl IntoIterator<Item = impl Into<String>>,
    ) -> MultiSelect<S> {
        MultiSelect {
            key: key.into(),
            label: label.into(),
            placeholder: "Select options…".to_string(),
            options: options.into_iter().collect(),
            selected: selected.into_iter().map(Into::into).collect(),
            max_chips: 4,
            model: MultiSelectModel::new(),
            get: None,
            on_change: None,
        }
    }

    /// Sets placeholder text shown when no options are selected.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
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

        let mut chips = wrap_row().grow(1.0).align(Align::Center).gap(5.0);
        if self.selected.is_empty() {
            chips = chips.child(
                text(self.placeholder.clone())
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
                    .size(TagSize::Medium)
                    .key(format!("{}:chip:{val}", self.key));
                if let Some(ref on_change) = self.on_change {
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
                    text(format!("+{}", self.selected.len() - shown_len))
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                );
            }
        }

        let mut trig = row()
            .key(anchor_key.clone())
            .role(Role::ComboBox)
            .label(self.label.clone())
            .expanded(self.model.open)
            .w_full()
            .min_h(38.0)
            .align(Align::Center)
            .gap(6.0)
            .pad_edges(weft::Edges {
                top: 6.0,
                right: 10.0,
                bottom: 6.0,
                left: if self.selected.is_empty() { 10.0 } else { 6.0 },
            })
            .fill(c.raised)
            .border(1.0, if focused { c.accent } else { c.line })
            .hover_border(if focused { c.accent } else { c.line_strong })
            .radius(t.radii.medium)
            .animate(quick(t))
            .child(chips)
            .child(
                icon(Builtin::ChevronDown)
                    .size(14.0)
                    .color(c.text_muted)
                    .el()
                    .shrink(0.0)
                    .rotate(if self.model.open { 180.0 } else { 0.0 })
                    .animate(quick(t)),
            );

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
            .label("Filter options")
            .value(&self.model.query)
            .placeholder("Filter…")
            .w_full()
            .h(30.0)
            .align(Align::Center)
            .pad_xy(8.0, 0.0)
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

        let mut list = col().w_full().max_h(210.0).scroll_y().gap(2.0).pad(4.0);
        if filtered.is_empty() {
            list = list.child(
                row().w_full().pad(10.0).center().child(
                    text("No matches")
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
            );
        } else {
            let any_icon = filtered.iter().any(|opt| opt.icon.is_some());
            for (idx, opt) in filtered.iter().enumerate() {
                let checked = self.selected.iter().any(|v| v == &opt.value);
                let is_hi = idx == active;
                let mut item = row()
                    .key(format!("{}:opt:{}", self.key, opt.value))
                    .role(Role::Option)
                    .label(opt.label.clone())
                    .selected(checked)
                    .w_full()
                    .h(30.0)
                    .align(Align::Center)
                    .gap(8.0)
                    .pad_xy(8.0, 0.0)
                    .radius(t.radii.small)
                    .fill(if is_hi {
                        selected_fill(t)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(if is_hi { hover_selected(t) } else { hover(t) })
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .child(
                        el().size(15.0, 15.0)
                            .shrink(0.0)
                            .radius(4.0)
                            .center()
                            .fill(if checked {
                                c.accent
                            } else {
                                Color::TRANSPARENT
                            })
                            .border(1.0, if checked { c.accent } else { c.line_strong })
                            .child(if checked {
                                icon(Builtin::Check).size(10.0).color(c.on_accent).el()
                            } else {
                                el()
                            }),
                    );
                if let Some(g) = opt.icon {
                    item = item.child(icon(g).size(14.0).color(c.text_muted).el().shrink(0.0));
                } else if any_icon {
                    item = item.child(el().w(14.0).shrink(0.0));
                }
                item = item.child(
                    text(opt.label.clone())
                        .grow(1.0)
                        .font_size(t.text.sm.size)
                        .color(c.text_strong),
                );
                if let Some(ref on_change) = self.on_change {
                    let f = Rc::clone(on_change);
                    let next = toggle_value(&self.selected, &opt.value);
                    item = item.on_press_with(move |s, a| f(s, a, next.clone()));
                }
                list = list.child(pressable(t, item, false));
            }
        }

        let mut footer = row()
            .w_full()
            .align(Align::Center)
            .pad_xy(8.0, 6.0)
            .gap(8.0)
            .child(
                text(format!("{} selected", self.selected.len()))
                    .grow(1.0)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        if !self.selected.is_empty()
            && let Some(ref on_change) = self.on_change
        {
            let f = Rc::clone(on_change);
            footer = footer.child(pressable(
                t,
                row()
                    .key(format!("{}:clear", self.key))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label("Clear all")
                    .pad_xy(6.0, 3.0)
                    .radius(t.radii.small)
                    .hover_fill(hover(t))
                    .child(
                        text("Clear")
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .on_press_with(move |s, a| f(s, a, Vec::new())),
                false,
            ));
        }

        let panel = col()
            .w(260.0)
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
            .clip()
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(6.0)
                    .pad_xy(8.0, 4.0)
                    .radius(t.radii.small)
                    .border(
                        1.0,
                        if search_focused {
                            c.accent
                        } else {
                            Color::TRANSPARENT
                        },
                    )
                    .animate(quick(t))
                    .child(icon(Builtin::Search).size(13.0).color(c.text_muted).el())
                    .child(search),
            )
            .child(el().w_full().h(1.0).fill(c.line))
            .child(list)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(footer);

        let mut ov = overlay()
            .key(format!("{}:ov", self.key))
            .anchor(anchor_key)
            .placement(
                Placement::default()
                    .side(Side::Bottom)
                    .cross(Cross::Start)
                    .gap(4.0),
            )
            .enter(popover_enter(t))
            .exit(popover_exit(t))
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
