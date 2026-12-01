//! A second window with its own state and view, and a key chord that works in any program.

use std::rc::Rc;

use weft::{Cx, El, HotKeyId, Runtime, Window, WindowId, col, text};

struct Main {
    opened: u32,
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
    Runtime::new(Main { opened: 0 }, main_view, (320.0, 200.0), 1.0, false)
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
    let id = register(&mut rt, CHORD).expect("the chord is free");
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
    let id = register(&mut rt, "ctrl+alt+cmd+f10").expect("free");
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
fn a_chord_that_is_not_one_is_refused_with_the_reason() {
    let mut rt = hotkey_rt();
    let e = register(&mut rt, "ctrl+alt+").unwrap_err();
    assert!(!e.is_empty());
    let e = register(&mut rt, "cmd+nonsense").unwrap_err();
    assert!(e.contains("nonsense"), "{e}");
    assert_eq!(rt.hotkey_count(), 0);
}
