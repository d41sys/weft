//! `mirror_rtl`: an element laid out right to left is drawn turned about, and turning it on or off
//! on a kept element draws again.

use weft_core::{Color, Cx, Direction, El, Runtime, col, el};
use weft_gfx::{Cmd, Paint};

const MARK: Color = Color::new(0.1, 0.2, 0.9, 1.0);

struct Ui {
    mirror: bool,
}

/// A 100 px box laid out right to left, with a 10 px mark at its left edge.
fn view(ui: &Ui, _: &Cx) -> El<Ui> {
    let boxed = col()
        .key("box")
        .size(100.0, 40.0)
        .dir(Direction::Rtl)
        .child(
            el().size(10.0, 10.0)
                .absolute()
                .left(0.0)
                .top(0.0)
                .fill(MARK),
        );
    col()
        .pad(20.0)
        .child(if ui.mirror { boxed.mirror_rtl() } else { boxed })
}

/// Where the mark's middle is drawn along x, through the layers it is in.
fn mark_x(rt: &mut Runtime<Ui>) -> f32 {
    let mut layers = Vec::new();
    for c in &rt.frame().cmds {
        match c {
            Cmd::PushLayer(l) => {
                let to_screen = layers.last().map_or(l.transform, |o| l.transform.then(o));
                layers.push(to_screen);
            }
            Cmd::PopLayer => {
                layers.pop();
            }
            Cmd::Rect {
                rect,
                paint: Paint::Solid(c),
                ..
            } if *c == MARK => {
                let mid = rect.center();
                return layers
                    .last()
                    .map_or(mid, |t| t.apply(mid).expect("in front"))
                    .x;
            }
            _ => {}
        }
    }
    panic!("the mark is drawn");
}

#[test]
fn mirroring_turned_on_and_off_on_a_kept_element_draws_again() {
    let mut rt = Runtime::new(Ui { mirror: false }, view, (400.0, 300.0), 1.0, false);
    let plain = mark_x(&mut rt);
    let b = rt.rect_of("box").expect("the box");
    assert!(
        (plain - (b.x + 5.0)).abs() < 0.01,
        "at the left edge: {plain}"
    );
    rt.update(|ui, _| ui.mirror = true);
    let turned = mark_x(&mut rt);
    assert!(
        (turned - (b.x + b.w - 5.0)).abs() < 0.01,
        "turned about to the right edge: {turned}"
    );
    rt.update(|ui, _| ui.mirror = false);
    assert!((mark_x(&mut rt) - plain).abs() < 0.01, "and back");
}
