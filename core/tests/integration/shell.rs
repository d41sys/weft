//! The application and the system around its windows, as a runtime with no window keeps them:
//! notifications that answer, links and files handed to the application, secrets, the person
//! closing the window or quitting, sleep and wake, a title bar the app draws, and the materials
//! under parts of the window.

use weft_core::{
    AppRequest, Color, Cx, El, Material, Notification, NotificationPermission,
    NotificationResponse, OpenTarget, Power, QuitReason, Runtime, WindowOptions, WindowRequest,
    col, el, text,
};
use weft_gfx::Cmd;
use weft_platform::Scene;

#[derive(Default)]
struct App {
    clicked: Vec<String>,
    events: Vec<String>,
    permission: Vec<NotificationPermission>,
    opened: Vec<OpenTarget>,
    power: Vec<Power>,
    secrets: Vec<String>,
    quit_reasons: Vec<QuitReason>,
    refuse_quit: bool,
    refuse_close: bool,
    close_asks: u32,
    pressed: u32,
}

fn view(_: &App, _: &Cx) -> El<App> {
    col().child(text("hello"))
}

fn rt() -> Runtime<App> {
    Runtime::new(App::default(), view, (320.0, 200.0), 1.0, false)
}

// ---- Notifications ----

#[test]
fn a_click_reaches_the_handler_with_the_id_through_the_queue() {
    let mut rt = rt();
    rt.on_notification(|s: &mut App, _, id| s.clicked.push(id.to_string()));
    rt.update(|_, a| a.notify("mail-1", "New mail", "From Ada"));
    rt.update(|_, a| a.notify("mail-2", "More mail", "From Grace"));
    assert_eq!(rt.posted_notifications().len(), 2);
    assert!(rt.click_notification("mail-2"));
    // Nothing runs until the turn that takes the queue, as for a `Proxy`.
    assert!(rt.state().clicked.is_empty());
    assert!(rt.is_dirty());
    rt.frame();
    assert_eq!(rt.state().clicked, ["mail-2"]);
    // A click takes it from the screen; a second click finds nothing.
    assert!(!rt.click_notification("mail-2"));
    assert_eq!(rt.posted_notifications().len(), 1);
}

#[test]
fn a_notification_posted_again_replaces_the_one_shown() {
    let mut rt = rt();
    rt.update(|_, a| a.notify("sync", "Syncing", "1 of 3"));
    rt.update(|_, a| a.notify("sync", "Syncing", "2 of 3"));
    assert_eq!(rt.posted_notifications().len(), 1);
    assert_eq!(rt.posted_notifications()[0].body, "2 of 3");
}

#[test]
fn buttons_replies_and_the_payload_reach_the_event_handler() {
    let mut rt = rt();
    rt.on_notification_event(|s: &mut App, _, e| {
        s.events
            .push(format!("{} {} {:?}", e.id, e.payload, e.response));
    });
    rt.on_notification(|s: &mut App, _, id| s.clicked.push(id.to_string()));
    rt.update(|_, a| {
        a.notify_with(
            Notification::new("chat", "Ada", "lunch?")
                .payload("thread=7")
                .button("snooze", "Snooze")
                .reply("Send", "Answer"),
        );
    });
    assert!(rt.respond_notification("chat", NotificationResponse::Button("snooze".into())));
    assert!(rt.respond_notification("chat", NotificationResponse::Reply("yes".into())));
    // A button and a reply leave it shown; a click answers both handlers and takes it away.
    assert_eq!(rt.posted_notifications().len(), 1);
    assert!(rt.click_notification("chat"));
    rt.frame();
    assert_eq!(
        rt.state().events,
        [
            "chat thread=7 Button(\"snooze\")",
            "chat thread=7 Reply(\"yes\")",
            "chat thread=7 Click",
        ]
    );
    // Only the click reaches the one that hears clicks.
    assert_eq!(rt.state().clicked, ["chat"]);
}

#[test]
fn a_refused_app_posts_nothing_and_its_badge_still_works() {
    let mut rt = rt();
    rt.set_notification_permission(NotificationPermission::Denied);
    rt.update(|_, a| {
        a.notify("mail-1", "New mail", "From Ada");
        a.set_badge("3");
    });
    assert!(rt.posted_notifications().is_empty());
    assert_eq!(
        rt.take_app_requests(),
        [AppRequest::Badge(Some("3".to_string()))]
    );
}

#[test]
fn a_handler_names_the_window_and_its_file() {
    let mut rt = rt();
    assert_eq!(rt.title(), None);
    rt.update(|_, a| {
        a.set_title("Draft — Notes");
        a.set_represented_file(Some("/tmp/draft.md".into()), true);
    });
    assert_eq!(rt.title(), Some("Draft — Notes"));
    let options = rt.window_options();
    assert_eq!(
        options.represented_file.as_deref(),
        Some(std::path::Path::new("/tmp/draft.md"))
    );
    assert!(options.edited);
}

#[test]
fn permission_is_read_and_asked_for_without_posting() {
    let mut rt = rt();
    rt.on_notification_permission(|s: &mut App, _, p| s.permission.push(p));
    rt.set_notification_permission(NotificationPermission::Undetermined);
    rt.update(|_, a| a.notification_permission());
    rt.frame();
    assert_eq!(
        rt.state().permission,
        [NotificationPermission::Undetermined]
    );
    // Asking is the one thing that lets the person decide; nothing was posted.
    rt.update(|_, a| a.request_notification_permission());
    rt.frame();
    assert_eq!(
        rt.state().permission,
        [
            NotificationPermission::Undetermined,
            NotificationPermission::Granted
        ]
    );
    assert!(rt.posted_notifications().is_empty());
}

// ---- Links and files ----

#[test]
fn links_and_files_arrive_in_order_also_before_the_first_frame() {
    let mut rt = rt();
    rt.on_open(|s: &mut App, _, t| s.opened.push(t.clone()));
    // The application was not yet running: what it was launched with waits for the window.
    rt.open_targets(vec![
        OpenTarget::Url("notes:new".into()),
        OpenTarget::File("/tmp/a.txt".into()),
    ]);
    assert!(rt.state().opened.is_empty());
    rt.frame();
    assert_eq!(
        rt.state().opened,
        [
            OpenTarget::Url("notes:new".into()),
            OpenTarget::File("/tmp/a.txt".into())
        ]
    );
}

// ---- Closing and quitting ----

#[test]
fn the_close_request_can_keep_the_window_open() {
    let mut rt = rt();
    rt.on_close_request(|s: &mut App, _| {
        s.close_asks += 1;
        !s.refuse_close
    });
    rt.update(|s, _| s.refuse_close = true);
    assert!(!Scene::close_requested(&mut rt));
    assert!(!rt.close_by_person());
    assert!(!rt.window_closed());
    rt.update(|s, _| s.refuse_close = false);
    assert!(rt.close_by_person());
    assert!(rt.window_closed());
    assert_eq!(rt.state().close_asks, 3);
}

#[test]
fn the_app_closing_its_own_window_is_not_asked() {
    let mut rt = rt();
    rt.on_close_request(|s: &mut App, _| {
        s.close_asks += 1;
        false
    });
    rt.update(|_, a| a.close());
    assert!(rt.window_closed());
    assert_eq!(rt.state().close_asks, 0);
}

#[test]
fn quitting_says_why_and_may_be_refused() {
    let mut rt = rt();
    rt.on_quit(|s: &mut App, _, why| {
        s.quit_reasons.push(why);
        !s.refuse_quit
    });
    assert!(rt.quit_for(QuitReason::Logout));
    assert_eq!(rt.take_app_requests(), [AppRequest::Quit]);
    rt.update(|s, _| s.refuse_quit = true);
    assert!(!Scene::quit_requested(&mut rt, QuitReason::Shutdown));
    assert!(!rt.quit_for(QuitReason::User));
    assert!(rt.take_app_requests().is_empty());
    // `Act::quit` of a runtime with no host is asked the same way: by the person's reason.
    rt.update(|_, a| a.quit());
    assert!(rt.take_app_requests().is_empty());
    rt.update(|s, _| s.refuse_quit = false);
    rt.update(|_, a| a.quit());
    assert_eq!(rt.take_app_requests(), [AppRequest::Quit]);
    assert_eq!(
        rt.state().quit_reasons,
        [
            QuitReason::Logout,
            QuitReason::Shutdown,
            QuitReason::User,
            QuitReason::User,
            QuitReason::User
        ]
    );
}

#[test]
fn sleep_and_wake_reach_the_handler() {
    let mut rt = rt();
    rt.on_power(|s: &mut App, _, p| s.power.push(p));
    rt.send_power(Power::Sleep);
    rt.send_power(Power::Wake);
    rt.frame();
    assert_eq!(rt.state().power, [Power::Sleep, Power::Wake]);
}

#[test]
fn launching_at_login_is_a_switch() {
    let mut rt = rt();
    assert!(!rt.launch_at_login());
    rt.update(|_, a| a.set_launch_at_login(true));
    assert!(rt.launch_at_login());
    rt.update(|_, a| a.set_launch_at_login(false));
    assert!(!rt.launch_at_login());
}

// ---- Secrets ----

#[test]
fn a_secret_goes_to_the_store_and_comes_back_with_the_error_when_it_cannot() {
    let mut rt = rt();
    rt.on_credential(|s: &mut App, _, answer| {
        let what = match (&answer.result, answer.kind) {
            (Ok(Some(secret)), _) => format!("{} got {}", answer.tag, secret.expose()),
            (Ok(None), _) => format!("{} ok", answer.tag),
            (Err(e), _) => format!("{} {e}", answer.tag),
        };
        s.secrets.push(what);
    });
    rt.update(|_, a| a.credential_set("save", "bate", "ada", "hunter2"));
    rt.update(|_, a| a.credential_get("load", "bate", "ada"));
    rt.frame();
    assert_eq!(rt.stored_credential("bate", "ada"), Some("hunter2"));
    rt.lock_credentials(true);
    rt.update(|_, a| a.credential_get("locked", "bate", "ada"));
    rt.lock_credentials(false);
    rt.update(|_, a| a.credential_get("none", "bate", "grace"));
    rt.update(|_, a| a.credential_delete("del", "bate", "ada"));
    rt.update(|_, a| a.credential_get("gone", "bate", "ada"));
    rt.frame();
    assert_eq!(
        rt.state().secrets,
        [
            "save ok",
            "load got hunter2",
            "locked the credential store is locked",
            "none no secret is kept under that name",
            "del ok",
            "gone no secret is kept under that name",
        ]
    );
    assert_eq!(rt.stored_credential("bate", "ada"), None);
}

#[test]
fn a_secret_replaces_the_one_before_it() {
    let mut rt = rt();
    rt.update(|_, a| a.credential_set("a", "svc", "me", "one"));
    rt.update(|_, a| a.credential_set("b", "svc", "me", "two"));
    rt.frame();
    assert_eq!(rt.stored_credential("svc", "me"), Some("two"));
}

#[test]
fn a_secret_does_not_print() {
    let secret = weft_core::credentials::Secret::new("hunter2");
    assert!(!format!("{secret:?}").contains("hunter2"));
    let mut wiped = secret.clone();
    wiped.wipe();
    assert!(wiped.is_empty());
}

// ---- The title bar and the window's state ----

fn bar_view(s: &App, cx: &Cx) -> El<App> {
    let inset = cx.titlebar_inset();
    col()
        .child(
            el().key("bar")
                .titlebar()
                .h(inset.height.max(28.0))
                .child(
                    el().key("button")
                        .size(24.0, 20.0)
                        .on_press(|s: &mut App| s.pressed += 1),
                )
                .pad_start(inset.leading),
        )
        .child(text(format!("pressed {}", s.pressed)))
}

#[test]
fn a_title_bar_the_app_draws_is_a_region_that_moves_the_window() {
    let mut rt = Runtime::new(App::default(), bar_view, (320.0, 200.0), 1.0, false);
    rt.set_window_options(WindowOptions::default().full_size_content());
    // The room the buttons take: the usual of the system until it says.
    let inset = rt.inset();
    assert_eq!((inset.leading, inset.height), (78.0, 28.0));
    // Empty bar: a press moves the window.
    assert!(Scene::drag_region_at(
        &mut rt,
        weft_core::Point::new(300.0, 10.0)
    ));
    // A press on a button in the bar is the button's, and a press below it is the page's.
    let button = rt.rect_of("button").expect("the button");
    assert!(!Scene::drag_region_at(
        &mut rt,
        weft_core::Point::new(button.x + 2.0, button.y + 2.0)
    ));
    assert!(!Scene::drag_region_at(
        &mut rt,
        weft_core::Point::new(10.0, 150.0)
    ));
}

/// The bar under an open overlay in the middle of the window: a menu.
fn bar_under_menu(s: &App, cx: &Cx) -> El<App> {
    bar_view(s, cx).child(
        weft_core::overlay()
            .key("over")
            .anchor_rect(weft_core::Rect::new(110.0, 80.0, 100.0, 10.0))
            .size(100.0, 60.0),
    )
}

/// The bar under a dialog (a modal overlay) in the middle of the window.
fn bar_under_dialog(s: &App, cx: &Cx) -> El<App> {
    bar_view(s, cx).child(
        weft_core::overlay()
            .key("over")
            .modal()
            .anchor_rect(weft_core::Rect::new(110.0, 80.0, 100.0, 10.0))
            .size(100.0, 60.0),
    )
}

#[test]
fn a_modal_overlay_leaves_the_title_bar_to_the_window() {
    let mut rt = Runtime::new(App::default(), bar_under_dialog, (320.0, 200.0), 1.0, false);
    rt.set_window_options(WindowOptions::default().full_size_content());
    rt.frame();
    let button = rt.rect_of("button").expect("the button");
    let over = rt.rect_of("over").expect("the dialog");
    // Nothing under a dialog takes a press: all of the bar moves the window, its button too.
    for (x, y) in [(300.0, 10.0), (button.x + 2.0, button.y + 2.0)] {
        assert!(
            Scene::drag_region_at(&mut rt, weft_core::Point::new(x, y)),
            "({x}, {y}) moves the window"
        );
    }
    // The dialog and the page below the bar are not the bar.
    assert!(!Scene::drag_region_at(
        &mut rt,
        weft_core::Point::new(over.x + 5.0, over.y + 5.0)
    ));
    assert!(!Scene::drag_region_at(
        &mut rt,
        weft_core::Point::new(10.0, 150.0)
    ));

    // A menu is not modal: a press on the bar closes it, as before.
    let mut rt = Runtime::new(App::default(), bar_under_menu, (320.0, 200.0), 1.0, false);
    rt.set_window_options(WindowOptions::default().full_size_content());
    rt.frame();
    assert!(!Scene::drag_region_at(
        &mut rt,
        weft_core::Point::new(300.0, 10.0)
    ));
}

#[test]
fn what_the_system_says_the_window_is_reaches_the_view_and_the_handler() {
    use std::cell::Cell;
    use std::rc::Rc;
    let seen = Rc::new(Cell::new(0u32));
    let mut rt = Runtime::new(App::default(), bar_view, (320.0, 200.0), 1.0, false);
    rt.set_window_options(WindowOptions::default().full_size_content());
    let counted = Rc::clone(&seen);
    rt.on_window_state(move |_: &mut App, _, _| counted.set(counted.get() + 1));
    let views = rt.stats().views_run;
    // Full screen takes the buttons out of the window: the view reads the inset, so it runs.
    Scene::window_info(
        &mut rt,
        weft_core::WindowInfo {
            fullscreen: true,
            ..Default::default()
        },
    );
    rt.frame();
    assert!(rt.stats().views_run > views);
    assert_eq!(rt.inset().leading, 0.0);
    assert!(rt.window_info().fullscreen);
    assert_eq!(seen.get(), 1);
    // The same again is nothing new.
    Scene::window_info(
        &mut rt,
        weft_core::WindowInfo {
            fullscreen: true,
            ..Default::default()
        },
    );
    assert_eq!(seen.get(), 1);
}

#[test]
fn what_a_handler_asks_of_the_window_is_kept_and_the_limits_follow() {
    let mut rt = rt();
    rt.update(|_, a| {
        a.toggle_zoom();
        a.set_min_size(Some((300.0, 200.0)));
        a.set_max_size(Some((900.0, 700.0)));
        a.set_aspect(Some(1.5));
    });
    assert_eq!(rt.take_window_requests(), [WindowRequest::ToggleZoom]);
    assert!(rt.window_info().zoomed);
    let limits = Scene::limits(&rt);
    assert_eq!(limits.min, Some(weft_core::Size::new(300.0, 200.0)));
    assert_eq!(limits.max, Some(weft_core::Size::new(900.0, 700.0)));
    assert_eq!(limits.aspect, Some(1.5));
    // They change while the window runs, and can be taken away.
    rt.update(|_, a| a.set_aspect(None));
    assert_eq!(Scene::limits(&rt).aspect, None);
}

// ---- Materials ----

fn material_view(_: &App, _: &Cx) -> El<App> {
    weft_core::row()
        .child(
            el().key("side")
                .w(100.0)
                .h(200.0)
                .material(Material::Sidebar),
        )
        .child(el().key("main").w(220.0).h(200.0).fill(Color::WHITE))
}

fn alpha_at(rt: &mut Runtime<App>, x: usize, y: usize) -> u8 {
    let image = rt.snapshot().expect("a picture");
    image.data[(y * image.width as usize + x) * 4 + 3]
}

#[test]
fn a_material_is_a_hole_where_the_system_draws_it_and_a_colour_where_it_does_not() {
    let mut rt = Runtime::new(App::default(), material_view, (320.0, 200.0), 1.0, false);
    // No system material (a script): a colour of the theme, opaque.
    assert!(Scene::materials(&mut rt).is_empty());
    assert_eq!(alpha_at(&mut rt, 50, 100), 255);

    // The system draws it: the region is reported, and the picture is transparent there only.
    Scene::set_materials(&mut rt, true, false);
    let regions = Scene::materials(&mut rt);
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].material, Material::Sidebar);
    assert_eq!(
        (regions[0].rect.x, regions[0].rect.w, regions[0].rect.h),
        (0.0, 100.0, 200.0)
    );
    assert_eq!(alpha_at(&mut rt, 50, 100), 0);
    assert_eq!(alpha_at(&mut rt, 200, 100), 255);
    assert!(rt.frame().cmds.iter().any(|c| matches!(
        c,
        Cmd::PushLayer(l) if l.blend == weft_core::BlendMode::DestinationOut
    )));

    // "Reduce transparency": no hole, no material regions, the colour again.
    Scene::set_materials(&mut rt, true, true);
    assert!(Scene::materials(&mut rt).is_empty());
    assert_eq!(alpha_at(&mut rt, 50, 100), 255);
}

#[test]
fn leaving_nodes_and_their_descendants_are_omitted_from_material_regions() {
    use weft_core::motion::{Motion, Transition};

    struct Panel {
        open: bool,
    }

    fn panel_view(s: &Panel, _: &Cx) -> El<Panel> {
        let mut root = weft_core::row().child(
            el().key("steady")
                .w(60.0)
                .h(200.0)
                .material(Material::Sidebar),
        );
        if s.open {
            root = root
                .child(
                    el().key("leaving-self")
                        .w(80.0)
                        .h(200.0)
                        .material(Material::Popover)
                        .exit(Transition::fade(Motion::ease(0.3))),
                )
                .child(
                    col()
                        .key("leaving-parent")
                        .w(80.0)
                        .h(200.0)
                        .exit(Transition::fade(Motion::ease(0.3)))
                        .child(
                            el().key("leaving-child")
                                .w(80.0)
                                .h(200.0)
                                .material(Material::Content),
                        ),
                );
        }
        root
    }

    let mut rt = Runtime::new(Panel { open: true }, panel_view, (320.0, 200.0), 1.0, false);
    Scene::set_materials(&mut rt, true, false);
    rt.frame();
    assert_eq!(Scene::materials(&mut rt).len(), 3);

    rt.update(|s, _| s.open = false);
    rt.frame();
    assert!(rt.is_animating(), "leaving nodes are still fading out");
    let regions = Scene::materials(&mut rt);
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].material, Material::Sidebar);
}

#[test]
fn titlebar_inset_guards_non_finite_and_negative_traffic_lights() {
    let mut rt = Runtime::new(App::default(), bar_view, (320.0, 200.0), 1.0, false);
    for (x, y) in [
        (f32::NAN, 10.0),
        (10.0, f32::INFINITY),
        (f32::NEG_INFINITY, f32::NAN),
    ] {
        rt.set_window_options(
            WindowOptions::default()
                .full_size_content()
                .traffic_lights(x, y),
        );
        assert_eq!(rt.inset(), weft_core::DEFAULT_INSET);
    }

    rt.set_window_options(
        WindowOptions::default()
            .full_size_content()
            .traffic_lights(-200.0, -200.0),
    );
    let clamped = rt.inset();
    assert_eq!((clamped.leading, clamped.height), (0.0, 0.0));

    rt.set_window_options(
        WindowOptions::default()
            .full_size_content()
            .traffic_lights(14.0, 12.0),
    );
    let shifted = rt.inset();
    assert_eq!((shifted.leading, shifted.height), (85.0, 34.0));
}

#[test]
fn a_material_under_the_whole_window_clears_it_transparent() {
    let mut rt = Runtime::new(
        App::default(),
        |_, _| col().child(text("hello")),
        (320.0, 200.0),
        1.0,
        false,
    );
    rt.set_window_options(WindowOptions::default().material(Material::Content));
    assert_ne!(rt.frame().clear, Color::TRANSPARENT);
    Scene::set_materials(&mut rt, true, false);
    assert_eq!(rt.frame().clear, Color::TRANSPARENT);
    let regions = Scene::materials(&mut rt);
    assert_eq!((regions[0].rect.w, regions[0].rect.h), (320.0, 200.0));
}

// ---- The Dock menu ----

fn dock(_: &App) -> weft_core::Menu<App> {
    weft_core::Menu::new("Dock")
        .command(weft_core::Command::new("New Note").action(|s: &mut App, _| s.pressed += 1))
        .separator()
        .windows()
}

#[test]
fn the_dock_menu_is_made_from_the_state_and_its_items_run() {
    let mut rt = rt();
    assert!(rt.dock_menu().is_none());
    rt.set_dock_menu(dock);
    let menu = rt.dock_menu().expect("a menu").clone();
    assert_eq!(menu.entries.len(), 3);
    assert_eq!(menu.entries[2], weft_platform::Entry::Windows);
    // The host is given it once, and again only when it changes.
    assert!(Scene::dock_menu(&mut rt).is_some());
    assert!(Scene::dock_menu(&mut rt).is_none());
    assert!(rt.press_dock_item(&["New Note"]));
    assert_eq!(rt.state().pressed, 1);
    assert!(!rt.press_dock_item(&["Missing"]));
}

#[test]
fn a_view_and_a_handler_hear_that_the_window_has_the_keys() {
    fn view(_: &App, cx: &Cx) -> El<App> {
        el().key(if cx.window().focused { "here" } else { "away" })
    }
    let mut rt = Runtime::new(App::default(), view, (200.0, 100.0), 1.0, false);
    rt.on_window_state(|s: &mut App, _, w| s.events.push(format!("{}", w.focused)));
    rt.on_focus_lost(|s: &mut App, _| s.events.push("lost".into()));
    rt.frame();
    rt.window_focus(true);
    rt.window_focus(true);
    rt.frame();
    assert!(rt.rect_of("here").is_some());
    rt.window_focus(false);
    rt.frame();
    assert!(rt.rect_of("away").is_some());
    assert_eq!(rt.state().events, ["true", "false", "lost"]);
}

#[test]
fn the_colour_in_place_of_a_material_fades_and_moves_with_its_element() {
    fn v(_: &App, _: &Cx) -> El<App> {
        el().child(
            el().w(100.0)
                .h(60.0)
                .material(Material::Sidebar)
                .opacity(0.5)
                .translate(50.0, 0.0),
        )
    }
    let mut rt = Runtime::new(App::default(), v, (320.0, 200.0), 1.0, false);
    let cmds = &rt.frame().cmds;
    let layer = cmds
        .iter()
        .position(|c| matches!(c, Cmd::PushLayer(l) if l.opacity == 0.5))
        .expect("the element's layer");
    let end = cmds
        .iter()
        .position(|c| matches!(c, Cmd::PopLayer))
        .expect("its end");
    let fill = cmds
        .iter()
        .position(|c| matches!(c, Cmd::Rect { rect, .. } if (rect.w, rect.h) == (100.0, 60.0)))
        .expect("the colour");
    assert!(layer < fill && fill < end, "{layer} < {fill} < {end}");
}
