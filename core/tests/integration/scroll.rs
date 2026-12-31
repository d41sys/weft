//! Scroll views with no window: what the wheel, the keys and the bars do, what stays where it is,
//! and what a handler can ask.

use serde_json::Value;
use weft_core::{Cx, El, KeyEvent, Rect, Runtime, col, el, row};
use weft_gfx::{Cmd, Paint};

struct Ui {
    /// How many 30 px items the main scroller holds.
    n: usize,
    /// The height of the first item.
    first: f32,
    pressed: Vec<String>,
}

impl Ui {
    fn new(n: usize) -> Ui {
        Ui {
            n,
            first: 30.0,
            pressed: Vec::new(),
        }
    }
}

fn item(i: usize, h: f32) -> El<Ui> {
    el().key(format!("item {i}"))
        .h(h)
        .fill(weft_core::Color::new(0.8, 0.8, 0.9, 1.0))
        .on_press(move |s: &mut Ui| s.pressed.push(format!("item {i}")))
}

/// A 200 x 100 scroller of `n` items 30 px high, in a 400 x 300 window.
fn view(s: &Ui, _: &Cx) -> El<Ui> {
    col()
        .child(
            col()
                .key("s")
                .size(200.0, 100.0)
                .scroll_y()
                .focusable()
                .children((0..s.n).map(|i| item(i, if i == 0 { s.first } else { 30.0 }))),
        )
        .child(
            el().key("add")
                .size(60.0, 20.0)
                .focusable()
                .on_press(|s: &mut Ui| s.n += 1),
        )
}

fn runtime(n: usize) -> Runtime<Ui> {
    Runtime::new(Ui::new(n), view, (400.0, 300.0), 1.0, false)
}

fn offset(rt: &mut Runtime<Ui>, key: &str) -> f32 {
    rt.scroll_offset(key).expect("a scroll view").1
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

fn center(r: Rect) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

fn key(name: &str) -> KeyEvent {
    KeyEvent::new(name)
}

#[test]
fn the_wheel_scrolls_and_clamps() {
    let mut rt = runtime(10);
    let s = rt.rect_of("s").unwrap();
    let (x, y) = center(s);
    assert_eq!(
        rt.scroll_extent("s"),
        Some((0.0, 200.0)),
        "300 of content in 100"
    );
    // A negative dy moves the content up: further down the list.
    assert!(rt.wheel(x, y, 0.0, -50.0));
    assert_eq!(offset(&mut rt, "s"), 50.0);
    assert_eq!(rt.rect_of("item 1").unwrap().y, 30.0 - 50.0);
    assert!(rt.wheel(x, y, 0.0, -1000.0));
    assert_eq!(offset(&mut rt, "s"), 200.0, "held to the end");
    assert!(!rt.wheel(x, y, 0.0, -10.0), "nothing moves at the end");
    assert!(rt.wheel(x, y, 0.0, 1000.0));
    assert_eq!(offset(&mut rt, "s"), 0.0, "held to the start");
    assert!(!rt.wheel(x, y, 0.0, 10.0));
    // Sideways does nothing to a view that scrolls up and down.
    assert!(!rt.wheel(x, y, -30.0, 0.0));
    // Off the view, the wheel is not for it.
    assert!(!rt.wheel(300.0, 250.0, 0.0, -50.0));
    assert_eq!(offset(&mut rt, "s"), 0.0);
}

#[test]
fn content_that_fits_does_not_scroll() {
    let mut rt = runtime(3);
    let (x, y) = center(rt.rect_of("s").unwrap());
    assert_eq!(rt.scroll_extent("s"), Some((0.0, 0.0)));
    assert!(!rt.wheel(x, y, 0.0, -50.0));
    assert_eq!(offset(&mut rt, "s"), 0.0);
}

#[test]
fn the_innermost_view_that_can_move_takes_the_wheel_and_hands_over_at_its_limit() {
    struct Nest;
    fn nest(_: &Nest, _: &Cx) -> El<Nest> {
        col().child(
            col()
                .key("outer")
                .size(200.0, 150.0)
                .scroll_y()
                .child(col().key("inner").h(100.0).scroll_y().child(el().h(300.0)))
                .child(el().key("tail").h(400.0)),
        )
    }
    let mut rt = Runtime::new(Nest, nest, (400.0, 300.0), 1.0, false);
    let (x, y) = center(rt.rect_of("inner").unwrap());
    assert_eq!(rt.scroll_extent("inner"), Some((0.0, 200.0)));
    assert_eq!(
        rt.scroll_extent("outer"),
        Some((0.0, 350.0)),
        "500 of content in 150"
    );
    assert!(rt.wheel(x, y, 0.0, -150.0));
    assert_eq!(rt.scroll_offset("inner").unwrap().1, 150.0);
    assert_eq!(
        rt.scroll_offset("outer").unwrap().1,
        0.0,
        "the inner one took it"
    );
    assert!(rt.wheel(x, y, 0.0, -100.0));
    assert_eq!(
        rt.scroll_offset("inner").unwrap().1,
        200.0,
        "to its end, and no further"
    );
    assert_eq!(rt.scroll_offset("outer").unwrap().1, 0.0);
    // The inner one cannot move any more: the outer one does.
    let (x, y) = center(rt.rect_of("inner").unwrap());
    assert!(rt.wheel(x, y, 0.0, -60.0));
    assert_eq!(rt.scroll_offset("inner").unwrap().1, 200.0);
    assert_eq!(rt.scroll_offset("outer").unwrap().1, 60.0);
    // And the other way: back up, the inner one first.
    // The inner view is partly out of the outer one now: take a point that is in both.
    let (x, _) = center(rt.rect_of("inner").unwrap());
    assert!(rt.wheel(x, 20.0, 0.0, 80.0));
    assert_eq!(rt.scroll_offset("inner").unwrap().1, 120.0);
    assert_eq!(rt.scroll_offset("outer").unwrap().1, 60.0);
}

#[test]
fn the_offset_lives_on_the_kept_node_and_survives_a_rebuild() {
    let mut rt = runtime(10);
    let (x, y) = center(rt.rect_of("s").unwrap());
    rt.wheel(x, y, 0.0, -75.0);
    let views = rt.stats().views_run;
    assert!(rt.press_key("add"));
    assert_eq!(rt.state().n, 11);
    assert_eq!(offset(&mut rt, "s"), 75.0);
    assert!(rt.stats().views_run > views, "the view ran again");
    assert_eq!(
        rt.scroll_extent("s"),
        Some((0.0, 230.0)),
        "the new item is in the content"
    );
    assert_eq!(rt.rect_of("item 2").unwrap().y, 60.0 - 75.0);
}

#[test]
fn what_is_scrolled_out_of_view_is_not_pressed_and_what_is_in_view_is_pressed_where_it_is_drawn() {
    let mut rt = runtime(10);
    let (x, y) = center(rt.rect_of("s").unwrap());
    rt.wheel(x, y, 0.0, -90.0);
    let r = rt.rect_of("item 4").unwrap();
    assert_eq!(r.y, 120.0 - 90.0);
    let (px, py) = center(r);
    assert!(rt.press_at(px, py));
    assert_eq!(rt.state().pressed, ["item 4"]);
    // Item 8 is far below the view; the point where it is drawn is outside the view.
    let r = rt.rect_of("item 8").unwrap();
    assert!(r.y > 100.0);
    let (px, py) = center(r);
    assert!(!rt.press_at(px, py));
    assert_eq!(rt.state().pressed, ["item 4"]);
}

#[test]
fn a_horizontal_view_scrolls_sideways() {
    struct Wide;
    fn wide(_: &Wide, _: &Cx) -> El<Wide> {
        col().child(
            row()
                .key("w")
                .size(100.0, 40.0)
                .scroll_x()
                .child(el().key("a").size(150.0, 40.0))
                .child(el().key("b").size(150.0, 40.0)),
        )
    }
    let mut rt = Runtime::new(Wide, wide, (400.0, 300.0), 1.0, false);
    assert_eq!(
        rt.scroll_extent("w"),
        Some((200.0, 0.0)),
        "300 of content in 100"
    );
    let (x, y) = center(rt.rect_of("w").unwrap());
    assert!(rt.wheel(x, y, -70.0, 0.0));
    assert_eq!(rt.scroll_offset("w"), Some((70.0, 0.0)));
    assert_eq!(rt.rect_of("b").unwrap().x, 150.0 - 70.0);
    assert!(!rt.wheel(x, y, 0.0, -70.0), "up and down is not its axis");
    assert!(rt.wheel(x, y, -500.0, 0.0));
    assert_eq!(rt.scroll_offset("w"), Some((200.0, 0.0)));
}

#[test]
fn the_tree_says_where_each_scroll_view_is() {
    let mut rt = runtime(10);
    let (x, y) = center(rt.rect_of("s").unwrap());
    rt.wheel(x, y, 0.0, -50.0);
    let tree = rt.tree();
    let s = find(&tree, "s").unwrap();
    assert_eq!(s["scroll"]["y"], 50.0);
    assert_eq!(s["scroll"]["x"], 0.0);
    assert_eq!(s["scroll"]["max_y"], 200.0);
    assert_eq!(s["scroll"]["max_x"], 0.0);
    assert_eq!(s["scroll"]["at_end"], false);
    assert_eq!(find(&tree, "item 1").unwrap()["bounds"]["y"], 30.0 - 50.0);
    assert!(find(&tree, "add").unwrap().get("scroll").is_none());
}

// ---- Bars ----

/// The thumb of the vertical bar of the view `s` while the pointer is over the bar, as the theme
/// sizes it: where it is (`y`, `h`), the x of its middle and how far it can go.
fn thumb(rt: &mut Runtime<Ui>, offset: f32) -> (f32, f32, f32, f32) {
    let tb = rt.theme().scrollbar.clone();
    let s = rt.rect_of("s").unwrap();
    let (view, content) = (s.h, s.h + rt.scroll_extent("s").unwrap().1);
    let len = s.h - 2.0 * tb.inset;
    let h = (len * view / content).max(tb.min_thumb);
    let travel = len - h;
    let max = content - view;
    (
        s.y + tb.inset + travel * offset / max,
        h,
        s.right() - tb.inset - tb.width_active / 2.0,
        travel,
    )
}

#[test]
fn dragging_the_thumb_moves_the_content_in_proportion() {
    let mut rt = runtime(10);
    let (x, y) = center(rt.rect_of("s").unwrap());
    // The bar shows when the view scrolls.
    rt.wheel(x, y, 0.0, -20.0);
    let (ty, th, tx, travel) = thumb(&mut rt, 20.0);
    rt.pointer_move(tx, ty + th / 2.0);
    rt.pointer_down(tx, ty + th / 2.0);
    rt.pointer_move(tx, ty + th / 2.0 + travel / 2.0);
    assert!(
        (offset(&mut rt, "s") - 120.0).abs() < 0.01,
        "half the travel is half of the 200 px, from 20: {}",
        offset(&mut rt, "s")
    );
    // The pointer may leave the bar sideways while it holds the thumb.
    rt.pointer_move(tx - 80.0, ty + th / 2.0 + travel);
    assert_eq!(offset(&mut rt, "s"), 200.0, "held to the end");
    rt.pointer_move(tx - 80.0, ty - 500.0);
    assert_eq!(offset(&mut rt, "s"), 0.0, "held to the start");
    rt.pointer_up(tx - 80.0, ty - 500.0);
    // Let go, a move no longer drags.
    rt.pointer_move(tx, ty + th / 2.0 + 10.0);
    assert_eq!(offset(&mut rt, "s"), 0.0);
    assert!(rt.state().pressed.is_empty(), "the thumb is not an item");
}

#[test]
fn a_press_on_the_track_pages_toward_it() {
    let mut rt = runtime(30);
    let (x, y) = center(rt.rect_of("s").unwrap());
    rt.wheel(x, y, 0.0, -10.0);
    let (ty, th, tx, _) = thumb(&mut rt, 10.0);
    let s = rt.rect_of("s").unwrap();
    // Below the thumb: a page down.
    let below = ty + th + 10.0;
    assert!(below < s.bottom() - 4.0);
    rt.pointer_move(tx, below);
    rt.pointer_down(tx, below);
    rt.pointer_up(tx, below);
    let page = 100.0 * 0.875;
    assert!((offset(&mut rt, "s") - (10.0 + page)).abs() < 0.01);
    // Above the thumb: a page up.
    let now = offset(&mut rt, "s");
    let (ty, _, tx, _) = thumb(&mut rt, now);
    rt.pointer_move(tx, ty - 5.0);
    rt.pointer_down(tx, ty - 5.0);
    rt.pointer_up(tx, ty - 5.0);
    assert!((offset(&mut rt, "s") - 10.0).abs() < 0.01);
    assert!(rt.state().pressed.is_empty());
}

/// How many things the frame draws.
fn thumbs(rt: &mut Runtime<Ui>) -> usize {
    let list = rt.frame();
    list.cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Rect { radii, .. } if radii.tl > 0.0 && radii.tl < 6.0))
        .count()
}

#[test]
fn the_bars_show_on_scroll_and_fade_out_on_the_motion_clock() {
    let mut rt = runtime(10);
    let tb = rt.theme().scrollbar.clone();
    let (x, y) = center(rt.rect_of("s").unwrap());
    assert_eq!(thumbs(&mut rt), 0, "no bar until something calls it up");
    rt.wheel(x, y, 0.0, -20.0);
    assert_eq!(thumbs(&mut rt), 1);
    assert!(rt.is_animating(), "the bar is going to fade");
    // Held for `hold`, then it fades over `fade`.
    rt.advance(tb.hold * 0.9);
    assert_eq!(thumbs(&mut rt), 1);
    rt.advance(tb.hold * 0.1 + tb.fade * 0.5);
    let list = rt.frame().clone();
    let alpha = list
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Rect {
                radii,
                paint: Paint::Solid(c),
                ..
            } if radii.tl > 0.0 && radii.tl < 6.0 => Some(c.a),
            _ => None,
        })
        .expect("the thumb is still drawn");
    assert!(
        alpha > 0.0 && alpha < tb.thumb.a * 0.9,
        "half faded: {alpha}"
    );
    rt.advance(tb.fade);
    assert_eq!(thumbs(&mut rt), 0, "gone");
    assert!(!rt.is_animating(), "and nothing moves any more");
    // The pointer coming over the view brings it back, and it fades again. (The wheel left it
    // over the view, so it goes out and comes in.)
    rt.pointer_leave();
    rt.pointer_move(x, y);
    assert_eq!(thumbs(&mut rt), 1);
    rt.advance(tb.hold + tb.fade + 0.1);
    assert_eq!(thumbs(&mut rt), 0);
    // Over the bar itself it stays for as long as the pointer does.
    rt.pointer_leave();
    rt.pointer_move(x, y);
    let s = rt.rect_of("s").unwrap();
    rt.pointer_move(s.right() - 3.0, y);
    assert_eq!(thumbs(&mut rt), 2, "the track and the thumb");
    rt.advance(5.0);
    assert_eq!(thumbs(&mut rt), 2);
    assert!(!rt.is_animating());
    rt.pointer_leave();
    assert!(rt.is_animating());
    rt.advance(tb.hold + tb.fade + 0.1);
    assert_eq!(thumbs(&mut rt), 0);
}

// ---- Keys ----

#[test]
fn the_keys_scroll_the_view_the_focus_is_in() {
    let mut rt = runtime(30);
    assert!(rt.focus("s"));
    assert!(rt.key_down(&key("ArrowDown")));
    assert_eq!(offset(&mut rt, "s"), 40.0);
    assert!(rt.key_down(&key("ArrowUp")));
    assert_eq!(offset(&mut rt, "s"), 0.0);
    assert!(!rt.key_down(&key("ArrowUp")), "already at the start");
    assert!(rt.key_down(&key("PageDown")));
    assert_eq!(offset(&mut rt, "s"), 87.5);
    assert!(rt.key_down(&key("Space")));
    assert_eq!(offset(&mut rt, "s"), 175.0);
    assert!(rt.key_down(&key("Space").shift()));
    assert_eq!(offset(&mut rt, "s"), 87.5);
    assert!(rt.key_down(&key("PageUp")));
    assert_eq!(offset(&mut rt, "s"), 0.0);
    assert!(rt.key_down(&key("End")));
    assert_eq!(offset(&mut rt, "s"), 800.0);
    assert!(rt.key_down(&key("Home")));
    assert_eq!(offset(&mut rt, "s"), 0.0);
    // Not with a modifier that means something else.
    assert!(!rt.key_down(&key("ArrowDown").cmd()));
    assert_eq!(offset(&mut rt, "s"), 0.0);
}

#[test]
fn keys_that_nothing_handled_go_to_the_view_around_the_focus() {
    struct Inner {
        handled: usize,
    }
    fn inner(s: &Inner, _: &Cx) -> El<Inner> {
        let _ = s;
        col().child(
            col()
                .key("s")
                .size(200.0, 100.0)
                .scroll_y()
                .child(
                    el().key("field")
                        .h(30.0)
                        .focusable()
                        .on_key(|s: &mut Inner, ev| {
                            if ev.key == "ArrowLeft" {
                                s.handled += 1;
                                return true;
                            }
                            false
                        }),
                )
                .child(el().h(400.0)),
        )
    }
    let mut rt = Runtime::new(Inner { handled: 0 }, inner, (400.0, 300.0), 1.0, false);
    assert!(rt.focus("field"));
    assert!(rt.key_down(&key("ArrowDown")));
    assert_eq!(rt.scroll_offset("s").unwrap().1, 40.0);
    // A key the element handles does not scroll.
    assert!(rt.key_down(&key("ArrowLeft")));
    assert_eq!(rt.state().handled, 1);
    // Nothing in focus: nothing scrolls.
    rt.blur();
    assert!(!rt.key_down(&key("ArrowDown")));
    assert_eq!(rt.scroll_offset("s").unwrap().1, 40.0);
}

#[test]
fn space_presses_what_is_focused_and_scrolls_otherwise() {
    let mut rt = runtime(30);
    assert!(rt.focus("add"));
    assert!(rt.key_down(&key("Space")));
    assert_eq!(rt.state().n, 31, "a press, not a scroll");
    assert_eq!(offset(&mut rt, "s"), 0.0);
}

// ---- Into view ----

struct Jump;

fn jumper(_: &Jump, _: &Cx) -> El<Jump> {
    col()
        .child(
            col()
                .key("s")
                .size(200.0, 100.0)
                .scroll_y()
                .children((0..20).map(|i| el().key(format!("item {i}")).h(30.0).focusable())),
        )
        .child(
            row()
                .children([0, 1, 5, 10, 19].map(|i| {
                    el().key(format!("go {i}"))
                        .size(20.0, 20.0)
                        .on_press_with(move |_, a| a.scroll_into_view(format!("item {i}")))
                }))
                .child(
                    el().key("end")
                        .size(20.0, 20.0)
                        .on_press_with(|_, a| a.scroll_to_end("s")),
                ),
        )
}

fn jump() -> Runtime<Jump> {
    Runtime::new(Jump, jumper, (400.0, 300.0), 1.0, false)
}

#[test]
fn scroll_into_view_moves_as_little_as_it_takes_and_leaves_a_margin() {
    let mut rt = jump();
    let margin = rt.theme().spacing.s2;
    let at = |rt: &mut Runtime<Jump>| rt.scroll_offset("s").unwrap().1;
    // Item 1 is in view with room to spare: nothing moves.
    assert!(rt.press_key("go 1"));
    assert_eq!(at(&mut rt), 0.0);
    // Item 5 is below the view: its bottom lands a margin above the bottom of the view.
    assert!(rt.press_key("go 5"));
    assert_eq!(at(&mut rt), 5.0 * 30.0 + 30.0 + margin - 100.0);
    assert_eq!(rt.rect_of("item 5").unwrap().bottom(), 100.0 - margin);
    assert!(rt.press_key("go 10"));
    assert_eq!(at(&mut rt), 10.0 * 30.0 + 30.0 + margin - 100.0);
    // From above: its top lands a margin below the top of the view.
    assert!(rt.press_key("go 5"));
    assert_eq!(rt.rect_of("item 5").unwrap().y, margin);
    // At the start of the content there is no room for the margin: the view stops there.
    assert!(rt.press_key("go 0"));
    assert_eq!(at(&mut rt), 0.0);
    // And at the end.
    assert!(rt.press_key("go 19"));
    assert_eq!(at(&mut rt), 500.0);
}

#[test]
fn scroll_to_end_goes_to_the_end() {
    let mut rt = jump();
    assert!(rt.press_key("end"));
    assert_eq!(rt.scroll_offset("s").unwrap().1, 500.0);
    assert!(rt.scroll_by("s", 0.0, -100.0));
    assert!(rt.scroll_to_end("s"));
    assert_eq!(rt.scroll_offset("s").unwrap().1, 500.0);
    assert!(!rt.scroll_to_end("nothing"));
}

#[test]
fn a_request_for_an_element_the_change_adds_is_met_once_the_view_has_it() {
    struct Grow(usize);
    fn grow(s: &Grow, _: &Cx) -> El<Grow> {
        col()
            .child(
                col()
                    .key("s")
                    .size(200.0, 100.0)
                    .scroll_y()
                    .children((0..s.0).map(|i| el().key(format!("item {i}")).h(30.0))),
            )
            .child(
                el().key("add")
                    .size(20.0, 20.0)
                    .on_press_with(|s: &mut Grow, a| {
                        s.0 += 10;
                        a.scroll_into_view(format!("item {}", s.0 - 4));
                    }),
            )
    }
    let mut rt = Runtime::new(Grow(5), grow, (400.0, 300.0), 1.0, false);
    assert!(rt.press_key("add"));
    let margin = rt.theme().spacing.s2;
    let r = rt.rect_of("item 11").unwrap();
    assert_eq!(r.bottom(), 100.0 - margin);
}

#[test]
fn a_request_for_nothing_is_dropped_and_does_not_wait() {
    struct Miss;
    fn miss(_: &Miss, _: &Cx) -> El<Miss> {
        col()
            .child(
                col()
                    .key("s")
                    .size(100.0, 50.0)
                    .scroll_y()
                    .child(el().h(200.0)),
            )
            .child(
                el().key("go")
                    .size(10.0, 10.0)
                    .on_press_with(|_, a| a.scroll_into_view("nothing")),
            )
    }
    let mut rt = Runtime::new(Miss, miss, (400.0, 300.0), 1.0, false);
    assert!(rt.press_key("go"));
    assert_eq!(rt.scroll_offset("s").unwrap().1, 0.0);
    rt.frame();
    assert!(!rt.is_dirty(), "nothing is left to do");
}

#[test]
fn focus_moved_by_the_keyboard_scrolls_the_element_into_view() {
    let mut rt = jump();
    let margin = rt.theme().spacing.s2;
    // Tab walks the items; the third is the last that is in view with its margin.
    for _ in 0..3 {
        rt.key_down(&key("Tab"));
    }
    assert_eq!(rt.focused().unwrap().as_str(), "item 2");
    assert_eq!(rt.scroll_offset("s").unwrap().1, 0.0);
    rt.key_down(&key("Tab"));
    assert_eq!(rt.focused().unwrap().as_str(), "item 3");
    assert_eq!(rt.rect_of("item 3").unwrap().bottom(), 100.0 - margin);
    // Shift+Tab back: no movement while it is in view.
    let at = rt.scroll_offset("s").unwrap().1;
    rt.key_down(&key("Tab").shift());
    assert_eq!(rt.scroll_offset("s").unwrap().1, at);
    // Shift+Tab to the first and past it (wrapping to the last): the view follows the focus.
    for _ in 0..3 {
        rt.key_down(&key("Tab").shift());
    }
    assert_eq!(rt.focused().unwrap().as_str(), "item 19");
    assert_eq!(rt.scroll_offset("s").unwrap().1, 500.0);
    // A press of the pointer on an element does not scroll it.
    let (x, y) = center(rt.rect_of("item 18").unwrap());
    let at = rt.scroll_offset("s").unwrap().1;
    rt.press_at(x, y);
    assert_eq!(rt.scroll_offset("s").unwrap().1, at);
}

// ---- Staying at the end, and staying put ----

struct Feed {
    lines: usize,
}

fn feed(s: &Feed, _: &Cx) -> El<Feed> {
    col()
        .child(
            col()
                .key("feed")
                .size(200.0, 100.0)
                .scroll_y()
                .stick_to_end()
                .children((0..s.lines).map(|i| el().key(format!("line {i}")).h(20.0))),
        )
        .child(
            el().key("add")
                .size(20.0, 20.0)
                .on_press(|s: &mut Feed| s.lines += 1),
        )
        .child(
            el().key("add10")
                .size(20.0, 20.0)
                .on_press(|s: &mut Feed| s.lines += 10),
        )
}

fn at_end(rt: &mut Runtime<Feed>) -> bool {
    let (_, y) = rt.scroll_offset("feed").unwrap();
    let (_, max) = rt.scroll_extent("feed").unwrap();
    (max - y).abs() < 0.01
}

#[test]
fn a_view_that_sticks_to_its_end_starts_there_and_follows_growth() {
    let mut rt = Runtime::new(Feed { lines: 3 }, feed, (400.0, 300.0), 1.0, false);
    assert_eq!(rt.scroll_offset("feed").unwrap().1, 0.0);
    rt.press_key("add10");
    assert_eq!(rt.scroll_extent("feed").unwrap().1, 13.0 * 20.0 - 100.0);
    assert!(at_end(&mut rt), "it was at its end, and went with it");
    for _ in 0..5 {
        rt.press_key("add");
        assert!(at_end(&mut rt));
    }
    assert_eq!(
        rt.rect_of("line 17").unwrap().bottom(),
        100.0,
        "the last line is at the bottom"
    );
}

#[test]
fn scrolling_away_lets_go_and_reaching_the_end_again_takes_hold() {
    let mut rt = Runtime::new(Feed { lines: 30 }, feed, (400.0, 300.0), 1.0, false);
    assert!(at_end(&mut rt));
    let (x, y) = center(rt.rect_of("feed").unwrap());
    // Up 100 px: let go.
    rt.wheel(x, y, 0.0, 100.0);
    let held = rt.scroll_offset("feed").unwrap().1;
    assert_eq!(held, 500.0 - 100.0);
    let line = rt.rect_of("line 20").unwrap().y;
    for _ in 0..4 {
        rt.press_key("add");
    }
    assert_eq!(
        rt.scroll_offset("feed").unwrap().1,
        held,
        "growth does not move the view"
    );
    assert_eq!(
        rt.rect_of("line 20").unwrap().y,
        line,
        "what is read stays where it is"
    );
    // Back to the end: it holds on again.
    rt.wheel(x, y, 0.0, -10_000.0);
    assert!(at_end(&mut rt));
    rt.press_key("add10");
    assert!(at_end(&mut rt), "taken hold of again");
    // A scroll of a px or two (within the threshold) does not let go.
    rt.wheel(x, y, 0.0, 2.0);
    rt.press_key("add");
    assert!(at_end(&mut rt));
    // Away by a page, then `scroll_to_end` takes hold from anywhere.
    rt.wheel(x, y, 0.0, 400.0);
    rt.press_key("add");
    assert!(!at_end(&mut rt));
    assert!(rt.scroll_to_end("feed"));
    rt.press_key("add");
    assert!(at_end(&mut rt));
}

#[test]
fn keys_and_the_thumb_let_go_too() {
    let mut rt = Runtime::new(Feed { lines: 30 }, feed, (400.0, 300.0), 1.0, false);
    assert!(at_end(&mut rt));
    rt.scroll_by("feed", 0.0, -50.0);
    rt.press_key("add");
    assert!(!at_end(&mut rt));
    rt.scroll_to_end("feed");
    assert!(at_end(&mut rt));
    rt.press_key("add");
    assert!(at_end(&mut rt));
}

struct Reader {
    /// The height of what is above the first thing read.
    above: f32,
}

fn reader(s: &Reader, _: &Cx) -> El<Reader> {
    col()
        .child(
            col()
                .key("r")
                .size(200.0, 100.0)
                .scroll_y()
                .child(el().key("a").h(100.0))
                .child(el().key("b").h(s.above))
                .child(
                    col()
                        .key("group")
                        .child(el().key("c").h(40.0))
                        .child(el().key("d").h(40.0)),
                )
                .child(el().key("e").h(300.0)),
        )
        .child(
            el().key("taller")
                .size(10.0, 10.0)
                .on_press(|s: &mut Reader| s.above += 80.0),
        )
        .child(
            el().key("shorter")
                .size(10.0, 10.0)
                .on_press(|s: &mut Reader| s.above -= 30.0),
        )
}

#[test]
fn what_is_read_stays_where_it_is_when_something_above_changes_height() {
    let mut rt = Runtime::new(Reader { above: 50.0 }, reader, (400.0, 300.0), 1.0, false);
    // 100 + 50 + 80 + 300 of content. Read from 180: c (top 150) is above; d (190) is the first
    // thing that starts in view.
    let (x, y) = center(rt.rect_of("r").unwrap());
    rt.wheel(x, y, 0.0, -180.0);
    assert_eq!(rt.rect_of("d").unwrap().y, 190.0 - 180.0);
    let before = rt.rect_of("d").unwrap().y;
    // The thing above grows by 80 px: d stays where it is on the screen.
    assert!(rt.press_key("taller"));
    assert_eq!(rt.rect_of("d").unwrap().y, before);
    assert_eq!(
        rt.scroll_offset("r").unwrap().1,
        260.0,
        "the offset went with it"
    );
    // And when it shrinks.
    assert!(rt.press_key("shorter"));
    assert_eq!(rt.rect_of("d").unwrap().y, before);
    // A change below the first element in view moves nothing.
    let at = rt.scroll_offset("r").unwrap().1;
    assert_eq!(rt.rect_of("e").unwrap().y, 100.0 + 100.0 + 80.0 - at);
}

#[test]
fn at_the_top_a_change_above_pushes_nothing() {
    let mut rt = Runtime::new(Reader { above: 50.0 }, reader, (400.0, 300.0), 1.0, false);
    assert!(rt.press_key("taller"));
    assert_eq!(rt.scroll_offset("r").unwrap().1, 0.0);
}

#[test]
fn content_that_shrinks_pulls_the_offset_back_into_range() {
    struct Cut(usize);
    fn cut(s: &Cut, _: &Cx) -> El<Cut> {
        col()
            .child(
                col()
                    .key("s")
                    .size(200.0, 100.0)
                    .scroll_y()
                    .children((0..s.0).map(|i| el().key(i).h(30.0))),
            )
            .child(
                el().key("cut")
                    .size(10.0, 10.0)
                    .on_press(|s: &mut Cut| s.0 -= 4),
            )
    }
    let mut rt = Runtime::new(Cut(10), cut, (400.0, 300.0), 1.0, false);
    rt.scroll_to_end("s");
    assert_eq!(rt.scroll_offset("s").unwrap().1, 200.0);
    rt.press_key("cut");
    assert_eq!(rt.scroll_offset("s").unwrap().1, 80.0);
    rt.press_key("cut");
    assert_eq!(rt.scroll_offset("s").unwrap().1, 0.0);
}

#[test]
fn non_finite_scroll_by_and_wheel_never_poison_scroll_offset() {
    let mut rt = runtime(10);
    let (x, y) = center(rt.rect_of("s").unwrap());
    assert!(rt.scroll_by("s", 0.0, 50.0));
    assert_eq!(rt.scroll_offset("s"), Some((0.0, 50.0)));

    for (dx, dy) in [
        (f32::NAN, 0.0),
        (0.0, f32::NAN),
        (f32::NAN, f32::NAN),
        (f32::INFINITY, 0.0),
        (0.0, f32::INFINITY),
        (f32::NEG_INFINITY, f32::NEG_INFINITY),
    ] {
        assert!(!rt.scroll_by("s", dx, dy));
        assert_eq!(rt.scroll_offset("s"), Some((0.0, 50.0)));
        assert!(!rt.wheel(x, y, dx, dy));
        assert_eq!(rt.scroll_offset("s"), Some((0.0, 50.0)));
    }

    // Subsequent finite scrolling and layout remain intact.
    assert!(rt.scroll_by("s", 0.0, 25.0));
    assert_eq!(rt.scroll_offset("s"), Some((0.0, 75.0)));
    assert!(rt.wheel(x, y, 0.0, -25.0));
    assert_eq!(rt.scroll_offset("s"), Some((0.0, 100.0)));
    rt.frame();
    let item = rt.rect_of("item 4").unwrap();
    assert!(item.x.is_finite() && item.y.is_finite());
}

/// `n` items in a scroller, in a column of their own; with `apart`, each item is above the one
/// before it.
struct Long {
    first: f32,
    apart: bool,
}

fn long(s: &Long, _: &Cx) -> El<Long> {
    let item = |i: usize| el().key(format!("item {i}")).shrink(0.0);
    let column = if s.apart {
        let from = move |i: usize| (199 - i) as f32 * 30.0;
        let tall = 6000.0 + s.first;
        let first = s.first;
        col().h(tall).shrink(0.0).children((0..200).map(move |i| {
            item(i)
                .absolute()
                .left(0.0)
                .top(from(i) + if i == 199 { 0.0 } else { first })
                .size(50.0, 30.0)
        }))
    } else {
        let first = s.first;
        col()
            .shrink(0.0)
            .children((0..200).map(move |i| item(i).h(if i == 0 { first } else { 30.0 })))
    };
    col()
        .child(col().key("s").size(200.0, 100.0).scroll_y().child(column))
        .child(
            el().key("grow")
                .size(60.0, 20.0)
                .on_press(|s: &mut Long| s.first += 45.0),
        )
}

#[test]
fn what_is_read_far_down_a_long_column_stays_whatever_order_its_items_are_in() {
    for apart in [false, true] {
        let state = Long { first: 30.0, apart };
        let mut rt = Runtime::new(state, long, (400.0, 300.0), 1.0, false);
        rt.frame();
        // Twice: what was found of the column is used again.
        rt.wheel(100.0, 50.0, 0.0, -2000.0);
        rt.wheel(100.0, 50.0, 0.0, -1000.0);
        let at = |rt: &mut Runtime<Long>| rt.scroll_offset("s").expect("a scroll view").1;
        assert_eq!(at(&mut rt), 3000.0);
        assert!(rt.press_key("grow"));
        assert_eq!(at(&mut rt), 3045.0, "apart: {apart}");
        rt.wheel(100.0, 50.0, 0.0, 100.0);
        assert!(rt.press_key("grow"));
        assert_eq!(at(&mut rt), 2990.0, "apart: {apart}");
    }
}
