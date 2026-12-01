//! Tabs: a strip of names, of which one is open, over the panel it opens.

use std::rc::Rc;

use weft::{Act, Color, Cx, El, Key, KeyEvent, Reorder, Role, col, el, row, text};

use crate::choice::{Axis, Choice, key_move, reach};
use crate::look::{Handler, hover, quick};

/// One tab: its name, which the app gives, whether it can be opened, and, for a strip that
/// reorders, a name for the tab that stays with it when it moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabItem {
    pub label: String,
    pub disabled: bool,
    pub id: Option<String>,
}

impl TabItem {
    pub fn new(label: impl Into<String>) -> TabItem {
        TabItem {
            label: label.into(),
            disabled: false,
            id: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// What the tab is called whatever its place (its element's key, and what the focus
    /// follows when the strip is reordered).
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl From<&str> for TabItem {
    fn from(label: &str) -> TabItem {
        TabItem::new(label)
    }
}

impl From<String> for TabItem {
    fn from(label: String) -> TabItem {
        TabItem::new(label)
    }
}

/// A strip of tabs with a line under it. Left and Right walk it and open the tab they reach
/// (Home and End the first and last), skipping those that are disabled; one tab at a time has
/// the Tab key, the open one. Given [`Tabs::on_move`], a tab can be dragged to another place
/// and moved with Alt and the arrows. Put [`Tabs::panel`] around what a tab opens.
pub struct Tabs<S> {
    key: Key,
    label: String,
    tabs: Vec<TabItem>,
    selected: usize,
    on_select: Option<Handler<S, usize>>,
    on_move: Option<Rc<dyn Fn(&mut S, usize, usize)>>,
}

impl<S: 'static> Tabs<S> {
    pub fn new<T: Into<TabItem>>(
        key: impl Into<Key>,
        label: impl Into<String>,
        tabs: impl IntoIterator<Item = T>,
    ) -> Tabs<S> {
        Tabs {
            key: key.into(),
            label: label.into(),
            tabs: tabs.into_iter().map(Into::into).collect(),
            selected: 0,
            on_select: None,
            on_move: None,
        }
    }

    pub fn selected(mut self, selected: usize) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Makes the strip reorder: runs with the place a tab was at and the place it is to be at.
    /// Give the tabs ids, so that the focus goes with the tab.
    pub fn on_move(mut self, f: impl Fn(&mut S, usize, usize) + 'static) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }

    /// Wraps what the open tab shows in a tab panel named after the tab, which tools tie to
    /// it. `tabs_key` is the key the strip has, `open` the name of the tab that is open.
    pub fn panel(tabs_key: impl Into<Key>, open: impl Into<String>, content: El<S>) -> El<S> {
        let tabs_key: Key = tabs_key.into();
        col()
            .key(format!("{}:panel", tabs_key.as_str()))
            .role(Role::TabPanel)
            .label(open)
            .child(content)
    }

    fn name(&self, i: usize) -> String {
        let id = self.tabs[i].id.clone().unwrap_or_else(|| i.to_string());
        format!("{}:{id}", self.key.as_str())
    }

    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let selected = self.selected.min(self.tabs.len().saturating_sub(1));
        let order = self.on_move.as_ref().map(|m| {
            Reorder::new(self.key.as_str(), self.tabs.len(), {
                let m = Rc::clone(m);
                move |s: &mut S, from, to| m(s, from, to)
            })
            .horizontal()
        });
        let mut strip = row()
            .key(self.key.clone())
            .role(Role::TabList)
            .label(self.label.clone())
            .gap(t.spacing.s1);
        for (i, tab) in self.tabs.iter().enumerate() {
            let on = i == selected;
            let name = self.name(i);
            let mut item = col()
                .role(Role::Tab)
                .label(tab.label.clone())
                .selected(on)
                .radius(t.radii.small)
                .hover_fill(if on { Color::TRANSPARENT } else { hover(t) })
                .animate(quick(t))
                .cursor(if tab.disabled {
                    weft::Cursor::NotAllowed
                } else {
                    weft::Cursor::Pointer
                })
                .disabled(tab.disabled)
                .opacity(if tab.disabled { 0.45 } else { 1.0 })
                .child(
                    text(tab.label.clone())
                        .pad_xy(t.spacing.s3, t.spacing.s2)
                        .font_size(t.text.md.size)
                        .weight(if on {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if on { c.text_strong } else { c.text_muted }),
                )
                .child(
                    el().h(2.0)
                        .radius(1.0)
                        .fill(if on { c.accent } else { Color::TRANSPARENT })
                        .animate(quick(t)),
                );
            if let Some(h) = &self.on_select {
                let h = Rc::clone(h);
                item = item.on_press_with(move |s, a| h(s, a, i));
            }
            item = match &order {
                Some(order) => order
                    .item(cx, i, name, item)
                    .role(Role::Tab)
                    .focus_ring(c.focus_ring),
                None => {
                    let item = item.key(name);
                    // One tab stop: the open tab.
                    if on && !tab.disabled {
                        item.focusable().focus_ring(c.focus_ring)
                    } else {
                        item
                    }
                }
            };
            strip = strip.child(item);
        }
        let names: Vec<String> = (0..self.tabs.len()).map(|i| self.name(i)).collect();
        if let Some(h) = self.on_select {
            let choices: Vec<Choice> = self
                .tabs
                .iter()
                .map(|t| Choice::new(t.label.clone()).disabled(t.disabled))
                .collect();
            let from = (0..names.len())
                .find(|&i| cx.is_focused(&names[i]))
                .unwrap_or(selected);
            strip = strip.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, Some(from), mv) else {
                    return false;
                };
                h(s, a, to);
                a.focus(names[to].clone());
                true
            });
        }
        col().gap(0.0).child(strip).child(el().h(1.0).fill(c.line))
    }
}
