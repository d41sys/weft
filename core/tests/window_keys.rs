//! Keys with nothing focused: the root's `on_key` sees them, and so does a handler of the
//! window for the ones nothing else took; neither sees a key a focused element handled.

use weft_core::{Cx, El, KeyEvent, Runtime, col, el, text, text_field};

#[derive(Default)]
struct Keys {
    root: Vec<String>,
    window: Vec<String>,
    name: String,
    pressed: u32,
    take_root: bool,
    take_window: bool,
}

fn view(s: &Keys, _: &Cx) -> El<Keys> {
    col()
        .key("root")
        .on_key(|s: &mut Keys, ev| {
            s.root.push(ev.key.clone());
            s.take_root
        })
        .child(
            text_field("name")
                .w(200.0)
                .value(&s.name)
                .on_change(|s: &mut Keys, _, v| s.name = v.to_string()),
        )
        .child(
            el().key("button")
                .size(60.0, 20.0)
                .focusable()
                .on_press(|s: &mut Keys| s.pressed += 1)
                .on_key(|_: &mut Keys, ev| ev.key == "b"),
        )
        .child(text("plain").key("plain"))
}

fn runtime() -> Runtime<Keys> {
    let mut rt = Runtime::new(Keys::default(), view, (300.0, 200.0), 1.0, false);
    rt.on_key_window(|s: &mut Keys, act, ev| {
        s.window.push(ev.key.clone());
        if ev.key == "/" {
            act.focus("name");
        }
        s.take_window
    });
    rt
}

fn press(rt: &mut Runtime<Keys>, key: &str) -> bool {
    rt.key_down(&KeyEvent::new(key))
}

#[test]
fn the_root_sees_a_key_when_nothing_is_focused() {
    let mut rt = runtime();
    rt.frame();
    assert_eq!(rt.focused(), None);
    assert!(!press(&mut rt, "k"), "not taken");
    assert_eq!(rt.state().root, ["k"]);
    rt.update(|s, _| s.take_root = true);
    assert!(press(&mut rt, "j"), "taken by the root");
    assert_eq!(rt.state().root, ["k", "j"]);
}

#[test]
fn the_root_does_not_see_what_a_focused_field_handled() {
    let mut rt = runtime();
    assert!(rt.focus("name"));
    assert!(press(&mut rt, "a"));
    assert!(press(&mut rt, "ArrowLeft"));
    assert_eq!(rt.state().name, "a");
    assert!(rt.state().root.is_empty(), "the field took both");
    assert!(rt.state().window.is_empty());

    // A key the field has no use for goes on to the root.
    press(&mut rt, "F1");
    assert_eq!(rt.state().root, ["F1"]);
}

#[test]
fn the_root_does_not_see_what_a_focused_element_handled() {
    let mut rt = runtime();
    assert!(rt.focus("button"));
    assert!(press(&mut rt, "b"), "the button's own handler took it");
    assert!(rt.state().root.is_empty());
    assert!(rt.state().window.is_empty());
    press(&mut rt, "x");
    assert_eq!(
        rt.state().root,
        ["x"],
        "it did not, so it went out to the root"
    );
}

#[test]
fn the_window_handler_gets_what_nothing_took() {
    let mut rt = runtime();
    rt.frame();
    assert!(!press(&mut rt, "k"));
    assert_eq!(rt.state().root, ["k"]);
    assert_eq!(rt.state().window, ["k"], "nothing focused, nothing took it");

    rt.update(|s, _| s.take_window = true);
    assert!(press(&mut rt, "m"));
    assert_eq!(rt.state().window, ["k", "m"]);

    // Taken by the root: the window never hears.
    rt.update(|s, _| s.take_root = true);
    press(&mut rt, "n");
    assert_eq!(rt.state().window, ["k", "m"]);
}

#[test]
fn the_window_handler_is_not_asked_for_keys_the_defaults_dealt_with() {
    let mut rt = runtime();
    rt.frame();
    // Tab moves the focus, to the field and then the button; Enter presses it.
    assert!(press(&mut rt, "Tab"));
    assert!(press(&mut rt, "Tab"));
    assert_eq!(rt.focused().map(|k| k.to_string()), Some("button".into()));
    assert!(press(&mut rt, "Enter"));
    assert_eq!(rt.state().pressed, 1);
    assert!(rt.state().window.is_empty(), "{:?}", rt.state().window);
    // The root saw them first, as with any key that reaches it.
    assert_eq!(rt.state().root, ["Tab", "Tab", "Enter"]);
}

#[test]
fn the_window_handler_can_ask_for_things_like_any_handler() {
    let mut rt = runtime();
    rt.frame();
    press(&mut rt, "/");
    assert_eq!(rt.focused().map(|k| k.to_string()), Some("name".into()));
    press(&mut rt, "h");
    press(&mut rt, "i");
    assert_eq!(rt.state().name, "hi");
}

#[test]
fn a_runtime_without_a_window_handler_behaves_as_before() {
    let mut rt = Runtime::new(Keys::default(), view, (300.0, 200.0), 1.0, false);
    assert!(!press(&mut rt, "k"));
    assert_eq!(rt.state().root, ["k"]);
}
