//! [`User`]: who someone is at a glance (picture, name, a line under it, a tag), with live
//! [`Presence`], a loading state, and an account menu.

use std::rc::Rc;

use weft::{Align, Cross, Cx, El, Key, Picture, Role, Side, col, row, text};

use crate::avatar::Avatar;
use crate::choice::Tone;
use crate::context_menu::MenuOption;
use crate::dropdown::{Dropdown, DropdownModel};
use crate::look::loaded_exit;
use crate::look::{graphemes, held, hover, quick};
use crate::progress::Skeleton;
use crate::tag::{Tag, TagSize};

/// Live availability presence state overlaid on a [`User`] avatar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// Available / active (green).
    Available,
    /// Busy / in a meeting (red).
    Busy,
    /// Away / idle (amber).
    Away,
    /// Do not disturb (red ring).
    DoNotDisturb,
    /// Offline / invisible (muted gray).
    Offline,
}

impl Presence {
    /// Human-readable presence label.
    pub fn label(self) -> &'static str {
        match self {
            Presence::Available => "Available",
            Presence::Busy => "Busy",
            Presence::Away => "Away",
            Presence::DoNotDisturb => "Do not disturb",
            Presence::Offline => "Offline",
        }
    }

    fn tone(self) -> Tone {
        match self {
            Presence::Available => Tone::Success,
            Presence::Busy | Presence::DoNotDisturb => Tone::Danger,
            Presence::Away => Tone::Warning,
            Presence::Offline => Tone::Neutral,
        }
    }
}

/// Visual size scale for a [`User`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UserSize {
    /// Compact `28px` avatar.
    Small,
    /// Standard `36px` avatar.
    #[default]
    Medium,
    /// Prominent `44px` avatar.
    Large,
}

impl UserSize {
    fn avatar_px(self) -> f32 {
        match self {
            UserSize::Small => 28.0,
            UserSize::Medium => 36.0,
            UserSize::Large => 44.0,
        }
    }
}

/// The menu a [`User`] opens, and whether it is open.
struct Menu<S> {
    items: Vec<MenuOption<S>>,
    open: bool,
    on_open: Option<crate::dropdown::OnOpen<S>>,
    side: Side,
    cross: Cross,
    min_width: Option<f32>,
}

/// Who someone is at a glance: an avatar (initials or a picture, with a presence badge), the
/// name, a line under it, a [`Tag`] beside the name, and an optional trailing element.
///
/// While [`User::loading`] it shows placeholders in their place and tells tools it is busy.
/// Given [`User::menu`] the whole row is the trigger of an account menu: a button named by the
/// person, keyed with the user's key (`"user"` when it has none), opening `<key>:menu`.
pub struct User<S> {
    key: Option<Key>,
    name: String,
    secondary: Option<String>,
    initials: Option<String>,
    picture: Option<Picture>,
    presence: Option<Presence>,
    tone: Tone,
    size: UserSize,
    tag: Option<(String, Tone)>,
    loading: bool,
    trailing: Option<El<S>>,
    menu: Option<Menu<S>>,
}

impl<S: 'static> User<S> {
    /// Creates a user called `name`.
    pub fn new(name: impl Into<String>) -> User<S> {
        User {
            key: None,
            name: name.into(),
            secondary: None,
            initials: None,
            picture: None,
            presence: None,
            tone: Tone::Neutral,
            size: UserSize::Medium,
            tag: None,
            loading: false,
            trailing: None,
            menu: None,
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets secondary text under the name (e.g. role, team, or handle).
    pub fn secondary(mut self, words: impl Into<String>) -> Self {
        self.secondary = Some(words.into());
        self
    }

    /// Overrides the auto-derived initials shown in the avatar coin.
    pub fn initials(mut self, letters: impl Into<String>) -> Self {
        self.initials = Some(letters.into());
        self
    }

    /// Shows this picture in the avatar in place of the initials once it has loaded.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    /// Overlays a live presence badge at the bottom-right of the avatar.
    pub fn presence(mut self, state: Presence) -> Self {
        self.presence = Some(state);
        self
    }

    /// Sets the avatar background tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the size scale (`Small`, `Medium`, `Large`).
    pub fn size(mut self, size: UserSize) -> Self {
        self.size = size;
        self
    }

    /// A small [`Tag`] after the name in `tone`, such as a role ("Admin") or a plan ("Pro").
    pub fn tag(mut self, words: impl Into<String>, tone: Tone) -> Self {
        self.tag = Some((words.into(), tone));
        self
    }

    /// While `true`, placeholders stand in for the avatar and the words, and tools hear that
    /// the user is busy loading.
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }

    /// Appends a trailing badge, action, or timestamp at the end of the row.
    pub fn trailing(mut self, el: El<S>) -> Self {
        self.trailing = Some(el);
        self
    }

    /// Makes the user the trigger of a menu of these options (account, settings, sign out).
    pub fn menu(mut self, items: Vec<MenuOption<S>>) -> Self {
        self.menu = Some(Menu {
            items,
            open: false,
            on_open: None,
            side: Side::Bottom,
            cross: Cross::Start,
            min_width: None,
        });
        self
    }

    fn menu_mut(&mut self) -> &mut Menu<S> {
        self.menu.get_or_insert_with(|| Menu {
            items: Vec::new(),
            open: false,
            on_open: None,
            side: Side::Bottom,
            cross: Cross::Start,
            min_width: None,
        })
    }

    /// Whether the menu is showing.
    pub fn open(mut self, open: bool) -> Self {
        self.menu_mut().open = open;
        self
    }

    /// Called with `true` when the user is pressed to open the menu, `false` when it closes.
    pub fn on_open(mut self, f: impl Fn(&mut S, bool) + 'static) -> Self {
        self.menu_mut().on_open = Some(Rc::new(f));
        self
    }

    /// Reads the menu's open state from `model` and keeps it there, through `get`.
    pub fn bind(
        mut self,
        model: &DropdownModel,
        get: impl Fn(&mut S) -> &mut DropdownModel + 'static,
    ) -> Self {
        let m = self.menu_mut();
        m.open = model.is_open();
        m.on_open = Some(Rc::new(move |s, open| get(s).set_open(open)));
        self
    }

    /// Where the menu opens against the user; below, lined up with the start, by default.
    pub fn menu_placement(mut self, side: Side, cross: Cross) -> Self {
        let m = self.menu_mut();
        m.side = side;
        m.cross = cross;
        self
    }

    /// The narrowest the menu may be.
    pub fn menu_min_width(mut self, px: f32) -> Self {
        self.menu_mut().min_width = Some(px);
        self
    }

    /// Builds the user element (and its menu while open).
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let px = self.size.avatar_px();
        let name_size = match self.size {
            UserSize::Small => t.text.xs.size,
            UserSize::Medium => t.text.sm.size,
            UserSize::Large => t.text.md.size,
        };

        let (coin, info) = if self.loading {
            let lines = col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(Skeleton::rect(name_size).w(px * 3.0).build(cx))
                .child(Skeleton::rect(t.text.xs.size).w(px * 2.0).build(cx));
            let stand = |key: &str, what: El<S>| {
                weft::col()
                    .key(key.to_string())
                    .exit(loaded_exit(t))
                    .child(what)
            };
            (
                stand("persona:skeleton-coin", Skeleton::circle(px).build(cx)),
                stand("persona:skeleton-lines", lines).grow(1.0).min_w(0.0),
            )
        } else {
            let letters = self
                .initials
                .clone()
                .unwrap_or_else(|| derive_initials(&self.name));
            let mut avatar = Avatar::new(self.name.clone(), letters)
                .size(px)
                .tone(self.tone);
            if let Some(p) = self.picture {
                avatar = avatar.picture(p);
            }
            if let Some(pres) = self.presence {
                avatar = avatar.status(pres.tone(), pres.label());
                if pres == Presence::DoNotDisturb {
                    avatar = avatar.status_bar(true);
                }
            }
            let mut head = row().align(Align::Center).gap(t.spacing.s2).child(
                text(self.name.clone())
                    .font_size(name_size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
            if let Some((words, tone)) = &self.tag {
                head = head.child(
                    Tag::new(words.clone())
                        .tone(*tone)
                        .size(TagSize::Small)
                        .build(cx),
                );
            }
            let mut info = col().grow(1.0).min_w(0.0).gap(1.0).child(head);
            if let Some(sec) = &self.secondary {
                info = info.child(
                    text(sec.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );
            }
            (avatar.build(cx), info)
        };

        let mut a11y_name = self.name.clone();
        if let Some(p) = self.presence {
            a11y_name = format!("{a11y_name}, {}", p.label());
        }
        if let Some((words, _)) = &self.tag {
            a11y_name = format!("{a11y_name}, {words}");
        }
        let mut r = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2 + 2.0)
            .child(coin.a11y_hidden(true))
            .child(info);
        if let Some(tr) = self.trailing {
            r = r.child(tr);
        }

        let Some(menu) = self.menu else {
            r = r.role(Role::Group).label(a11y_name).busy(self.loading);
            if let Some(k) = self.key {
                r = r.key(k);
            }
            return r;
        };
        let key = self.key.unwrap_or_else(|| Key::from("user"));
        let r = r
            .pad_xy(t.spacing.s2, t.spacing.s1)
            .radius(t.radii.medium)
            .animate(quick(t))
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .busy(self.loading);
        let mut d = Dropdown::custom(key, a11y_name, r)
            .items(menu.items)
            .open(menu.open)
            .placement(menu.side, menu.cross);
        if let Some(f) = menu.on_open {
            d = d.on_open(move |s, open| f(s, open));
        }
        if let Some(w) = menu.min_width {
            d = d.min_width(w);
        }
        d.build(cx).w_full()
    }
}

/// Derives up to two uppercase initials from a person's full name.
pub fn derive_initials(name: &str) -> String {
    let initials: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|word| graphemes(word).next())
        .map(str::to_uppercase)
        .collect();
    if initials.is_empty() {
        "?".to_string()
    } else {
        initials
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_initials_extracts_up_to_two_letters() {
        assert_eq!(derive_initials("Ada Lovelace"), "AL");
        assert_eq!(derive_initials("Zed"), "Z");
        assert_eq!(derive_initials("  grace hopper  "), "GH");
        assert_eq!(derive_initials("đặng ánh"), "ĐÁ");
        // A letter keeps its marks when they are characters of their own.
        assert_eq!(derive_initials("e\u{301}mile zola"), "E\u{301}Z");
        assert_eq!(derive_initials(""), "?");
    }
}
