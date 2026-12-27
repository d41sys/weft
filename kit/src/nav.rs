//! [`Nav`]: the links of an app's side navigation, in groups that open and close, lit by the
//! route the app is on.

use std::collections::HashMap;
use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, col, text};

use crate::button::{ButtonSize, IconButton};
use crate::choice::Tone;
use crate::look::{count_words, disclosure_body, disclosure_chevron, tone_tint};
use crate::option_row::OptionRow;
use crate::tag::Tag;

/// The link of `hrefs` the route `path` is on: the longest that is `path` itself or a whole
/// leading part of it, cut at a `/` (`/settings` is on `/settings/team`, not on
/// `/settings-v2`). A query or a fragment of `path` does not count; `/` is on every route but
/// only wins when nothing longer does.
pub fn select_nav_href<'a>(
    path: &str,
    hrefs: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let path = if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    };
    hrefs
        .into_iter()
        .filter(|h| {
            let h: &str = if h.len() > 1 {
                h.trim_end_matches('/')
            } else {
                h
            };
            h == path
                || h == "/"
                || (path.starts_with(h) && path.as_bytes().get(h.len()) == Some(&b'/'))
        })
        .max_by_key(|h| h.trim_end_matches('/').len())
}

/// How tall the rows of a [`Nav`] are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavDensity {
    /// 32 px rows, for a dense app.
    Compact,
    /// 40 px rows.
    #[default]
    Normal,
    /// 48 px rows, for touch.
    Spacious,
}

impl NavDensity {
    /// The height of a row.
    pub fn height(self) -> f32 {
        match self {
            NavDensity::Compact => 32.0,
            NavDensity::Normal => 40.0,
            NavDensity::Spacious => 48.0,
        }
    }
}

/// How a [`Nav`] shows the link of the route the app is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavVariant {
    /// The row is filled.
    #[default]
    Solid,
    /// The row has a quiet wash of the accent, which darkens under the pointer.
    Subtle,
}

/// One link of a [`Nav`]: words, a picture, a count or a dot after the words.
#[derive(Clone, Debug, PartialEq)]
pub struct NavItem {
    pub(crate) href: String,
    pub(crate) label: String,
    pub(crate) icon: Option<Builtin>,
    badge: Option<u32>,
    dot: bool,
    pub(crate) disabled: bool,
}

impl NavItem {
    /// A link to `href` that says `label`.
    pub fn new(href: impl Into<String>, label: impl Into<String>) -> NavItem {
        NavItem {
            href: href.into(),
            label: label.into(),
            icon: None,
            badge: None,
            dot: false,
            disabled: false,
        }
    }

    /// A picture before the words; it is all a collapsed nav shows.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// A count after the words (shown as "99+" past 99; tools hear the whole number). Zero
    /// shows nothing.
    pub fn badge(mut self, count: u32) -> Self {
        self.badge = Some(count);
        self
    }

    /// A dot after the words, for something new.
    pub fn dot(mut self, on: bool) -> Self {
        self.dot = on;
        self
    }

    /// A disabled link is dimmed and takes no press.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Where the link goes.
    pub fn href(&self) -> &str {
        &self.href
    }

    fn spoken(&self) -> String {
        match self.badge {
            Some(n) if n > 0 => format!("{}, {n}", self.label),
            _ => self.label.clone(),
        }
    }
}

/// A heading over links of a [`Nav`] that opens and closes them.
#[derive(Clone, Debug, PartialEq)]
pub struct NavGroup {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) icon: Option<Builtin>,
    pub(crate) items: Vec<NavItem>,
    default_open: bool,
}

impl NavGroup {
    /// A group known as `id` (in the [`NavModel`] and its key) that says `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> NavGroup {
        NavGroup {
            id: id.into(),
            label: label.into(),
            icon: None,
            items: Vec::new(),
            default_open: false,
        }
    }

    /// A picture before the words.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Adds a link.
    pub fn item(mut self, item: NavItem) -> Self {
        self.items.push(item);
        self
    }

    /// Open until the person closes it. A group with the current route in it is open anyway.
    pub fn default_open(mut self, on: bool) -> Self {
        self.default_open = on;
        self
    }
}

/// Which groups of a [`Nav`] the person opened or closed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavModel {
    open: HashMap<String, bool>,
}

impl NavModel {
    /// No group opened or closed by hand yet.
    pub fn new() -> NavModel {
        NavModel::default()
    }

    /// Whether the person opened (`Some(true)`) or closed (`Some(false)`) the group `id`.
    pub fn is_open(&self, id: &str) -> Option<bool> {
        self.open.get(id).copied()
    }

    /// Opens or closes the group `id`.
    pub fn set_open(&mut self, id: impl Into<String>, open: bool) {
        self.open.insert(id.into(), open);
    }
}

enum Entry {
    Heading(String),
    Item(NavItem),
    Group(NavGroup),
}

type Navigate<S> = Rc<dyn Fn(&mut S, &mut Act, &str)>;
type Toggle<S> = Rc<dyn Fn(&mut S, &str, bool)>;

/// An app's side navigation: links, headings, and groups of links that open and close, in a
/// landmark named `label`. The link of the current [`Nav::path`] is lit and tools hear it is
/// the current page ([`select_nav_href`] picks it); a group with it inside is open.
///
/// A link is keyed `<key>:<href>` and a group heading `<key>:group:<id>`. A press on a link
/// calls [`Nav::on_navigate`] with its href. [`Nav::collapsed`] shows only the pictures, as
/// icon buttons named by their words, with the links of groups laid out flat.
pub struct Nav<S> {
    key: Key,
    label: String,
    entries: Vec<Entry>,
    path: String,
    density: NavDensity,
    variant: NavVariant,
    collapsed: bool,
    open: HashMap<String, bool>,
    on_navigate: Option<Navigate<S>>,
    on_toggle: Option<Toggle<S>>,
}

impl<S: 'static> Nav<S> {
    /// A navigation keyed `key`, named `label` for tools.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Nav<S> {
        Nav {
            key: key.into(),
            label: label.into(),
            entries: Vec::new(),
            path: String::new(),
            density: NavDensity::Normal,
            variant: NavVariant::Solid,
            collapsed: false,
            open: HashMap::new(),
            on_navigate: None,
            on_toggle: None,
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

    /// Adds a quiet heading over the links after it (hidden while collapsed).
    pub fn heading(mut self, words: impl Into<String>) -> Self {
        self.entries.push(Entry::Heading(words.into()));
        self
    }

    /// The route the app is on.
    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }

    /// How tall the rows are.
    pub fn density(mut self, density: NavDensity) -> Self {
        self.density = density;
        self
    }

    /// How the current link is shown.
    pub fn variant(mut self, variant: NavVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Shows only the pictures, as a rail.
    pub fn collapsed(mut self, on: bool) -> Self {
        self.collapsed = on;
        self
    }

    /// Called with the href of a link that is pressed.
    pub fn on_navigate(mut self, f: impl Fn(&mut S, &mut Act, &str) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }

    /// Reads which groups are open from `model` and keeps them there, through `get`.
    pub fn bind(
        mut self,
        model: &NavModel,
        get: impl Fn(&mut S) -> &mut NavModel + 'static,
    ) -> Self {
        self.open = model.open.clone();
        self.on_toggle = Some(Rc::new(move |s, id, open| get(s).set_open(id, open)));
        self
    }

    /// Builds the navigation.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let hrefs = self.entries.iter().flat_map(|e| match e {
            Entry::Item(i) => vec![i.href.as_str()],
            Entry::Group(g) => g.items.iter().map(|i| i.href.as_str()).collect(),
            Entry::Heading(_) => vec![],
        });
        let current = select_nav_href(&self.path, hrefs).map(str::to_string);
        let ctx = Ctx {
            key: &key,
            current: current.as_deref(),
            density: self.density,
            variant: self.variant,
            on_navigate: self.on_navigate.clone(),
        };

        let mut list = col()
            .key(self.key.clone())
            .role(Role::Navigation)
            .label(self.label)
            .gap(2.0)
            .hover_group();
        if self.collapsed {
            list = list.align(Align::Center);
        } else {
            list = list.w_full();
        }
        for entry in self.entries {
            match entry {
                Entry::Heading(words) if !self.collapsed => {
                    list = list.child(
                        text(words)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(t.colors.text_muted)
                            .pad_xy(t.spacing.s2 + 2.0, t.spacing.s1)
                            .role(Role::Heading),
                    );
                }
                Entry::Heading(_) => {}
                Entry::Item(item) => list = list.child(ctx.link(cx, &item, self.collapsed, 0.0)),
                Entry::Group(g) if self.collapsed => {
                    for item in &g.items {
                        list = list.child(ctx.link(cx, item, true, 0.0));
                    }
                }
                Entry::Group(g) => {
                    let holds = g.items.iter().any(|i| Some(i.href.as_str()) == ctx.current);
                    let open = self.open.get(&g.id).copied().unwrap_or(g.default_open) || holds;
                    let head_key = format!("{key}:group:{}", g.id);
                    let id = g.id.clone();
                    let toggle = self.on_toggle.clone();
                    let mut head = OptionRow::new(head_key.clone(), g.label.clone())
                        .role(Role::Button)
                        .focusable(true)
                        .on_press(move |s, _| {
                            if let Some(f) = &toggle {
                                f(s, &id, !open);
                            }
                        });
                    if let Some(glyph) = g.icon {
                        head = head.icon(glyph);
                    }
                    let head = head
                        .build(cx)
                        .h(self.density.height())
                        .focus_ring(t.colors.focus_ring)
                        .expanded(open)
                        .child(disclosure_chevron(open, 14.0, t.colors.text_muted));
                    // A closed group's links are not made: a sidebar of many groups costs what
                    // its open ones show. Its links span the whole width, as their light does;
                    // only what is in them starts further in.
                    let body = open.then(|| {
                        g.items.iter().fold(col().w_full().gap(2.0), |body, item| {
                            body.child(ctx.link(cx, item, false, t.spacing.s4))
                        })
                    });
                    list = list.child(head).child(disclosure_body(head_key, t, body));
                }
            }
        }
        list
    }
}

struct Ctx<'a, S> {
    key: &'a str,
    current: Option<&'a str>,
    density: NavDensity,
    variant: NavVariant,
    on_navigate: Option<Navigate<S>>,
}

impl<S: 'static> Ctx<'_, S> {
    fn link(&self, cx: &Cx, item: &NavItem, collapsed: bool, indent: f32) -> El<S> {
        let t = cx.theme();
        let here = self.current == Some(item.href.as_str());
        let k = format!("{}:{}", self.key, item.href);
        let go = self.on_navigate.clone();
        let href = item.href.clone();
        let press = move |s: &mut S, a: &mut Act| {
            if let Some(f) = &go {
                f(s, a, &href);
            }
        };
        if collapsed {
            let b = IconButton::new(k, item.spoken(), item.icon.unwrap_or(Builtin::Circle))
                .size(match self.density {
                    NavDensity::Compact => ButtonSize::Small,
                    NavDensity::Normal => ButtonSize::Large,
                    NavDensity::Spacious => ButtonSize::Large,
                })
                .selected(here)
                .disabled(item.disabled)
                .on_press(press)
                .build(cx)
                .role(Role::Link);
            return if here { b.current() } else { b };
        }
        let solid = self.variant == NavVariant::Solid;
        let mut row = OptionRow::new(k, item.label.clone())
            .role(Role::Link)
            .focusable(true)
            .selected(here)
            .chosen(here)
            .quiet(!here)
            .highlighted(here && solid)
            .indent(indent)
            .disabled(item.disabled)
            .on_press(press);
        if let Some(g) = item.icon {
            row = row.icon(g);
        }
        if let Some(n) = item.badge.filter(|n| *n > 0) {
            row = row.tag(count_words(cx, n));
        }
        let mut r = row
            .build(cx)
            .label(item.spoken())
            .h(self.density.height())
            .focus_ring(t.colors.focus_ring);
        if here && !solid {
            // The accent's wash, so the pointer's own wash still shows over it.
            let wash = tone_tint(t, Tone::Accent);
            r = r
                .fill(wash)
                .hover_fill(wash.with_alpha(wash.a + 0.06))
                .yield_fill(Color::TRANSPARENT);
        }
        if item.dot {
            r = r.child(
                Tag::dot("New")
                    .tone(Tone::Accent)
                    .build(cx)
                    .a11y_hidden(true),
            );
        }
        if here { r.current() } else { r }
    }
}

#[cfg(test)]
mod tests {
    use super::select_nav_href;

    #[test]
    fn the_longest_href_on_a_segment_boundary_wins() {
        let hrefs = ["/", "/settings", "/settings/team", "/docs"];
        assert_eq!(
            select_nav_href("/settings/team/7", hrefs),
            Some("/settings/team")
        );
        assert_eq!(select_nav_href("/settings", hrefs), Some("/settings"));
        assert_eq!(select_nav_href("/settings/", hrefs), Some("/settings"));
        assert_eq!(select_nav_href("/settings-v2", hrefs), Some("/"));
        assert_eq!(select_nav_href("/docs?q=1#top", hrefs), Some("/docs"));
        assert_eq!(select_nav_href("/x", ["/settings"]), None);
        assert_eq!(select_nav_href("/", hrefs), Some("/"));
    }
}
