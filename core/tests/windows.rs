//! A second window with its own state and view, and a key chord that works in any program.

use std::rc::Rc;

use weft_core::{Cx, El, HotKeyEvent, HotKeyId, Runtime, Window, WindowId, col, text};

struct Main {
    opened: u32,
    heard: Vec<HotKeyEvent>,
}

struct Palette {
    picked: String,
}

fn main_view(s: &Main, _: &Cx) -> El<Main> {
    col().child(text(format!("opened {}", s.opened)).key("count"))
}

fn palette_view(s: &Palette, _: &Cx) -> El<Palette> {
    col()
        .child(text(format!("picked: {}", s.picked)).key("picked"))
        .child(
            text("Pick")
                .key("pick")
                .on_press(|s: &mut Palette| s.picked = "pear".into()),
        )
        .child(
            text("Done")
                .key("done")
                .on_press_with(|_: &mut Palette, a| a.close()),
        )
}

fn palette() -> Window<Palette> {
    Window::new(
        "Palette",
        (240.0, 160.0),
        Palette {
            picked: String::new(),
        },
        palette_view,
    )
}

fn main_rt() -> Runtime<Main> {
    Runtime::new(
        Main {
            opened: 0,
            heard: Vec::new(),
        },
        main_view,
        (320.0, 200.0),
        1.0,
        false,
    )
}

#[test]
fn a_window_is_not_open_until_it_is_opened_and_then_has_its_own_state_and_view() {
    let mut main = main_rt();
    let window = palette();
    assert!(!window.is_open());
    assert!(main.windows().is_empty());

    main.open_window(&window);
    assert!(window.is_open());
    assert_eq!(main.windows(), [window.id()]);
    assert_ne!(window.id(), WindowId::MAIN);
    assert_eq!(window.runtime().window_id(), window.id());
    assert_eq!(main.window_id(), WindowId::MAIN);

    // Each shows its own view, and a press in one changes only its own state.
    let mut second = window.runtime();
    assert_eq!(second.rect_of("count"), None);
    assert!(second.rect_of("picked").is_some());
    second.press_key("pick");
    assert_eq!(second.state().picked, "pear");
    drop(second);
    assert_eq!(main.state().opened, 0);
    assert_eq!(main.rect_of("picked"), None);
    assert!(main.rect_of("count").is_some());
}

#[test]
fn a_handler_opens_a_window_and_its_own_handler_closes_it() {
    let mut main = main_rt();
    let window = Rc::new(palette());
    let w = Rc::clone(&window);
    main.update(move |s, a| {
        s.opened += 1;
        a.open_window(&w);
    });
    assert!(window.is_open());
    assert_eq!(main.windows().len(), 1);
    assert_eq!(main.state().opened, 1);

    // Opening one that is open again does nothing.
    let w = Rc::clone(&window);
    main.update(move |_, a| a.open_window(&w));
    assert_eq!(main.windows().len(), 1);

    // "Done" in the window: Act::close, from its own handler.
    window.runtime().press_key("done");
    assert!(!window.is_open(), "closed by its own handler");
    assert!(main.windows().is_empty());
    // The main window is as it was.
    assert!(main.rect_of("count").is_some());
}

#[test]
fn another_window_closes_it_by_its_id() {
    let mut main = main_rt();
    let (a, b) = (palette(), palette());
    main.open_window(&a);
    main.open_window(&b);
    assert_eq!(main.windows(), [a.id(), b.id()]);
    assert_ne!(a.id(), b.id());

    let id = a.id();
    main.update(move |_, act| act.close_window(id));
    assert!(!a.is_open());
    assert!(b.is_open(), "the other stays");
    assert_eq!(main.windows(), [b.id()]);

    // An id that is not open is ignored, and the window can be opened again.
    main.update(move |_, act| act.close_window(id));
    main.open_window(&a);
    assert!(a.is_open());
    assert_eq!(main.windows(), [b.id(), a.id()]);
    main.close_window(b.id());
    main.close_window(a.id());
    assert!(main.windows().is_empty());
}

#[test]
fn the_state_of_a_closed_window_is_still_there_to_read() {
    let mut main = main_rt();
    let window = palette();
    main.open_window(&window);
    window.runtime().press_key("pick");
    main.close_window(window.id());
    assert!(!window.is_open());
    assert_eq!(window.runtime().state().picked, "pear");
}

#[test]
fn a_window_closed_by_the_system_says_so() {
    use weft_platform::Scene;
    let mut main = main_rt();
    let window = palette();
    main.open_window(&window);
    // What the host does when the person closes it.
    window.runtime().closed();
    assert!(!window.is_open());
    assert!(main.windows().is_empty());
}

// ---- Hot keys ----

fn hotkey_rt() -> Runtime<Main> {
    main_rt()
}

/// A chord nobody else holds: Ctrl Alt Cmd with a function key.
/// (Each test that registers one uses its own: they run together in one process.)
const CHORD: &str = "ctrl+alt+cmd+f11";

fn register(rt: &mut Runtime<Main>, chord: &str) -> Result<HotKeyId, String> {
    rt.register_hotkey(chord, |s, _| s.opened += 1)
}

#[test]
fn a_hot_key_is_registered_and_given_back() {
    if !cfg!(target_os = "macos") {
        let mut rt = hotkey_rt();
        assert!(register(&mut rt, CHORD).is_err(), "only macOS has them");
        return;
    }
    let mut rt = hotkey_rt();
    let id = match register(&mut rt, CHORD) {
        Ok(id) => id,
        Err(e) if e.contains("the system refused the hot key") => {
            eprintln!("the system gave no hot key to the test process: {e}: skipped");
            return;
        }
        Err(e) => panic!("the chord is free: {e}"),
    };
    assert_eq!(rt.hotkey_count(), 1);
    // The same chord twice is refused.
    assert!(register(&mut rt, CHORD).is_err());
    assert_eq!(rt.hotkey_count(), 1);

    assert!(rt.unregister_hotkey(id));
    assert!(!rt.unregister_hotkey(id), "once");
    assert_eq!(rt.hotkey_count(), 0);
    // The system has it back: it can be registered again.
    let again = register(&mut rt, CHORD).expect("free again");
    assert_ne!(again, id);
    // And dropping the runtime gives it back too.
    drop(rt);
    let mut other = hotkey_rt();
    register(&mut other, CHORD).expect("free after the runtime was dropped");
}

#[test]
fn a_press_runs_the_handler_on_the_state_through_the_loop() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let mut rt = hotkey_rt();
    let id = match register(&mut rt, "ctrl+alt+cmd+f10") {
        Ok(id) => id,
        Err(e) if e.contains("the system refused the hot key") => {
            eprintln!("the system gave no hot key to the test process: {e}: skipped");
            return;
        }
        Err(e) => panic!("free: {e}"),
    };
    assert_eq!(rt.state().opened, 0);
    assert!(rt.press_hotkey(id));
    assert!(rt.press_hotkey(id));
    // Nothing ran on the thread that pressed; the loop runs what it was sent.
    assert_eq!(rt.run_proxied(), 2);
    assert_eq!(rt.state().opened, 2);
    // The view shows it.
    assert!(rt.tree().to_string().contains("opened 2"));
    rt.unregister_hotkey(id);
    assert!(!rt.press_hotkey(id));
}

#[test]
fn a_hot_key_hears_its_press_and_its_release_in_order() {
    if !cfg!(target_os = "macos") {
        let mut rt = hotkey_rt();
        let e = rt.register_hotkey_events(CHORD, |_, _, _| {}).unwrap_err();
        assert!(!e.is_empty(), "an Err that says why");
        return;
    }
    let mut rt = hotkey_rt();
    let id = match rt.register_hotkey_events("ctrl+alt+cmd+f9", |s, _, event| {
        s.heard.push(event);
    }) {
        Ok(id) => id,
        Err(e) if e.contains("the system refused the hot key") => {
            eprintln!("the system gave no hot key to the test process: {e}: skipped");
            return;
        }
        Err(e) => panic!("free: {e}"),
    };
    assert!(rt.press_hotkey(id));
    assert!(rt.release_hotkey(id));
    assert!(rt.press_hotkey(id));
    assert_eq!(rt.run_proxied(), 3);
    assert_eq!(
        rt.state().heard,
        [
            HotKeyEvent::Pressed,
            HotKeyEvent::Released,
            HotKeyEvent::Pressed
        ]
    );
    // A handler for the press alone is not called for the release.
    let plain = register(&mut rt, "ctrl+alt+cmd+f8").expect("free");
    assert!(rt.press_hotkey(plain));
    assert!(rt.release_hotkey(plain));
    assert_eq!(rt.run_proxied(), 2);
    assert_eq!(rt.state().opened, 1);
    rt.unregister_hotkey(id);
    assert!(!rt.release_hotkey(id));
}

#[test]
fn a_chord_that_is_not_one_is_refused_with_the_reason() {
    let mut rt = hotkey_rt();
    let e = register(&mut rt, "ctrl+alt+").unwrap_err();
    assert!(!e.is_empty());
    let e = register(&mut rt, "cmd+nonsense").unwrap_err();
    assert!(e.contains("nonsense"), "{e}");
    assert_eq!(rt.hotkey_count(), 0);
}

// ---- Panels ----

#[test]
fn a_panel_says_how_it_wants_to_appear_before_it_is_opened() {
    use weft_core::{Lifetime, WindowLevel, WindowOptions, WindowPlace};
    use weft_platform::Scene;

    let window = palette();
    // Left alone, a window is an ordinary one.
    let plain = Scene::window_options(&*window.runtime());
    assert_eq!(plain, WindowOptions::default());
    assert!(plain.activating && plain.resizable && !plain.borderless);
    assert_eq!(plain.level, WindowLevel::Normal);
    assert_eq!(plain.place, WindowPlace::System);

    let panel = palette()
        .level(WindowLevel::Floating)
        .borderless()
        .non_activating()
        .resizable(false)
        .place(WindowPlace::PointerScreen { x: 0.5, y: 0.25 });
    let options = Scene::window_options(&*panel.runtime());
    assert_eq!(options.level, WindowLevel::Floating);
    assert!(options.borderless && !options.activating && !options.resizable);
    assert_eq!(
        options.place,
        WindowPlace::PointerScreen { x: 0.5, y: 0.25 }
    );
    // Asking for a panel does not change how long the application runs.
    assert_eq!(
        Scene::lifetime(&*panel.runtime()),
        Lifetime::QuitWithLastWindow
    );
}

#[test]
fn a_panel_can_be_placed_by_an_anchor_point_and_a_fraction_of_the_screen() {
    use weft_core::{Anchor, WindowPlace};
    use weft_platform::{Area, place_anchored};

    // A launcher: its top edge a sixth of the way down the visible frame, centred across it.
    let place = WindowPlace::PointerScreenAnchored {
        anchor: Anchor::TOP,
        x: 0.5,
        y: 1.0 / 6.0,
    };
    let panel = palette().place(place);
    let options = weft_platform::Scene::window_options(&*panel.runtime());
    assert_eq!(options.place, place);
    assert_ne!(
        options.place,
        WindowPlace::PointerScreen {
            x: 0.5,
            y: 1.0 / 6.0
        }
    );
    // What the host does with it, on a screen whose visible frame is below the menu bar.
    let visible = Area::new(0.0, 0.0, 1440.0, 875.0);
    let (x, y) = place_anchored(visible, (520.0, 64.0), Anchor::TOP, 0.5, 1.0 / 6.0);
    assert_eq!(x, 460.0);
    assert!((875.0 - (y + 64.0) - 875.0 / 6.0).abs() < 1e-9, "{y}");
}

#[test]
fn a_panel_closes_when_it_loses_the_keys_and_opens_again_as_it_was() {
    use weft_platform::Scene;

    let mut main = main_rt();
    let panel = palette().close_on_focus_loss();
    main.open_window(&panel);
    panel.runtime().press_key("pick");

    // Gaining the keys is not losing them.
    Scene::focus_changed(&mut *panel.runtime(), true);
    assert!(panel.is_open());
    Scene::focus_changed(&mut *panel.runtime(), false);
    assert!(!panel.is_open(), "the focus went elsewhere");
    assert_eq!(main.windows(), []);

    // Nothing is lost by it: its state is there, and the next opening shows it.
    assert_eq!(panel.runtime().state().picked, "pear");
    main.open_window(&panel);
    assert!(panel.is_open());
}

#[test]
fn a_window_that_does_not_ask_stays_when_it_loses_the_keys() {
    use weft_platform::Scene;

    let mut main = main_rt();
    let window = palette();
    main.open_window(&window);
    Scene::focus_changed(&mut *window.runtime(), false);
    assert!(window.is_open());
}

#[test]
fn a_handler_for_the_loss_of_the_keys_runs_with_the_state() {
    use weft_platform::Scene;

    let mut main = main_rt();
    let window = palette().on_focus_lost(|s, _| s.picked = "lost".into());
    main.open_window(&window);
    Scene::focus_changed(&mut *window.runtime(), false);
    assert_eq!(window.runtime().state().picked, "lost");
    assert!(window.is_open());
}

#[test]
fn a_window_has_a_scheme_of_its_own() {
    use weft_core::SchemeChoice;
    use weft_platform::Scene;

    let window = palette().scheme(SchemeChoice::Dark);
    assert_eq!(Scene::appearance(&*window.runtime()), Some(true));
    let light = palette().scheme(SchemeChoice::Light);
    assert_eq!(Scene::appearance(&*light.runtime()), Some(false));
    // Following the system leaves the frame to the system.
    assert_eq!(Scene::appearance(&*palette().runtime()), None);
}
