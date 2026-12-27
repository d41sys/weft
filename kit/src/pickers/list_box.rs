//! [`ListBox`]: a list that stands on the page, to choose one or many from.

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::{Act, Color, Cx, El, Key, KeyEvent, Role, col};

use crate::look::{Handler, Inset, hover, quick, scaled, selected_fill};
use crate::option_row::{OptionHeading, OptionRow};

/// How long a pause ends the word being typed, seconds.
const TYPE_PAUSE: f32 = 0.7;
/// How many rows Page Up and Page Down go.
const PAGE: usize = 8;

/// One row of a [`ListBox`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListBoxItem {
    /// What the app knows it by.
    pub id: String,
    /// Its words.
    pub label: String,
    /// Quiet words under them.
    pub detail: Option<String>,
    /// The heading it stands under; rows of one group follow one another.
    pub group: Option<String>,
    /// Shown but passed by.
    pub disabled: bool,
}

impl ListBoxItem {
    /// A row with these words.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> ListBoxItem {
        ListBoxItem {
            id: id.into(),
            label: label.into(),
            detail: None,
            group: None,
            disabled: false,
        }
    }

    /// Quiet words under the label.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// The heading it stands under.
    pub fn group(mut self, heading: impl Into<String>) -> Self {
        self.group = Some(heading.into());
        self
    }

    /// Shown dimmed, and passed by.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The ids of the rows from place `from` to place `to`, both included and in either order, that
/// can be chosen.
pub fn list_range(items: &[ListBoxItem], from: usize, to: usize) -> BTreeSet<String> {
    let (a, b) = (from.min(to), from.max(to));
    items
        .iter()
        .take(b.saturating_add(1))
        .skip(a)
        .filter(|i| !i.disabled)
        .map(|i| i.id.clone())
        .collect()
}

/// The row that typing `typed` goes to from place `from`: the next whose words start with it.
/// One letter typed again and again goes from one such row to the next.
pub fn list_type_ahead(items: &[ListBoxItem], from: usize, typed: &str) -> Option<usize> {
    let mut chars = typed.chars();
    let first = chars.next()?;
    let again = chars.all(|c| c == first);
    let want: String = if again {
        first.to_lowercase().collect()
    } else {
        typed.to_lowercase()
    };
    let n = items.len();
    let start = if typed.chars().count() == 1 || again {
        from.saturating_add(1)
    } else {
        from
    };
    (0..n)
        .map(|k| (start % n + k) % n)
        .find(|&i| !items[i].disabled && items[i].label.to_lowercase().starts_with(&want))
}

/// What a [`ListBox`] keeps between frames: the row the keys are on, where a range starts and
/// what has been typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListBoxModel {
    active: Option<usize>,
    anchor: Option<usize>,
    typed: String,
}

impl ListBoxModel {
    /// The place of the row the keys are on.
    pub fn active(&self) -> Option<usize> {
        self.active
    }
}

/// A list that stands on the page. It takes the focus as one: Up and Down, Home, End and the
/// page keys move, typing goes to the row that starts so, and with [`ListBox::multiple`] Space
/// turns a row on and off, Shift with a move or a press chooses a range, and Cmd or Ctrl with
/// A chooses all. Without it the row the keys are on is the chosen one.
pub struct ListBox<S> {
    key: Key,
    label: String,
    items: Vec<ListBoxItem>,
    selected: BTreeSet<String>,
    multiple: bool,
    height: Option<f32>,
    model: ListBoxModel,
    get: Option<fn(&mut S) -> &mut ListBoxModel>,
    on_change: Option<Handler<S, BTreeSet<String>>>,
}

impl<S: 'static> ListBox<S> {
    /// A list named `label` of `items`, with the ids in `selected` chosen.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: impl IntoIterator<Item = ListBoxItem>,
        selected: &BTreeSet<String>,
    ) -> ListBox<S> {
        ListBox {
            key: key.into(),
            label: label.into(),
            items: items.into_iter().collect(),
            selected: selected.clone(),
            multiple: false,
            height: None,
            model: ListBoxModel::default(),
            get: None,
            on_change: None,
        }
    }

    /// Many may be chosen.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// The most it is high, px; past it the rows scroll.
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px);
        self
    }

    /// The model the app keeps.
    pub fn bind(mut self, model: &ListBoxModel, get: fn(&mut S) -> &mut ListBoxModel) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Runs with the chosen ids after each change.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, BTreeSet<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the list.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let row_key = {
            let key = key.clone();
            move |id: &str| format!("{key}:row:{id}")
        };
        let items = Rc::new(self.items);
        let multiple = self.multiple;
        // The row the keys start from: where they were, else the first chosen, else the first.
        let active = self
            .model
            .active
            .filter(|&i| i < items.len())
            .or_else(|| items.iter().position(|i| self.selected.contains(&i.id)))
            .or_else(|| items.iter().position(|i| !i.disabled));
        let nest = Inset::of(t);
        let keyed = cx.is_focused(&key) && cx.focus_visible();
        let mut list = col()
            .key(key.clone())
            .role(Role::ListBox)
            .label(self.label)
            .w_full()
            .pad(nest.pad(1.0))
            .border(1.0, if keyed { c.accent } else { c.line })
            .animate(quick(t))
            .radius(nest.outer())
            .hover_group()
            .focusable()
            // The frame itself takes the accent, as a field's does.
            .focus_ring(Color::TRANSPARENT);
        if let Some(h) = self.height {
            list = list.max_h(h).scroll_y();
        }
        if multiple {
            list = list.multiselectable();
        }
        if let Some(i) = active {
            list = list.active_descendant(row_key(&items[i].id));
        }

        if let (Some(get), Some(at)) = (self.get, active) {
            let (items, selected, on_change, row_key) = (
                Rc::clone(&items),
                self.selected.clone(),
                self.on_change.clone(),
                row_key.clone(),
            );
            let typed_timer = format!("{key}:typed");
            list = list.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let m = ev.mods;
                let emit = |s: &mut S, a: &mut Act, next: BTreeSet<String>| {
                    if next != selected
                        && let Some(f) = &on_change
                    {
                        f(s, a, next);
                    }
                };
                if (m.cmd || m.ctrl) && !m.alt {
                    if multiple && ev.key.eq_ignore_ascii_case("a") {
                        emit(s, a, list_range(&items, 0, items.len()));
                        return true;
                    }
                    return false;
                }
                if m.alt {
                    return false;
                }
                let open = |i: &usize| !items[*i].disabled;
                let n = items.len();
                let to = match ev.key.as_str() {
                    "ArrowDown" => (at + 1..n).find(open),
                    "ArrowUp" => (0..at).rev().find(open),
                    "Home" => (0..n).find(open),
                    "End" => (0..n).rev().find(open),
                    "PageDown" => (at..=(at + PAGE).min(n - 1)).rev().find(open),
                    "PageUp" => (at.saturating_sub(PAGE)..=at).find(open),
                    " " | "Space" | "Enter" => {
                        if items[at].disabled {
                            return true;
                        }
                        let one = BTreeSet::from([items[at].id.clone()]);
                        let model = get(s);
                        let anchor = model.anchor.unwrap_or(at);
                        model.active = Some(at);
                        if !m.shift {
                            model.anchor = Some(at);
                        }
                        let next = if !multiple {
                            one
                        } else if m.shift {
                            &selected | &list_range(&items, anchor, at)
                        } else {
                            &selected ^ &one
                        };
                        emit(s, a, next);
                        return true;
                    }
                    k if k.chars().count() == 1 => {
                        let model = get(s);
                        model.typed.push_str(k);
                        let found = list_type_ahead(&items, at, &model.typed);
                        a.after(typed_timer.clone(), TYPE_PAUSE, move |s: &mut S, _| {
                            get(s).typed.clear();
                        });
                        if let Some(to) = found {
                            let model = get(s);
                            model.active = Some(to);
                            model.anchor = Some(to);
                            a.scroll_into_view(row_key(&items[to].id));
                            if !multiple {
                                emit(s, a, BTreeSet::from([items[to].id.clone()]));
                            }
                        }
                        return true;
                    }
                    _ => return false,
                };
                // At an end the key is still the list's, so the page does not scroll.
                let Some(to) = to else { return true };
                a.scroll_into_view(row_key(&items[to].id));
                let model = get(s);
                let anchor = model.anchor.unwrap_or(at);
                model.active = Some(to);
                model.anchor = Some(if m.shift { anchor } else { to });
                if !multiple {
                    emit(s, a, BTreeSet::from([items[to].id.clone()]));
                } else if m.shift {
                    emit(s, a, list_range(&items, anchor, to));
                }
                true
            });
        }

        let mut group: Option<&str> = None;
        for (i, item) in items.iter().enumerate() {
            if item.group.as_deref() != group {
                group = item.group.as_deref();
                if let Some(heading) = group {
                    list = list.child(OptionHeading::new(heading).lead_slot(multiple).build(cx));
                }
            }
            let chosen = self.selected.contains(&item.id);
            let lit = keyed && active == Some(i);
            let mut option = OptionRow::new(row_key(&item.id), item.label.clone())
                .in_menu(true)
                .selected(chosen)
                .chosen(chosen)
                .highlighted(lit)
                .disabled(item.disabled);
            if multiple {
                option = option.check(chosen);
            }
            if let Some(d) = &item.detail {
                option = option.description(d.clone());
            }
            let mut r = option.build(cx).shrink(0.0).min_h(scaled(t, 28.0));
            if chosen && !multiple {
                r = r.fill(selected_fill(t));
            } else if chosen && !lit {
                r = r.fill(hover(t));
            } else if !lit {
                r = r.fill(Color::TRANSPARENT);
            }
            if let (Some(get), false) = (self.get, item.disabled) {
                let (items, selected, on_change, field, id) = (
                    Rc::clone(&items),
                    self.selected.clone(),
                    self.on_change.clone(),
                    key.clone(),
                    item.id.clone(),
                );
                r = r.on_press_with(move |s, a| {
                    a.focus(field.clone());
                    let shift = a.mods().shift;
                    let model = get(s);
                    let anchor = model.anchor.unwrap_or(i);
                    model.active = Some(i);
                    model.anchor = Some(if shift { anchor } else { i });
                    let one = BTreeSet::from([id.clone()]);
                    let next = if !multiple {
                        one
                    } else if shift {
                        &selected | &list_range(&items, anchor, i)
                    } else {
                        &selected ^ &one
                    };
                    if next != selected
                        && let Some(f) = &on_change
                    {
                        f(s, a, next);
                    }
                });
            }
            list = list.child(r);
        }
        list
    }
}
