//! [`PageTabs`]: tabs that are links, one page each, selected at once on a press and busy
//! until the app's route reaches the page.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, col, el, row};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::segment_track::{Segment, SegmentTrack, SegmentedVariant};
use crate::tag::{Tag, TagSize};

/// One tab of [`PageTabs`]: the page it goes to and its words.
#[derive(Clone, Debug, PartialEq)]
pub struct PageTab {
    href: String,
    value: Option<String>,
    label: String,
    icon: Option<Builtin>,
    badge: Option<u32>,
    disabled: bool,
}

impl PageTab {
    /// A tab that goes to `href` and says `label`.
    pub fn new(href: impl Into<String>, label: impl Into<String>) -> PageTab {
        PageTab {
            href: href.into(),
            value: None,
            label: label.into(),
            icon: None,
            badge: None,
            disabled: false,
        }
    }

    /// What [`PageTabs::value`] equals when this tab's page is showing, when the href carries
    /// more than that (`?range=day` is `day`). The href itself otherwise.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// A picture before the words.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// A count after the words; zero shows nothing.
    pub fn badge(mut self, count: u32) -> Self {
        self.badge = Some(count);
        self
    }

    /// A disabled tab is dimmed and takes no press.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Where the tab goes.
    pub fn href(&self) -> &str {
        &self.href
    }

    /// What the tab matches: its value, or its href.
    pub fn matches(&self) -> &str {
        self.value.as_deref().unwrap_or(&self.href)
    }
}

/// How [`PageTabs`] are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageTabsLook {
    /// Ghost buttons in a row, the chosen one lit.
    #[default]
    Tabs,
    /// Segments on a sunken track, for a page's views in a toolbar.
    Segmented,
    /// Underlined link tabs over a hairline baseline with a sliding accent bar.
    Underline,
    /// Capsule pill link tabs with a soft active fill.
    Pill,
    /// Stacked vertical navigation rail with a leading accent bar.
    Rail,
}

/// The tab pressed while its page is on its way, kept in the app's state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageTabsModel {
    pending: Option<String>,
}

impl PageTabsModel {
    /// No tab on its way.
    pub fn new() -> PageTabsModel {
        PageTabsModel::default()
    }

    /// What the tab on its way matches, if one is.
    pub fn pending(&self) -> Option<&str> {
        self.pending.as_deref()
    }

    /// The navigation ended: the tabs show the route the app is on again, whether or not it
    /// reached the pressed page.
    pub fn settle(&mut self) {
        self.pending = None;
    }
}

type GetModel<S> = Rc<dyn Fn(&mut S) -> &mut PageTabsModel>;
type Navigate<S> = Rc<dyn Fn(&mut S, &mut Act, &str)>;

/// Tabs that are links: one page per tab, the selection read from the app's route
/// ([`PageTabs::value`]). A pressed tab is selected at once and the row is busy until `value`
/// moves to it (with a [`PageTabsModel`] to hold it), or while [`PageTabs::pending`] says the
/// next page is on its way. [`PageTabsModel::settle`] gives the selection back to the route.
///
/// The row is a navigation landmark named by its label; each tab is a link keyed
/// `<key>:<n>`, and the one of the page showing is the current page for tools.
pub struct PageTabs<S> {
    key: Key,
    label: String,
    tabs: Vec<PageTab>,
    value: String,
    pending: bool,
    held: Option<String>,
    hold: Option<GetModel<S>>,
    look: PageTabsLook,
    size: ButtonSize,
    on_select: Option<Navigate<S>>,
}

impl<S: 'static> PageTabs<S> {
    /// A row keyed `key`, named `label` for tools ("Project views").
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> PageTabs<S> {
        PageTabs {
            key: key.into(),
            label: label.into(),
            tabs: Vec::new(),
            value: String::new(),
            pending: false,
            held: None,
            hold: None,
            look: PageTabsLook::Tabs,
            size: ButtonSize::Medium,
            on_select: None,
        }
    }

    /// The tabs, in order.
    pub fn tabs(mut self, tabs: Vec<PageTab>) -> Self {
        self.tabs = tabs;
        self
    }

    /// The tab of the page showing: its value or its href, read from the app's route.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// The next page is on its way: the row is busy.
    pub fn pending(mut self, on: bool) -> Self {
        self.pending = on;
        self
    }

    /// Holds the pressed tab in `model` (through `get`) so it shows selected until the route
    /// reaches it.
    pub fn bind(
        mut self,
        model: &PageTabsModel,
        get: impl Fn(&mut S) -> &mut PageTabsModel + 'static,
    ) -> Self {
        self.held = model.pending.clone();
        self.hold = Some(Rc::new(get));
        self
    }

    /// Ghost buttons ([`PageTabsLook::Tabs`]) or a segmented track.
    pub fn look(mut self, look: PageTabsLook) -> Self {
        self.look = look;
        self
    }

    /// The size of the tabs.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Called with the href of a pressed tab, to go to its page.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, &str) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the row.
    pub fn build(self, cx: &Cx) -> El<S> {
        let key = self.key.as_str().to_string();
        let on_way = self.held.as_deref().filter(|p| *p != self.value);
        let busy = self.pending || on_way.is_some();
        let shown = on_way.unwrap_or(&self.value).to_string();
        let chosen = self.tabs.iter().position(|t| t.matches() == shown);
        let here = self.tabs.iter().position(|t| t.matches() == self.value);

        let press = |tab: &PageTab| {
            let go = self.on_select.clone();
            let hold = self.hold.clone();
            let href = tab.href.clone();
            let matches = tab.matches().to_string();
            move |s: &mut S, a: &mut Act| {
                if let Some(h) = &hold {
                    h(s).pending = Some(matches.clone());
                }
                if let Some(f) = &go {
                    f(s, a, &href);
                }
            }
        };
        let finish = |i: usize, el: El<S>| -> El<S> {
            let el = el.key(format!("{key}:{i}")).role(Role::Link);
            if here == Some(i) { el.current() } else { el }
        };

        let strip = match self.look {
            PageTabsLook::Tabs => {
                let mut r = row().align(Align::Center).gap(2.0);
                for (i, tab) in self.tabs.iter().enumerate() {
                    let mut b = Button::new(format!("{key}:{i}"), tab.label.clone())
                        .variant(ButtonVariant::Ghost)
                        .size(self.size)
                        .selected(chosen == Some(i))
                        .disabled(tab.disabled)
                        .on_press(press(tab));
                    if let Some(g) = tab.icon {
                        b = b.icon(g);
                    }
                    let mut el = b.build(cx);
                    if let Some(n) = tab.badge.filter(|n| *n > 0) {
                        el = el.child(
                            Tag::new(n.to_string())
                                .tone(Tone::Accent)
                                .size(TagSize::Small)
                                .build(cx),
                        );
                    }
                    r = r.child(finish(i, el));
                }
                r
            }
            PageTabsLook::Segmented
            | PageTabsLook::Underline
            | PageTabsLook::Pill
            | PageTabsLook::Rail => {
                let (seg_var, vertical) = match self.look {
                    PageTabsLook::Segmented => (SegmentedVariant::Track, false),
                    PageTabsLook::Underline => (SegmentedVariant::Underline, false),
                    PageTabsLook::Pill => (SegmentedVariant::Pill, false),
                    PageTabsLook::Rail => (SegmentedVariant::Underline, true),
                    PageTabsLook::Tabs => unreachable!(),
                };
                let mut track = SegmentTrack::new(format!("{key}:track"), self.label.clone())
                    .role(Role::Group)
                    .size(self.size)
                    .variant(seg_var)
                    .vertical(vertical)
                    .equal(false)
                    .selected(chosen);
                for tab in &self.tabs {
                    let mut seg = Segment::new(tab.label.clone()).disabled(tab.disabled);
                    if let Some(g) = tab.icon {
                        seg = seg.icon(g);
                    }
                    if let Some(n) = tab.badge.filter(|n| *n > 0) {
                        seg = seg.trail(
                            Tag::new(n.to_string())
                                .tone(Tone::Accent)
                                .size(TagSize::Small)
                                .build(cx),
                        );
                    }
                    track = track.segment(seg);
                }
                let presses: Vec<_> = self.tabs.iter().map(press).collect();
                let mut presses = presses.into_iter().map(Some).collect::<Vec<_>>();
                let disabled: Vec<bool> = self.tabs.iter().map(|t| t.disabled).collect();
                let built = track.build_with(cx, |i, item| {
                    let item = finish(i, item);
                    match presses.get_mut(i).and_then(Option::take) {
                        Some(p) if !disabled[i] => item.on_press_with(p),
                        _ => item,
                    }
                });
                if self.look == PageTabsLook::Underline {
                    col()
                        .gap(0.0)
                        .child(built)
                        .child(Divider::horizontal().build(cx))
                } else if self.look == PageTabsLook::Rail {
                    el().w_full().child(built)
                } else {
                    built
                }
            }
        };
        if self.look == PageTabsLook::Rail {
            col()
                .key(self.key)
                .role(Role::Navigation)
                .label(self.label)
                .busy(busy)
                .child(strip)
        } else {
            row()
                .key(self.key)
                .role(Role::Navigation)
                .label(self.label)
                .busy(busy)
                .scroll_x()
                .child(strip)
        }
    }
}
