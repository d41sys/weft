//! [`IconPicker`]: a glyph out of a grid, with a search and categories.

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::{Act, Align, Cx, El, Icon, Key, KeyEvent, Role, col, el, icon, row, text, text_field};

use super::{
    OptionPills, PickOption, nothing, popup, search_head, trigger, trigger_key, trigger_words,
};
use crate::look::{Handler, Press, Pressing, RowLight, eased_height, pressable, scaled};
use crate::option_row::menu_row_radius;

/// One glyph of an [`IconPicker`].
#[derive(Clone)]
pub struct IconItem {
    /// What the app knows it by.
    pub id: String,
    /// Its name, which the search reads.
    pub label: String,
    /// The place of its category in the picker's list.
    pub category: usize,
    /// The drawing.
    pub glyph: Icon,
}

impl IconItem {
    /// A glyph of the first category.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        glyph: impl Into<Icon>,
    ) -> IconItem {
        IconItem {
            id: id.into(),
            label: label.into(),
            category: 0,
            glyph: glyph.into(),
        }
    }

    /// The place of its category.
    pub fn category(mut self, category: usize) -> Self {
        self.category = category;
        self
    }
}

/// Where a key takes a cursor at `at` among `count` cells in rows of `columns`: `"left"` and
/// `"right"` go along and on to the next row, `"up"` and `"down"` go a row, staying in the
/// column (the last row may be short), `"first"` and `"last"` to the ends. `None` when that
/// leaves the grid.
pub fn icon_grid_step(to: &str, at: usize, count: usize, columns: usize) -> Option<usize> {
    if at >= count || columns == 0 {
        return None;
    }
    match to {
        "left" => at.checked_sub(1),
        "right" => (at + 1 < count).then_some(at + 1),
        "up" => at.checked_sub(columns),
        "down" => {
            let below = at + columns;
            if below < count {
                Some(below)
            } else {
                // A short last row: its end, when there is a row below at all.
                (at / columns < (count - 1) / columns).then_some(count - 1)
            }
        }
        "first" => Some(0),
        "last" => Some(count - 1),
        _ => None,
    }
}

/// What an [`IconPicker`] keeps between frames.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IconPickerModel {
    open: bool,
    query: String,
    category: Option<usize>,
    active: usize,
}

impl IconPickerModel {
    /// Whether the popup is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the popup and forgets the search.
    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.active = 0;
    }
}

/// The words of an [`IconPicker`], which the app gives.
#[derive(Clone, Debug)]
pub struct IconPickerLabels {
    /// The control's name ("Project icon").
    pub name: String,
    /// What the button says with nothing chosen.
    pub placeholder: String,
    /// The search field's name.
    pub search: String,
    /// What the empty search field says.
    pub search_placeholder: String,
    /// The pill that shows every category ("All").
    pub all: String,
    /// What is said when nothing matches.
    pub no_matches: String,
}

/// A button that shows the chosen glyph and opens a grid of them, with a search and the
/// categories. Down from the search goes into the grid, where the arrows walk it both ways,
/// Home and End go to the ends, Up from the first row goes back to the search, Enter or Space
/// takes a glyph, and Escape closes.
pub struct IconPicker<S> {
    key: Key,
    labels: IconPickerLabels,
    categories: Vec<String>,
    icons: Vec<IconItem>,
    selected: Option<String>,
    columns: usize,
    model: IconPickerModel,
    get: Option<fn(&mut S) -> &mut IconPickerModel>,
    on_change: Option<Handler<S, String>>,
}

impl<S: 'static> IconPicker<S> {
    /// A picker of `icons` under `categories` (none is allowed), with the glyph `selected`.
    pub fn new(
        key: impl Into<Key>,
        labels: IconPickerLabels,
        categories: impl IntoIterator<Item = impl Into<String>>,
        icons: impl IntoIterator<Item = IconItem>,
        selected: Option<&str>,
    ) -> IconPicker<S> {
        IconPicker {
            key: key.into(),
            labels,
            categories: categories.into_iter().map(Into::into).collect(),
            icons: icons.into_iter().collect(),
            selected: selected.map(str::to_string),
            columns: 8,
            model: IconPickerModel::default(),
            get: None,
            on_change: None,
        }
    }

    /// How many glyphs stand in a row (8 by default).
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.clamp(1, 24);
        self
    }

    /// The model the app keeps.
    pub fn bind(
        mut self,
        model: &IconPickerModel,
        get: fn(&mut S) -> &mut IconPickerModel,
    ) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Runs with the id of the glyph that was chosen.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the button, and the popup while it is open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let chosen = self
            .icons
            .iter()
            .find(|i| self.selected.as_ref() == Some(&i.id));
        let shown = chosen.map(|i| i.label.as_str());
        let lead = chosen.map(|i| {
            el().size(24.0, 24.0)
                .center()
                .child(icon(i.glyph.clone()).size(16.0).color(c.text_strong).el())
        });
        let button = trigger(
            cx,
            &key,
            &self.labels.name,
            trigger_words(cx, shown, &self.labels.placeholder),
            shown,
            self.model.open,
            lead,
        );
        let Some(get) = self.get else {
            return col().key(key).w_full().child(button);
        };
        let at = self
            .selected
            .as_ref()
            .and_then(|id| self.icons.iter().position(|i| &i.id == id));
        let button = button.on_press_with(move |s, _| {
            let m = get(s);
            if m.open {
                m.close();
            } else {
                m.open = true;
                m.category = None;
                m.active = at.unwrap_or(0);
            }
        });
        let mut out = col().key(key.clone()).w_full().child(button);
        if self.model.open {
            out = out.child(self.panel(cx, &key, get));
        }
        out
    }

    fn panel(self, cx: &Cx, key: &str, get: fn(&mut S) -> &mut IconPickerModel) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let query = self.model.query.trim();
        let category = self.model.category.filter(|&i| i < self.categories.len());
        let found: Vec<&IconItem> = self
            .icons
            .iter()
            .filter(|i| category.is_none_or(|cat| i.category == cat))
            .filter(|i| crate::search::fuzzy(query, &i.label).is_some())
            .collect();
        let columns = self.columns;
        let count = found.len();
        let active = self.model.active.min(count.saturating_sub(1));
        let cell = scaled(t, 34.0);
        // One inset for the pills, the grid and what is under them, on all four sides.
        let edge = t.spacing.s2;
        let width = cell * columns as f32 + 2.0 * (columns as f32 - 1.0);
        let search_key = format!("{key}:search");
        let cell_keys: Rc<[String]> = found
            .iter()
            .map(|i| format!("{key}:icon:{}", i.id))
            .collect();
        let choose = {
            let on_change = self.on_change.clone();
            Rc::new(move |s: &mut S, a: &mut Act, id: &str| {
                get(s).close();
                if let Some(f) = &on_change {
                    f(s, a, id.to_string());
                }
            })
        };

        let field = {
            let (cells, choose) = (Rc::clone(&cell_keys), Rc::clone(&choose));
            let first = found.first().map(|i| i.id.clone());
            text_field(search_key.clone())
                .label(self.labels.search.clone())
                .value(&self.model.query)
                .placeholder(&self.labels.search_placeholder)
                .on_change(move |s, _, q: &str| {
                    let m = get(s);
                    m.query = q.to_string();
                    m.active = 0;
                })
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    if ev.mods != weft::Mods::default() {
                        return false;
                    }
                    match ev.key.as_str() {
                        "Escape" => get(s).close(),
                        "Enter" => {
                            if let Some(id) = &first {
                                choose(s, a, id);
                            }
                        }
                        "ArrowDown" => {
                            if let Some(k) = cells.get(active) {
                                a.focus(k.clone());
                                a.scroll_into_view(k.clone());
                            }
                        }
                        _ => return false,
                    }
                    true
                })
        };

        let mut panel = col().w(width + 2.0 * edge).pad(edge).gap(edge);
        if !self.categories.is_empty() {
            let pills = std::iter::once(PickOption::new("all", self.labels.all.clone())).chain(
                self.categories
                    .iter()
                    .enumerate()
                    .map(|(i, name)| PickOption::new(i.to_string(), name.clone())),
            );
            let on = category.map_or_else(|| "all".to_string(), |i| i.to_string());
            panel = panel.child(
                OptionPills::new(
                    format!("{key}:categories"),
                    self.labels.name.clone(),
                    pills,
                    &BTreeSet::from([on]),
                )
                .on_change(move |s, _, next| {
                    let m = get(s);
                    m.category = next.iter().next().and_then(|id| id.parse().ok());
                    m.active = 0;
                })
                .build(cx),
            );
        }

        let grid_keys = Rc::clone(&cell_keys);
        let back = search_key.clone();
        let mut grid = col()
            .key(format!("{key}:grid"))
            .role(Role::ListBox)
            .label(self.labels.name.clone())
            .max_h(cell * 6.0 + 10.0)
            .gap(2.0)
            .hover_group()
            .scroll_y()
            .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                if ev.mods != weft::Mods::default() || count == 0 {
                    return false;
                }
                let to = match ev.key.as_str() {
                    "ArrowLeft" if a.rtl() => "right",
                    "ArrowRight" if a.rtl() => "left",
                    "ArrowLeft" => "left",
                    "ArrowRight" => "right",
                    "ArrowUp" => "up",
                    "ArrowDown" => "down",
                    "Home" => "first",
                    "End" => "last",
                    _ => return false,
                };
                match icon_grid_step(to, active, count, columns) {
                    Some(next) => {
                        get(s).active = next;
                        a.focus(grid_keys[next].clone());
                        a.scroll_into_view(grid_keys[next].clone());
                    }
                    None if to == "up" => a.focus(back.clone()),
                    None => {}
                }
                true
            });
        if found.is_empty() {
            grid = grid.child(nothing(cx, key, &self.labels.no_matches));
        }
        for (r, items) in found.chunks(columns).enumerate() {
            let mut line = row().gap(2.0).shrink(0.0);
            for (n, item) in items.iter().enumerate() {
                let i = r * columns + n;
                let on = self.selected.as_ref() == Some(&item.id);
                let (choose, id) = (Rc::clone(&choose), item.id.clone());
                let mut b = el()
                    .key(cell_keys[i].clone())
                    .role(Role::Option)
                    .label(item.label.clone())
                    .selected(on)
                    .size(cell, cell)
                    .shrink(0.0)
                    .center()
                    .radius(menu_row_radius(t))
                    .picture_light(t, on)
                    .press(t, Press::Compact)
                    .tooltip(item.label.clone())
                    .on_press_with(move |s, a| choose(s, a, &id))
                    .child(
                        icon(item.glyph.clone())
                            .size(scaled(t, 18.0))
                            .color(if on { c.accent } else { c.text_body })
                            .el(),
                    );
                // One Tab stop: the cell the arrows are on.
                b = if i == active {
                    pressable(t, b, false)
                } else {
                    b.cursor(weft::Cursor::Pointer)
                };
                line = line.child(b);
            }
            grid = grid.child(line);
        }
        panel = panel.child(eased_height(
            col().key(format!("{key}:grid-box")).child(grid),
        ));
        let mut body = col().child(search_head(cx, key, field)).child(panel);
        if let Some(item) = found.get(active) {
            // Its picture stands under the first column's.
            body = body.child(el().w_full().h(1.0).fill(c.line)).child(
                row()
                    .align(Align::Center)
                    .gap(edge)
                    .pad_xy(edge * 2.0, edge)
                    .child(icon(item.glyph.clone()).size(14.0).color(c.text_muted).el())
                    .child(
                        text(item.label.clone())
                            .key(format!("{key}:name"))
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            );
        }

        popup(cx, key, trigger_key(key), &self.labels.name, move |s| {
            get(s).close()
        })
        .initial_focus(search_key)
        .pad(0.0)
        .child(body)
    }
}
