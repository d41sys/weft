//! [`MegaMenu`]: a site's top navigation bar whose sections open wide panels of link columns
//! and media cards (Once UI's `MegaMenu`).
//!
//! A section opens on a press, on ArrowDown from its trigger, or when the pointer rests on its
//! trigger for a moment (hover intent); once one is open, moving to another trigger switches at
//! once. Leaving the menu closes it after a short grace, so a pointer that cuts a corner on its
//! way to the panel does not lose it. The timer runs only while an open or a close is pending.
//! In the panel, ArrowUp and ArrowDown move within a column, ArrowLeft and ArrowRight across
//! columns, and Escape closes it and returns the focus to its trigger.

use std::rc::Rc;

use weft::{
    Act, Align, Cx, El, Icon, ImageFit, Key, KeyEvent, Nav, Picture, Role, col, image, row,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{Card, CardStyle, card_frame};
use crate::choice::{Axis, Choice, key_move, reach};
use crate::look::{Handler, collapse_exit, disclosure_chevron, expand_spring, reveal_slip};
use crate::option_row::OptionRow;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// Seconds the pointer rests on a trigger before its section opens.
const OPEN_DELAY: f32 = 0.12;
/// Seconds after the pointer leaves the menu before it closes.
const CLOSE_DELAY: f32 = 0.3;
/// How often a pending open or close is checked, seconds.
const TICK: f32 = 0.03;

/// One link in a [`MegaGroup`].
#[derive(Clone, Debug, PartialEq)]
pub struct MegaLink {
    id: String,
    title: String,
    description: Option<String>,
    icon: Option<Icon>,
}

impl MegaLink {
    /// A link that reports `id` to `on_select`, titled `title`.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> MegaLink {
        MegaLink {
            id: id.into(),
            title: title.into(),
            description: None,
            icon: None,
        }
    }

    /// A line under the title.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// A picture before the title.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// A column of links in a section's panel, with an optional heading.
#[derive(Clone, Debug, PartialEq)]
pub struct MegaGroup {
    title: Option<String>,
    links: Vec<MegaLink>,
}

impl MegaGroup {
    /// A column of `links`.
    pub fn new(links: impl IntoIterator<Item = MegaLink>) -> MegaGroup {
        MegaGroup {
            title: None,
            links: links.into_iter().collect(),
        }
    }

    /// The column's heading.
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = Some(words.into());
        self
    }
}

/// A media card beside a section's columns: a picture, a title and a line, pressed as a whole.
#[derive(Clone, Debug, PartialEq)]
pub struct MegaCard {
    id: String,
    title: String,
    body: Option<String>,
    picture: Option<Picture>,
    icon: Option<Icon>,
}

impl MegaCard {
    /// A card that reports `id` to `on_select`, titled `title`.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> MegaCard {
        MegaCard {
            id: id.into(),
            title: title.into(),
            body: None,
            picture: None,
            icon: None,
        }
    }

    /// The words under the title.
    pub fn body(mut self, words: impl Into<String>) -> Self {
        self.body = Some(words.into());
        self
    }

    /// The picture across the card's top (the app loads it).
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    /// A picture before the title, for a card with no picture.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// One trigger of the bar and its panel: columns of links, then media cards.
#[derive(Clone, Debug, PartialEq)]
pub struct MegaSection {
    label: String,
    groups: Vec<MegaGroup>,
    cards: Vec<MegaCard>,
}

impl MegaSection {
    /// A section whose trigger reads `label`.
    pub fn new(label: impl Into<String>) -> MegaSection {
        MegaSection {
            label: label.into(),
            groups: Vec::new(),
            cards: Vec::new(),
        }
    }

    /// Adds a column of links.
    pub fn group(mut self, group: MegaGroup) -> Self {
        self.groups.push(group);
        self
    }

    /// Adds a media card.
    pub fn card(mut self, card: MegaCard) -> Self {
        self.cards.push(card);
        self
    }
}

/// An open or a close that waits for the pointer to rest.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pending {
    to: Option<usize>,
    left: f32,
}

/// Which section of a [`MegaMenu`] is open, and the open or close that hover intent is waiting
/// to make. The app keeps it in its state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MegaMenuModel {
    open: Option<usize>,
    pending: Option<Pending>,
}

impl MegaMenuModel {
    /// A closed menu.
    pub fn new() -> MegaMenuModel {
        MegaMenuModel::default()
    }

    /// The open section.
    pub fn open(&self) -> Option<usize> {
        self.open
    }

    /// Opens `section` (or closes with `None`) now, dropping what was pending.
    pub fn set_open(&mut self, section: Option<usize>) {
        self.open = section;
        self.pending = None;
    }

    /// Whether an open or a close is waiting.
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// The pointer came onto trigger `section`: with a section open it switches now, else it
    /// opens after `delay` seconds of rest.
    pub fn hover(&mut self, section: usize, delay: f32) {
        if self.open.is_some() {
            self.set_open(Some(section));
        } else {
            self.pending = Some(Pending {
                to: Some(section),
                left: delay,
            });
        }
    }

    /// The pointer left the menu: an open section closes after `delay` seconds, and a waiting
    /// open is dropped.
    pub fn leave(&mut self, delay: f32) {
        self.pending = self.open.map(|_| Pending {
            to: None,
            left: delay,
        });
    }

    /// The pointer came back onto the menu: a waiting close is dropped.
    pub fn stay(&mut self) {
        if self.pending.is_some_and(|p| p.to.is_none()) {
            self.pending = None;
        }
    }

    /// `seconds` went by: a pending change whose time is up is made.
    pub fn tick(&mut self, seconds: f32) {
        if let Some(p) = &mut self.pending {
            p.left -= seconds.max(0.0);
            if p.left <= 0.0 {
                let to = p.to;
                self.set_open(to);
            }
        }
    }
}

type Get<S> = fn(&mut S) -> &mut MegaMenuModel;

/// Whether a modifier key is held with the key.
fn held(ev: &KeyEvent) -> bool {
    let m = ev.mods;
    m.shift || m.ctrl || m.alt || m.cmd
}

/// Changes the model with `f`, then tells `on_open` when the open section changed.
fn change<S>(
    s: &mut S,
    a: &mut Act,
    get: Get<S>,
    on_open: &Option<Handler<S, Option<usize>>>,
    f: impl FnOnce(&mut MegaMenuModel),
) {
    let before = get(s).open;
    f(get(s));
    let after = get(s).open;
    if before != after
        && let Some(h) = on_open
    {
        h(s, a, after);
    }
}

/// A top navigation bar of sections whose panels hold columns of links and media cards.
pub struct MegaMenu<S> {
    key: Key,
    label: String,
    sections: Vec<MegaSection>,
    model: MegaMenuModel,
    get: Get<S>,
    open_delay: f32,
    close_delay: f32,
    on_open: Option<Handler<S, Option<usize>>>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> MegaMenu<S> {
    /// A navigation bar named `label` (the app's words) bound to the model `get` reaches.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &MegaMenuModel,
        get: fn(&mut S) -> &mut MegaMenuModel,
    ) -> MegaMenu<S> {
        MegaMenu {
            key: key.into(),
            label: label.into(),
            sections: Vec::new(),
            model: *model,
            get,
            open_delay: OPEN_DELAY,
            close_delay: CLOSE_DELAY,
            on_open: None,
            on_select: None,
        }
    }

    /// Adds a section.
    pub fn section(mut self, section: MegaSection) -> Self {
        self.sections.push(section);
        self
    }

    /// Adds sections.
    pub fn sections(mut self, sections: impl IntoIterator<Item = MegaSection>) -> Self {
        self.sections.extend(sections);
        self
    }

    /// Seconds the pointer rests on a trigger before it opens (0.12 by default) and after it
    /// leaves before the menu closes (0.3).
    pub fn delays(mut self, open: f32, close: f32) -> Self {
        self.open_delay = open.max(0.0);
        self.close_delay = close.max(0.0);
        self
    }

    /// Runs after the open section changes, with the one open now.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Runs with the `id` of a pressed link or card; the menu closes first.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the bar, and the open section's panel under it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let get = self.get;
        let open = self.model.open.filter(|&i| i < self.sections.len());
        let on_open = self.on_open;

        let mut bar = card_frame(t, CardStyle::Sunken, row())
            .key(format!("{k}:bar"))
            .role(Role::Navigation)
            .label(self.label)
            .w_full()
            .align(Align::Center)
            .gap(6.0)
            .pad_xy(10.0, 8.0);
        for (i, sec) in self.sections.iter().enumerate() {
            let active = open == Some(i);
            let first = first_item(&k, sec);
            let (press, hover, keys) = (on_open.clone(), on_open.clone(), on_open.clone());
            let delay = self.open_delay;
            let mut trigger = Button::new(format!("{k}:trigger:{i}"), sec.label.clone())
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Compact)
                .selected(active)
                .on_press(move |s, a| {
                    change(s, a, get, &press, |m| {
                        m.set_open(if active { None } else { Some(i) })
                    });
                })
                .build(cx)
                .expanded(active)
                .child(disclosure_chevron(active, 12.0, c.text_muted))
                .on_hover_with(move |s, a, over| {
                    if over {
                        change(s, a, get, &hover, |m| m.hover(i, delay));
                    }
                })
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    if ev.key != "ArrowDown" || held(ev) {
                        return false;
                    }
                    change(s, a, get, &keys, |m| m.set_open(Some(i)));
                    if let Some(f) = &first {
                        a.focus(f.clone());
                    }
                    true
                });
            if active {
                trigger = trigger.controls(format!("{k}:panel:{i}"));
            }
            bar = bar.child(trigger);
        }
        if !self.sections.is_empty() {
            let choices: Vec<Choice> = self
                .sections
                .iter()
                .map(|sec| Choice::new(sec.label.clone()))
                .collect();
            let from = (0..self.sections.len())
                .find(|i| cx.is_focused(&format!("{k}:trigger:{i}")))
                .or(open);
            let k_nav = k.clone();
            bar = bar.on_key_with(move |_, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, from, mv) else {
                    return false;
                };
                a.focus(format!("{k_nav}:trigger:{to}"));
                true
            });
        }

        let (stay, close_delay) = (on_open.clone(), self.close_delay);
        let mut root = card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(10.0)
            .child(bar)
            .on_hover_with(move |s, a, over| {
                change(s, a, get, &stay, |m| {
                    if over {
                        m.stay();
                    } else {
                        m.leave(close_delay);
                    }
                });
            });
        if self.model.is_pending() {
            let tick = on_open.clone();
            root = root.on_interval_with(TICK, move |s, a| {
                let dt = a.elapsed();
                change(s, a, get, &tick, |m| m.tick(dt));
            });
        }

        if let Some(i) = open {
            let (esc, trigger) = (on_open.clone(), format!("{k}:trigger:{i}"));
            root = root.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                if ev.key != "Escape" || held(ev) {
                    return false;
                }
                change(s, a, get, &esc, |m| m.set_open(None));
                a.focus(trigger.clone());
                true
            });
        }

        let mut wrap = col()
            .key(format!("{k}:panel-wrap"))
            .w_full()
            .clip()
            .ease_height(expand_spring());
        if let Some(i) = open {
            wrap = wrap.child(panel(
                cx,
                &k,
                i,
                &self.sections[i],
                get,
                on_open,
                self.on_select,
            ));
        }
        root.child(wrap)
    }
}

/// The key of the first link or card of `sec`, where ArrowDown on its trigger goes.
fn first_item(k: &str, sec: &MegaSection) -> Option<String> {
    sec.groups
        .iter()
        .flat_map(|g| g.links.first())
        .next()
        .map(|l| format!("{k}:link:{}", l.id))
        .or_else(|| sec.cards.first().map(|c| format!("{k}:card:{}", c.id)))
}

/// The panel of section `i`.
fn panel<S: 'static>(
    cx: &Cx,
    k: &str,
    i: usize,
    sec: &MegaSection,
    get: Get<S>,
    on_open: Option<Handler<S, Option<usize>>>,
    on_select: Option<Handler<S, String>>,
) -> El<S> {
    let t = cx.theme();
    let choose = |id: String| {
        let (on_open, on_select) = (on_open.clone(), on_select.clone());
        move |s: &mut S, a: &mut Act| {
            change(s, a, get, &on_open, |m| m.set_open(None));
            if let Some(f) = &on_select {
                f(s, a, id.clone());
            }
        }
    };

    // The keys of each column, for ArrowLeft and ArrowRight.
    let mut columns: Vec<Vec<String>> = Vec::new();
    let mut body = row().gap(t.spacing.s5).align(Align::Start);
    for (g, group) in sec.groups.iter().enumerate() {
        let mut column = col()
            .key(format!("{k}:group:{g}"))
            .role(Role::List)
            .w(240.0)
            .gap(2.0)
            .arrow_nav(Nav::Vertical);
        if let Some(title) = &group.title {
            column = column.label(title.clone()).child(
                Text::new(title.clone())
                    .size(TypeSize::Xs)
                    .weight(TypeWeight::Semibold)
                    .ink(TextInk::Muted)
                    .build(cx)
                    .pad_xy(t.spacing.s2, t.spacing.s1),
            );
        }
        let mut keys = Vec::new();
        for link in &group.links {
            let key = format!("{k}:link:{}", link.id);
            let mut opt = OptionRow::new(key.clone(), link.title.clone())
                .role(Role::Link)
                .focusable(true)
                .highlighted(cx.is_focused(&key))
                .on_press(choose(link.id.clone()));
            if let Some(d) = &link.description {
                opt = opt.description(d.clone());
            }
            if let Some(icon) = &link.icon {
                opt = opt.icon(icon.clone());
            }
            column = column.child(opt.build(cx));
            keys.push(key);
        }
        columns.push(keys);
        body = body.child(column);
    }
    if !sec.cards.is_empty() {
        let mut column = col().gap(t.spacing.s2).arrow_nav(Nav::Vertical);
        let mut keys = Vec::new();
        for card in &sec.cards {
            let key = format!("{k}:card:{}", card.id);
            let mut words = col().gap(4.0).pad(t.spacing.s3);
            let mut title = row().gap(t.spacing.s2).align(Align::Center);
            if card.picture.is_none()
                && let Some(icon) = &card.icon
            {
                title = title.child(
                    weft::icon(icon.clone())
                        .size(16.0)
                        .color(t.colors.accent)
                        .el(),
                );
            }
            title = title.child(
                Text::new(card.title.clone())
                    .size(TypeSize::Sm)
                    .weight(TypeWeight::Semibold)
                    .build(cx),
            );
            words = words.child(title);
            if let Some(b) = &card.body {
                words = words.child(
                    Text::new(b.clone())
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .wrap(true)
                        .build(cx),
                );
            }
            let mut frame = Card::new()
                .key(key.clone())
                .style(CardStyle::Panel)
                .pad(0.0);
            if let Some(p) = &card.picture {
                frame = frame.child(image(p).w_full().h(112.0).fit(ImageFit::Cover));
            }
            let frame = frame
                .child(words)
                .on_press(card.title.clone(), choose(card.id.clone()))
                .build(cx)
                .w(240.0)
                .clip();
            column = column.child(frame);
            keys.push(key);
        }
        columns.push(keys);
        body = body.child(column);
    }

    let at = columns.iter().enumerate().find_map(|(ci, keys)| {
        keys.iter()
            .position(|key| cx.is_focused(key))
            .map(|ri| (ci, ri))
    });
    card_frame(t, CardStyle::Sunken, col())
        .key(format!("{k}:panel:{i}"))
        .role(Role::Group)
        .w_full()
        .pad(t.spacing.s3)
        .enter(reveal_slip(-4.0))
        .exit(collapse_exit(t))
        .child(body)
        .on_key_with(move |_, a: &mut Act, ev: &KeyEvent| {
            if held(ev) {
                return false;
            }
            let Some((ci, ri)) = at else {
                return false;
            };
            let step = match (ev.key.as_str(), a.rtl()) {
                ("ArrowRight", false) | ("ArrowLeft", true) => 1,
                ("ArrowLeft", false) | ("ArrowRight", true) => -1,
                _ => return false,
            };
            let n = columns.len() as isize;
            let to = (ci as isize + step).rem_euclid(n) as usize;
            let keys = &columns[to];
            if let Some(key) = keys.get(ri.min(keys.len().saturating_sub(1))) {
                a.focus(key.clone());
            }
            true
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_intent_waits_then_opens_and_switches_at_once() {
        let mut m = MegaMenuModel::new();
        m.hover(1, 0.1);
        assert_eq!(m.open(), None);
        m.tick(0.05);
        assert_eq!(m.open(), None);
        m.tick(0.06);
        assert_eq!(m.open(), Some(1));
        assert!(!m.is_pending());
        m.hover(2, 0.1);
        assert_eq!(m.open(), Some(2));
    }

    #[test]
    fn leaving_closes_after_grace_unless_the_pointer_returns() {
        let mut m = MegaMenuModel::new();
        m.set_open(Some(0));
        m.leave(0.3);
        m.tick(0.2);
        m.stay();
        m.tick(1.0);
        assert_eq!(m.open(), Some(0));
        m.leave(0.3);
        m.tick(0.31);
        assert_eq!(m.open(), None);
        // Leaving before a waiting open drops it.
        m.hover(1, 0.1);
        m.leave(0.3);
        m.tick(1.0);
        assert_eq!(m.open(), None);
    }
}
