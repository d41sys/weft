//! The application and the system around its windows: notifications that answer, a secret in the
//! credential store, how the app starts and ends, the Dock menu and the window's chrome.

use weft::{Align, Cx, DEFAULT_INSET, Notification, Role, col, row, text, text_field};

use super::parts::{Kind, View, button, caption, samples, section, section_w, switch};
use crate::App;

pub fn notifications(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    section(
        t,
        "Notifications",
        col()
            .gap(t.spacing.s3)
            .child(
                samples(cx)
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(button(
                        cx,
                        "notify",
                        "Post one",
                        Kind::Primary,
                        false,
                        |_, a| {
                            a.notify_with(
                                Notification::new("gallery-mail", "New mail", "From Ada: lunch?")
                                    .payload("thread=7")
                                    .button("snooze", "Snooze")
                                    .reply("Send", "Answer"),
                            );
                        },
                    ))
                    .child(button(
                        cx,
                        "ask-permission",
                        "Ask to allow",
                        Kind::Secondary,
                        false,
                        |_, a| a.request_notification_permission(),
                    ))
                    .child(button(
                        cx,
                        "badge",
                        "Badge 3",
                        Kind::Quiet,
                        false,
                        |_, a| a.set_badge("3"),
                    )),
            )
            .child(
                text(s.engine.inbox.clone())
                    .key("inbox")
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_body),
            )
            .child(
                text(format!("Allowed: {}", s.engine.permission))
                    .key("permission")
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_muted),
            )
            .child(caption(
                t,
                "A click, a button or an answer typed into the notification comes back as an \
                 event with the id and the payload. A person who refused still sees the badge.",
            )),
    )
}

pub fn secrets(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    section(
        t,
        "Secrets",
        col()
            .gap(t.spacing.s3)
            .child(super::parts::input(
                t,
                text_field("secret")
                    .w(260.0)
                    .masked(true)
                    .placeholder("A secret to keep")
                    .value(&s.engine.secret_field)
                    .on_change(|s: &mut App, _, v| s.engine.secret_field = v.to_string()),
            ))
            .child(
                samples(cx)
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(button(
                        cx,
                        "secret-keep",
                        "Keep",
                        Kind::Primary,
                        s.engine.secret_field.is_empty(),
                        |s, a| {
                            a.credential_set(
                                "keep",
                                "weft-gallery",
                                "demo",
                                s.engine.secret_field.clone(),
                            );
                            // The field is emptied and its text overwritten: the secret is held
                            // only for the call.
                            weft::credentials::wipe_string(&mut s.engine.secret_field);
                        },
                    ))
                    .child(button(
                        cx,
                        "secret-read",
                        "Read back",
                        Kind::Secondary,
                        false,
                        |_, a| a.credential_get("read", "weft-gallery", "demo"),
                    ))
                    .child(button(
                        cx,
                        "secret-forget",
                        "Forget",
                        Kind::Quiet,
                        false,
                        |_, a| a.credential_delete("forget", "weft-gallery", "demo"),
                    )),
            )
            .child(
                text(s.engine.secret_note.clone())
                    .key("secret-note")
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_body),
            )
            .child(caption(
                t,
                "The system's own store, the keychain or the Secret Service, called off the main \
                 thread. The answer says if the store is locked or the person refused.",
            )),
    )
}

pub fn lifecycle(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    section(
        t,
        "Starting and ending",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(switch(
                        cx,
                        "unsaved",
                        "Unsaved work",
                        s.engine.unsaved,
                        |s, _| s.engine.unsaved = !s.engine.unsaved,
                    ))
                    .child(
                        text("Unsaved work")
                            .font_size(t.text.sm.size)
                            .color(t.colors.text_body),
                    ),
            )
            .child(caption(
                t,
                "With unsaved work the window keeps itself open when it is closed, and the app \
                 does not quit when the person quits it; a logout or a shutdown is not asked.",
            ))
            .child(
                text(s.engine.lifecycle_note.clone())
                    .key("lifecycle-note")
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_body),
            )
            .child(
                text(if s.engine.opened.is_empty() {
                    "Nothing opened with the app yet".to_string()
                } else {
                    format!("Opened with the app: {}", s.engine.opened.join(", "))
                })
                .key("opened")
                .font_size(t.text.sm.size)
                .color(t.colors.text_body),
            )
            .child(
                text(s.engine.power_note.clone())
                    .key("power-note")
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_muted),
            )
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(switch(
                        cx,
                        "login",
                        "Launch at login",
                        s.engine.login,
                        |s, a| {
                            s.engine.login = !s.engine.login;
                            a.set_launch_at_login(s.engine.login);
                        },
                    ))
                    .child(
                        text("Launch at login")
                            .font_size(t.text.sm.size)
                            .color(t.colors.text_body),
                    ),
            )
            .child(
                text(s.engine.dock_note.clone())
                    .key("dock-note")
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_muted),
            ),
    )
}

pub fn chrome(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let open = s.engine.chrome.is_open();
    section(
        t,
        "Window chrome",
        col()
            .gap(t.spacing.s3)
            .child(
                super::chrome::frame(
                    cx,
                    &s.engine.chrome_preview,
                    |s: &mut App| &mut s.engine.chrome_preview,
                    DEFAULT_INSET,
                    true,
                    (section_w(cx, 560.0), 170.0),
                )
                .key("chrome-preview")
                .role(Role::Group)
                .label("A window whose content runs under the title bar")
                .radius(t.radii.medium)
                .border(1.0, t.colors.line)
                .clip(),
            )
            .child(
                samples(cx)
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(button(
                        cx,
                        "open-chrome",
                        if open { "Close it" } else { "Open the window" },
                        Kind::Secondary,
                        false,
                        |s, a| {
                            if s.engine.chrome.is_open() {
                                a.close_window(s.engine.chrome.id());
                            } else {
                                a.open_window(&s.engine.chrome);
                            }
                        },
                    ))
                    .child(
                        text(format!(
                            "Window: {}{}",
                            if cx.window().fullscreen {
                                "full screen"
                            } else if cx.window().zoomed {
                                "zoomed"
                            } else {
                                "normal"
                            },
                            match &cx.window().display {
                                Some(d) => format!(" on {d}"),
                                None => String::new(),
                            }
                        ))
                        .key("window-state")
                        .font_size(t.text.sm.size)
                        .color(t.colors.text_muted),
                    ),
            )
            .child(caption(
                t,
                "The real window (the button) puts the sidebar over the system's material, \
                 leaves room for the traffic lights, moves by its title bar, remembers where it \
                 was and keeps a least size. The picture draws the buttons where the system \
                 would.",
            )),
    )
}
