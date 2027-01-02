//! Pointer, focus and keys with no window: what a person would see and what state they reach.

use serde_json::Value;
use weft_core::{
    Align, Color, Cursor, Cx, DragEvent, DragPhase, El, GestureEvent, GesturePhase, GestureStep,
    Justify, KeyEvent, Point, Runtime, Size, WheelEvent, col, el, row, text, text_field,
};
use weft_gfx::{Cmd, DisplayList, Paint};

const OFF: Color = Color::new(0.8, 0.1, 0.1, 1.0);
const HOVER: Color = Color::new(0.1, 0.7, 0.1, 1.0);
const PRESSED: Color = Color::new(0.9, 0.7, 0.0, 1.0);
const RING: Color = Color::new(0.0, 0.0, 1.0, 1.0);

#[derive(Default)]
struct Ui {
    on: bool,
    presses: u32,
    log: Vec<String>,
    /// The second switch is disabled while this is true.
    locked: bool,
    drags: Vec<DragEvent>,
    wheels: Vec<WheelEvent>,
    gestures: Vec<GestureStep>,
}

fn switch(key: &'static str, disabled: bool) -> El<Ui> {
    row()
        .key(key)
        .size(50.0, 30.0)
        .pad(3.0)
        .radius(15.0)
        .fill(OFF)
        .hover_fill(HOVER)
        .pressed_fill(PRESSED)
        .focus_ring(RING)
        .cursor(Cursor::Pointer)
        .focusable()
        .disabled(disabled)
        .align(Align::Center)
        .justify(Justify::Start)
        .on_press(move |s: &mut Ui| {
            s.on = !s.on;
            s.presses += 1;
            s.log.push(format!("press {key}"));
        })
        .child(
            el().key("knob")
                .size(24.0, 24.0)
                .radius(12.0)
                .fill(Color::WHITE),
        )
}

fn ui(s: &Ui, _: &Cx) -> El<Ui> {
    col()
        .key("outer")
        .pad(20.0)
        .gap(20.0)
        .fill(Color::WHITE)
        .on_key(|s: &mut Ui, k: &KeyEvent| {
            s.log.push(format!("outer {}", k.key));
            k.key == "o"
        })
        .child(switch("switch", false))
        .child(switch("locked", s.locked))
        .child(
            el().key("pad")
                .size(100.0, 60.0)
                .cursor(Cursor::Grab)
                .on_drag(|s: &mut Ui, e| s.drags.push(e))
                .on_wheel(|s: &mut Ui, e| s.wheels.push(e))
                .on_gesture(|s: &mut Ui, e| s.gestures.push(*e))
                .child(
                    el().key("inner")
                        .size(20.0, 20.0)
                        .cursor(Cursor::Text)
                        .on_key(|s: &mut Ui, k: &KeyEvent| {
                            s.log.push(format!("inner {}", k.key));
                            k.key == "i"
                        }),
                ),
        )
}

fn rt() -> Runtime<Ui> {
    Runtime::new(Ui::default(), ui, (300.0, 300.0), 1.0, false)
}

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

fn fills(list: &DisplayList, color: Color) -> usize {
    list.cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Rect { paint: Paint::Solid(p), .. } if *p == color))
        .count()
}

fn rings(list: &DisplayList) -> usize {
    list.cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Border { colors, .. } if colors.top == RING))
        .count()
}

/// The picture, or `None` when the machine has no GPU and says so (`WEFT_NO_GPU=1`).
fn picture(rt: &mut Runtime<Ui>) -> Option<weft_core::RgbaImage> {
    match rt.snapshot() {
        Ok(image) => Some(image),
        Err(e) if std::env::var_os("WEFT_NO_GPU").is_some() => {
            eprintln!("SKIPPED picture check: WEFT_NO_GPU is set ({e})");
            None
        }
        Err(e) => panic!("no picture: {e}"),
    }
}

fn px(image: &weft_core::RgbaImage, x: f32, y: f32) -> [u8; 3] {
    let i = (y as usize * image.width as usize + x as usize) * 4;
    [image.data[i], image.data[i + 1], image.data[i + 2]]
}

fn near(a: [u8; 3], c: Color) -> bool {
    let want = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as i32);
    a.iter()
        .zip(want)
        .all(|(&a, w)| (i32::from(a) - w).abs() <= 3)
}

#[test]
fn down_and_up_on_the_switch_flips_it() {
    let mut rt = rt();
    let c = rt.rect_of("switch").unwrap().center();
    rt.pointer_down(c.x, c.y);
    assert!(!rt.state().on, "it flips on release, not on press");
    assert!(rt.pointer_up(c.x, c.y));
    assert!(rt.state().on);
    assert_eq!(rt.state().presses, 1);

    // On the knob, which has no handler: the switch's runs.
    let k = rt.rect_of("knob").unwrap().center();
    rt.pointer_down(k.x, k.y);
    assert!(rt.pointer_up(k.x, k.y));
    assert!(!rt.state().on);
}

#[test]
fn down_move_off_up_does_not_press() {
    let mut rt = rt();
    let r = rt.rect_of("switch").unwrap();
    let c = r.center();
    rt.pointer_down(c.x, c.y);
    rt.pointer_move(r.right() + 40.0, c.y);
    assert!(!rt.pointer_up(r.right() + 40.0, c.y));
    assert_eq!(rt.state().presses, 0);

    // Leaving, and not coming back, then a release elsewhere: still nothing, whatever the
    // pointer did on the way.
    rt.pointer_down(c.x, c.y);
    rt.pointer_move(r.right() + 40.0, c.y);
    rt.pointer_move(r.right() + 60.0, c.y + 10.0);
    assert!(!rt.pointer_up(r.right() + 60.0, c.y + 10.0));
    assert_eq!(rt.state().presses, 0);

    // The button went up while the pointer was out of the window.
    rt.pointer_down(c.x, c.y);
    rt.pointer_leave();
    assert!(!rt.pointer_up(r.right() + 40.0, c.y));
    assert_eq!(rt.state().presses, 0);

    // Down on one element, up on another: nothing.
    let other = rt.rect_of("locked").unwrap().center();
    rt.pointer_down(c.x, c.y);
    assert!(!rt.pointer_up(other.x, other.y));
    assert_eq!(rt.state().presses, 0);

    // An up with no down is no press.
    assert!(!rt.pointer_up(c.x, c.y));
}

#[test]
fn a_press_arms_again_when_the_pointer_comes_back_with_the_button_down() {
    let mut rt = rt();
    let r = rt.rect_of("switch").unwrap();
    let c = r.center();
    let off = (r.right() + 40.0, c.y);

    // Down, off, back, up: it presses, and the pressed fill follows the pointer out and in.
    rt.pointer_down(c.x, c.y);
    assert_eq!(fills(rt.frame(), PRESSED), 1);
    rt.pointer_move(off.0, off.1);
    assert_eq!(
        fills(rt.frame(), PRESSED),
        0,
        "off the element it is not pressed"
    );
    rt.pointer_move(c.x, c.y);
    assert_eq!(fills(rt.frame(), PRESSED), 1, "back on it, pressed again");
    assert!(rt.pointer_up(c.x, c.y));
    assert_eq!(rt.state().presses, 1);
    assert_eq!(fills(rt.frame(), PRESSED), 0);

    // Down, off, up: no press.
    rt.pointer_down(c.x, c.y);
    rt.pointer_move(off.0, off.1);
    assert!(!rt.pointer_up(off.0, off.1));
    assert_eq!(rt.state().presses, 1);

    // Off and back and off again, then up: no press either.
    rt.pointer_down(c.x, c.y);
    rt.pointer_move(off.0, off.1);
    rt.pointer_move(c.x, c.y);
    rt.pointer_move(off.0, off.1);
    assert!(!rt.pointer_up(off.0, off.1));
    assert_eq!(rt.state().presses, 1);

    // Out of the window and back in, still down.
    rt.pointer_down(c.x, c.y);
    rt.pointer_leave();
    rt.pointer_move(c.x, c.y);
    assert!(rt.pointer_up(c.x, c.y));
    assert_eq!(rt.state().presses, 2);
}

#[test]
fn hover_and_pressed_fills_show_in_the_list_and_the_picture() {
    let mut rt = rt();
    let r = rt.rect_of("switch").unwrap();
    let c = r.center();
    // A point on the track, clear of the knob (which sits at the left when off).
    let track = (r.right() - 6.0, c.y);
    assert_eq!(fills(rt.frame(), HOVER), 0);
    if let Some(img) = picture(&mut rt) {
        assert!(
            near(px(&img, track.0, track.1), OFF),
            "{:?}",
            px(&img, track.0, track.1)
        );
    }

    rt.pointer_move(c.x, c.y);
    assert!(rt.is_dirty());
    assert_eq!(fills(rt.frame(), HOVER), 1);
    if let Some(img) = picture(&mut rt) {
        assert!(near(px(&img, track.0, track.1), HOVER));
    }

    rt.pointer_down(c.x, c.y);
    assert_eq!(fills(rt.frame(), PRESSED), 1);
    assert_eq!(fills(rt.frame(), HOVER), 0);
    if let Some(img) = picture(&mut rt) {
        assert!(near(px(&img, track.0, track.1), PRESSED));
    }

    // Moving off while held drops the pressed look and the hover look.
    rt.pointer_move(r.right() + 40.0, c.y);
    assert_eq!(fills(rt.frame(), PRESSED), 0);
    assert_eq!(fills(rt.frame(), HOVER), 0);
    assert_eq!(fills(rt.frame(), OFF), 2, "both switches are plain again");

    rt.pointer_leave();
    rt.pointer_up(0.0, 0.0);
}

#[test]
fn pointer_moves_that_change_nothing_visible_ask_for_no_frame() {
    let mut rt = rt();
    rt.frame();
    let lists = rt.stats().lists_built;
    rt.pointer_move(290.0, 290.0);
    rt.pointer_move(280.0, 285.0);
    assert!(!rt.is_dirty());
    assert_eq!(rt.stats().lists_built, lists);
    let c = rt.rect_of("switch").unwrap().center();
    rt.pointer_move(c.x, c.y);
    assert!(rt.is_dirty(), "over something with a hover fill");
}

#[test]
fn a_disabled_element_ignores_presses() {
    // Enabled, the second switch presses.
    let mut open = rt();
    assert!(open.press_key("locked"));
    assert_eq!(open.state().presses, 1);

    let r = open.rect_of("locked").unwrap();
    let mut rt = Runtime::new(
        Ui {
            locked: true,
            ..Ui::default()
        },
        ui,
        (300.0, 300.0),
        1.0,
        false,
    );
    let c = r.center();
    rt.pointer_down(c.x, c.y);
    assert!(!rt.pointer_up(c.x, c.y));
    assert!(!rt.press_key("locked"));
    assert!(!rt.press_at(c.x, c.y));
    assert!(!rt.focus("locked"), "and it takes no focus");
    assert_eq!(rt.focused(), None);
    assert_eq!(rt.state().presses, 0);

    let tree = rt.tree();
    let locked = find(&tree, "locked").unwrap();
    assert_eq!(locked["disabled"], true);
    assert!(locked.get("focusable").is_none());
    assert_eq!(
        locked["children"][0]["disabled"], true,
        "what is inside is disabled too"
    );
    let sw = find(&tree, "switch").unwrap();
    assert_eq!(sw["focusable"], true);
    assert!(sw.get("disabled").is_none());

    // No hover look on it either.
    rt.pointer_move(c.x, c.y);
    assert_eq!(fills(rt.frame(), HOVER), 0);
}

#[test]
fn a_drag_reports_the_distance_since_the_press() {
    let mut rt = rt();
    let r = rt.rect_of("pad").unwrap();
    let (x, y) = (r.x + 10.0, r.y + 10.0);
    // The press lands on the pad's child, which has no drag handler: the pad's gets it.
    let inner = rt.rect_of("inner").unwrap().center();
    rt.pointer_down(inner.x, inner.y);
    rt.pointer_move(inner.x + 5.0, inner.y + 2.0);
    // Wherever the pointer goes, the drag follows it.
    rt.pointer_move(x + 200.0, y + 100.0);
    rt.pointer_up(x + 200.0, y + 100.0);
    rt.pointer_move(0.0, 0.0);

    let d = &rt.state().drags;
    let phases: Vec<_> = d.iter().map(|e| e.phase).collect();
    assert_eq!(
        phases,
        [
            DragPhase::Start,
            DragPhase::Move,
            DragPhase::Move,
            DragPhase::End
        ]
    );
    assert_eq!((d[0].dx, d[0].dy), (0.0, 0.0));
    assert_eq!((d[1].dx, d[1].dy), (5.0, 2.0));
    let (ex, ey) = (x + 200.0 - inner.x, y + 100.0 - inner.y);
    assert_eq!((d[2].dx, d[2].dy), (ex, ey));
    assert_eq!((d[3].dx, d[3].dy), (ex, ey));
    assert_eq!(d.len(), 4, "nothing after the button went up");
}

#[test]
fn the_wheel_goes_to_the_deepest_handler_under_the_pointer() {
    let mut rt = rt();
    let pad = rt.rect_of("pad").unwrap();
    let inner = rt.rect_of("inner").unwrap().center();
    assert!(rt.wheel(inner.x, inner.y, 1.5, -12.0));
    assert_eq!(
        rt.state().wheels,
        [WheelEvent {
            dx: 1.5,
            dy: -12.0,
            mods: Default::default(),
            // From the top left of the element whose handler ran, not of the one under it.
            at: Point::new(inner.x - pad.x, inner.y - pad.y),
            size: Size::new(pad.w, pad.h),
        }]
    );
    assert!(
        !rt.wheel(290.0, 290.0, 0.0, 5.0),
        "over nothing that listens"
    );
    assert_eq!(rt.state().wheels.len(), 1);
}

#[test]
fn a_gesture_says_where_it_is_from_the_corner_of_the_element_that_hears_it() {
    let mut rt = rt();
    let pad = rt.rect_of("pad").unwrap();
    let inner = rt.rect_of("inner").unwrap().center();
    assert!(rt.gesture(&GestureEvent::pinch(GesturePhase::Begin, inner, 1.5)));
    let step = rt.state().gestures[0];
    assert_eq!(step.at, Point::new(inner.x - pad.x, inner.y - pad.y));
    assert_eq!(step.size, Size::new(pad.w, pad.h));
    assert_eq!(step.pinch(), Some(1.5));
}

#[test]
fn the_cursor_is_the_deepest_hovered_ones_and_hover_events_pair_up() {
    let mut rt = rt();
    assert_eq!(rt.cursor(), Cursor::Default);
    let sw = rt.rect_of("switch").unwrap().center();
    rt.pointer_move(sw.x, sw.y);
    assert_eq!(rt.cursor(), Cursor::Pointer);
    let inner = rt.rect_of("inner").unwrap().center();
    rt.pointer_move(inner.x, inner.y);
    assert_eq!(rt.cursor(), Cursor::Text);
    let pad = rt.rect_of("pad").unwrap();
    rt.pointer_move(pad.right() - 3.0, pad.bottom() - 3.0);
    assert_eq!(
        rt.cursor(),
        Cursor::Grab,
        "the child names none, the pad does"
    );
    rt.pointer_leave();
    assert_eq!(rt.cursor(), Cursor::Default);
}

#[test]
fn on_hover_tells_enter_and_leave() {
    struct H(Vec<bool>);
    fn view(_: &H, _: &Cx) -> El<H> {
        col().child(
            el().key("a")
                .size(50.0, 50.0)
                .on_hover(|s: &mut H, on| s.0.push(on)),
        )
    }
    let mut rt = Runtime::new(H(Vec::new()), view, (100.0, 100.0), 1.0, false);
    rt.pointer_move(10.0, 10.0);
    rt.pointer_move(20.0, 20.0);
    assert_eq!(rt.state().0, [true]);
    rt.pointer_move(80.0, 80.0);
    assert_eq!(rt.state().0, [true, false]);
    rt.pointer_move(10.0, 10.0);
    rt.pointer_leave();
    assert_eq!(rt.state().0, [true, false, true, false]);
}

fn three(locked_middle: bool) -> Runtime<bool> {
    fn view(locked: &bool, _: &Cx) -> El<bool> {
        row()
            .gap(10.0)
            .child(el().key("1").size(40.0, 20.0).focusable())
            .child(el().key("2").size(40.0, 20.0).focusable().disabled(*locked))
            .child(el().key("3").size(40.0, 20.0).focusable())
    }
    Runtime::new(locked_middle, view, (200.0, 100.0), 1.0, false)
}

fn focus_after(rt: &mut Runtime<bool>, ev: KeyEvent) -> Option<String> {
    rt.key_down(&ev);
    rt.focused().map(|k| k.to_string())
}

#[test]
fn tab_walks_the_focusable_elements_in_order_and_wraps() {
    let mut rt = three(true);
    let tab = || KeyEvent::new("Tab");
    assert_eq!(rt.focused(), None);
    let got: Vec<_> = (0..3)
        .map(|_| focus_after(&mut rt, tab()).unwrap())
        .collect();
    assert_eq!(got, ["1", "3", "1"], "the disabled one is skipped");

    let mut rt = three(true);
    let back = || KeyEvent::new("Tab").shift();
    let got: Vec<_> = (0..3)
        .map(|_| focus_after(&mut rt, back()).unwrap())
        .collect();
    assert_eq!(
        got,
        ["3", "1", "3"],
        "Shift+Tab goes the other way and wraps"
    );

    let mut rt = three(false);
    let got: Vec<_> = (0..4)
        .map(|_| focus_after(&mut rt, tab()).unwrap())
        .collect();
    assert_eq!(got, ["1", "2", "3", "1"]);
    assert_eq!(focus_after(&mut rt, back()).as_deref(), Some("3"));
    assert_eq!(focus_after(&mut rt, back()).as_deref(), Some("2"));

    let tree = rt.tree();
    assert_eq!(find(&tree, "2").unwrap()["focused"], true);
    assert!(find(&tree, "1").unwrap().get("focused").is_none());
}

#[test]
fn tab_with_nothing_to_focus_does_nothing_and_ctrl_tab_is_left_alone() {
    fn view(_: &(), _: &Cx) -> El<()> {
        col().child(el().key("a").size(10.0, 10.0))
    }
    let mut rt = Runtime::new((), view, (50.0, 50.0), 1.0, false);
    assert!(!rt.key_down(&KeyEvent::new("Tab")));
    let mut rt = three(false);
    assert!(!rt.key_down(&KeyEvent::new("Tab").ctrl()));
    assert_eq!(rt.focused(), None);
}

#[test]
fn a_focused_element_that_becomes_disabled_lets_go_of_the_focus() {
    struct Lock(bool);
    fn view(s: &Lock, _: &Cx) -> El<Lock> {
        col()
            .child(
                el().key("lock")
                    .absolute()
                    .size(5.0, 5.0)
                    .on_press(|s: &mut Lock| s.0 = true),
            )
            .child(el().key("f").size(40.0, 20.0).focusable().disabled(s.0))
    }
    let mut rt = Runtime::new(Lock(false), view, (100.0, 100.0), 1.0, false);
    assert!(rt.focus("f"));
    assert_eq!(rt.focused().unwrap().as_str(), "f");
    assert!(rt.press_key("lock"));
    rt.tree();
    assert_eq!(rt.focused(), None);
}

#[test]
fn a_press_in_a_control_goes_to_the_field_in_it() {
    fn view(off: &bool, _: &Cx) -> El<bool> {
        col().child(
            row()
                .key("box")
                .press_to_field()
                .size(200.0, 40.0)
                .child(el().key("picture").size(40.0, 40.0))
                .child(el().key("button").focusable().size(40.0, 40.0))
                .child(
                    text_field("field")
                        .value("hi")
                        .disabled(*off)
                        .size(80.0, 40.0),
                ),
        )
    }
    let mut rt = Runtime::new(false, view, (300.0, 100.0), 1.0, false);
    let press = |rt: &mut Runtime<bool>, x: f32, y: f32| {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.focused().map(|k| k.as_str().to_string())
    };
    assert_eq!(press(&mut rt, 20.0, 20.0).as_deref(), Some("field"));
    assert_eq!(press(&mut rt, 60.0, 20.0).as_deref(), Some("button"));
    assert_eq!(press(&mut rt, 190.0, 20.0).as_deref(), Some("field"));
    assert_eq!(press(&mut rt, 250.0, 80.0), None, "outside it");

    rt.update(|off, _| *off = true);
    rt.frame();
    assert_eq!(press(&mut rt, 20.0, 20.0), None, "the field is off");
}

#[test]
fn a_pointer_focus_has_no_ring_and_a_keyboard_focus_has() {
    let mut rt = rt();
    let r = rt.rect_of("switch").unwrap();
    let c = r.center();
    assert_eq!(rings(rt.frame()), 0);

    rt.pointer_down(c.x, c.y);
    rt.pointer_up(c.x, c.y);
    assert_eq!(
        rt.focused().unwrap().as_str(),
        "switch",
        "a press focuses a focusable element"
    );
    assert_eq!(rings(rt.frame()), 0, "but draws no ring");
    let ring_px = (r.x - 3.0, c.y);
    if let Some(img) = picture(&mut rt) {
        assert!(!near(px(&img, ring_px.0, ring_px.1), RING));
    }

    // Tab to the next one and back: the focus comes from the keyboard now.
    rt.key_down(&KeyEvent::new("Tab"));
    assert_eq!(rt.focused().unwrap().as_str(), "locked");
    rt.key_down(&KeyEvent::new("Tab").shift());
    assert_eq!(rt.focused().unwrap().as_str(), "switch");
    assert_eq!(rings(rt.frame()), 1);
    if let Some(img) = picture(&mut rt) {
        assert!(
            near(px(&img, ring_px.0, ring_px.1), RING),
            "{:?}",
            px(&img, ring_px.0, ring_px.1)
        );
        // Two px wide and two px off the box: the gap and the inside are not ring.
        assert!(!near(px(&img, r.x - 1.0, c.y), RING));
        assert!(!near(px(&img, r.x + 1.0, c.y), RING));
        assert!(!near(px(&img, r.x - 6.0, c.y), RING));
    }

    // A press puts it away again.
    rt.pointer_down(c.x, c.y);
    rt.pointer_up(c.x, c.y);
    assert_eq!(rings(rt.frame()), 0);
    // Pressing where nothing takes focus clears it.
    rt.pointer_down(290.0, 290.0);
    assert_eq!(rt.focused(), None);
}

#[test]
fn an_unhandled_key_goes_outward_and_a_handled_one_stops() {
    let mut rt = rt();
    assert!(!rt.focus("inner"), "not focusable");
    // Focus the switch: its only ancestor with a handler is `outer`.
    assert!(rt.focus("switch"));
    assert!(!rt.key_down(&KeyEvent::new("x")));
    assert_eq!(
        rt.state().log,
        ["outer x"],
        "no handler on the switch: the outer one saw it"
    );
    assert!(rt.key_down(&KeyEvent::new("o")));
    assert_eq!(rt.state().log, ["outer x", "outer o"]);
}

#[test]
fn keys_start_at_the_focused_element_and_stop_where_one_says_so() {
    struct Chain(Vec<String>);
    fn view(_: &Chain, _: &Cx) -> El<Chain> {
        col()
            .on_key(|s: &mut Chain, k: &KeyEvent| {
                s.0.push(format!("root {}", k.key));
                false
            })
            .child(
                col()
                    .key("mid")
                    .on_key(|s: &mut Chain, k: &KeyEvent| {
                        s.0.push(format!("mid {}", k.key));
                        k.key == "m"
                    })
                    .child(el().key("leaf").size(20.0, 20.0).focusable().on_key(
                        |s: &mut Chain, k: &KeyEvent| {
                            s.0.push(format!("leaf {}", k.key));
                            k.key == "l"
                        },
                    )),
            )
    }
    let mut rt = Runtime::new(Chain(Vec::new()), view, (100.0, 100.0), 1.0, false);
    assert!(rt.focus("leaf"));
    assert!(rt.key_down(&KeyEvent::new("l")));
    assert!(rt.key_down(&KeyEvent::new("m")));
    assert!(!rt.key_down(&KeyEvent::new("z")));
    assert_eq!(
        rt.state().0,
        ["leaf l", "leaf m", "mid m", "leaf z", "mid z", "root z"]
    );
}

#[test]
fn space_and_enter_press_the_focused_element() {
    let mut rt = rt();
    // Nothing in focus: a key has nowhere to go.
    assert!(!rt.key_down(&KeyEvent::new("Space")));
    assert!(!rt.state().on);

    assert!(rt.focus("switch"));
    assert!(rt.key_down(&KeyEvent::new("Space")));
    assert!(rt.state().on);
    assert!(rt.key_down(&KeyEvent::new("Enter")));
    assert!(!rt.state().on);
    assert!(rt.key_down(&KeyEvent::new(" ")));
    assert!(rt.state().on);
    assert_eq!(rt.state().presses, 3);

    // With the command key held, Space is somebody else's.
    assert!(!rt.key_down(&KeyEvent::new("Space").cmd()));
    assert_eq!(rt.state().presses, 3);

    // The tree and the picture follow.
    let tree = rt.tree();
    assert_eq!(find(&tree, "switch").unwrap()["focused"], true);
}

#[test]
fn an_element_that_takes_the_key_itself_is_not_pressed_by_it() {
    struct K(u32, u32);
    fn view(_: &K, _: &Cx) -> El<K> {
        el().key("b")
            .size(30.0, 30.0)
            .focusable()
            .on_press(|s: &mut K| s.0 += 1)
            .on_key(|s: &mut K, k: &KeyEvent| {
                s.1 += 1;
                k.key == "Enter"
            })
    }
    let mut rt = Runtime::new(K(0, 0), view, (50.0, 50.0), 1.0, false);
    assert!(rt.focus("b"));
    assert!(rt.key_down(&KeyEvent::new("Enter")));
    assert_eq!((rt.state().0, rt.state().1), (0, 1));
    assert!(rt.key_down(&KeyEvent::new("Space")));
    assert_eq!((rt.state().0, rt.state().1), (1, 2));
}

#[test]
fn text_is_not_focusable_by_default_and_focus_needs_a_key() {
    fn view(_: &(), _: &Cx) -> El<()> {
        col()
            .child(text("hello").key("t"))
            .child(el().size(10.0, 10.0).focusable())
    }
    let mut rt = Runtime::new((), view, (50.0, 50.0), 1.0, false);
    assert!(!rt.focus("t"));
    assert!(!rt.focus("nothing"));
    assert!(
        rt.key_down(&KeyEvent::new("Tab")),
        "an unkeyed element takes focus"
    );
    assert_eq!(rt.focused(), None, "but has no key to report");
    let tree = rt.tree();
    assert_eq!(tree["children"][1]["focused"], true);
}
