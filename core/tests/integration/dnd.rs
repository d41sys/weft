//! Picking elements up and dropping them on others inside the window: where a reorder puts an
//! item, what shows while it is held, what cancels it, and the keys that do the same.

use weft_core::{Cx, El, ItemDrop, KeyEvent, Reorder, Runtime, col, el, move_item, row, text};

#[derive(Default)]
struct App {
    items: Vec<String>,
    moves: Vec<(usize, usize)>,
    pressed: Vec<String>,
    drops: Vec<ItemDrop>,
}

const ITEM_H: f32 = 30.0;

fn view(s: &App, cx: &Cx) -> El<App> {
    let order = Reorder::new("names", s.items.len(), |s: &mut App, from, to| {
        s.moves.push((from, to));
        move_item(&mut s.items, from, to);
    });
    col()
        .key("root")
        .w(200.0)
        .children(s.items.iter().enumerate().map(|(i, name)| {
            let n = name.clone();
            order.item(
                cx,
                i,
                name.as_str(),
                el().w(200.0)
                    .h(ITEM_H)
                    .child(text(name.clone()))
                    .on_press(move |s: &mut App| s.pressed.push(n.clone())),
            )
        }))
        // A target of its own, apart from the list, and something that carries a payload.
        .child(
            el().key("bin")
                .w(200.0)
                .h(40.0)
                .on_item_drop(|s: &mut App, d| s.drops.push(d.clone())),
        )
        .child(el().key("tag").w(60.0).h(20.0).draggable("tag"))
}

fn app() -> Runtime<App> {
    let s = App {
        items: ["a", "b", "c", "d"].map(String::from).to_vec(),
        ..App::default()
    };
    Runtime::new(s, view, (300.0, 400.0), 1.0, false)
}

fn order(rt: &Runtime<App>) -> String {
    rt.state().items.concat()
}

/// Picks `from` up by its middle and takes it to `(x, y)`, in steps.
fn carry(rt: &mut Runtime<App>, from: &str, to: (f32, f32)) {
    let r = rt.rect_of(from).unwrap();
    let start = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.pointer_down(start.0, start.1);
    for k in 1..=5 {
        let t = k as f32 / 5.0;
        rt.pointer_move(
            start.0 + (to.0 - start.0) * t,
            start.1 + (to.1 - start.1) * t,
        );
    }
}

/// The point in the lower or upper half of an item, a quarter of its height from the edge.
fn half(rt: &mut Runtime<App>, key: &str, lower: bool) -> (f32, f32) {
    let r = rt.rect_of(key).unwrap();
    let y = if lower {
        r.y + r.h * 0.75
    } else {
        r.y + r.h * 0.25
    };
    (r.x + r.w / 2.0, y)
}

#[test]
fn an_item_dropped_on_the_lower_half_of_another_goes_after_it() {
    let mut rt = app();
    let to = half(&mut rt, "c", true);
    carry(&mut rt, "a", to);
    rt.pointer_up(to.0, to.1);
    assert_eq!(order(&rt), "bcad");
    assert_eq!(rt.state().moves, [(0, 2)]);
}

#[test]
fn an_item_dropped_on_the_upper_half_of_another_goes_before_it() {
    let mut rt = app();
    let to = half(&mut rt, "c", false);
    carry(&mut rt, "a", to);
    rt.pointer_up(to.0, to.1);
    assert_eq!(order(&rt), "bacd");
    assert_eq!(rt.state().moves, [(0, 1)]);
}

#[test]
fn an_item_can_go_up_the_list_and_to_the_ends() {
    let mut rt = app();
    let to = half(&mut rt, "b", false);
    carry(&mut rt, "d", to);
    rt.pointer_up(to.0, to.1);
    assert_eq!(order(&rt), "adbc");

    let mut rt = app();
    let to = half(&mut rt, "a", false);
    carry(&mut rt, "c", to);
    rt.pointer_up(to.0, to.1);
    assert_eq!(order(&rt), "cabd", "before the first");

    let mut rt = app();
    let to = half(&mut rt, "d", true);
    carry(&mut rt, "a", to);
    rt.pointer_up(to.0, to.1);
    assert_eq!(order(&rt), "bcda", "after the last");
    assert_eq!(rt.state().moves, [(0, 3)]);
}

#[test]
fn the_insertion_line_is_on_the_side_the_item_would_go_in() {
    let mut rt = app();
    let to = half(&mut rt, "c", true);
    carry(&mut rt, "a", to);
    let held = rt.dragging().expect("a is held");
    assert_eq!(held.source.as_ref().map(|k| k.as_str()), Some("a"));
    let over = held.over.expect("over c");
    assert_eq!(over.key.as_ref().map(|k| k.as_str()), Some("c"));
    assert!(over.after_y);

    let c = rt.rect_of("c").unwrap();
    let line = rt.rect_of("c:line").expect("the line shows under c");
    assert!(
        (line.y + line.h / 2.0 - (c.y + c.h)).abs() < 1.5,
        "{line:?}"
    );
    assert_eq!((line.x, line.w, line.h), (c.x, c.w, 2.0));
    assert!(rt.rect_of("b:line").is_none());

    // On the upper half it moves to the top edge of the same item.
    rt.pointer_move(to.0, c.y + 5.0);
    let line = rt.rect_of("c:line").expect("the line shows over c");
    assert!((line.y + line.h / 2.0 - c.y).abs() < 1.5, "{line:?}");

    rt.pointer_up(to.0, c.y + 5.0);
    assert!(rt.rect_of("c:line").is_none(), "gone with the drop");
    assert!(rt.dragging().is_none());
}

#[test]
fn no_line_shows_where_the_drop_would_move_nothing() {
    let mut rt = app();
    // b over the upper half of c is where it already is.
    let to = half(&mut rt, "c", false);
    carry(&mut rt, "b", to);
    assert!(rt.rect_of("c:line").is_none());
    rt.pointer_up(to.0, to.1);
    assert_eq!(order(&rt), "abcd");
    assert!(rt.state().moves.is_empty());

    // And on itself.
    let mut rt = app();
    let to = half(&mut rt, "b", true);
    carry(&mut rt, "b", to);
    assert!(rt.rect_of("b:line").is_none());
    rt.pointer_up(to.0, to.1);
    assert!(rt.state().moves.is_empty());
}

#[test]
fn the_held_item_follows_the_pointer_and_is_not_under_it() {
    let mut rt = app();
    let a = rt.rect_of("a").unwrap();
    let to = half(&mut rt, "c", true);
    carry(&mut rt, "a", to);
    let held = rt.rect_of("a").unwrap();
    assert_eq!(held.x, a.x);
    // The tree says which element is held, and only that one.
    let tree = rt.tree().to_string();
    assert_eq!(tree.matches("\"held\":true").count(), 1, "{tree}");
    assert!(
        (held.y - (a.y + to.1 - (a.y + a.h / 2.0))).abs() < 0.01,
        "{held:?}"
    );
    // What it covers answers the pointer: c, not a.
    assert_eq!(
        rt.dragging()
            .unwrap()
            .over
            .unwrap()
            .key
            .as_ref()
            .map(|k| k.as_str()),
        Some("c")
    );
    assert_eq!(rt.cursor(), weft_core::Cursor::Grabbing);
    rt.pointer_up(to.0, to.1);
    assert_eq!(rt.cursor(), Default::default());
    assert!(!rt.tree().to_string().contains("\"held\""));
}

#[test]
fn escape_and_a_drop_elsewhere_put_the_item_back_and_run_nothing() {
    let mut rt = app();
    let a = rt.rect_of("a").unwrap();
    let to = half(&mut rt, "c", true);
    carry(&mut rt, "a", to);
    assert!(rt.key_down(&KeyEvent::new("Escape")));
    assert!(rt.dragging().is_none());
    assert_eq!(rt.rect_of("a").unwrap(), a, "back in its place");
    rt.pointer_up(to.0, to.1);
    assert!(rt.state().moves.is_empty());
    assert!(rt.state().pressed.is_empty(), "a drag is not a press");

    // Let go over nothing that takes it.
    let mut rt = app();
    carry(&mut rt, "a", (280.0, 380.0));
    assert!(rt.dragging().is_some_and(|d| d.over.is_none()));
    rt.pointer_up(280.0, 380.0);
    assert!(rt.state().moves.is_empty());
    assert_eq!(rt.rect_of("a").unwrap(), a);
}

#[test]
fn a_press_that_hardly_moves_is_a_press_and_a_drag_is_not() {
    let mut rt = app();
    let r = rt.rect_of("b").unwrap();
    let (x, y) = (r.x + 20.0, r.y + 15.0);
    rt.pointer_down(x, y);
    rt.pointer_move(x + 2.0, y + 1.0);
    assert!(rt.dragging().is_none(), "under the slop");
    rt.pointer_up(x + 2.0, y + 1.0);
    assert_eq!(rt.state().pressed, ["b"]);

    let mut rt = app();
    let to = half(&mut rt, "d", true);
    carry(&mut rt, "b", to);
    rt.pointer_up(to.0, to.1);
    assert!(rt.state().pressed.is_empty());
}

#[test]
fn the_target_gets_the_payload_and_where_the_pointer_was_in_it() {
    let mut rt = app();
    let bin = rt.rect_of("bin").unwrap();
    carry(&mut rt, "tag", (bin.x + 150.0, bin.y + 10.0));
    assert!(rt.pointer_up(bin.x + 150.0, bin.y + 10.0));
    let d = &rt.state().drops;
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].payload, "tag");
    assert_eq!((d[0].x, d[0].y, d[0].w, d[0].h), (150.0, 10.0, 200.0, 40.0));
    assert!(d[0].after_x() && !d[0].after_y());
    // The list items took no tag: its payload is not theirs, and the list did not change.
    assert_eq!(order(&rt), "abcd");
}

#[test]
fn alt_and_the_arrows_move_the_focused_item() {
    let mut rt = app();
    assert!(rt.focus("b"));
    assert!(rt.key_down(&KeyEvent::new("ArrowDown").alt()));
    assert_eq!(order(&rt), "acbd");
    assert_eq!(rt.state().moves, [(1, 2)]);
    // The focus went with it.
    assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("b"));
    assert!(rt.key_down(&KeyEvent::new("ArrowDown").alt()));
    assert_eq!(order(&rt), "acdb");
    // At the end there is nowhere to go, and the key is still the list's.
    assert!(rt.key_down(&KeyEvent::new("ArrowDown").alt()));
    assert_eq!(order(&rt), "acdb");
    assert!(rt.key_down(&KeyEvent::new("ArrowUp").alt()));
    assert_eq!(order(&rt), "acbd");
    assert!(rt.key_down(&KeyEvent::new("Home").alt()));
    assert_eq!(order(&rt), "bacd");
    assert!(rt.key_down(&KeyEvent::new("End").alt()));
    assert_eq!(order(&rt), "acdb");
    assert_eq!(rt.state().moves, [(1, 2), (2, 3), (3, 2), (2, 0), (0, 3)]);
}

#[test]
fn the_arrows_alone_do_not_reorder() {
    let mut rt = app();
    assert!(rt.focus("b"));
    rt.key_down(&KeyEvent::new("ArrowDown"));
    rt.key_down(&KeyEvent::new("ArrowDown").shift());
    rt.key_down(&KeyEvent::new("ArrowDown").alt().ctrl());
    assert_eq!(order(&rt), "abcd");
}

#[test]
fn a_row_of_items_is_reordered_by_the_halves_left_and_right() {
    #[derive(Default)]
    struct Tabs {
        names: Vec<String>,
    }
    fn tabs(s: &Tabs, cx: &Cx) -> El<Tabs> {
        let order = Reorder::new("tabs", s.names.len(), |s: &mut Tabs, from, to| {
            move_item(&mut s.names, from, to);
        })
        .horizontal();
        row().children(s.names.iter().enumerate().map(|(i, n)| {
            order.item(
                cx,
                i,
                n.as_str(),
                el().w(60.0).h(24.0).child(text(n.clone())),
            )
        }))
    }
    let mut rt = Runtime::new(
        Tabs {
            names: ["x", "y", "z"].map(String::from).to_vec(),
        },
        tabs,
        (300.0, 100.0),
        1.0,
        false,
    );
    let z = rt.rect_of("z").unwrap();
    let x = rt.rect_of("x").unwrap();
    let start = (x.x + 30.0, x.y + 12.0);
    rt.pointer_down(start.0, start.1);
    for k in 1..=4 {
        rt.pointer_move(start.0 + (z.x + 50.0 - start.0) * k as f32 / 4.0, start.1);
    }
    let line = rt
        .rect_of("z:line")
        .expect("a vertical line at the right of z");
    assert_eq!((line.w, line.h), (2.0, z.h));
    assert!((line.x + 1.0 - (z.x + z.w)).abs() < 1.5, "{line:?}");
    rt.pointer_up(z.x + 50.0, start.1);
    assert_eq!(rt.state().names.concat(), "yzx");

    assert!(rt.focus("x"));
    assert!(rt.key_down(&KeyEvent::new("ArrowLeft").alt()));
    assert_eq!(rt.state().names.concat(), "yxz");
}

#[test]
fn move_item_is_remove_and_insert() {
    let mut v = vec![1, 2, 3, 4];
    assert!(move_item(&mut v, 3, 0));
    assert_eq!(v, [4, 1, 2, 3]);
    assert!(move_item(&mut v, 0, 99), "past the end is the end");
    assert_eq!(v, [1, 2, 3, 4]);
    assert!(!move_item(&mut v, 2, 2));
    assert!(!move_item(&mut v, 9, 0));
    assert_eq!(v, [1, 2, 3, 4]);
    let mut empty: Vec<u8> = Vec::new();
    assert!(!move_item(&mut empty, 0, 0));
}
