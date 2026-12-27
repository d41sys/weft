//! [`TabBar`]: a phone's bottom navigation, the few places people go most in thumb reach and a
//! More tab that opens a sheet of the rest.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Popup, Role, col, el, row};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::dialog::{Edge, Sheet};
use crate::look::{mark_enter, mark_exit, solid_danger_fill};
use crate::tag::{TagSize, corner_count};

/// What a [`TabBarItem`] shows over its icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabBadge {
    /// Nothing.
    #[default]
    None,
    /// A count, "99+" past 99; zero shows nothing.
    Count(u32),
    /// A dot, when no number is worth showing.
    Dot,
}

/// One place of a [`TabBar`]: its icon over one short word.
#[derive(Clone, Debug, PartialEq)]
pub struct TabBarItem {
    href: String,
    label: String,
    icon: Builtin,
    badge: TabBadge,
    badge_name: String,
}

impl TabBarItem {
    /// A tab that goes to `href`, with `icon` over `label`.
    pub fn new(href: impl Into<String>, label: impl Into<String>, icon: Builtin) -> TabBarItem {
        TabBarItem {
            href: href.into(),
            label: label.into(),
            icon,
            badge: TabBadge::None,
            badge_name: String::new(),
        }
    }

    /// A count or a dot over the icon, and the tab's name for tools while it shows
    /// ("Inbox, 3 unread", "Inbox, new"): the app's words, as the kit has none.
    pub fn badge(mut self, badge: TabBadge, name: impl Into<String>) -> Self {
        self.badge = badge;
        self.badge_name = name.into();
        self
    }

    /// Where the tab goes.
    pub fn href(&self) -> &str {
        &self.href
    }
}

type Navigate<S> = Rc<dyn Fn(&mut S, &mut Act, &str)>;

/// A phone's bottom navigation: each [`TabBarItem`] fills its share of the bar, its icon over
/// its word, and the one of [`TabBar::selected`] is lit and the current page for tools. With
/// [`TabBar::more`] the last tab opens a bottom [`Sheet`] of everything else (a [`Nav`], say).
///
/// It shows at and below [`TabBar::show_below`] (768 px, a phone, by default) and is an empty
/// element above it, where a sidebar is the navigation. Tabs are keyed `<key>:<n>`, the More
/// tab `<key>:more` and its sheet `<key>:sheet`.
///
/// [`Nav`]: crate::Nav
pub struct TabBar<S> {
    key: Key,
    label: String,
    items: Vec<TabBarItem>,
    selected: Option<String>,
    show_below: Option<f32>,
    on_navigate: Option<Navigate<S>>,
    more: Option<More<S>>,
}

struct More<S> {
    label: String,
    open: bool,
    on_open: Option<crate::dropdown::OnOpen<S>>,
    content: Vec<El<S>>,
}

impl<S: 'static> TabBar<S> {
    /// A bar keyed `key`, named `label` for tools.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> TabBar<S> {
        TabBar {
            key: key.into(),
            label: label.into(),
            items: Vec::new(),
            selected: None,
            show_below: Some(768.0),
            on_navigate: None,
            more: None,
        }
    }

    /// Adds a tab.
    pub fn item(mut self, item: TabBarItem) -> Self {
        self.items.push(item);
        self
    }

    /// The href of the page showing.
    pub fn selected(mut self, href: impl Into<String>) -> Self {
        self.selected = Some(href.into());
        self
    }

    /// The widest window, in px, the bar shows in; `None` shows it always.
    pub fn show_below(mut self, px: Option<f32>) -> Self {
        self.show_below = px;
        self
    }

    /// Called with the href of a pressed tab.
    pub fn on_navigate(mut self, f: impl Fn(&mut S, &mut Act, &str) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }

    /// Adds a last tab that says `label` ("More") and opens a sheet of `content` while `open`;
    /// `on_open` hears `true` to open it and `false` to close it.
    pub fn more(
        mut self,
        label: impl Into<String>,
        open: bool,
        on_open: impl Fn(&mut S, bool) + 'static,
        content: impl IntoIterator<Item = El<S>>,
    ) -> Self {
        self.more = Some(More {
            label: label.into(),
            open,
            on_open: Some(Rc::new(on_open)),
            content: content.into_iter().collect(),
        });
        self
    }

    /// Whether the bar shows in a window `width` px wide.
    pub fn shows_at(&self, width: f32) -> bool {
        self.show_below.is_none_or(|w| width <= w)
    }

    /// Builds the bar (and the sheet while it is open).
    pub fn build(self, cx: &Cx) -> El<S> {
        if !self.shows_at(cx.size().0) {
            return weft::el().a11y_hidden(true);
        }
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let tab = |k: String, label: String, glyph: Builtin, lit: bool| {
            Button::new(k, label)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Large)
                .icon(glyph)
                .stacked(true)
                .selected(lit)
        };
        let mut bar = row()
            .key(self.key.clone())
            .role(Role::Navigation)
            .label(self.label)
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s1)
            .pad_xy(t.spacing.s2, t.spacing.s1)
            .fill(t.colors.raised)
            .border(1.0, t.colors.line);
        for (i, item) in self.items.into_iter().enumerate() {
            let here = self.selected.as_deref() == Some(item.href.as_str());
            let shows_badge =
                matches!(item.badge, TabBadge::Count(n) if n > 0) || item.badge == TabBadge::Dot;
            let spoken = if shows_badge && !item.badge_name.is_empty() {
                item.badge_name.clone()
            } else {
                item.label.clone()
            };
            let go = self.on_navigate.clone();
            let href = item.href.clone();
            let mut b = tab(format!("{key}:{i}"), item.label, item.icon, here);
            match item.badge {
                TabBadge::Count(n) if n > 0 => {
                    b = b.corner(corner_count(
                        cx,
                        format!("{key}:{i}"),
                        n,
                        TagSize::XSmall,
                        t.colors.raised,
                    ));
                }
                TabBadge::Dot => {
                    // On the picture's corner in a ring of the bar, as a count is, which is
                    // taller: the room above brings the dot down to the picture.
                    let dot = el()
                        .size(12.0, 12.0)
                        .center()
                        .radius(t.radii.pill)
                        .fill(t.colors.raised)
                        .child(
                            el().size(8.0, 8.0)
                                .radius(t.radii.pill)
                                .fill(solid_danger_fill(t)),
                        );
                    b = b.corner(
                        el().key(format!("{key}:{i}:dot"))
                            .pad_edges(weft::Edges {
                                top: 4.0,
                                ..weft::Edges::default()
                            })
                            .a11y_hidden(true)
                            .enter(mark_enter())
                            .exit(mark_exit(t))
                            .child(dot),
                    );
                }
                _ => {}
            }
            let mut b = b
                .on_press(move |s, a| {
                    if let Some(f) = &go {
                        f(s, a, &href);
                    }
                })
                .build(cx)
                .role(Role::Link)
                .label(spoken)
                .grow(1.0);
            if here {
                b = b.current();
            }
            bar = bar.child(b);
        }

        let Some(more) = self.more else {
            return bar;
        };
        let open = more.open;
        let toggle = more.on_open.clone();
        let b = tab(
            format!("{key}:more"),
            more.label.clone(),
            Builtin::Dots,
            open,
        )
        .on_press(move |s, _| {
            if let Some(f) = &toggle {
                f(s, !open);
            }
        })
        .build(cx)
        .grow(1.0)
        .has_popup(Popup::Dialog)
        .expanded(open);
        bar = bar.child(b);
        if !open {
            return bar;
        }
        let close = more.on_open;
        let [dim, sheet] = Sheet::new(format!("{key}:sheet"), more.label, Edge::Bottom)
            .grab_handle(true)
            .scroll_body(true)
            .size(cx.size().1 * 0.6)
            .children(more.content)
            .on_dismiss(move |s, _| {
                if let Some(f) = &close {
                    f(s, false);
                }
            })
            .build(cx);
        col().w_full().child(bar).child(dim).child(sheet)
    }
}
