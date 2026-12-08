//! Identity: a person or a thing, several of them, and who someone is at a glance.

use weft::{Align, Builtin, Cx, El, col};
use weft_kit::{
    Avatar, AvatarGroup, Button, ButtonSize, ButtonVariant, MenuOption, Presence, Tone, User,
    UserSize,
};

use super::{TONES, readout, specimens, st, st_mut};
use crate::App;
use crate::doc::{DocPage, Example};

const TEAM: [(&str, &str); 8] = [
    ("Ada Lovelace", "AL"),
    ("Grace Hopper", "GH"),
    ("Alan Turing", "AT"),
    ("Katherine Johnson", "KJ"),
    ("Edsger Dijkstra", "ED"),
    ("Barbara Liskov", "BL"),
    ("Donald Knuth", "DK"),
    ("Frances Allen", "FA"),
];

// ---------------------------------------------------------------------------------------------
// Avatar

pub fn avatar(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("avatar")
        .once_ui("components/avatar")
        .example(
            Example::new(
                "avatar-sizes",
                "Sizes",
                specimens(cx).children([24.0, 32.0, 40.0, 56.0, 72.0].into_iter().map(|px| {
                    Avatar::new("Ada Lovelace", "AL")
                        .key(format!("avatar-size-{px}"))
                        .size(px)
                        .build(cx)
                })),
            )
            .description("Initials on a tint the name picks: the same name has the same colour in light and dark.")
            .code(r#"Avatar::new("Ada Lovelace", "AL").size(40.0).build(cx)"#)
            .note("The name is what tools hear; the initials are only drawn."),
        )
        .example(
            Example::new(
                "avatar-names",
                "Tints from names",
                specimens(cx).children(
                    TEAM.iter()
                        .map(|(name, ini)| Avatar::new(*name, *ini).size(40.0).build(cx)),
                ),
            )
            .code(r#"Avatar::new("Grace Hopper", "GH").build(cx)"#),
        )
        .example(
            Example::new(
                "avatar-tones",
                "Tones",
                specimens(cx).children(TONES.into_iter().map(|(tone, name)| {
                    Avatar::new(name, &name[..1]).size(40.0).tone(tone).build(cx)
                })),
            )
            .description("tone sets the tint instead of the name.")
            .code(r#"Avatar::new("Support", "S").tone(Tone::Accent).build(cx)"#),
        )
        .example(
            Example::new(
                "avatar-status",
                "Status",
                specimens(cx)
                    .child(
                        Avatar::new("Ada Lovelace", "AL")
                            .size(48.0)
                            .status(Tone::Success, "Online")
                            .build(cx),
                    )
                    .child(
                        Avatar::new("Grace Hopper", "GH")
                            .size(48.0)
                            .status(Tone::Warning, "Away")
                            .build(cx),
                    )
                    .child(
                        Avatar::new("Alan Turing", "AT")
                            .size(48.0)
                            .status(Tone::Danger, "Do not disturb")
                            .status_bar(true)
                            .build(cx),
                    )
                    .child(
                        Avatar::new("Katherine Johnson", "KJ")
                            .size(48.0)
                            .status(Tone::Neutral, "Offline")
                            .build(cx),
                    ),
            )
            .description("A dot at the corner; its name is said after the person's.")
            .code(
                r#"Avatar::new("Alan Turing", "AT")
    .status(Tone::Danger, "Do not disturb")
    .status_bar(true)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// AvatarGroup

pub fn avatar_group(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    DocPage::of("avatar-group")
        .once_ui("components/avatarGroup")
        .example(
            Example::new(
                "avatar-group-basic",
                "Basic",
                AvatarGroup::new(TEAM.iter().take(4).copied()).build(cx),
            )
            .description("Overlapping avatars, each cut out of the one under it by a ring of the surface.")
            .code(
                r#"AvatarGroup::new([("Ada Lovelace", "AL"), ("Grace Hopper", "GH"), ...]).build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "avatar-group-overflow",
                "Overflow and sizes",
                col()
                    .gap(t.spacing.s3)
                    .child(
                        AvatarGroup::new(TEAM.iter().copied())
                            .max_visible(4)
                            .size(24.0)
                            .build(cx),
                    )
                    .child(AvatarGroup::new(TEAM.iter().copied()).max_visible(4).build(cx))
                    .child(
                        AvatarGroup::new(TEAM.iter().copied())
                            .max_visible(5)
                            .size(48.0)
                            .build(cx),
                    ),
            )
            .description("max_visible shows that many, then a +N for the rest.")
            .code(r#"AvatarGroup::new(team).max_visible(4).size(48.0).build(cx)"#),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// User

pub fn user(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let sizes = [
        (UserSize::Small, "Small"),
        (UserSize::Medium, "Medium"),
        (UserSize::Large, "Large"),
    ];
    let presences = [
        (Presence::Available, "Ada Lovelace", "Available"),
        (Presence::Busy, "Grace Hopper", "Busy"),
        (Presence::Away, "Alan Turing", "Away"),
        (
            Presence::DoNotDisturb,
            "Katherine Johnson",
            "Do not disturb",
        ),
        (Presence::Offline, "Edsger Dijkstra", "Offline"),
    ];
    let pick = |words: &'static str| {
        move |s: &mut App, _: &mut weft::Act| {
            let d = st_mut(s);
            d.user_menu = false;
            d.user_note = words.into();
        }
    };
    let account = User::new("Ada Lovelace")
        .key("user-account")
        .secondary("ada@weft.dev")
        .presence(Presence::Available)
        .menu(vec![
            MenuOption::new("Profile")
                .icon(Builtin::User)
                .on_press(pick("Profile")),
            MenuOption::new("Settings")
                .icon(Builtin::Settings)
                .on_press(pick("Settings")),
            MenuOption::separator(),
            MenuOption::new("Sign out")
                .icon(Builtin::LogOut)
                .danger(true)
                .on_press(pick("Signed out")),
        ])
        .open(d.user_menu)
        .on_open(|s: &mut App, open| st_mut(s).user_menu = open)
        .build(cx);
    DocPage::of("user")
        .once_ui("components/user")
        .example(
            Example::new(
                "user-menu",
                "Account menu",
                col()
                    .align(Align::Start)
                    .gap(t.spacing.s3)
                    .child(account)
                    .child(readout(cx, "user-note", &d.user_note, "Nothing picked yet")),
            )
            .description("With a menu the whole row is a button that opens it.")
            .code(
                r#"User::new("Ada Lovelace")
    .key("account")
    .secondary("ada@weft.dev")
    .menu(vec![
        MenuOption::new("Profile").icon(Builtin::User).on_press(...),
        MenuOption::separator(),
        MenuOption::new("Sign out").danger(true).on_press(...),
    ])
    .open(s.open)
    .on_open(|s: &mut App, open| s.open = open)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "user-sizes",
                "Sizes",
                col().gap(t.spacing.s3).children(sizes.into_iter().map(|(size, name)| {
                    User::new("Ada Lovelace")
                        .secondary(name)
                        .size(size)
                        .build(cx)
                })),
            )
            .description("An avatar, the name and a line under it, as one unit.")
            .code(
                r#"User::new("Ada Lovelace")
    .secondary("Analyst")
    .size(UserSize::Large)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "user-presence",
                "Presence",
                col().gap(t.spacing.s3).children(presences.into_iter().map(
                    |(presence, name, words)| {
                        User::new(name).secondary(words).presence(presence).build(cx)
                    },
                )),
            )
            .description("A badge on the avatar says whether they are there.")
            .code(r#"User::new("Grace Hopper").presence(Presence::Busy).build(cx)"#),
        )
        .example(
            Example::new(
                "user-tag",
                "Tag, trailing and loading",
                col()
                    .gap(t.spacing.s3)
                    .child(
                        User::new("Grace Hopper")
                            .secondary("grace@weft.dev")
                            .tag("Owner", Tone::Accent)
                            .trailing(
                                Button::new("user-tag-message", "Message")
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Small)
                                    .build(cx),
                            )
                            .build(cx)
                            .w_full(),
                    )
                    .child(User::new("Loading").secondary("…").loading(true).build(cx)),
            )
            .description("tag sits beside the name; trailing goes at the end of the row; loading shows placeholders.")
            .code(
                r#"User::new("Grace Hopper")
    .tag("Owner", Tone::Accent)
    .trailing(Button::new("message", "Message").build(cx))
    .build(cx);
User::new("Loading").loading(true).build(cx)"#,
            ),
        )
        .build(s, cx)
}
