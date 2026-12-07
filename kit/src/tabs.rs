//! Tabs: a strip of names, of which one is open, over the panel it opens. A tab can be closed or
//! pinned, and a strip that is too narrow for its tabs has a menu of them all.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, KeyEvent, MenuItem, Popup, Reorder, Role, ScrollState,
    col, el, icon, menu, row, text,
};

use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::choice::{Axis, Choice, key_move, reach};
use crate::look::{
    Handler, held, held_surface, hover, hover_surface, popover_enter, popover_exit, quick,
    reveal_slip, slip_spring,
};

/// Visual style of a [`Tabs`] strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabsVariant {
    /// Classic tab strip with an animated accent underline and bottom hairline divider.
    #[default]
    Underline,
    /// Recessed pill track with a spring-animated raised active pill.
    Pill,
}

/// What a strip of tabs keeps for the app: whether its tabs are wider than the strip, and whether
/// the menu of them is open. Keep one in the state and bind the strip to it ([`Tabs::bind`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabsModel {
    overflowing: bool,
    open: bool,
}

impl TabsModel {
    /// Creates a tab strip model with no overflow and closed overflow menu.
    pub fn new() -> TabsModel {
        TabsModel::default()
    }

    /// The tabs are wider than the strip, so the menu button is shown.
    pub fn is_overflowing(&self) -> bool {
        self.overflowing
    }

    /// The menu of the tabs is open.
    pub fn is_menu_open(&self) -> bool {
        self.open
    }

    /// Closes the tab overflow menu.
    pub fn close_menu(&mut self) {
        self.open = false;
    }

    fn seen(&mut self, view: ScrollState) {
        self.overflowing = view.content.w > view.viewport.w + 0.5;
        if !self.overflowing {
            self.open = false;
        }
    }
}

/// One tab: its name, which the app gives, whether it can be opened, and, for a strip that
/// reorders, a name for the tab that stays with it when it moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabItem {
    /// Display label for the tab.
    pub label: String,
    /// Whether the tab cannot be selected.
    pub disabled: bool,
    /// Optional stable identifier preserved across tab reordering.
    pub id: Option<String>,
    /// The tab has a close button, and Delete closes it (when the strip has
    /// [`Tabs::on_close`]).
    pub closable: bool,
    /// The tab is kept: it is marked, has no close button, and is to be put before the others.
    pub pinned: bool,
    /// Optional leading vector icon rendered before the label.
    pub icon: Option<Builtin>,
}

impl TabItem {
    /// Creates a tab item with the given label.
    pub fn new(label: impl Into<String>) -> TabItem {
        TabItem {
            label: label.into(),
            disabled: false,
            id: None,
            closable: false,
            pinned: false,
            icon: None,
        }
    }

    /// Sets a leading vector icon rendered before the tab label.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// A close button on the tab, and Delete on it: for a strip that has [`Tabs::on_close`].
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// A kept tab: a dot marks it, it has no close button, and it is closer. The app puts the
    /// pinned tabs first.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Disables the tab when `true`.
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

type MoveHandler<S> = Rc<dyn Fn(&mut S, usize, usize)>;

/// A strip of tabs with an underline or recessed pill track ([`TabsVariant`]). Left and Right
/// walk it and open the tab they reach (Home and End the first and last), skipping those that are
/// disabled; one tab at a time has the Tab key, the open one. Given [`Tabs::on_move`], a tab can
/// be dragged to another place and moved with Alt and the arrows. Put [`Tabs::panel`] around what
/// a tab opens.
pub struct Tabs<S> {
    key: Key,
    label: String,
    tabs: Vec<TabItem>,
    selected: usize,
    variant: TabsVariant,
    on_select: Option<Handler<S, usize>>,
    on_move: Option<MoveHandler<S>>,
    on_close: Option<(CloseLabel, Handler<S, usize>)>,
    pinned_label: Option<String>,
    overflow_label: Option<String>,
    model: TabsModel,
    get: Option<fn(&mut S) -> &mut TabsModel>,
}

/// The name of the close button of the tab with a name.
type CloseLabel = Rc<dyn Fn(&str) -> String>;

impl<S: 'static> Tabs<S> {
    /// Creates a tab strip from `tabs`.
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
            variant: TabsVariant::Underline,
            on_select: None,
            on_move: None,
            on_close: None,
            pinned_label: None,
            overflow_label: None,
            model: TabsModel::default(),
            get: None,
        }
    }

    /// Sets the visual style of the tab strip ([`TabsVariant::Underline`] or
    /// [`TabsVariant::Pill`]).
    pub fn variant(mut self, variant: TabsVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Shorthand for `.variant(TabsVariant::Pill)` — renders a recessed pill track with a
    /// spring-animated active pill.
    pub fn pill(self) -> Self {
        self.variant(TabsVariant::Pill)
    }

    /// Lets the closable tabs be closed: `name` gives the name of the close button of the tab
    /// with the name it is given ("Close Inbox"), `f` runs with the place of the tab to close.
    /// The app removes it, and takes care of what is open then.
    pub fn on_close(
        mut self,
        name: impl Fn(&str) -> String + 'static,
        f: impl Fn(&mut S, &mut Act, usize) + 'static,
    ) -> Self {
        self.on_close = Some((Rc::new(name), Rc::new(f)));
        self
    }

    /// What tools are told of a pinned tab, besides its name ("Pinned").
    pub fn pinned_label(mut self, words: impl Into<String>) -> Self {
        self.pinned_label = Some(words.into());
        self
    }

    /// The name of the button that opens the menu of the tabs, which shows when they do not
    /// fit; needs [`Tabs::bind`].
    pub fn overflow_label(mut self, words: impl Into<String>) -> Self {
        self.overflow_label = Some(words.into());
        self
    }

    /// The strip scrolls sideways when its tabs do not fit, and shows a menu of all of them
    /// (the open one checked) by `model`, which `get` finds in the state.
    pub fn bind(mut self, model: &TabsModel, get: fn(&mut S) -> &mut TabsModel) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// Sets the index of the currently open tab.
    pub fn selected(mut self, selected: usize) -> Self {
        self.selected = selected;
        self
    }

    /// Sets the handler called with the newly selected tab index.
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
        let open = open.into();
        col()
            .key(format!("{}:panel", tabs_key.as_str()))
            .role(Role::TabPanel)
            .label(open.clone())
            .child(
                col()
                    .key(format!("{}:panel:{open}", tabs_key.as_str()))
                    .enter(reveal_slip(5.0))
                    .child(content),
            )
    }

    fn name(&self, i: usize) -> String {
        let id = self.tabs[i].id.clone().unwrap_or_else(|| i.to_string());
        format!("{}:{id}", self.key.as_str())
    }

    /// Builds the tab strip element.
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
        let is_pill = self.variant == TabsVariant::Pill;
        let mut strip = if is_pill {
            row()
                .key(self.key.clone())
                .role(Role::TabList)
                .label(self.label.clone())
                .align(Align::Center)
                .pad(3.0)
                .gap(2.0)
                .fill(c.sunken)
                .border(1.0, c.line)
                .radius(t.radii.medium)
        } else {
            row()
                .key(self.key.clone())
                .role(Role::TabList)
                .label(self.label.clone())
                .gap(t.spacing.s1)
        };
        for (i, tab) in self.tabs.iter().enumerate() {
            let on = i == selected;
            let name = self.name(i);
            let can_close = tab.closable && !tab.pinned && !tab.disabled && self.on_close.is_some();
            let ink = if on { c.text_strong } else { c.text_muted };
            let mut item = if is_pill {
                let mut pill = row()
                    .role(Role::Tab)
                    .label(tab.label.clone())
                    .selected(on)
                    .h(26.0)
                    .pad_xy(10.0, 0.0)
                    .gap(5.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(if on { c.raised } else { Color::TRANSPARENT })
                    .hover_fill(if on {
                        hover_surface(t, c.raised)
                    } else {
                        hover(t)
                    })
                    .pressed_fill(if on {
                        held_surface(t, c.raised)
                    } else {
                        held(t)
                    })
                    .border(1.0, if on { c.line } else { Color::TRANSPARENT })
                    .animate(slip_spring())
                    .cursor(if tab.disabled {
                        weft::Cursor::NotAllowed
                    } else {
                        weft::Cursor::Pointer
                    })
                    .disabled(tab.disabled)
                    .opacity(if tab.disabled { 0.5 } else { 1.0 });
                if tab.pinned {
                    pill = pill.child(el().w(5.0).h(5.0).shrink(0.0).radius(2.5).fill(if on {
                        c.accent
                    } else {
                        c.text_faint
                    }));
                }
                if let Some(glyph) = tab.icon {
                    pill = pill.child(
                        icon(glyph)
                            .size(12.0)
                            .color(if on { c.accent } else { c.text_muted })
                            .el()
                            .shrink(0.0),
                    );
                }
                pill = pill.child(
                    text(tab.label.clone())
                        .font_size(11.5)
                        .weight(if on {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(ink)
                        .wrap(false),
                );
                if can_close && let Some((label, close)) = &self.on_close {
                    let close = Rc::clone(close);
                    pill = pill.child(
                        row()
                            .key(format!("{name}:close"))
                            .role(Role::Button)
                            .pressed_scale(crate::look::PRESS_SCALE)
                            .label(label(&tab.label))
                            .size(18.0, 18.0)
                            .shrink(0.0)
                            .radius(t.radii.small)
                            .hover_fill(hover(t))
                            .pressed_fill(held(t))
                            .animate(quick(t))
                            .cursor(weft::Cursor::Pointer)
                            .center()
                            .child(icon(Builtin::Close).size(11.0).color(ink).el())
                            .on_press_with(move |s, a| close(s, a, i)),
                    );
                }
                pill
            } else {
                let mut head = row()
                    .align(Align::Center)
                    .margin_xy(0.0, 4.0)
                    .radius(t.radii.small)
                    .hover_fill(if on { Color::TRANSPARENT } else { hover(t) })
                    .pressed_fill(if on { Color::TRANSPARENT } else { held(t) })
                    .animate(quick(t));
                if tab.pinned {
                    head = head.child(
                        el().w(5.0)
                            .h(5.0)
                            .shrink(0.0)
                            .radius(2.5)
                            .fill(if on { c.accent } else { c.text_faint })
                            .margin_start(t.spacing.s2),
                    );
                }
                if let Some(glyph) = tab.icon {
                    head = head.child(
                        icon(glyph)
                            .size(12.0)
                            .color(if on { c.accent } else { c.text_muted })
                            .el()
                            .shrink(0.0)
                            .margin_start(t.spacing.s2),
                    );
                }
                let mut label = text(tab.label.clone()).pad_xy(
                    if tab.pinned || tab.icon.is_some() {
                        t.spacing.s2
                    } else {
                        t.spacing.s3
                    },
                    t.spacing.s1,
                );
                if can_close {
                    label = label.pad_end(t.spacing.s1);
                }
                head = head.child(
                    label
                        .font_size(t.text.sm.size)
                        .weight(if on {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(ink),
                );
                if can_close && let Some((label, close)) = &self.on_close {
                    let close = Rc::clone(close);
                    head = head.child(
                        row()
                            .key(format!("{name}:close"))
                            .role(Role::Button)
                            .pressed_scale(crate::look::PRESS_SCALE)
                            .label(label(&tab.label))
                            .size(18.0, 18.0)
                            .shrink(0.0)
                            .margin_end(t.spacing.s1 + 2.0)
                            .radius(t.radii.small)
                            .hover_fill(hover(t))
                            .pressed_fill(held(t))
                            .animate(quick(t))
                            .cursor(weft::Cursor::Pointer)
                            .center()
                            .child(icon(Builtin::Close).size(11.0).color(ink).el())
                            .on_press_with(move |s, a| close(s, a, i)),
                    );
                }
                col()
                    .role(Role::Tab)
                    .label(tab.label.clone())
                    .selected(on)
                    .cursor(if tab.disabled {
                        weft::Cursor::NotAllowed
                    } else {
                        weft::Cursor::Pointer
                    })
                    .disabled(tab.disabled)
                    .opacity(if tab.disabled { 0.5 } else { 1.0 })
                    .child(head)
                    .child(
                        el().key(format!("{name}:bar"))
                            .h(2.0)
                            .radius(1.0)
                            .fill(if on { c.accent } else { Color::TRANSPARENT })
                            .scale(if on { 1.0 } else { 0.4 })
                            .opacity(if on { 1.0 } else { 0.0 })
                            .animate(slip_spring()),
                    )
            };
            if on {
                item = item.controls(format!("{}:panel", self.key.as_str()));
            }
            if tab.pinned
                && let Some(words) = &self.pinned_label
            {
                item = item.describe(words.clone());
            }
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
        let scrolls = self.get.is_some();
        if let Some(h) = self.on_select.clone() {
            let choices: Vec<Choice> = self
                .tabs
                .iter()
                .map(|t| Choice::new(t.label.clone()).disabled(t.disabled))
                .collect();
            let from = (0..names.len())
                .find(|&i| cx.is_focused(&names[i]))
                .unwrap_or(selected);
            let closing: Vec<bool> = self
                .tabs
                .iter()
                .map(|t| t.closable && !t.pinned && !t.disabled)
                .collect();
            let close = self.on_close.as_ref().map(|(_, f)| Rc::clone(f));
            let named = self.tabs.iter().all(|t| t.id.is_some());
            let names = names.clone();
            strip = strip.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                if ev.key == "Delete" && !ev.mods.alt && !ev.mods.ctrl && !ev.mods.cmd {
                    let (Some(close), true) = (&close, closing.get(from) == Some(&true)) else {
                        return false;
                    };
                    close(s, a, from);
                    // The focus goes to the next tab, or to the one before the last.
                    let next = if from + 1 < names.len() {
                        Some(if named { from + 1 } else { from })
                    } else {
                        from.checked_sub(1)
                    };
                    if let Some(n) = next {
                        a.focus(names[n].clone());
                    }
                    return true;
                }
                let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, Some(from), mv) else {
                    return false;
                };
                h(s, a, to);
                a.focus(names[to].clone());
                if scrolls {
                    a.scroll_into_view(names[to].clone());
                }
                true
            });
        }
        let Some(get) = self.get else {
            return if is_pill {
                strip
            } else {
                col().gap(0.0).child(strip).child(el().h(1.0).fill(c.line))
            };
        };
        // The strip scrolls sideways, and tells the model when its tabs are wider than it.
        let strip = strip
            .grow(1.0)
            .min_w(0.0)
            .scroll_x()
            .hide_bar_x()
            .on_scroll(move |s, view| get(s).seen(view));
        let mut bar = row().align(Align::Center).gap(t.spacing.s1).child(strip);
        if self.model.overflowing {
            let more = format!("{}:more", self.key.as_str());
            let list = format!("{}:menu", self.key.as_str());
            let mut button = IconButton::<S>::new(
                more.as_str(),
                self.overflow_label.clone().unwrap_or_default(),
                Builtin::ChevronDown,
            )
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Small)
            .on_press(move |s, _| {
                let m = get(s);
                m.open = !m.open;
            })
            .build(cx)
            .size(28.0, 26.0)
            .pad_edges(weft::Edges::all(0.0))
            .has_popup(Popup::Menu)
            .expanded(self.model.open);
            if self.model.open {
                let items = self
                    .tabs
                    .iter()
                    .enumerate()
                    .map(|(i, tab)| {
                        let mut item = MenuItem::new(tab.label.clone())
                            .checked(i == selected)
                            .disabled(tab.disabled);
                        if let Some(h) = &self.on_select {
                            let h = Rc::clone(h);
                            let to = names[i].clone();
                            item = item.on_press_with(move |s, a| {
                                h(s, a, i);
                                a.scroll_into_view(to.clone());
                            });
                        }
                        item
                    })
                    .collect();
                button = button.child(
                    menu(cx, list, more, items, move |s| get(s).open = false)
                        .enter(popover_enter(t))
                        .exit(popover_exit(t)),
                );
            }
            bar = bar.child(
                col()
                    .shrink(0.0)
                    .pad_edges(weft::Edges {
                        top: 0.0,
                        right: 0.0,
                        bottom: 4.0,
                        left: 0.0,
                    })
                    .child(button),
            );
        }
        if is_pill {
            bar
        } else {
            col().gap(0.0).child(bar).child(el().h(1.0).fill(c.line))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_pill_variant_and_item_icon_configure_cleanly() {
        let tabs: Tabs<()> = Tabs::new(
            "t",
            "Views",
            [
                TabItem::new("Springs").icon(Builtin::Zap),
                TabItem::new("Shaders").icon(Builtin::FlaskConical),
            ],
        )
        .pill()
        .selected(1);
        assert_eq!(tabs.variant, TabsVariant::Pill);
        assert_eq!(tabs.selected, 1);
        assert_eq!(tabs.tabs[0].icon, Some(Builtin::Zap));
        assert_eq!(tabs.tabs[1].icon, Some(Builtin::FlaskConical));
    }
}
