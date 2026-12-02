//! The steps of a script that stand for the system around the window: notifications, links and
//! files handed to the application, secrets, the media the window plays and records (a clip, the
//! microphone's permission and level), the person closing the window or quitting, sleep and
//! wake, the title bar and the window's state. The runtime of a script has no system, so it keeps
//! what an app would send to it and plays what the system would say.

use std::path::PathBuf;

use super::Words;
use crate::media::MicrophonePermission;
use crate::shell::{
    NotificationPermission, NotificationResponse, OpenTarget, Power, QuitReason, WindowRequest,
};
use crate::{AppRequest, Runtime};
use weft_base::Point;

/// What a window's state is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Zoomed,
    FullScreen,
    Minimised,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    ExpectNotification {
        id: String,
        title: Option<String>,
    },
    ExpectNoNotification(String),
    ClickNotification(String),
    NotificationButton(String, String),
    NotificationReply(String, String),
    NotificationDismiss(String),
    NotificationPermission(NotificationPermission),
    ExpectBadge(Option<String>),
    CredentialSet {
        service: String,
        account: String,
        secret: String,
    },
    CredentialGet {
        service: String,
        account: String,
    },
    CredentialDelete {
        service: String,
        account: String,
    },
    CredentialLock(bool),
    ExpectCredential {
        service: String,
        account: String,
        want: Option<String>,
    },
    LaunchUrl(String),
    LaunchFile(String),
    CloseWindow,
    ExpectWindowOpen(bool),
    Quit(QuitReason),
    ExpectQuit(bool),
    Power(Power),
    Window(WindowRequest),
    ExpectMode(Mode, bool),
    TitlebarDrag(f32, f32),
    TitlebarDoubleClick(f32, f32),
    ExpectTitlebar(f32, f32, bool),
    ExpectInset {
        leading: f32,
        height: f32,
    },
    Insets(weft_platform::Insets),
    Keyboard(f32),
    Back(Option<bool>),
    Forward(Option<bool>),
    Dock(Vec<String>),
    ExpectDock(Vec<String>, bool),
    LaunchAtLogin(bool),
    ExpectLaunchAtLogin(bool),
    MediaClip {
        seconds: f64,
        size: (u32, u32),
        fps: f64,
        captions: bool,
    },
    MediaPermission(MicrophonePermission),
    MediaAnswer(MicrophonePermission),
    MediaLevel(f32),
    ExpectMedia(String, bool),
}

fn on_off(w: &mut Words, name: &str) -> Result<bool, String> {
    match w.word("`on` or `off`")? {
        "on" | "yes" | "true" => Ok(true),
        "off" | "no" | "false" => Ok(false),
        other => Err(format!("`{name}` wants `on` or `off`, got `{other}`")),
    }
}

fn path(text: &str) -> Vec<String> {
    text.split('/').map(|t| t.trim().to_string()).collect()
}

/// The step the command is, when it is one of these; `None` for any other command.
pub(super) fn parse(name: &str, w: &mut Words) -> Option<Result<Step, String>> {
    parse_step(name, w).transpose()
}

fn parse_step(name: &str, w: &mut Words) -> Result<Option<Step>, String> {
    let step = match name {
        "expect-notification" => {
            let id = w.text("a notification id")?;
            let title = if w.rest.trim().is_empty() {
                None
            } else {
                Some(w.text("the title")?)
            };
            w.end()?;
            Step::ExpectNotification { id, title }
        }
        "expect-no-notification" => {
            let id = w.text("a notification id")?;
            w.end()?;
            Step::ExpectNoNotification(id)
        }
        "click-notification" => {
            let id = w.text("a notification id")?;
            w.end()?;
            Step::ClickNotification(id)
        }
        "notification-button" => {
            let id = w.word("a notification id")?.to_string();
            let button = w.text("a button id")?;
            w.end()?;
            Step::NotificationButton(id, button)
        }
        "notification-reply" => {
            let id = w.word("a notification id")?.to_string();
            let text = w.text("the answer")?;
            w.end()?;
            Step::NotificationReply(id, text)
        }
        "notification-dismiss" => {
            let id = w.text("a notification id")?;
            w.end()?;
            Step::NotificationDismiss(id)
        }
        "notification-permission" => {
            let p = match w.word("`granted`, `denied` or `undetermined`")? {
                "granted" => NotificationPermission::Granted,
                "denied" => NotificationPermission::Denied,
                "undetermined" => NotificationPermission::Undetermined,
                "unsupported" => NotificationPermission::Unsupported,
                other => {
                    return Err(format!(
                        "`notification-permission` wants `granted`, `denied`, `undetermined` or `unsupported`, got `{other}`"
                    ));
                }
            };
            w.end()?;
            Step::NotificationPermission(p)
        }
        "media-clip" => {
            let seconds = f64::from(w.num("a length in seconds")?);
            let shape = w.word("a size such as `192x108`")?;
            let size = shape
                .split_once('x')
                .and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)))
                .filter(|(a, b)| *a > 0 && *b > 0)
                .ok_or_else(|| {
                    format!("`media-clip` wants a size such as `192x108`, got `{shape}`")
                })?;
            let fps = f64::from(w.num("frames per second")?);
            let captions = match w.next() {
                None => false,
                Some("captions") => true,
                Some(other) => {
                    return Err(format!(
                        "`media-clip` ends with `captions` or nothing, got `{other}`"
                    ));
                }
            };
            if seconds <= 0.0 || fps <= 0.0 {
                return Err("`media-clip` wants a length and a rate above zero".to_string());
            }
            w.end()?;
            Step::MediaClip {
                seconds,
                size,
                fps,
                captions,
            }
        }
        "media-permission" | "media-answer" => {
            let p = match w.word("`granted`, `denied`, `undetermined` or `unsupported`")? {
                "granted" => MicrophonePermission::Granted,
                "denied" => MicrophonePermission::Denied,
                "undetermined" => MicrophonePermission::Undetermined,
                "unsupported" => MicrophonePermission::Unsupported,
                other => {
                    return Err(format!(
                        "`{name}` wants `granted`, `denied`, `undetermined` or `unsupported`, got `{other}`"
                    ));
                }
            };
            w.end()?;
            if name == "media-permission" {
                Step::MediaPermission(p)
            } else {
                Step::MediaAnswer(p)
            }
        }
        "media-level" => {
            let level = w.num("a level from 0 to 1")?;
            w.end()?;
            Step::MediaLevel(level.clamp(0.0, 1.0))
        }
        "expect-media" | "expect-no-media" => {
            let call = w.text("what the player was asked, as `video-play`")?;
            w.end()?;
            Step::ExpectMedia(call, name == "expect-media")
        }
        "expect-badge" => {
            let label = w.text("a label or `none`")?;
            w.end()?;
            Step::ExpectBadge((label != "none").then_some(label))
        }
        "credential-set" => {
            let service = w.word("a service")?.to_string();
            let account = w.word("an account")?.to_string();
            let secret = w.text("the secret")?;
            w.end()?;
            Step::CredentialSet {
                service,
                account,
                secret,
            }
        }
        "credential-get" | "credential-delete" => {
            let service = w.word("a service")?.to_string();
            let account = w.word("an account")?.to_string();
            w.end()?;
            if name == "credential-get" {
                Step::CredentialGet { service, account }
            } else {
                Step::CredentialDelete { service, account }
            }
        }
        "credential-lock" => {
            let on = on_off(w, name)?;
            w.end()?;
            Step::CredentialLock(on)
        }
        "expect-credential" => {
            let service = w.word("a service")?.to_string();
            let account = w.word("an account")?.to_string();
            let want = w.text("the secret or `missing`")?;
            w.end()?;
            Step::ExpectCredential {
                service,
                account,
                want: (want != "missing").then_some(want),
            }
        }
        "launch-url" => {
            let url = w.word("a link")?.to_string();
            w.end()?;
            Step::LaunchUrl(url)
        }
        "launch-file" => {
            let file = w.text("a file")?;
            w.end()?;
            Step::LaunchFile(file)
        }
        "close-window" => {
            w.end()?;
            Step::CloseWindow
        }
        "expect-window" => {
            let open = match w.word("`open` or `closed`")? {
                "open" => true,
                "closed" => false,
                other => {
                    return Err(format!(
                        "`expect-window` wants `open` or `closed`, got `{other}`"
                    ));
                }
            };
            w.end()?;
            Step::ExpectWindowOpen(open)
        }
        "quit" => {
            let reason = match w.word("`user`, `logout`, `shutdown` or `restart`")? {
                "user" => QuitReason::User,
                "logout" => QuitReason::Logout,
                "shutdown" => QuitReason::Shutdown,
                "restart" => QuitReason::Restart,
                other => {
                    return Err(format!(
                        "`quit` wants `user`, `logout`, `shutdown` or `restart`, got `{other}`"
                    ));
                }
            };
            w.end()?;
            Step::Quit(reason)
        }
        "expect-quit" => {
            let yes = match w.word("`yes` or `no`")? {
                "yes" => true,
                "no" => false,
                other => return Err(format!("`expect-quit` wants `yes` or `no`, got `{other}`")),
            };
            w.end()?;
            Step::ExpectQuit(yes)
        }
        "power" => {
            let p = match w.word("`sleep` or `wake`")? {
                "sleep" => Power::Sleep,
                "wake" => Power::Wake,
                other => return Err(format!("`power` wants `sleep` or `wake`, got `{other}`")),
            };
            w.end()?;
            Step::Power(p)
        }
        "window-minimise" | "window-zoom" | "window-center" => {
            w.end()?;
            Step::Window(match name {
                "window-minimise" => WindowRequest::Minimise,
                "window-zoom" => WindowRequest::ToggleZoom,
                _ => WindowRequest::Center,
            })
        }
        "window-full-screen" => {
            let on = on_off(w, name)?;
            w.end()?;
            Step::Window(WindowRequest::FullScreen(on))
        }
        "expect-mode" => {
            let mode = match w.word("`zoomed`, `full-screen` or `minimised`")? {
                "zoomed" => Mode::Zoomed,
                "full-screen" => Mode::FullScreen,
                "minimised" => Mode::Minimised,
                other => {
                    return Err(format!(
                        "`expect-mode` wants `zoomed`, `full-screen` or `minimised`, got `{other}`"
                    ));
                }
            };
            let on = on_off(w, name)?;
            w.end()?;
            Step::ExpectMode(mode, on)
        }
        "titlebar-drag" | "titlebar-double-click" => {
            let (x, y) = (w.num("x")?, w.num("y")?);
            w.end()?;
            if name == "titlebar-drag" {
                Step::TitlebarDrag(x, y)
            } else {
                Step::TitlebarDoubleClick(x, y)
            }
        }
        "expect-titlebar" => {
            let (x, y) = (w.num("x")?, w.num("y")?);
            let yes = match w.word("`yes` or `no`")? {
                "yes" => true,
                "no" => false,
                other => {
                    return Err(format!(
                        "`expect-titlebar` wants `yes` or `no`, got `{other}`"
                    ));
                }
            };
            w.end()?;
            Step::ExpectTitlebar(x, y, yes)
        }
        "expect-inset" => {
            let (leading, height) = (w.num("the leading inset")?, w.num("the height")?);
            w.end()?;
            Step::ExpectInset { leading, height }
        }
        "insets" => {
            let top = w.num("the top inset")?;
            let left = w.num("the left inset")?;
            let bottom = w.num("the bottom inset")?;
            let right = w.num("the right inset")?;
            w.end()?;
            Step::Insets(weft_platform::Insets::new(top, left, bottom, right))
        }
        "keyboard" => {
            let height = w.num("the keyboard's height")?;
            w.end()?;
            Step::Keyboard(height)
        }
        "back" => {
            let taken = match w.next() {
                None => None,
                Some("handled") => Some(true),
                Some("unhandled") => Some(false),
                Some(other) => {
                    return Err(format!(
                        "`back` wants `handled` or `unhandled`, got `{other}`"
                    ));
                }
            };
            w.end()?;
            Step::Back(taken)
        }
        "forward" => {
            let taken = match w.next() {
                None => None,
                Some("handled") => Some(true),
                Some("unhandled") => Some(false),
                Some(other) => {
                    return Err(format!(
                        "`forward` wants `handled` or `unhandled`, got `{other}`"
                    ));
                }
            };
            w.end()?;
            Step::Forward(taken)
        }
        "dock" => {
            let p = w.text("a menu path")?;
            w.end()?;
            Step::Dock(path(&p))
        }
        "expect-dock" => {
            let p = w.text("a menu path")?;
            let present = match w.word("`present` or `missing`")? {
                "present" => true,
                "missing" => false,
                other => {
                    return Err(format!(
                        "`expect-dock` wants `present` or `missing`, got `{other}`"
                    ));
                }
            };
            w.end()?;
            Step::ExpectDock(path(&p), present)
        }
        "launch-at-login" => {
            let on = on_off(w, name)?;
            w.end()?;
            Step::LaunchAtLogin(on)
        }
        "expect-launch-at-login" => {
            let on = on_off(w, name)?;
            w.end()?;
            Step::ExpectLaunchAtLogin(on)
        }
        _ => return Ok(None),
    };
    Ok(Some(step))
}

fn want(ok: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what()) }
}

/// Plays a step on the runtime. What the system would answer is delivered before it returns.
pub(super) fn run<S: 'static>(rt: &mut Runtime<S>, step: &Step) -> Result<(), String> {
    match step {
        Step::ExpectNotification { id, title } => {
            let shown = rt.posted_notifications().iter().find(|n| n.id == *id);
            let n = shown.ok_or_else(|| format!("no notification `{id}` is shown"))?;
            if let Some(title) = title {
                want(n.title == *title, || {
                    format!("notification `{id}` says {:?}, not {title:?}", n.title)
                })?;
            }
        }
        Step::ExpectNoNotification(id) => {
            want(
                !rt.posted_notifications().iter().any(|n| n.id == *id),
                || format!("notification `{id}` is shown"),
            )?;
        }
        Step::ClickNotification(id) => {
            want(rt.click_notification(id), || {
                format!("no notification `{id}` is shown")
            })?;
        }
        Step::NotificationButton(id, button) => {
            want(
                rt.respond_notification(id, NotificationResponse::Button(button.clone())),
                || format!("no notification `{id}` is shown"),
            )?;
        }
        Step::NotificationReply(id, text) => {
            want(
                rt.respond_notification(id, NotificationResponse::Reply(text.clone())),
                || format!("no notification `{id}` is shown"),
            )?;
        }
        Step::NotificationDismiss(id) => {
            want(
                rt.respond_notification(id, NotificationResponse::Dismiss),
                || format!("no notification `{id}` is shown"),
            )?;
        }
        Step::NotificationPermission(p) => rt.set_notification_permission(*p),
        Step::ExpectBadge(label) => {
            let last = rt.app_requests().iter().rev().find_map(|r| match r {
                AppRequest::Badge(b) => Some(b.clone()),
                _ => None,
            });
            want(last.as_ref() == Some(label), || {
                format!("the badge is {:?}, not {label:?}", last.flatten())
            })?;
        }
        Step::CredentialSet {
            service,
            account,
            secret,
        } => {
            let (service, account, secret) = (service.clone(), account.clone(), secret.clone());
            rt.update(move |_, a| a.credential_set("script", service, account, secret));
        }
        Step::CredentialGet { service, account } => {
            let (service, account) = (service.clone(), account.clone());
            rt.update(move |_, a| a.credential_get("script", service, account));
        }
        Step::CredentialDelete { service, account } => {
            let (service, account) = (service.clone(), account.clone());
            rt.update(move |_, a| a.credential_delete("script", service, account));
        }
        Step::CredentialLock(on) => rt.lock_credentials(*on),
        Step::ExpectCredential {
            service,
            account,
            want: expected,
        } => {
            let held = rt.stored_credential(service, account);
            want(held == expected.as_deref(), || {
                format!(
                    "the store holds {} under {service}/{account}, not {}",
                    held.map_or("nothing".to_string(), |_| "another secret".to_string()),
                    expected
                        .as_ref()
                        .map_or("nothing".to_string(), |_| "that one".to_string())
                )
            })?;
        }
        Step::MediaClip {
            seconds,
            size,
            fps,
            captions,
        } => {
            let clip = crate::media::fake::Clip {
                duration: *seconds,
                size: *size,
                fps: *fps,
                captions: if *captions {
                    vec![crate::media::fake::Captions {
                        label: "English".into(),
                        language: Some("en".into()),
                        cues: vec![
                            (0.0, 0.7, "A few generated frames".into()),
                            (0.7, 1.5, "and a quiet tone".into()),
                        ],
                    }]
                } else {
                    Vec::new()
                },
            };
            want(rt.fake_clip(clip), || {
                "the window plays through the system, not a stand-in".to_string()
            })?;
        }
        Step::MediaPermission(p) | Step::MediaAnswer(p) => {
            let fake = rt
                .fake_media()
                .ok_or("the window plays through the system")?;
            if matches!(step, Step::MediaPermission(_)) {
                fake.set_permission(*p);
            } else {
                fake.set_answer(*p);
            }
        }
        Step::MediaLevel(level) => {
            let fake = rt
                .fake_media()
                .ok_or("the window plays through the system")?;
            fake.set_level(*level);
        }
        Step::ExpectMedia(call, yes) => {
            let fake = rt
                .fake_media()
                .ok_or("the window plays through the system")?;
            let calls = fake.calls();
            let seen = calls.iter().any(|c| c.contains(call.as_str()));
            want(seen == *yes, || {
                format!(
                    "the player {} `{call}` (it was asked: {})",
                    if seen { "was asked" } else { "was not asked" },
                    calls.join(", ")
                )
            })?;
        }
        Step::LaunchUrl(url) => rt.open_targets(vec![OpenTarget::Url(url.clone())]),
        Step::LaunchFile(file) => rt.open_targets(vec![OpenTarget::File(PathBuf::from(file))]),
        Step::CloseWindow => {
            rt.close_by_person();
        }
        Step::ExpectWindowOpen(open) => {
            want(rt.window_closed() != *open, || {
                format!("the window is {}", if *open { "closed" } else { "open" })
            })?;
        }
        Step::Quit(reason) => {
            rt.quit_for(*reason);
        }
        Step::ExpectQuit(yes) => {
            let asked = rt.app_requests().contains(&AppRequest::Quit);
            want(asked == *yes, || {
                format!(
                    "the application {} quit",
                    if asked { "does" } else { "does not" }
                )
            })?;
        }
        Step::Power(p) => rt.send_power(*p),
        Step::Window(request) => {
            let request = *request;
            rt.update(move |_, a| match request {
                WindowRequest::Minimise => a.minimise(),
                WindowRequest::ToggleZoom => a.toggle_zoom(),
                WindowRequest::FullScreen(on) => a.set_full_screen(on),
                WindowRequest::Center => a.center(),
            });
        }
        Step::ExpectMode(mode, on) => {
            let info = rt.window_info();
            let now = match mode {
                Mode::Zoomed => info.zoomed,
                Mode::FullScreen => info.fullscreen,
                Mode::Minimised => info.minimised,
            };
            want(now == *on, || format!("the window is {mode:?}: {now}"))?;
        }
        Step::TitlebarDrag(x, y) => {
            want(rt.titlebar_at(Point::new(*x, *y)), || {
                format!("a press at {x} {y} does not move the window")
            })?;
        }
        Step::TitlebarDoubleClick(x, y) => {
            want(rt.titlebar_at(Point::new(*x, *y)), || {
                format!("a press at {x} {y} does not move the window")
            })?;
            rt.update(|_, a| a.toggle_zoom());
        }
        Step::ExpectTitlebar(x, y, yes) => {
            let is = rt.titlebar_at(Point::new(*x, *y));
            want(is == *yes, || {
                format!(
                    "a press at {x} {y} {} the window",
                    if is { "moves" } else { "does not move" }
                )
            })?;
        }
        Step::ExpectInset { leading, height } => {
            let inset = rt.inset();
            want(
                (inset.leading - leading).abs() < 0.005 && (inset.height - height).abs() < 0.005,
                || {
                    format!(
                        "the title bar inset is {} {}, not {leading} {height}",
                        inset.leading, inset.height
                    )
                },
            )?;
        }
        Step::Insets(safe_area) => {
            let info = weft_platform::WindowInfo {
                safe_area: *safe_area,
                ..rt.window_info().clone()
            };
            rt.set_window_info(info);
        }
        Step::Keyboard(keyboard) => {
            let info = weft_platform::WindowInfo {
                keyboard: *keyboard,
                ..rt.window_info().clone()
            };
            rt.set_window_info(info);
        }
        Step::Back(taken) => {
            let handled = rt.back_pressed();
            if let Some(taken) = taken {
                want(handled == *taken, || {
                    format!(
                        "the back button was {}",
                        if handled { "taken" } else { "not taken" }
                    )
                })?;
            }
        }
        Step::Forward(taken) => {
            let handled = rt.forward_pressed();
            if let Some(taken) = taken {
                want(handled == *taken, || {
                    format!(
                        "the forward button was {}",
                        if handled { "taken" } else { "not taken" }
                    )
                })?;
            }
        }
        Step::Dock(path) => {
            let titles: Vec<&str> = path.iter().map(String::as_str).collect();
            want(rt.press_dock_item(&titles), || {
                format!(
                    "the Dock menu has no item `{}` that can be chosen",
                    path.join("/")
                )
            })?;
        }
        Step::ExpectDock(path, present) => {
            let titles: Vec<&str> = path.iter().map(String::as_str).collect();
            let app = rt.menu_bar().map_or_else(String::new, |b| b.app.clone());
            let is = rt
                .dock_menu()
                .is_some_and(|m| m.find(&app, &titles).is_some());
            want(is == *present, || {
                format!(
                    "the Dock menu {} `{}`",
                    if is { "has" } else { "has no" },
                    path.join("/")
                )
            })?;
        }
        Step::LaunchAtLogin(on) => {
            let on = *on;
            rt.update(move |_, a| a.set_launch_at_login(on));
        }
        Step::ExpectLaunchAtLogin(on) => {
            want(rt.launch_at_login() == *on, || {
                format!(
                    "the application {} at login",
                    if *on { "does not start" } else { "starts" }
                )
            })?;
        }
    }
    // What the system answers comes at the next turn: it is the next turn.
    rt.run_proxied();
    Ok(())
}
