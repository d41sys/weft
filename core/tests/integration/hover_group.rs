//! A hover group's one light: the chosen item gives its fill up to the item under the pointer
//! or the keyboard focus, gets it back when the pointer leaves, and none of it runs the view.

use std::sync::atomic::{AtomicUsize, Ordering};

use weft_core::{Color, Cx, El, KeyEvent, Rect, Runtime, col, el};
use weft_gfx::{Cmd, Paint};

const CHOSEN: Color = Color::new(1.0, 0.0, 0.0, 1.0);
const OVER: Color = Color::new(0.0, 0.0, 1.0, 1.0);

static VIEWS: AtomicUsize = AtomicUsize::new(0);

fn item(key: &str, chosen: bool) -> El<()> {
    let e = el().key(key).size(100.0, 20.0).hover_fill(OVER).focusable();
    if chosen {
        e.fill(CHOSEN).yield_fill(Color::TRANSPARENT)
    } else {
        e
    }
}

fn view(_: &(), _: &Cx) -> El<()> {
    VIEWS.fetch_add(1, Ordering::Relaxed);
    col()
        .size(300.0, 300.0)
        .child(
            col()
                .key("list")
                .gap(10.0)
                .hover_group()
                .child(item("a", false))
                .child(item("b", true))
                .child(item("c", false)),
        )
        .child(
            // A group of its own: its light does not take the first one's.
            col()
                .key("other")
                .hover_group()
                .child(item("x", true))
                .child(item("y", false)),
        )
}

fn fills(rt: &mut Runtime<()>, color: Color) -> Vec<Rect> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: Paint::Solid(p),
                ..
            } if *p == color => Some(*rect),
            _ => None,
        })
        .collect()
}

fn centre(rt: &mut Runtime<()>, key: &str) -> (f32, f32) {
    let r = rt.rect_of(key).expect("laid out");
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

#[test]
fn the_light_follows_the_pointer_within_its_group_without_a_view_run() {
    let mut rt = Runtime::new((), view, (300.0, 300.0), 1.0, false);
    rt.frame();
    let (b, x) = (rt.rect_of("b").unwrap(), rt.rect_of("x").unwrap());
    assert_eq!(
        fills(&mut rt, CHOSEN),
        [b, x],
        "each group's chosen item at rest"
    );

    let runs = VIEWS.load(Ordering::Relaxed);
    let (ax, ay) = centre(&mut rt, "a");
    rt.pointer_move(ax, ay);
    rt.frame();
    assert_eq!(
        fills(&mut rt, CHOSEN),
        [x],
        "b gives its fill up; the other group keeps x"
    );
    assert_eq!(fills(&mut rt, OVER), [rt.rect_of("a").unwrap()]);

    // Over the gap between a and b, a keeps the light.
    let a = rt.rect_of("a").unwrap();
    rt.pointer_move(ax, a.y + a.h + 5.0);
    rt.frame();
    assert_eq!(fills(&mut rt, OVER), [a]);
    assert_eq!(fills(&mut rt, CHOSEN), [x]);

    rt.pointer_move(290.0, 290.0);
    rt.frame();
    assert_eq!(
        fills(&mut rt, CHOSEN),
        [b, x],
        "leaving the group gives it back"
    );
    assert!(fills(&mut rt, OVER).is_empty());
    assert_eq!(
        VIEWS.load(Ordering::Relaxed),
        runs,
        "moving the light runs no view"
    );
}

#[test]
fn the_focus_from_the_keyboard_takes_the_light() {
    let mut rt = Runtime::new((), view, (300.0, 300.0), 1.0, false);
    rt.frame();
    rt.key_down(&KeyEvent::new("Tab"));
    rt.frame();
    let (a, x) = (rt.rect_of("a").unwrap(), rt.rect_of("x").unwrap());
    assert_eq!(fills(&mut rt, OVER), [a]);
    assert_eq!(fills(&mut rt, CHOSEN), [x]);
    // On the chosen item itself the focus leaves its fill as it is.
    rt.key_down(&KeyEvent::new("Tab"));
    rt.frame();
    let b = rt.rect_of("b").unwrap();
    assert_eq!(fills(&mut rt, CHOSEN), [b, x]);
    assert!(fills(&mut rt, OVER).is_empty());
}

#[test]
fn a_key_moves_the_light_from_under_a_resting_pointer_and_the_pointer_takes_it_back() {
    let mut rt = Runtime::new((), view, (300.0, 300.0), 1.0, false);
    rt.frame();
    let (cx, cy) = centre(&mut rt, "c");
    rt.pointer_move(cx, cy);
    rt.frame();
    let (a, c, x) = (
        rt.rect_of("a").unwrap(),
        rt.rect_of("c").unwrap(),
        rt.rect_of("x").unwrap(),
    );
    assert_eq!(fills(&mut rt, OVER), [c]);
    rt.key_down(&KeyEvent::new("Tab"));
    rt.frame();
    assert_eq!(
        fills(&mut rt, OVER),
        [a],
        "the key's item, not the pointer's, is lit"
    );
    // A move that stays on the same item leaves the keyboard's light where it is.
    rt.pointer_move(cx + 1.0, cy);
    rt.frame();
    assert_eq!(fills(&mut rt, OVER), [a]);
    let (bx, by) = centre(&mut rt, "b");
    rt.pointer_move(bx, by);
    rt.frame();
    let b = rt.rect_of("b").unwrap();
    assert_eq!(
        fills(&mut rt, OVER),
        [b],
        "the pointer takes the light back"
    );
    assert_eq!(fills(&mut rt, CHOSEN), [x]);
    // The focus from the keyboard does not hold the light once the pointer has moved on.
    rt.pointer_move(290.0, 290.0);
    rt.frame();
    assert_eq!(fills(&mut rt, CHOSEN), [b, x]);
    assert!(fills(&mut rt, OVER).is_empty());
}

fn nested(_: &(), _: &Cx) -> El<()> {
    col().size(300.0, 300.0).child(
        col()
            .key("outer")
            .gap(10.0)
            .hover_group()
            .child(item("o", false))
            .child(
                col()
                    .key("inner")
                    .pad(10.0)
                    .hover_group()
                    .child(item("i", false)),
            )
            // A tile whose chosen mark sits under its picture.
            .child(
                el().key("tile")
                    .size(100.0, 40.0)
                    .hover_fill(OVER)
                    .child(
                        el().key("mark")
                            .absolute()
                            .size(100.0, 40.0)
                            .fill(CHOSEN)
                            .yield_fill(Color::TRANSPARENT),
                    )
                    .child(el().key("icon").absolute().size(20.0, 20.0)),
            ),
    )
}

#[test]
fn a_group_inside_a_group_does_not_keep_the_outer_light() {
    let mut rt = Runtime::new((), nested, (300.0, 300.0), 1.0, false);
    rt.frame();
    let (ox, oy) = centre(&mut rt, "o");
    rt.pointer_move(ox, oy);
    rt.frame();
    let o = rt.rect_of("o").unwrap();
    assert_eq!(fills(&mut rt, OVER), [o]);
    // Onto the inner group's padding, a gap of the inner group, not of the outer one.
    let inner = rt.rect_of("inner").unwrap();
    rt.pointer_move(inner.x + 2.0, inner.y + 2.0);
    rt.frame();
    assert!(
        fills(&mut rt, OVER).is_empty(),
        "the outer item gives its light up"
    );
}

#[test]
fn a_chosen_mark_inside_the_lit_item_keeps_its_fill() {
    let mut rt = Runtime::new((), nested, (300.0, 300.0), 1.0, false);
    rt.frame();
    let mark = rt.rect_of("mark").unwrap();
    let icon = rt.rect_of("icon").unwrap();
    rt.pointer_move(icon.x + 5.0, icon.y + 5.0);
    rt.frame();
    assert_eq!(
        fills(&mut rt, CHOSEN),
        [mark],
        "over the picture of the chosen tile"
    );
    let (ox, oy) = centre(&mut rt, "o");
    rt.pointer_move(ox, oy);
    rt.frame();
    assert!(
        fills(&mut rt, CHOSEN).is_empty(),
        "another item has the light"
    );
}

/// A list whose items have a motion; the state says whether one is in a box of its own fill.
fn moving(covered: &bool, _: &Cx) -> El<bool> {
    let item = |key: &str| {
        el().key(key)
            .size(100.0, 20.0)
            .hover_fill(OVER)
            .animate(weft_core::motion::Motion::spring_bouncy(0.1, 0.0))
    };
    let third = if *covered {
        col().fill(Color::WHITE).child(item("c"))
    } else {
        item("c")
    };
    col().size(300.0, 60.0).hover_group().child(
        col()
            .key("rows")
            .scroll()
            .h(60.0)
            .child(item("a"))
            .child(item("b"))
            .child(third)
            .child(item("d"))
            .child(item("e")),
    )
}

fn moving_list(covered: bool) -> Runtime<bool> {
    let mut rt = Runtime::new(covered, moving, (300.0, 60.0), 1.0, false);
    rt.frame();
    rt
}

/// The one box of the light's hue there is, whatever its alpha.
fn light(rt: &mut Runtime<bool>) -> Option<Rect> {
    let mut found = rt.frame().cmds.iter().filter_map(|c| match c {
        Cmd::Rect {
            rect,
            paint: Paint::Solid(p),
            ..
        } if p.b == 1.0 && p.a > 0.0 => Some(*rect),
        _ => None,
    });
    let first = found.next();
    assert_eq!(found.next(), None, "one light, not two");
    first
}

fn settle(rt: &mut Runtime<bool>) {
    for _ in 0..200 {
        if !rt.is_animating() {
            return;
        }
        rt.advance(1.0 / 120.0);
        rt.frame();
    }
    panic!("the light never comes to rest");
}

#[test]
fn the_light_slides_from_one_item_to_the_next() {
    let mut rt = moving_list(false);
    rt.pointer_move(50.0, 10.0);
    settle(&mut rt);
    assert_eq!(light(&mut rt).map(|r| (r.y, r.h)), Some((0.0, 20.0)));
    rt.pointer_move(50.0, 50.0);
    assert_eq!(light(&mut rt).map(|r| r.y), Some(0.0), "it sets out");
    assert!(rt.is_settling());
    let mut last = 0.0;
    for _ in 0..4 {
        rt.advance(1.0 / 60.0);
        let y = light(&mut rt).expect("a light on the way").y;
        assert!(y > last && y <= 40.0, "{last} then {y}");
        last = y;
    }
    // Sent back half way, it turns from where it is.
    rt.pointer_move(50.0, 10.0);
    let y = light(&mut rt).expect("a light").y;
    assert!((y - last).abs() < 0.01, "{last} then {y}");
    settle(&mut rt);
    assert_eq!(
        light(&mut rt),
        Some(Rect::new(0.0, 0.0, 100.0, 20.0)),
        "at rest it is the item's own fill"
    );
}

#[test]
fn a_light_that_leaves_half_way_goes_out_where_it_is() {
    let mut rt = moving_list(false);
    rt.pointer_move(50.0, 10.0);
    settle(&mut rt);
    rt.pointer_move(50.0, 50.0);
    rt.advance(0.03);
    light(&mut rt).expect("a light on the way");
    rt.pointer_leave();
    settle(&mut rt);
    assert_eq!(light(&mut rt), None);
}

#[test]
fn a_light_does_not_slide_under_what_covers_it() {
    // The middle one of the items is in a box of its own fill: the light goes over to it as the
    // fills of the items do.
    let mut rt = moving_list(true);
    rt.pointer_move(50.0, 10.0);
    settle(&mut rt);
    rt.pointer_move(50.0, 50.0);
    rt.advance(0.03);
    let ys: Vec<f32> = rt
        .frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: Paint::Solid(p),
                ..
            } if p.b == 1.0 && p.r == 0.0 && p.a > 0.0 => Some(rect.y),
            _ => None,
        })
        .collect();
    assert_eq!(ys, [0.0, 40.0], "one goes out, the other comes on");
    settle(&mut rt);
}

#[test]
fn rows_that_scroll_under_a_resting_pointer_do_not_drag_the_light() {
    let mut rt = moving_list(false);
    rt.pointer_move(50.0, 10.0);
    settle(&mut rt);
    rt.wheel(50.0, 10.0, 0.0, 20.0);
    for _ in 0..3 {
        let rows: Vec<f32> = rt
            .frame()
            .cmds
            .iter()
            .filter_map(|c| match c {
                Cmd::Rect {
                    rect,
                    paint: Paint::Solid(p),
                    ..
                } if p.b == 1.0 && p.a > 0.0 => Some(rect.y.rem_euclid(20.0)),
                _ => None,
            })
            .collect();
        assert!(
            rows.iter().all(|y| *y == rows[0]),
            "each on a row: {rows:?}"
        );
        rt.advance(0.02);
    }
    settle(&mut rt);
}

#[test]
fn with_reduced_motion_the_light_is_there_at_once() {
    let mut rt = moving_list(false);
    rt.set_reduced_motion(true);
    rt.pointer_move(50.0, 10.0);
    settle(&mut rt);
    rt.pointer_move(50.0, 50.0);
    settle(&mut rt);
    assert_eq!(light(&mut rt).map(|r| r.y), Some(40.0));

    // Reduced while it slides, it lands.
    rt.set_reduced_motion(false);
    rt.pointer_move(50.0, 10.0);
    rt.advance(0.02);
    rt.frame();
    rt.set_reduced_motion(true);
    settle(&mut rt);
    assert_eq!(light(&mut rt).map(|r| r.y), Some(0.0));
}

/// Items in no group: three rows alike with a row of buttons in the first, and a wide one after.
fn loose(_: &bool, _: &Cx) -> El<bool> {
    let row = |key: &str, w: f32| {
        el().key(key)
            .size(w, 20.0)
            .hover_fill(OVER)
            .animate(weft_core::motion::Motion::ease(0.1))
    };
    col()
        .size(300.0, 300.0)
        .align(weft_core::Align::Start)
        .child(row("a", 100.0))
        .child(row("b", 100.0))
        // Of another width and height: not one of them.
        .child(row("other", 160.0).h(40.0))
        .child(row("off", 100.0).disabled(true))
}

#[test]
fn between_items_alike_the_light_slides_with_no_group() {
    let mut rt = Runtime::new(false, loose, (300.0, 300.0), 1.0, false);
    rt.pointer_move(50.0, 10.0);
    settle(&mut rt);
    assert_eq!(light(&mut rt).map(|r| r.y), Some(0.0));
    rt.pointer_move(50.0, 30.0);
    let mut last = 0.0;
    for _ in 0..4 {
        rt.advance(1.0 / 60.0);
        let y = light(&mut rt).expect("one light, on its way").y;
        assert!(y > last && y <= 20.0, "{last} then {y}");
        last = y;
    }
    settle(&mut rt);
    assert_eq!(light(&mut rt), Some(Rect::new(0.0, 20.0, 100.0, 20.0)));
    // Off the items it goes out where it is, and one that comes back at once turns it round.
    rt.pointer_move(250.0, 30.0);
    rt.advance(0.03);
    assert_eq!(light(&mut rt).map(|r| r.y), Some(20.0), "it fades in place");
    rt.pointer_move(50.0, 10.0);
    rt.advance(0.03);
    let y = light(&mut rt).expect("a light").y;
    assert!(y > 0.0 && y < 20.0, "it slides back: {y}");
    settle(&mut rt);
    rt.pointer_leave();
    settle(&mut rt);
    assert_eq!(light(&mut rt), None);
}

#[test]
fn the_light_does_not_slide_to_an_item_of_another_kind_or_a_disabled_one() {
    let mut rt = Runtime::new(false, loose, (300.0, 300.0), 1.0, false);
    let shown = |rt: &mut Runtime<bool>| -> Vec<f32> {
        let cmds = &rt.frame().cmds;
        let blue = cmds.iter().filter_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: Paint::Solid(p),
                ..
            } if p.b == 1.0 && p.r == 0.0 && p.a > 0.0 => Some(rect.y),
            _ => None,
        });
        blue.collect()
    };
    rt.pointer_move(50.0, 30.0);
    settle(&mut rt);
    rt.pointer_move(50.0, 60.0);
    rt.advance(0.03);
    assert_eq!(
        shown(&mut rt),
        [20.0, 40.0],
        "one goes out, the other comes on"
    );
    settle(&mut rt);
    rt.pointer_move(50.0, 90.0);
    settle(&mut rt);
    assert_eq!(shown(&mut rt), [0.0; 0], "a disabled one has no light");
}

#[test]
fn a_handle_between_two_items_lights_up_in_its_place_and_the_light_goes_past_it() {
    // In a hover group (`true`) or in none.
    fn view(group: &bool, _: &Cx) -> El<bool> {
        let part = |key: &str, w: f32| {
            el().key(key)
                .size(w, 20.0)
                .hover_fill(OVER)
                .animate(weft_core::motion::Motion::ease(0.1))
        };
        let items = weft_core::row()
            .child(part("a", 100.0))
            .child(part("handle", 8.0).role(weft_core::Role::Splitter))
            .child(part("b", 100.0));
        col()
            .size(300.0, 300.0)
            .child(if *group { items.hover_group() } else { items })
    }
    let lit = |rt: &mut Runtime<bool>| -> Vec<(f32, f32)> {
        let cmds = &rt.frame().cmds;
        let blue = cmds.iter().filter_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: Paint::Solid(p),
                ..
            } if p.b > 0.9 && p.a > 0.0 => Some((rect.x, rect.w)),
            _ => None,
        });
        blue.collect()
    };
    let (a, handle, b) = ((0.0, 100.0), (100.0, 8.0), (108.0, 100.0));
    for group in [false, true] {
        let mut rt = Runtime::new(group, view, (300.0, 300.0), 1.0, false);
        // Slowly over it, both ways: each shows its fill in its own place.
        for (from, to) in [(50.0, 104.0), (104.0, 150.0), (150.0, 104.0), (104.0, 50.0)] {
            rt.pointer_move(from, 10.0);
            settle(&mut rt);
            rt.pointer_move(to, 10.0);
            for _ in 0..20 {
                rt.advance(1.0 / 60.0);
                for at in lit(&mut rt) {
                    assert!(
                        [a, handle, b].contains(&at),
                        "group {group}: a light at {at:?}"
                    );
                }
            }
        }
        // Fast past it: the light slides from the one item to the other.
        settle(&mut rt);
        rt.pointer_move(150.0, 10.0);
        rt.advance(0.05);
        let on = lit(&mut rt);
        assert!(
            matches!(on[..], [(x, _)] if x > 0.0 && x < 108.0),
            "group {group}: {on:?}"
        );
    }
}

const WASHED: Color = Color::new(1.0, 0.0, 0.0, 0.2);

/// Items in no group: one over a box that clips with two more in it, `open` high.
fn folding(open: &f32, _: &Cx) -> El<f32> {
    let item = |key: &str| {
        el().key(key)
            .size(100.0, 20.0)
            .shrink(0.0)
            .hover_fill(OVER)
            .animate(weft_core::motion::Motion::spring_bouncy(0.1, 0.0))
    };
    col().size(300.0, 60.0).child(item("head")).child(
        col()
            .clip()
            .h(*open)
            .child(item("in"))
            .child(item("last").fill(WASHED)),
    )
}

/// Where the light is a frame after the pointer went from `from` to `to`.
fn between(open: f32, from: f32, to: f32) -> (Runtime<f32>, Vec<Rect>) {
    let mut rt = Runtime::new(open, folding, (300.0, 60.0), 1.0, false);
    rt.frame();
    rt.pointer_move(50.0, from);
    for _ in 0..200 {
        rt.advance(1.0 / 120.0);
        rt.frame();
    }
    rt.pointer_move(50.0, to);
    rt.frame();
    rt.advance(1.0 / 60.0);
    let lights = rt.frame().cmds.iter().filter_map(|c| match c {
        Cmd::Rect {
            rect,
            paint: Paint::Solid(p),
            ..
        } if p.b == 1.0 && p.r == 0.0 && p.a > 0.0 => Some(*rect),
        _ => None,
    });
    let lights = lights.collect();
    (rt, lights)
}

#[test]
fn the_light_slides_into_a_box_that_clips_unless_it_cuts_the_item() {
    let (_, whole) = between(40.0, 10.0, 30.0);
    assert_eq!(whole.len(), 1, "one light on its way: {whole:?}");
    assert!(whole[0].y > 0.0 && whole[0].y < 20.0, "{whole:?}");
    // Half folded, the row in the box is cut: the light is not drawn over what hides it.
    let (_, cut) = between(10.0, 10.0, 25.0);
    assert!(
        cut.iter().all(|r| r.y == 0.0 || r.y == 20.0),
        "each stays on its own item: {cut:?}"
    );
}

#[test]
fn a_chosen_items_wash_goes_as_the_light_comes_and_is_back_after() {
    let red = |rt: &mut Runtime<f32>| {
        let washes = rt.frame().cmds.iter().filter_map(|c| match c {
            Cmd::Rect {
                paint: Paint::Solid(p),
                ..
            } if p.r > 0.0 => Some(p.a),
            _ => None,
        });
        washes.fold(0.0, f32::max)
    };
    let (mut rt, lights) = between(40.0, 30.0, 50.0);
    assert!(
        lights.len() == 1 && lights[0].y > 20.0 && lights[0].y < 40.0,
        "{lights:?}"
    );
    let going = red(&mut rt);
    assert!(going > 0.0 && going < WASHED.a, "it fades: {going}");

    let (mut rt, lights) = between(40.0, 50.0, 30.0);
    assert!(
        lights.len() == 1 && lights[0].y > 20.0 && lights[0].y < 40.0,
        "{lights:?}"
    );
    let coming = red(&mut rt);
    assert!(coming < WASHED.a, "it comes back by and by: {coming}");
    for _ in 0..200 {
        rt.advance(1.0 / 120.0);
        rt.frame();
    }
    assert_eq!(red(&mut rt), WASHED.a);
}

/// How a row says that it is chosen.
#[derive(Clone, Copy, Debug)]
enum Chosen {
    Wash,
    Yields,
    WashInGroup,
}

/// The wash of a chosen row, which the light shows through.
const TINT: Color = Color::new(1.0, 0.0, 0.0, 0.4);

/// Three rows, the middle one chosen.
fn chosen(how: &Chosen, _: &Cx) -> El<Chosen> {
    let row = |key: &str| {
        el().key(key)
            .size(100.0, 20.0)
            .hover_fill(OVER)
            .animate(weft_core::motion::Motion::ease(0.1))
    };
    let middle = if matches!(how, Chosen::Yields) {
        row("b").fill(CHOSEN).yield_fill(Color::TRANSPARENT)
    } else {
        row("b").fill(TINT)
    };
    let rows = col().child(row("a")).child(middle).child(row("c"));
    if matches!(how, Chosen::WashInGroup) {
        rows.hover_group()
    } else {
        rows
    }
}

#[test]
fn a_chosen_item_is_neither_bare_nor_filled_twice_as_the_light_comes_and_goes() {
    // How much of the chosen row is filled: by the part of it the light is on, and its own fill.
    let filled = |rt: &mut Runtime<Chosen>, whole: f32| {
        let mut sum = 0.0;
        for c in &rt.frame().cmds {
            if let Cmd::Rect {
                rect,
                paint: Paint::Solid(p),
                ..
            } = c
            {
                let over = (rect.bottom().min(40.0) - rect.y.max(20.0)).max(0.0) / 20.0;
                sum += over * if p.b > 0.0 { p.a } else { p.a / whole };
            }
        }
        sum
    };
    for how in [Chosen::Wash, Chosen::Yields, Chosen::WashInGroup] {
        // Onto it, off it, and across it, both ways.
        for (from, to) in [(0, 1), (1, 0), (2, 1), (1, 2), (0, 2), (2, 0)] {
            let mut rt = Runtime::new(how, chosen, (100.0, 60.0), 1.0, false);
            let middle = |i: i32| 10.0 + 20.0 * i as f32;
            rt.pointer_move(50.0, middle(from));
            for _ in 0..60 {
                rt.advance(1.0 / 60.0);
                rt.frame();
            }
            rt.pointer_move(50.0, middle(to));
            for frame in 0..60 {
                rt.advance(1.0 / 60.0);
                let whole = if matches!(how, Chosen::Yields) {
                    1.0
                } else {
                    TINT.a
                };
                let part = filled(&mut rt, whole);
                assert!(
                    (part - 1.0).abs() < 0.02,
                    "{how:?}, from {from} to {to}, frame {frame}: {part} of it is filled"
                );
            }
        }
    }
}

#[test]
fn the_light_takes_the_next_items_colour_no_sooner_than_it_leaves() {
    const FAINT: Color = Color::new(0.0, 0.0, 0.0, 0.05);
    // As a chosen row under the pointer is to a plain one.
    const STRONG: Color = Color::new(0.0, 0.0, 0.0, 0.1);
    fn view(_: &(), _: &Cx) -> El<()> {
        let row = |key: &str, over: Color| {
            el().key(key)
                .size(100.0, 20.0)
                .hover_fill(over)
                .animate(weft_core::motion::Motion::ease(0.1))
        };
        col().child(row("a", FAINT)).child(row("b", STRONG))
    }
    // How dark the first row is.
    let dark = |rt: &mut Runtime<()>| {
        let mut sum = 0.0;
        for c in &rt.frame().cmds {
            if let Cmd::Rect {
                rect,
                paint: Paint::Solid(p),
                ..
            } = c
            {
                sum += (rect.bottom().min(20.0) - rect.y.max(0.0)).max(0.0) / 20.0 * p.a;
            }
        }
        sum
    };
    let mut rt = Runtime::new((), view, (100.0, 40.0), 1.0, false);
    rt.pointer_move(50.0, 10.0);
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
    assert!((dark(&mut rt) - FAINT.a).abs() < 1e-3);
    rt.pointer_move(50.0, 30.0);
    for frame in 0..60 {
        rt.advance(1.0 / 60.0);
        let now = dark(&mut rt);
        assert!(now < FAINT.a + 0.001, "frame {frame}: {now}");
    }
    assert!(dark(&mut rt) < 1e-3);
}

#[test]
fn a_fill_on_its_way_to_another_is_never_darker_than_both() {
    const FAINT: Color = Color::new(0.0, 0.0, 0.0, 0.1);
    const GREY: Color = Color::new(0.85, 0.85, 0.85, 1.0);
    fn fading(grey: &bool, _: &Cx) -> El<bool> {
        el().key("box")
            .size(100.0, 20.0)
            .fill(if *grey { GREY } else { FAINT })
            .animate(weft_core::motion::Motion::ease(0.2))
    }
    // Over white.
    let lightness = |rt: &mut Runtime<bool>| {
        let fill = rt.frame().cmds.iter().find_map(|c| match c {
            Cmd::Rect {
                paint: Paint::Solid(p),
                ..
            } => Some(*p),
            _ => None,
        });
        fill.map_or(1.0, |p| 1.0 - p.a + p.a * p.r)
    };
    let mut rt = Runtime::new(false, fading, (100.0, 20.0), 1.0, false);
    assert!((lightness(&mut rt) - 0.9).abs() < 1e-3);
    rt.update(|grey, _| *grey = true);
    for _ in 0..20 {
        rt.advance(1.0 / 60.0);
        let at = lightness(&mut rt);
        assert!((0.849..=0.901).contains(&at), "{at}");
    }
    assert!((lightness(&mut rt) - 0.85).abs() < 1e-3);
}

#[test]
fn where_the_theme_says_so_the_light_is_on_the_next_item_at_once() {
    fn view(_: &(), _: &Cx) -> El<()> {
        let rows = [("a", true), ("b", false), ("c", false)];
        col().size(300.0, 300.0).child(col().hover_group().children(
            rows.map(|(key, chosen)| {
                item(key, chosen).animate(weft_core::motion::Motion::ease(0.1))
            }),
        ))
    }
    let mut rt = Runtime::new((), view, (300.0, 300.0), 1.0, false);
    let theme = |mut t: weft_core::Theme| {
        t.motion.light_slides = false;
        t
    };
    rt.set_themes(
        theme(weft_core::Theme::light()),
        theme(weft_core::Theme::dark()),
    );
    rt.frame();
    for key in ["b", "c", "b"] {
        let (x, y) = centre(&mut rt, key);
        rt.pointer_move(x, y);
        let on = rt.rect_of(key).unwrap();
        assert_eq!(fills(&mut rt, OVER), [on], "{key}");
        assert!(fills(&mut rt, CHOSEN).is_empty(), "the chosen item yields");
        assert!(!rt.is_moving(), "nothing is on its way");
    }
    rt.pointer_leave();
    let chosen = rt.rect_of("a").unwrap();
    assert_eq!(fills(&mut rt, CHOSEN), [chosen]);
    assert!(fills(&mut rt, OVER).is_empty());
}

#[test]
fn an_element_is_drawn_towards_the_pointer_with_no_view_run() {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    fn view(_: &(), _: &Cx) -> El<()> {
        RUNS.fetch_add(1, Ordering::Relaxed);
        el().size(300.0, 300.0).child(
            el().key("eye")
                .absolute()
                .left(140.0)
                .top(140.0)
                .size(20.0, 20.0)
                .fill(OVER)
                .toward_pointer(5.0, 5.0)
                .animate(weft_core::motion::Motion::ease(0.1)),
        )
    }
    let mut rt = Runtime::new((), view, (300.0, 300.0), 1.0, false);
    let at = |rt: &mut Runtime<()>| rt.rect_of("eye").unwrap();
    rt.frame();
    let rest = at(&mut rt);
    let runs = RUNS.load(Ordering::Relaxed);
    let look = |rt: &mut Runtime<()>, x: f32, y: f32| {
        rt.pointer_move(x, y);
        rt.advance(0.5);
        assert!(!rt.is_moving(), "a pointer at rest draws nothing");
        let r = at(rt);
        (r.x - rest.x, r.y - rest.y)
    };
    let (far, up) = look(&mut rt, 299.0, 150.0);
    assert!(far > 2.5 && far <= 5.0 && up.abs() < 0.01, "{far} {up}");
    let (near, _) = look(&mut rt, 165.0, 150.0);
    assert!(near > 0.0 && near < far, "{near} {far}");
    let (left, down) = look(&mut rt, 1.0, 299.0);
    assert!(left < -1.5 && down > 1.5, "{left} {down}");
    rt.pointer_leave();
    rt.advance(0.5);
    assert_eq!(at(&mut rt), rest);
    assert_eq!(RUNS.load(Ordering::Relaxed), runs);
}
