//! Tabs: a strip of names, of which one is open, over the panel it opens. A tab can be closed or
//! pinned, and a strip that is too narrow for its tabs has a menu of them all.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, KeyEvent, Popup, Reorder, Role, ScrollState, col, el,
    icon, row, text,
};

use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::context_menu::{MenuOption, dropdown_menu};
use crate::divider::Divider;
use crate::look::{Action, Handler, Inset, held, hover, quick, reveal_slip, selection_mark};
use crate::segment_track::{Segment, SegmentTrack};
use crate::status_indicator::{StatusIndicator, StatusSize};
use crate::tag::{Tag, TagSize};

/// The room round the × of a tab that can be closed, in px: above it, below it and after it.
const CLOSE_GAP: f32 = 2.0;

/// Visual style of a [`Tabs`] strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabsVariant {
    /// Classic tab strip with an animated accent underline and bottom hairline divider.
    #[default]
    Underline,
    /// Recessed pill track with a spring-animated raised active pill.
    Pill,
    /// Classic folder-style enclosed tabs where the active tab rises with a crisp border over
    /// the baseline.
    Enclosed,
    /// Borderless strip with a soft tinted wash behind the active tab.
    Soft,
    /// High-emphasis strip with a solid accent fill behind the active tab.
    Solid,
    /// Outlined active tab box sitting on a clean transparent strip.
    Boxed,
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

    fn seen(&mut self, view: ScrollState, vertical: bool) {
        self.overflowing = if vertical {
            view.content.h > view.viewport.h + 0.5
        } else {
            view.content.w > view.viewport.w + 0.5
        };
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
    /// Optional count badge shown after the label (hidden when zero).
    pub badge: Option<u32>,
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
            badge: None,
        }
    }

    /// Sets a leading vector icon rendered before the tab label.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Sets an optional count badge rendered after the label.
    pub fn badge(mut self, count: u32) -> Self {
        self.badge = Some(count);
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

/// A strip of tabs with an underline or recessed pill track ([`TabsVariant`]), side by side or,
/// [`Tabs::vertical`], stacked down the side of what they open. Left and Right (Up and Down when
/// stacked) walk it and open the tab they reach (Home and End the first and last), skipping those
/// that are disabled; one tab at a time has the Tab key, the open one. Given [`Tabs::on_move`], a tab can
/// be dragged to another place and moved with Alt and the arrows. Put [`Tabs::panel`] around what
/// a tab opens.
pub struct Tabs<S> {
    key: Key,
    label: String,
    tabs: Vec<TabItem>,
    selected: usize,
    variant: TabsVariant,
    vertical: bool,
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
            vertical: false,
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

    /// Stacks the tabs top to bottom (`true`), as the sections down the side of a settings page;
    /// Up and Down walk them. The underline style marks the open tab with a bar at its start and
    /// has its line at the end of the strip. Side by side unless told otherwise.
    pub fn vertical(mut self, on: bool) -> Self {
        self.vertical = on;
        self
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
        let vertical = self.vertical;
        let order = self.on_move.as_ref().map(|m| {
            let order = Reorder::new(self.key.as_str(), self.tabs.len(), {
                let m = Rc::clone(m);
                move |s: &mut S, from, to| m(s, from, to)
            });
            if vertical { order } else { order.horizontal() }
        });
        let variant = self.variant;
        let is_pill = variant == TabsVariant::Pill;
        let has_baseline = matches!(variant, TabsVariant::Underline | TabsVariant::Enclosed);
        // What every tab has, in either style: the panel it opens, its press, its key and its
        // place in the order of the keys (or the reordering that moves it).
        let decorate = |i: usize, mut item: El<S>| -> El<S> {
            let tab = &self.tabs[i];
            let on = i == selected;
            let name = self.name(i);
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
            item
        };
        let close_label = |tab: &TabItem| {
            let can_close = tab.closable && !tab.pinned && !tab.disabled && self.on_close.is_some();
            can_close
                .then(|| {
                    self.on_close
                        .as_ref()
                        .map(|(label, f)| (label(&tab.label), Rc::clone(f)))
                })
                .flatten()
        };
        let mut strip = if is_pill {
            let mut track = SegmentTrack::new(self.key.clone(), self.label.clone())
                .role(Role::TabList)
                .equal(false)
                .vertical(vertical)
                .selected(Some(selected));
            for (i, tab) in self.tabs.iter().enumerate() {
                let on = i == selected;
                let mut seg = Segment::new(tab.label.clone()).disabled(tab.disabled);
                if tab.pinned {
                    seg = seg.lead(pin_mark(cx, on));
                }
                if let Some(glyph) = tab.icon {
                    seg = seg.icon(glyph);
                }
                if let Some(n) = tab.badge.filter(|&n| n > 0) {
                    seg = seg.trail(
                        Tag::new(n.to_string())
                            .tone(if on { Tone::Accent } else { Tone::Neutral })
                            .size(TagSize::XSmall)
                            .build(cx),
                    );
                }
                if let Some((label, close)) = close_label(tab) {
                    let size = ButtonSize::XSmall;
                    seg = seg.end_button(
                        IconButton::new(format!("{}:close", self.name(i)), label, Builtin::Close)
                            .size(size)
                            .tone(Tone::Neutral)
                            .on_press(move |s, a| close(s, a, i))
                            .build(cx),
                        size.height(),
                    );
                }
                track = track.segment(seg);
            }
            track.build_with(cx, |i, cell| {
                let tab = &self.tabs[i];
                decorate(
                    i,
                    cell.role(Role::Tab)
                        .label(tab.label.clone())
                        .selected(i == selected),
                )
            })
        } else {
            let mut strip = if vertical { col() } else { row() }
                .key(self.key.clone())
                .role(Role::TabList)
                .hover_group()
                .label(self.label.clone())
                .vertical(vertical)
                .gap(t.spacing.s1);
            // Where tabs can be closed each head is taller by the room round the ×, the same
            // above it, below it and after it, and its corners go round it; the strip is as high.
            let closes = self.tabs.iter().any(|tab| close_label(tab).is_some());
            let nest = Inset {
                gap: if closes { CLOSE_GAP } else { 0.0 },
                radius: t.radii.small,
            };
            for (i, tab) in self.tabs.iter().enumerate() {
                let on = i == selected;
                let name = self.name(i);
                let can_close = close_label(tab).is_some();
                let solid_on = on && variant == TabsVariant::Solid;
                let ink = if solid_on {
                    c.on_accent
                } else if on {
                    c.text_strong
                } else {
                    c.text_muted
                };
                let (head_fill, head_border, head_r) = match (variant, on) {
                    (TabsVariant::Enclosed, true) => (c.raised, c.line, nest.outer()),
                    (TabsVariant::Soft, true) => (
                        c.accent
                            .with_alpha(if t.scheme.is_dark() { 0.18 } else { 0.12 }),
                        Color::TRANSPARENT,
                        t.radii.medium,
                    ),
                    (TabsVariant::Solid, true) => (c.accent, Color::TRANSPARENT, t.radii.medium),
                    (TabsVariant::Boxed, true) => (c.raised, c.line_strong, t.radii.medium),
                    _ => (Color::TRANSPARENT, Color::TRANSPARENT, nest.outer()),
                };
                let mut head = row()
                    .align(Align::Center)
                    .pad_xy(0.0, nest.gap)
                    .radius(head_r)
                    .fill(head_fill)
                    .border(
                        if head_border.is_transparent() {
                            0.0
                        } else {
                            1.0
                        },
                        head_border,
                    )
                    .hover_fill(if on { Color::TRANSPARENT } else { hover(t) })
                    .pressed_fill(if on { Color::TRANSPARENT } else { held(t) })
                    .animate(quick(t));
                if tab.pinned {
                    head = head.child(pin_mark(cx, on).margin_start(t.spacing.s2));
                }
                if let Some(glyph) = tab.icon {
                    head = head.child(
                        icon(glyph)
                            .size(12.0)
                            .color(if solid_on {
                                c.on_accent
                            } else if on {
                                c.accent
                            } else {
                                c.text_muted
                            })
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
                if can_close || tab.badge.is_some_and(|n| n > 0) {
                    label = label.pad_end(t.spacing.s1);
                }
                if vertical {
                    label = label.max_lines(1).tooltip_when_cut().grow(1.0).min_w(0.0);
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
                if let Some(n) = tab.badge.filter(|&n| n > 0) {
                    head = head.child(
                        Tag::new(n.to_string())
                            .tone(if on && !solid_on {
                                Tone::Accent
                            } else {
                                Tone::Neutral
                            })
                            .size(TagSize::XSmall)
                            .build(cx)
                            .margin_end(t.spacing.s2),
                    );
                }
                if let Some((label, close)) = close_label(tab) {
                    head = head.child(
                        IconButton::new(format!("{name}:close"), label, Builtin::Close)
                            .size(ButtonSize::XSmall)
                            .tone(Tone::Neutral)
                            .on_press(move |s, a| close(s, a, i))
                            .build(cx)
                            .margin_end(nest.gap),
                    );
                }
                let show_bar = variant == TabsVariant::Underline;
                // One accent bar for the whole strip, under the open tab: it slides here from
                // the tab it was under. The other tabs keep its room empty.
                let bar = if show_bar && on {
                    selection_mark(
                        format!("{}:mark", self.key.as_str()),
                        el().key(format!("{name}:bar"))
                            .radius(t.radii.pill)
                            .fill(c.accent),
                    )
                } else {
                    el()
                };
                // Side by side the bar is under the tab; stacked it is at its start.
                let (item, head, bar) = if vertical {
                    (
                        row().w_full().align(Align::Center).gap(t.spacing.s1),
                        head.grow(1.0).margin_xy(0.0, 2.0 - nest.gap),
                        if show_bar {
                            bar.w(2.0).h(t.spacing.s5)
                        } else {
                            bar
                        },
                    )
                } else {
                    (
                        col(),
                        head.margin_xy(
                            0.0,
                            if variant == TabsVariant::Enclosed {
                                2.0
                            } else {
                                4.0
                            } - nest.gap,
                        ),
                        if show_bar { bar.h(2.0) } else { bar },
                    )
                };
                let item = item
                    .role(Role::Tab)
                    .label(tab.label.clone())
                    .selected(on)
                    .cursor(if tab.disabled {
                        weft::Cursor::NotAllowed
                    } else {
                        weft::Cursor::Pointer
                    })
                    .disabled(tab.disabled)
                    .opacity(if tab.disabled { 0.5 } else { 1.0 });
                let item = if !show_bar {
                    item.child(head)
                } else if vertical {
                    item.child(bar).child(head)
                } else {
                    item.child(head).child(bar)
                };
                strip = strip.child(decorate(i, item));
            }
            strip
        };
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
                let axis = if vertical {
                    Axis::Vertical
                } else {
                    Axis::Horizontal
                };
                let Some(mv) = key_move(ev, axis, a.rtl()) else {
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
        // The underline & enclosed styles carry a baseline rule.
        let ruled = |bar: El<S>| -> El<S> {
            match (has_baseline, vertical) {
                (false, _) => bar,
                (true, false) => col()
                    .gap(0.0)
                    .child(bar)
                    .child(Divider::horizontal().build(cx)),
                (true, true) => row()
                    .gap(t.spacing.s2)
                    .child(bar)
                    .child(Divider::vertical().build(cx)),
            }
        };
        let Some(get) = self.get else {
            return ruled(strip);
        };
        // The strip scrolls along its length, and tells the model when its tabs are longer than
        // it.
        let strip = if vertical {
            strip.grow(1.0).min_h(0.0).scroll_y().hide_bar_y()
        } else {
            strip.grow(1.0).min_w(0.0).scroll_x().hide_bar_x()
        }
        .on_scroll(move |s, view| get(s).seen(view, vertical));
        let mut bar = if vertical { col() } else { row() }
            .align(if vertical {
                Align::Stretch
            } else {
                Align::Center
            })
            .gap(t.spacing.s1)
            .child(strip);
        if self.model.overflowing {
            let more = format!("{}:more", self.key.as_str());
            let list = format!("{}:menu", self.key.as_str());
            let mut button = IconButton::<S>::new(
                more.as_str(),
                self.overflow_label.clone().unwrap_or_default(),
                Builtin::ChevronDown,
            )
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Compact)
            .on_press(move |s, _| {
                let m = get(s);
                m.open = !m.open;
            })
            .build(cx)
            .has_popup(Popup::Menu)
            .expanded(self.model.open);
            if self.model.open {
                let items = self
                    .tabs
                    .iter()
                    .enumerate()
                    .map(|(i, tab)| {
                        let mut item = MenuOption::new(tab.label.clone())
                            .checked(i == selected)
                            .disabled(tab.disabled);
                        if let Some(h) = &self.on_select {
                            let h = Rc::clone(h);
                            let to = names[i].clone();
                            item = item.on_press(move |s, a| {
                                h(s, a, i);
                                a.glide_into_view(to.clone());
                            });
                        }
                        item
                    })
                    .collect();
                let close: Action<S> = Rc::new(move |s, _| get(s).open = false);
                button = button.child(dropdown_menu(cx, &list, &more, items, close));
            }
            bar = bar.child(
                col()
                    .shrink(0.0)
                    .pad_edges(weft::Edges {
                        top: 0.0,
                        right: 0.0,
                        bottom: if vertical { 0.0 } else { 4.0 },
                        left: 0.0,
                    })
                    .child(button),
            );
        }
        ruled(bar)
    }
}

/// The mark of a pinned tab: a small dot in the accent while the tab is open. The tab says it is
/// pinned, so tools do not hear the dot.
fn pin_mark<S>(cx: &Cx, on: bool) -> El<S> {
    StatusIndicator::tone(if on { Tone::Accent } else { Tone::Neutral })
        .dot_only()
        .size(StatusSize::Small)
        .build(cx)
        .a11y_hidden(true)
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

    #[test]
    fn stacked_tabs_walk_with_up_and_down_not_left_and_right() {
        use weft::Runtime;
        fn strip(open: usize) -> Tabs<usize> {
            Tabs::new("t", "Sections", ["General", "Keys", "Billing"])
                .vertical(true)
                .selected(open)
                .on_select(|s: &mut usize, _, i| *s = i)
        }
        fn underline(open: &usize, cx: &Cx) -> El<usize> {
            col().child(strip(*open).build(cx))
        }
        fn pill(open: &usize, cx: &Cx) -> El<usize> {
            col().child(strip(*open).pill().build(cx))
        }
        let views: [fn(&usize, &Cx) -> El<usize>; 2] = [underline, pill];
        for view in views {
            let mut rt = Runtime::new(0usize, view, (320.0, 240.0), 1.0, false);
            rt.frame();
            assert!(rt.focus("t:0"));
            rt.key_down(&KeyEvent::new("ArrowRight"));
            rt.frame();
            assert_eq!(*rt.state(), 0, "Right does not walk a stacked strip");
            rt.key_down(&KeyEvent::new("ArrowDown"));
            rt.frame();
            assert_eq!(*rt.state(), 1);
            assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("t:1"));
            rt.key_down(&KeyEvent::new("ArrowUp"));
            rt.frame();
            assert_eq!(*rt.state(), 0);
            let (first, second) = (rt.rect_of("t:0").unwrap(), rt.rect_of("t:1").unwrap());
            assert!(second.y >= first.y + first.h - 0.5, "the tabs are stacked");
        }
    }
}
