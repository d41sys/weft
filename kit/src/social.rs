//! [`SocialLinks`], a row of brand icon buttons that open the app's profiles, and
//! [`ShareButton`], which shares an address: through the system's share sheet where the system
//! has one (`Cx::can_share`), and elsewhere through a menu that copies the link or opens a
//! site's share page.
//!
//! The brand drawings ([`Brand`]) are the `simple-icons` paths, bundled under CC0 1.0 (see the
//! repository's NOTICE). Each is the brand's mark alone, tinted like any icon.

use std::rc::Rc;
use std::sync::LazyLock;

use weft::{Act, Align, Builtin, Cx, El, Icon, Key, Live, Popup, Role, row};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::context_menu::{MenuOption, dropdown_menu};
use crate::glyphs::Glyph;
use crate::look::{Action, Handler};

/// A brand whose mark the kit bundles (from `simple-icons`, CC0 1.0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Brand {
    /// Bluesky.
    Bluesky,
    /// Discord.
    Discord,
    /// Facebook.
    Facebook,
    /// GitHub.
    GitHub,
    /// Instagram.
    Instagram,
    /// LinkedIn.
    LinkedIn,
    /// Mastodon.
    Mastodon,
    /// Reddit.
    Reddit,
    /// Telegram.
    Telegram,
    /// Threads.
    Threads,
    /// X (formerly Twitter).
    X,
    /// YouTube.
    YouTube,
}

impl Brand {
    /// Every bundled brand, in the order of the enum.
    pub const ALL: [Brand; 12] = [
        Brand::Bluesky,
        Brand::Discord,
        Brand::Facebook,
        Brand::GitHub,
        Brand::Instagram,
        Brand::LinkedIn,
        Brand::Mastodon,
        Brand::Reddit,
        Brand::Telegram,
        Brand::Threads,
        Brand::X,
        Brand::YouTube,
    ];

    /// The brand's mark.
    pub fn icon(self) -> Icon {
        static SET: LazyLock<Vec<Icon>> = LazyLock::new(|| {
            let svg = [
                ("bluesky", include_str!("social/bluesky.svg")),
                ("discord", include_str!("social/discord.svg")),
                ("facebook", include_str!("social/facebook.svg")),
                ("github", include_str!("social/github.svg")),
                ("instagram", include_str!("social/instagram.svg")),
                ("linkedin", include_str!("social/linkedin.svg")),
                ("mastodon", include_str!("social/mastodon.svg")),
                ("reddit", include_str!("social/reddit.svg")),
                ("telegram", include_str!("social/telegram.svg")),
                ("threads", include_str!("social/threads.svg")),
                ("x", include_str!("social/x.svg")),
                ("youtube", include_str!("social/youtube.svg")),
            ];
            svg.iter()
                .map(|(name, src)| Icon::from_svg(name, src).expect("a bundled brand mark parses"))
                .collect()
        });
        SET[self as usize].clone()
    }

    /// The address of the brand's page for sharing a link, with `{url}`, `{title}` and `{text}`
    /// (the title, a space and the url) where they go; `None` for a brand with no such page
    /// (Discord, GitHub, Instagram, Mastodon and YouTube).
    pub fn share_template(self) -> Option<&'static str> {
        Some(match self {
            Brand::Bluesky => "https://bsky.app/intent/compose?text={text}",
            Brand::Facebook => "https://www.facebook.com/sharer/sharer.php?u={url}",
            Brand::LinkedIn => "https://www.linkedin.com/sharing/share-offsite/?url={url}",
            Brand::Reddit => "https://www.reddit.com/submit?url={url}&title={title}",
            Brand::Telegram => "https://t.me/share/url?url={url}&text={title}",
            Brand::Threads => "https://www.threads.net/intent/post?text={text}",
            Brand::X => "https://x.com/intent/post?text={title}&url={url}",
            Brand::Discord
            | Brand::GitHub
            | Brand::Instagram
            | Brand::Mastodon
            | Brand::YouTube => return None,
        })
    }
}

impl From<Brand> for Icon {
    fn from(b: Brand) -> Icon {
        b.icon()
    }
}

/// `words` with every byte outside the unreserved set of RFC 3986 percent-encoded, for a query.
pub fn encode_uri_component(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    for b in words.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `template` with `{url}`, `{title}` and `{text}` (title, space, url; the url alone when the
/// title is empty) put in, each percent-encoded.
pub fn share_intent(template: &str, url: &str, title: &str) -> String {
    let text = if title.is_empty() {
        url.to_string()
    } else {
        format!("{title} {url}")
    };
    template
        .replace("{url}", &encode_uri_component(url))
        .replace("{title}", &encode_uri_component(title))
        .replace("{text}", &encode_uri_component(&text))
}

/// One profile in [`SocialLinks`]: the button's accessible name, its picture and its address.
#[derive(Clone, Debug, PartialEq)]
pub struct SocialLink {
    label: String,
    icon: Icon,
    url: String,
}

impl SocialLink {
    /// A link named `label` (the app's words, `"Weft on GitHub"`), drawn as `icon` (a
    /// [`Brand`] or any [`Icon`]), that opens `url`.
    pub fn new(label: impl Into<String>, icon: impl Into<Icon>, url: impl Into<String>) -> Self {
        SocialLink {
            label: label.into(),
            icon: icon.into(),
            url: url.into(),
        }
    }
}

/// A row of icon buttons, one per profile; each is a link that opens its address with
/// [`Act::open_url`] unless `on_open` takes it.
pub struct SocialLinks<S> {
    key: Key,
    label: String,
    links: Vec<SocialLink>,
    size: ButtonSize,
    variant: ButtonVariant,
    on_open: Option<Handler<S, String>>,
}

impl<S: 'static> SocialLinks<S> {
    /// A group named `label` (the app's words) of `links`. Each button is keyed `{key}:{n}`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        links: impl IntoIterator<Item = SocialLink>,
    ) -> Self {
        SocialLinks {
            key: key.into(),
            label: label.into(),
            links: links.into_iter().collect(),
            size: ButtonSize::Small,
            variant: ButtonVariant::Ghost,
            on_open: None,
        }
    }

    /// The buttons' size (`Small` by default).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// The buttons' variant (`Ghost` by default).
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Runs with the address of a pressed link in place of opening it.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Builds the row.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let mut group = row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .gap(t.spacing.s1);
        for (i, link) in self.links.into_iter().enumerate() {
            let open = self.on_open.clone();
            let url = link.url;
            let button = IconButton::new(format!("{}:{i}", self.key), link.label, link.icon)
                .size(self.size)
                .variant(self.variant)
                .on_press(move |s, a| match &open {
                    Some(f) => f(s, a, url.clone()),
                    None => a.open_url(url.clone()),
                });
            group = group.child(button.build(cx).role(Role::Link));
        }
        group
    }
}

/// One site a [`ShareButton`]'s menu offers: its name, picture and share-page address (see
/// [`share_intent`] for the placeholders).
#[derive(Clone, Debug, PartialEq)]
pub struct ShareTarget {
    label: String,
    icon: Icon,
    template: String,
}

impl ShareTarget {
    /// A site named `label`, drawn as `icon`, whose share page is `template`.
    pub fn new(
        label: impl Into<String>,
        icon: impl Into<Icon>,
        template: impl Into<String>,
    ) -> Self {
        ShareTarget {
            label: label.into(),
            icon: icon.into(),
            template: template.into(),
        }
    }

    /// The brand's own share page ([`Brand::share_template`]) named `label`; `None` for a brand
    /// that has none.
    pub fn brand(brand: Brand, label: impl Into<String>) -> Option<Self> {
        Some(ShareTarget::new(label, brand, brand.share_template()?))
    }

    /// An e-mail with the title as its subject and the address as its body.
    pub fn email(label: impl Into<String>) -> Self {
        ShareTarget::new(label, Builtin::Mail, "mailto:?subject={title}&body={url}")
    }
}

/// How a [`ShareButton`] shared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShareVia {
    /// The system's share sheet.
    Sheet,
    /// The link was copied.
    Copy,
    /// The share page of the target at this index was opened.
    Target(usize),
}

/// A button that shares `url`. Where the system has a share sheet ([`Cx::can_share`], or
/// [`ShareButton::system_sheet`]) a press shows it; otherwise a press opens a menu: copy the
/// link, then a share page per target.
pub struct ShareButton<S> {
    key: Key,
    label: String,
    url: String,
    title: String,
    icon_only: bool,
    size: ButtonSize,
    variant: ButtonVariant,
    sheet: Option<bool>,
    open: bool,
    copy: Option<(String, Option<String>)>,
    targets: Vec<ShareTarget>,
    on_open: Option<Handler<S, bool>>,
    on_share: Option<Handler<S, ShareVia>>,
}

impl<S: 'static> ShareButton<S> {
    /// A button named `label` (the app's words) that shares `url`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, url: impl Into<String>) -> Self {
        ShareButton {
            key: key.into(),
            label: label.into(),
            url: url.into(),
            title: String::new(),
            icon_only: false,
            size: ButtonSize::Medium,
            variant: ButtonVariant::Secondary,
            sheet: None,
            open: false,
            copy: None,
            targets: Vec::new(),
            on_open: None,
            on_share: None,
        }
    }

    /// The title shared with the address (a share page's text, an e-mail's subject).
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = words.into();
        self
    }

    /// Draws only the share icon, with `label` as its name.
    pub fn icon_only(mut self, on: bool) -> Self {
        self.icon_only = on;
        self
    }

    /// The button's size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// The button's variant.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Whether a press shows the system's share sheet ([`Act::share`]) in place of the menu. By
    /// default it does where the system has one ([`Cx::can_share`]).
    pub fn system_sheet(mut self, on: bool) -> Self {
        self.sheet = Some(on);
        self
    }

    /// Whether the menu is open (the app keeps it; see `on_open`).
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Runs with `true` to open the menu and `false` to close it.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// The menu's first item, named `label`, copies the address; `copied` is announced after.
    pub fn copy_link(mut self, label: impl Into<String>, copied: Option<String>) -> Self {
        self.copy = Some((label.into(), copied));
        self
    }

    /// Adds a site to the menu.
    pub fn target(mut self, target: ShareTarget) -> Self {
        self.targets.push(target);
        self
    }

    /// Adds sites to the menu.
    pub fn targets(mut self, targets: impl IntoIterator<Item = ShareTarget>) -> Self {
        self.targets.extend(targets);
        self
    }

    /// Runs after each share, with how it went.
    pub fn on_share(mut self, f: impl Fn(&mut S, &mut Act, ShareVia) + 'static) -> Self {
        self.on_share = Some(Rc::new(f));
        self
    }

    /// Builds the button, and its menu while open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let key = self.key.as_str().to_string();
        let on_share = self.on_share.clone();
        let told = move |s: &mut S, a: &mut Act, via: ShareVia| {
            if let Some(f) = &on_share {
                f(s, a, via);
            }
        };

        let sheet = self.sheet.unwrap_or_else(|| cx.can_share());
        let press: Action<S> = if sheet {
            let text = if self.title.is_empty() {
                self.url.clone()
            } else {
                format!("{} {}", self.title, self.url)
            };
            let told = told.clone();
            Rc::new(move |s, a| {
                a.share(text.clone());
                told(s, a, ShareVia::Sheet);
            })
        } else {
            let (on_open, open) = (self.on_open.clone(), self.open);
            Rc::new(move |s, a| {
                if let Some(f) = &on_open {
                    f(s, a, !open);
                }
            })
        };

        let trigger = if self.icon_only {
            IconButton::new(self.key.clone(), self.label, Glyph::Share)
                .size(self.size)
                .variant(self.variant)
                .on_press(move |s, a| press(s, a))
                .build(cx)
        } else {
            Button::new(self.key.clone(), self.label)
                .icon(Glyph::Share)
                .size(self.size)
                .variant(self.variant)
                .on_press(move |s, a| press(s, a))
                .build(cx)
        };
        if sheet {
            return trigger;
        }
        let trigger = trigger.has_popup(Popup::Menu).expanded(self.open);
        let mut wrap = row().key(format!("{key}:wrap")).child(trigger);
        if !self.open {
            return wrap;
        }

        let mut items = Vec::new();
        if let Some((label, copied)) = self.copy {
            let (url, told) = (self.url.clone(), told.clone());
            items.push(
                MenuOption::new(label)
                    .icon(Glyph::Link)
                    .on_press(move |s, a| {
                        a.copy(url.clone());
                        if let Some(words) = &copied {
                            a.announce(words.clone(), Live::Polite);
                        }
                        told(s, a, ShareVia::Copy);
                    }),
            );
            if !self.targets.is_empty() {
                items.push(MenuOption::separator());
            }
        }
        for (i, target) in self.targets.into_iter().enumerate() {
            let address = share_intent(&target.template, &self.url, &self.title);
            let told = told.clone();
            items.push(
                MenuOption::new(target.label)
                    .icon(target.icon)
                    .on_press(move |s, a| {
                        a.open_url(address.clone());
                        told(s, a, ShareVia::Target(i));
                    }),
            );
        }
        let on_open = self.on_open;
        let close: Action<S> = Rc::new(move |s, a| {
            if let Some(f) = &on_open {
                f(s, a, false);
            }
        });
        wrap = wrap.child(dropdown_menu(
            cx,
            &format!("{key}:menu"),
            &format!("{key}:wrap"),
            items,
            close,
        ));
        wrap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_brand_mark_parses() {
        for b in Brand::ALL {
            assert_eq!(b.icon().view_size(), (24.0, 24.0), "{b:?}");
        }
    }

    #[test]
    fn intents_encode_what_they_carry() {
        assert_eq!(encode_uri_component("a b&c/é"), "a%20b%26c%2F%C3%A9");
        assert_eq!(
            share_intent(
                Brand::X.share_template().unwrap(),
                "https://weft.dev/?a=1",
                "Hi & bye"
            ),
            "https://x.com/intent/post?text=Hi%20%26%20bye&url=https%3A%2F%2Fweft.dev%2F%3Fa%3D1"
        );
        assert_eq!(
            share_intent("{text}", "https://w.dev", ""),
            "https%3A%2F%2Fw.dev"
        );
        assert!(Brand::GitHub.share_template().is_none());
    }
}
