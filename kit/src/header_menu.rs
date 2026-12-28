//! [`HeaderMenu`]: the links of a landing page's header, inline with dropdown groups on a wide
//! window, behind a menu button that opens a panel under the header on a narrow one.

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Key, Placement, Role, Side, overlay, row};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::context_menu::MenuOption;
use crate::dropdown::Dropdown;
use crate::look::overlay_surface;
use crate::nav::{Nav, NavGroup, NavItem};
use crate::nav_icon::NavIcon;

/// Which part of a [`HeaderMenu`] is open, kept in the app's state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeaderMenuModel {
    panel: bool,
    group: Option<String>,
}

impl HeaderMenuModel {
    /// All closed.
    pub fn new() -> HeaderMenuModel {
        HeaderMenuModel::default()
    }

    /// Whether the narrow window's panel is open.
    pub fn panel_open(&self) -> bool {
        self.panel
    }

    /// The id of the wide window's group whose dropdown is open.
    pub fn open_group(&self) -> Option<&str> {
        self.group.as_deref()
    }

    /// Closes everything, as following a link does.
    pub fn close(&mut self) {
        self.panel = false;
        self.group = None;
    }
}

type GetModel<S> = Rc<dyn Fn(&mut S) -> &mut HeaderMenuModel>;
type Navigate<S> = Rc<dyn Fn(&mut S, &mut Act, &str)>;

enum Entry {
    Item(NavItem),
    Group(NavGroup),
}

/// The links of a site's header, as [`NavItem`]s and [`NavGroup`]s.
///
/// In a window wider than [`HeaderMenu::collapse_below`] (1024 px by default) they are inline:
/// each link a ghost button, each group a [`Dropdown`] of its links. In a narrower one they are
/// behind a [`NavIcon`] whose lines turn into a cross, and open in a panel under the element
/// keyed `header` (the header bar), as a [`Nav`] with an optional footer (the page's main call
/// to action). Following a link, Escape, a press outside, or the button again closes it.
///
/// Links are keyed `<key>:<href>`; a group's trigger `<key>:group:<id>`; the menu button
/// `<key>:toggle` and the panel `<key>:panel`.
pub struct HeaderMenu<S> {
    key: Key,
    label: String,
    header: Key,
    entries: Vec<Entry>,
    path: String,
    footer: Option<El<S>>,
    below: f32,
    model: HeaderMenuModel,
    get: Option<GetModel<S>>,
    on_navigate: Option<Navigate<S>>,
}

impl<S: 'static> HeaderMenu<S> {
    /// A header menu keyed `key`, named `label` for tools ("Main"), whose panel opens under the
    /// element keyed `header`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        header: impl Into<Key>,
    ) -> HeaderMenu<S> {
        HeaderMenu {
            key: key.into(),
            label: label.into(),
            header: header.into(),
            entries: Vec::new(),
            path: String::new(),
            footer: None,
            below: 1024.0,
            model: HeaderMenuModel::default(),
            get: None,
            on_navigate: None,
        }
    }

    /// Adds a link.
    pub fn item(mut self, item: NavItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    /// Adds a group of links.
    pub fn group(mut self, group: NavGroup) -> Self {
        self.entries.push(Entry::Group(group));
        self
    }

    /// The route the app is on, lighting its link.
    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }

    /// Pins an element to the foot of the narrow window's panel.
    pub fn footer(mut self, footer: El<S>) -> Self {
        self.footer = Some(footer);
        self
    }

    /// The widest window, in px, that shows the menu button in place of the inline links.
    pub fn collapse_below(mut self, px: f32) -> Self {
        self.below = px;
        self
    }

    /// Reads what is open from `model` and keeps it there, through `get`.
    pub fn bind(
        mut self,
        model: &HeaderMenuModel,
        get: impl Fn(&mut S) -> &mut HeaderMenuModel + 'static,
    ) -> Self {
        self.model = model.clone();
        self.get = Some(Rc::new(get));
        self
    }

    /// Called with the href of a link that is followed (everything closes first).
    pub fn on_navigate(mut self, f: impl Fn(&mut S, &mut Act, &str) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }

    /// Whether a window `width` px wide shows the menu button.
    pub fn collapsed_at(&self, width: f32) -> bool {
        width <= self.below
    }

    /// Builds the inline links, or the menu button and its panel.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let get = self.get.clone();
        let go = self.on_navigate.clone();
        let follow = Rc::new(move |s: &mut S, a: &mut Act, href: &str| {
            if let Some(g) = &get {
                g(s).close();
            }
            if let Some(f) = &go {
                f(s, a, href);
            }
        });
        let current = crate::nav::select_nav_href(
            &self.path,
            self.entries.iter().flat_map(|e| match e {
                Entry::Item(i) => vec![i.href.as_str()],
                Entry::Group(g) => g.items.iter().map(|i| i.href.as_str()).collect(),
            }),
        )
        .map(str::to_string);

        if !self.collapsed_at(cx.size().0) {
            let mut links = row()
                .key(self.key)
                .role(Role::Navigation)
                .label(self.label)
                .hover_group()
                .align(Align::Center)
                .gap(t.spacing.s1);
            for entry in self.entries {
                match entry {
                    Entry::Item(item) => {
                        let here = current.as_deref() == Some(item.href.as_str());
                        let f = Rc::clone(&follow);
                        let href = item.href.clone();
                        let mut b = Button::new(format!("{key}:{}", item.href), item.label)
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Small)
                            .selected(here)
                            .disabled(item.disabled)
                            .on_press(move |s, a| f(s, a, &href));
                        if let Some(g) = item.icon {
                            b = b.icon(g);
                        }
                        let b = b.build(cx).role(Role::Link);
                        links = links.child(if here { b.current() } else { b });
                    }
                    Entry::Group(group) => {
                        let options = group
                            .items
                            .iter()
                            .map(|item| {
                                let f = Rc::clone(&follow);
                                let href = item.href.clone();
                                let mut o = MenuOption::new(item.label.clone())
                                    .disabled(item.disabled)
                                    .on_press(move |s, a| f(s, a, &href));
                                if let Some(g) = item.icon {
                                    o = o.icon(g);
                                }
                                o
                            })
                            .collect();
                        let id = group.id.clone();
                        let open = self.model.group.as_deref() == Some(id.as_str());
                        let get = self.get.clone();
                        let mut d = Dropdown::new(format!("{key}:group:{id}"), group.label)
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Small)
                            .items(options)
                            .open(open)
                            .on_open(move |s, on| {
                                if let Some(g) = &get {
                                    g(s).group = on.then(|| id.clone());
                                }
                            });
                        if let Some(g) = group.icon {
                            d = d.leading_icon(g);
                        }
                        links = links.child(d.build(cx));
                    }
                }
            }
            return links;
        }

        let open = self.model.panel;
        let get = self.get.clone();
        let toggle = NavIcon::new(format!("{key}:toggle"), self.label.clone())
            .active(open)
            .on_press(move |s, on| {
                if let Some(g) = &get {
                    g(s).panel = on;
                }
            })
            .build(cx);
        let mut wrap = row().key(self.key).align(Align::Center).child(toggle);
        if !open {
            return wrap;
        }
        let mut nav = Nav::new(format!("{key}:nav"), self.label.clone()).path(self.path);
        for entry in self.entries {
            nav = match entry {
                Entry::Item(i) => nav.item(i),
                Entry::Group(g) => nav.group(g.default_open(true)),
            };
        }
        let f = Rc::clone(&follow);
        let nav = nav.on_navigate(move |s, a, href| f(s, a, href)).build(cx);
        // Grown to the panel, which is as wide as the header, so the light of a row spans it.
        let mut body = weft::col().grow(1.0).gap(t.spacing.s3).child(nav);
        if let Some(foot) = self.footer {
            body = body.child(foot);
        }
        let get = self.get;
        let panel = overlay_surface(
            t,
            overlay()
                .key(format!("{key}:panel"))
                .role(Role::Dialog)
                .label(self.label)
                .anchor(self.header)
                .placement(Placement::default().side(Side::Bottom).gap(0.0).margin(0.0))
                .match_anchor_width()
                .press_through(true)
                .max_h(cx.size().1)
                .scroll_y()
                .pad(t.spacing.s3)
                .on_dismiss_with(move |s, _| {
                    if let Some(g) = &get {
                        g(s).panel = false;
                    }
                })
                .child(body),
        );
        wrap = wrap.child(panel);
        wrap
    }
}
