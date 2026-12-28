//! Social: ReactionBar, ShareButton and SocialLinks.

use weft::{Align, Cx, El, col, row};
use weft_kit::{
    Brand, ButtonSize, ButtonVariant, ReactionBar, ShareButton, ShareTarget, ShareVia, SocialLink,
    SocialLinks,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, readout};

pub fn reaction_bar(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let total: u32 = m.reactions.iter().map(|r| r.count).sum();
    DocPage::of("reaction-bar")
        .example(
            Example::new(
                "reaction-bar-toggle",
                "Toggle counts",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        ReactionBar::new("reaction-bar-post", m.reactions.iter().cloned())
                            .on_toggle(|s: &mut App, _, id| {
                                if let Some(r) = st(s).reactions.iter_mut().find(|r| r.id == id) {
                                    r.reacted = !r.reacted;
                                    if r.reacted {
                                        r.count += 1;
                                    } else {
                                        r.count = r.count.saturating_sub(1);
                                    }
                                }
                            })
                            .build(cx),
                    )
                    .child(readout(
                        cx,
                        "reaction-bar-total",
                        format!("{total} reactions"),
                    )),
            )
            .description("Each chip shows its count; the ones you reacted with are lit.")
            .code(
                r#"ReactionBar::new("reactions", [
    ReactionItem::new("like", "Like", Builtin::ThumbsUp, 12, true),
    ReactionItem::new("love", "Love", Builtin::Heart, 4, false),
])
.on_toggle(|s: &mut App, _, id| s.toggle(&id))
.build(cx)"#,
            )
            .note("The app keeps the counts: on_toggle hands it the id of the chip pressed."),
        )
        .build(s, cx)
}

/// The share button's targets, in its menu's order.
const TARGETS: [&str; 4] = ["X", "LinkedIn", "Bluesky", "email"];

const URL: &str = "https://weft.dev/blog/kit-gallery";

pub fn share_button(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let targets = || {
        [Brand::X, Brand::LinkedIn, Brand::Bluesky]
            .into_iter()
            .filter_map(|b| ShareTarget::brand(b, format!("Share on {b:?}")))
            .chain([ShareTarget::email("Send by email")])
    };
    let said = |s: &mut App, via| {
        let m = st(s);
        m.share_last = match via {
            ShareVia::Sheet => "Shared with the system sheet".into(),
            ShareVia::Copy => {
                m.share_copied = Some(URL.into());
                "Copied the link".into()
            }
            ShareVia::Target(i) => format!("Shared to {}", TARGETS[i]),
        };
    };
    let icon_only = |key: &'static str, variant, size| {
        ShareButton::new(key, "Share", URL)
            .icon_only(true)
            .variant(variant)
            .size(size)
            .system_sheet(false)
            .open(m.share_icon == Some(key))
            .on_open(move |s: &mut App, _, open| st(s).share_icon = open.then_some(key))
            .copy_link("Copy link", m.share_copied.clone())
            .targets(targets())
            .on_share(move |s: &mut App, _, via| said(s, via))
            .build(cx)
    };
    DocPage::of("share-button")
        .example(
            Example::new(
                "share-button-menu",
                "Menu of targets",
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(
                        ShareButton::new("share-button-main", "Share", URL)
                            .title("The new kit gallery")
                            .system_sheet(false)
                            .open(m.share_open)
                            .on_open(|s: &mut App, _, open| st(s).share_open = open)
                            .copy_link("Copy link", m.share_copied.clone())
                            .targets(targets())
                            .on_share(move |s: &mut App, _, via| said(s, via))
                            .build(cx),
                    )
                    .child(readout(cx, "share-button-last", &m.share_last)),
            )
            .description("A press opens a menu: copy the link, then one share page per target.")
            .code(
                r#"ShareButton::new("share", "Share", URL)
    .title("The new kit gallery")
    .open(s.share_open)
    .on_open(|s: &mut App, _, open| s.share_open = open)
    .copy_link("Copy link", s.copied.clone())
    .targets([Brand::X, Brand::LinkedIn].into_iter()
        .filter_map(|b| ShareTarget::brand(b, format!("Share on {b:?}"))))
    .on_share(|s: &mut App, _, via| s.last = via)
    .build(cx)"#,
            )
            .note("With system_sheet(true) (a phone's default) a press shows the system's share sheet instead."),
        )
        .example(
            Example::new(
                "share-button-icon",
                "Icon only",
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(icon_only(
                        "share-button-icon-ghost",
                        ButtonVariant::Ghost,
                        ButtonSize::Small,
                    ))
                    .child(icon_only(
                        "share-button-icon-outline",
                        ButtonVariant::Outline,
                        ButtonSize::Small,
                    )),
            )
            .code(
                r#"ShareButton::new("share", "Share", URL)
    .icon_only(true)
    .variant(ButtonVariant::Ghost)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn profiles() -> [SocialLink; 4] {
    [
        SocialLink::new("GitHub", Brand::GitHub.icon(), "https://github.com/weft"),
        SocialLink::new("X", Brand::X.icon(), "https://x.com/weft"),
        SocialLink::new(
            "Bluesky",
            Brand::Bluesky.icon(),
            "https://bsky.app/profile/weft.dev",
        ),
        SocialLink::new(
            "YouTube",
            Brand::YouTube.icon(),
            "https://youtube.com/@weft",
        ),
    ]
}

pub fn social_links(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("social-links")
        .example(
            Example::new(
                "social-links-row",
                "Profiles",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        SocialLinks::new("social-links-main", "Follow us", profiles())
                            .on_open(|s: &mut App, _, url| st(s).social_last = format!("Opened {url}"))
                            .build(cx),
                    )
                    .child(readout(cx, "social-links-last", &m.social_last)),
            )
            .description("One icon button per profile; a press opens its address.")
            .code(
                r#"SocialLinks::new("social", "Follow us", [
    SocialLink::new("GitHub", Brand::GitHub.icon(), "https://github.com/weft"),
    SocialLink::new("X", Brand::X.icon(), "https://x.com/weft"),
])
.on_open(|s: &mut App, _, url| s.opened = url)
.build(cx)"#,
            )
            .note("Without on_open each link opens with Act::open_url. The marks are simple-icons, CC0."),
        )
        .example(
            Example::new(
                "social-links-variants",
                "Sizes and variants",
                col()
                    .gap(t.spacing.s3)
                    .child(
                        SocialLinks::new("social-links-small", "Follow us", profiles())
                            .size(ButtonSize::Small)
                            .build(cx),
                    )
                    .child(
                        SocialLinks::new("social-links-outline", "Follow us", profiles())
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Large)
                            .build(cx),
                    ),
            )
            .code(
                r#"SocialLinks::new("social", "Follow us", links)
    .variant(ButtonVariant::Outline)
    .size(ButtonSize::Large)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
