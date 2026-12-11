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
