//! What a handler can ask of the window (`Act`), and the window following the system: focus,
//! scheme, reduced motion, the clipboard, hover after a layout change, and `memo`'s limits.

use serde_json::Value;
use weft::{
    Color, Cx, DragEvent, El, KeyEvent, Runtime, Scheme, SchemeChoice, Theme, WheelEvent, col, el,
    memo, row, text,
};
use weft_gfx::Cmd;

const RING: Color = Color::new(0.0, 0.0, 1.0, 1.0);

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

fn flag(rt: &mut Runtime<Ui>, key: &str, name: &str) -> bool {
    find(&rt.tree(), key).unwrap_or_else(|| panic!("no {key}"))[name] == true
}

#[derive(Default)]
struct Ui {
    /// Shows the element `late` (and enables `gate`).
    open: bool,
    log: Vec<String>,
}

fn button(key: &'static str) -> El<Ui> {
    el().key(key).size(40.0, 20.0).focusable()
}

fn ui(s: &Ui, cx: &Cx) -> El<Ui> {
    let mut late = col().gap(4.0);
    if s.open {
        late = late.child(button("late"));
    }
    col()
        .key("root")
        .gap(8.0)
        .child(
            button("a")
                .on_press_with(|_, a| a.focus("b"))
                .on_key_with(|s, a, ev| {
                    s.log.push(format!("a {}", ev.key));
                    match ev.key.as_str() {
                        "n" => a.focus_next(),
                        "p" => a.focus_prev(),
                        "x" => a.blur(),
                        _ => return false,
                    }
                    true
                }),
        )
        .child(button("b").on_press_with(|_, a| {
            a.focus("c");
            a.focus("a");
            a.focus("c");
        }))
        .child(button("c"))
        .child(button("gate").disabled(!s.open))
        .child(button("enabler").on_press_with(|s, a| {
            s.open = true;
            a.focus("gate");
        }))
        .child(button("opener").on_press_with(|s, a| {
            s.open = true;
            a.focus("late");
        }))
        .child(button("closer").on_press_with(|s, a| {
            s.open = false;
            a.focus("nowhere");
        }))
        .child(late)
        .child(text(format!("{:?}", cx.scheme())).key("scheme"))
}

fn rt() -> Runtime<Ui> {
    Runtime::new(Ui::default(), ui, (200.0, 300.0), 1.0, false)
}

#[test]
fn a_handler_moves_the_focus_to_another_key() {
    let mut rt = rt();
    assert_eq!(rt.focused(), None);
    assert!(rt.press_key("a"));
    assert_eq!(rt.focused().unwrap().as_str(), "b");
    assert!(flag(&mut rt, "b", "focused"));
    assert!(!flag(&mut rt, "a", "focused"));

    // Requests are done in the order they were made: b asks for c, a, c.
    assert!(rt.press_key("b"));
    assert_eq!(rt.focused().unwrap().as_str(), "c");
}

#[test]
fn a_press_with_the_pointer_can_move_the_focus_too() {
    let mut rt = rt();
    let c = rt.rect_of("a").unwrap().center();
    rt.press_at(c.x, c.y);
    assert_eq!(rt.focused().unwrap().as_str(), "b");
}

#[test]
fn the_keyboard_moves_the_focus_next_previous_and_away() {
    let mut rt = rt();
    rt.focus("a");
    rt.key_down(&KeyEvent::new("n"));
    assert_eq!(rt.focused().unwrap().as_str(), "b");

    // Backwards from the first wraps to the last one that can take it (`gate` is disabled and
    // `late` is not there).
    rt.focus("a");
    rt.key_down(&KeyEvent::new("p"));
    assert_eq!(rt.focused().unwrap().as_str(), "closer");

    rt.focus("a");
    rt.key_down(&KeyEvent::new("x"));
    assert_eq!(rt.focused(), None);
    assert!(!flag(&mut rt, "a", "focused"));
    assert_eq!(rt.state().log, ["a n", "a p", "a x"]);
}

#[test]
fn the_ring_shows_for_the_focus_a_key_gave_and_not_for_the_one_a_press_gave() {
    fn view(_: &(), _: &Cx) -> El<()> {
        col()
            .child(
                el().key("a")
                    .size(40.0, 20.0)
                    .focusable()
                    .focus_ring(RING)
                    .on_key_with(|_, a, _| {
                        a.focus("b");
                        true
                    }),
            )
            .child(
                el().key("b")
                    .size(40.0, 20.0)
                    .focusable()
                    .focus_ring(RING)
                    .on_press_with(|_, a| a.focus("a")),
            )
    }
    let rings = |rt: &mut Runtime<()>| {
        rt.frame()
            .cmds
            .iter()
            .filter(|c| matches!(c, Cmd::Border { colors, .. } if colors.top == RING))
            .count()
    };
    let mut rt = Runtime::new((), view, (100.0, 100.0), 1.0, false);
    rt.key_down(&KeyEvent::new("Tab"));
    assert_eq!(rt.focused().unwrap().as_str(), "a");
    assert_eq!(rings(&mut rt), 1);
    rt.key_down(&KeyEvent::new("k"));
    assert_eq!(rt.focused().unwrap().as_str(), "b");
    assert_eq!(rings(&mut rt), 1, "a key moved it: the ring shows on b");

    let c = rt.rect_of("b").unwrap().center();
    rt.press_at(c.x, c.y);
    assert_eq!(rt.focused().unwrap().as_str(), "a");
    assert_eq!(rings(&mut rt), 0, "a press moved it: no ring");
}

#[test]
fn a_request_for_an_element_the_handler_adds_or_enables_waits_for_the_view() {
    // `late` does not exist until the handler's state change has been through the view.
    let mut rt = rt();
    assert!(rt.rect_of("late").is_none());
    assert!(rt.press_key("opener"));
    assert!(rt.state().open);
    assert_eq!(rt.focused().unwrap().as_str(), "late");
    assert!(flag(&mut rt, "late", "focused"));

    // `gate` is disabled until the handler's own change of state enables it.
    let mut rt = Runtime::new(Ui::default(), ui, (200.0, 300.0), 1.0, false);
    assert!(flag(&mut rt, "gate", "disabled"));
    assert!(!rt.focus("gate"), "refused while disabled");
    assert!(rt.press_key("enabler"));
    assert_eq!(rt.focused().unwrap().as_str(), "gate");
    assert!(!flag(&mut rt, "gate", "disabled"));
}

#[test]
fn a_request_that_cannot_be_met_is_dropped_and_does_not_linger() {
    let mut rt = rt();
    rt.focus("a");
    assert!(rt.press_key("closer"));
    assert_eq!(
        rt.focused().unwrap().as_str(),
        "a",
        "nothing has the key `nowhere`"
    );
    // The view runs again with other state; the dropped request does not come back.
    assert!(rt.press_key("opener"));
    assert_eq!(rt.focused().unwrap().as_str(), "late");
    assert!(rt.press_key("closer"));
    // `late` is gone and the focus with it; `nowhere` still does not exist.
    assert_eq!(rt.focused(), None);
}

// ---- Every kind of handler gets an Act ----

fn kinds(_: &(), _: &Cx) -> El<()> {
    row()
        .child(
            el().key("press")
                .size(30.0, 30.0)
                .on_press_with(|_, a| a.copy("press")),
        )
        .child(
            el().key("hover")
                .size(30.0, 30.0)
                .on_hover_with(|_, a, on| a.copy(format!("hover {on}"))),
        )
        .child(
            el().key("drag")
                .size(30.0, 30.0)
                .on_drag_with(|_, a, e: DragEvent| a.copy(format!("drag {:?}", e.phase))),
        )
        .child(
            el().key("wheel")
                .size(30.0, 30.0)
                .on_wheel_with(|_, a, e: WheelEvent| a.copy(format!("wheel {}", e.dy))),
        )
        .child(
            el().key("keys")
                .size(30.0, 30.0)
                .focusable()
                .on_key_with(|_, a, ev: &KeyEvent| {
                    a.copy(format!("key {}", ev.key));
                    true
                }),
        )
}

#[test]
fn every_kind_of_handler_can_act() {
    let mut rt = Runtime::new((), kinds, (300.0, 100.0), 1.0, false);
    let at = |rt: &mut Runtime<()>, key: &str| rt.rect_of(key).unwrap().center();

    assert!(rt.press_key("press"));
    assert_eq!(rt.clipboard().as_deref(), Some("press"));

    let h = at(&mut rt, "hover");
    rt.pointer_move(h.x, h.y);
    assert_eq!(rt.clipboard().as_deref(), Some("hover true"));
    rt.pointer_move(290.0, 90.0);
    assert_eq!(rt.clipboard().as_deref(), Some("hover false"));

    let d = at(&mut rt, "drag");
    rt.pointer_down(d.x, d.y);
    assert_eq!(rt.clipboard().as_deref(), Some("drag Start"));
    rt.pointer_up(d.x, d.y);
    assert_eq!(rt.clipboard().as_deref(), Some("drag End"));

    let w = at(&mut rt, "wheel");
    assert!(rt.wheel(w.x, w.y, 0.0, -7.0));
    assert_eq!(rt.clipboard().as_deref(), Some("wheel -7"));

    assert!(rt.focus("keys"));
    rt.key_down(&KeyEvent::new("q"));
    assert_eq!(rt.clipboard().as_deref(), Some("key q"));
}

// ---- Clipboard ----

#[test]
fn copy_reaches_the_in_memory_clipboard_and_not_the_systems() {
    fn view(_: &(), _: &Cx) -> El<()> {
        col().child(el().key("c").size(20.0, 20.0).on_press_with(|_, a| {
            a.copy("first");
            a.copy(String::from("second"));
        }))
    }
    let mut rt = Runtime::new((), view, (100.0, 100.0), 1.0, false);
    assert_eq!(rt.clipboard(), None, "nothing copied yet");
    assert!(rt.press_key("c"));
    assert_eq!(
        rt.clipboard().as_deref(),
        Some("second"),
        "the last copy wins"
    );

    // A second runtime has a clipboard of its own.
    let other = Runtime::new((), view, (100.0, 100.0), 1.0, false);
    assert_eq!(other.clipboard(), None);
}

// ---- The scheme ----

#[test]
fn the_app_s_scheme_wins_over_the_system_until_it_follows_the_system_again() {
    let mut rt = rt();
    let said = |rt: &mut Runtime<Ui>| {
        find(&rt.tree(), "scheme").unwrap()["text"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(said(&mut rt), "Light");

    // The system goes dark and the view sees it.
    rt.set_dark(true);
    assert_eq!(said(&mut rt), "Dark");
    assert_eq!(rt.scheme_choice(), SchemeChoice::System);

    // The app says light: it stays light when the system flips either way.
    rt.set_scheme(Scheme::Light);
    assert_eq!(said(&mut rt), "Light");
    rt.set_dark(false);
    assert_eq!(said(&mut rt), "Light");
    rt.set_dark(true);
    assert_eq!(said(&mut rt), "Light");

    // Back to the system: it follows what the system is now, and then follows it.
    rt.set_scheme(SchemeChoice::System);
    assert_eq!(said(&mut rt), "Dark");
    rt.set_dark(false);
    assert_eq!(said(&mut rt), "Light");

    // An explicit dark holds against a light system.
    rt.set_scheme(Scheme::Dark);
    assert_eq!(said(&mut rt), "Dark");
    rt.set_dark(true);
    rt.set_dark(false);
    assert_eq!(said(&mut rt), "Dark");
}

struct Look;

fn look(_: &Look, cx: &Cx) -> El<Look> {
    let t = cx.theme();
    col()
        .fill(t.colors.page)
        .child(text(format!("{:?} {}", cx.scheme(), cx.reduced_motion())).key("seen"))
        .child(
            el().key("light")
                .size(30.0, 20.0)
                .on_press_with(|_, a| a.set_scheme(Scheme::Light)),
        )
        .child(
            el().key("dark")
                .size(30.0, 20.0)
                .on_press_with(|_, a| a.set_scheme(Scheme::Dark)),
        )
        .child(
            el().key("system")
                .size(30.0, 20.0)
                .on_press_with(|_, a| a.set_scheme(SchemeChoice::System)),
        )
        .child(el().key("teal").size(30.0, 20.0).on_press_with(|_, a| {
            a.set_theme(Theme::light().with_accent(Color::new(0.0, 0.6, 0.6, 1.0)))
        }))
        .child(
            el().key("calm")
                .size(30.0, 20.0)
                .on_press_with(|_, a| a.set_reduced_motion(true)),
        )
        .child(
            el().key("lively")
                .size(30.0, 20.0)
                .on_press_with(|_, a| a.set_reduced_motion(false)),
        )
}

#[test]
fn a_handler_sets_the_scheme_the_theme_and_reduced_motion() {
    let mut rt = Runtime::new(Look, look, (200.0, 200.0), 1.0, false);
    let seen = |rt: &mut Runtime<Look>| {
        find(&rt.tree(), "seen").unwrap()["text"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(seen(&mut rt), "Light false");

    // The system is dark; the app presses the light button, and it holds.
    rt.set_dark(true);
    assert_eq!(seen(&mut rt), "Dark false");
    assert!(rt.press_key("light"));
    assert_eq!(seen(&mut rt), "Light false");
    rt.set_dark(false);
    rt.set_dark(true);
    assert_eq!(seen(&mut rt), "Light false");
    assert!(rt.press_key("system"));
    assert_eq!(seen(&mut rt), "Dark false");
    assert!(rt.press_key("dark"));
    rt.set_dark(false);
    assert_eq!(seen(&mut rt), "Dark false");

    assert!(rt.press_key("teal"));
    assert_eq!(rt.theme().colors.accent, Color::new(0.0, 0.6, 0.6, 1.0));
    assert_eq!(seen(&mut rt), "Light false");

    assert!(rt.press_key("calm"));
    assert!(rt.reduced_motion());
    assert_eq!(seen(&mut rt), "Light true");
    assert!(rt.press_key("lively"));
    assert!(!rt.reduced_motion());
    assert_eq!(seen(&mut rt), "Light false");
}

#[test]
fn the_window_tells_the_runtime_the_system_s_appearance_and_reduced_motion() {
    use weft_platform::Scene;
    let mut rt = Runtime::new(Look, look, (200.0, 200.0), 1.0, false);
    let seen = |rt: &mut Runtime<Look>| {
        find(&rt.tree(), "seen").unwrap()["text"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(seen(&mut rt), "Light false");
    Scene::set_dark(&mut rt, true);
    Scene::set_reduced_motion(&mut rt, true);
    assert_eq!(seen(&mut rt), "Dark true");

    // What the app chose holds against what the window says next.
    assert!(rt.press_key("light"));
    Scene::set_dark(&mut rt, false);
    Scene::set_dark(&mut rt, true);
    assert_eq!(seen(&mut rt), "Light true");
    Scene::set_reduced_motion(&mut rt, false);
    assert_eq!(seen(&mut rt), "Light false");
}

// ---- Scrolling, frames ----

#[test]
fn scroll_into_view_is_recorded_for_the_scroll_views_to_come() {
    fn view(_: &(), _: &Cx) -> El<()> {
        col()
            .child(
                el().key("a")
                    .size(20.0, 20.0)
                    .on_press_with(|_, a| a.scroll_into_view("row 40")),
            )
            .child(el().key("b").size(20.0, 20.0).on_press_with(|_, a| {
                a.scroll_into_view("row 1");
                a.scroll_into_view("row 2");
            }))
    }
    let mut rt = Runtime::new((), view, (100.0, 100.0), 1.0, false);
    assert_eq!(rt.scroll_request(), None);
    assert!(rt.press_key("a"));
    assert_eq!(rt.scroll_request().map(|k| k.as_str()), Some("row 40"));
    assert!(rt.press_key("b"));
    assert_eq!(
        rt.scroll_request().map(|k| k.as_str()),
        Some("row 2"),
        "the latest wins"
    );
    assert_eq!(rt.take_scroll_request().unwrap().as_str(), "row 2");
    assert_eq!(rt.scroll_request(), None);
}

#[test]
fn a_requested_frame_is_a_dirty_one() {
    fn view(_: &(), _: &Cx) -> El<()> {
        col().child(
            el().key("a")
                .size(20.0, 20.0)
                .on_press_with(|_, a| a.request_frame()),
        )
    }
    let mut rt = Runtime::new((), view, (100.0, 100.0), 1.0, false);
    rt.frame();
    assert!(!rt.is_dirty());
    let lists = rt.stats().lists_built;
    assert!(rt.press_key("a"));
    assert!(rt.is_dirty());
    rt.frame();
    assert_eq!(rt.stats().lists_built, lists + 1);
}

// ---- Hover after a layout change ----

#[derive(Default)]
struct Slide {
    /// Pushes the target down by this much.
    push: f32,
    hovers: Vec<bool>,
}

fn slide(s: &Slide, _: &Cx) -> El<Slide> {
    col()
        .child(el().key("spacer").w(100.0).h(s.push))
        .child(
            el().key("target")
                .size(100.0, 40.0)
                .on_hover(|s: &mut Slide, on| s.hovers.push(on))
                .child(el().key("inner").size(10.0, 10.0)),
        )
        .child(
            el().key("grow")
                .size(30.0, 10.0)
                .on_press(|s: &mut Slide| s.push = 50.0),
        )
        .child(
            el().key("shrink")
                .size(30.0, 10.0)
                .on_press(|s: &mut Slide| s.push = 0.0),
        )
}

#[test]
fn an_element_that_moves_under_a_resting_pointer_becomes_hovered_with_no_pointer_event() {
    let mut rt = Runtime::new(Slide::default(), slide, (200.0, 200.0), 1.0, false);
    // The pointer rests at y = 70: below the target (0..40) for now.
    rt.pointer_move(50.0, 70.0);
    let tree = rt.tree();
    assert!(find(&tree, "target").unwrap().get("hovered").is_none());
    assert!(rt.state().hovers.is_empty());

    // A layout change (the spacer grows) puts the target under the pointer. No pointer event.
    assert!(rt.press_key("grow"));
    let tree = rt.tree();
    assert_eq!(find(&tree, "target").unwrap()["hovered"], true);
    assert_eq!(rt.state().hovers, [true]);

    // And away again, the same way.
    assert!(rt.press_key("shrink"));
    let tree = rt.tree();
    assert!(find(&tree, "target").unwrap().get("hovered").is_none());
    assert_eq!(rt.state().hovers, [true, false]);
}

#[test]
fn a_resize_that_moves_things_tests_hover_again_too() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        let (w, _) = cx.size();
        row()
            .child(el().key("filler").w(w - 100.0).h(50.0))
            .child(el().key("edge").size(100.0, 50.0))
    }
    let mut rt = Runtime::new((), view, (300.0, 100.0), 1.0, false);
    rt.pointer_move(250.0, 20.0);
    assert_eq!(find(&rt.tree(), "edge").unwrap()["hovered"], true);
    rt.resize((500.0, 100.0), 1.0);
    let tree = rt.tree();
    assert!(find(&tree, "edge").unwrap().get("hovered").is_none());
    assert_eq!(find(&tree, "filler").unwrap()["hovered"], true);
}

#[test]
fn hover_that_keeps_moving_its_own_element_does_not_loop() {
    // Entering the target pushes it away, leaving it pulls it back: each test of hover changes
    // the layout. The runtime stops after a few rounds and carries on at the next input.
    #[derive(Default)]
    struct Flip {
        away: bool,
        hovers: u32,
    }
    fn view(s: &Flip, _: &Cx) -> El<Flip> {
        col()
            .child(el().w(10.0).h(if s.away { 100.0 } else { 0.0 }))
            .child(
                el().key("t")
                    .size(100.0, 100.0)
                    .on_hover(|s: &mut Flip, _| {
                        s.away = !s.away;
                        s.hovers += 1;
                    }),
            )
    }
    let mut rt = Runtime::new(Flip::default(), view, (200.0, 300.0), 1.0, false);
    rt.pointer_move(50.0, 50.0);
    let _ = rt.tree();
    assert!(rt.state().hovers >= 1);
    assert!(rt.state().hovers < 20, "bounded: {}", rt.state().hovers);
}

// ---- memo ----

#[test]
#[should_panic(expected = "memo")]
fn styling_chained_after_memo_is_refused() {
    let _: El<()> = memo("m", 1, || el().size(10.0, 10.0)).fill(Color::WHITE);
}

#[test]
#[should_panic(expected = "memo")]
fn a_child_chained_after_memo_is_refused() {
    let _: El<()> = memo("m", 1, el).child(el());
}

#[test]
#[should_panic(expected = "memo")]
fn a_handler_chained_after_memo_is_refused() {
    let _: El<()> = memo("m", 1, el).on_press(|_: &mut ()| {});
}

#[test]
fn a_key_chained_after_memo_is_the_memos_key() {
    fn view(_: &(), _: &Cx) -> El<()> {
        col().child(memo("old", 1, || el().size(10.0, 10.0)).key("new"))
    }
    let mut rt = Runtime::new((), view, (100.0, 100.0), 1.0, false);
    assert!(rt.rect_of("new").is_some());
    assert!(rt.rect_of("old").is_none());
}
