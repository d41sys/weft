//! Arrow: its motion goes forward, whichever way the box around it is set.

use weft::{Cx, Direction, El, Runtime, col};
use weft_gfx::Cmd;
use weft_kit::{Arrow, ArrowMotion};

struct Ui {
    rtl_box: bool,
}

fn view(ui: &Ui, cx: &Cx) -> El<Ui> {
    let card = col()
        .key("card")
        .size(200.0, 100.0)
        .on_press(|_: &mut Ui| {})
        .child(Arrow::new().motion(ArrowMotion::Nudge).build(cx));
    let page = col().pad(20.0).child(card);
    if ui.rtl_box {
        page.dir(Direction::Rtl)
    } else {
        page
    }
}

/// Where the arrow's path is drawn along x: the moves of the layers it is in and its own.
fn arrow_x(rt: &mut Runtime<Ui>) -> f32 {
    let mut dx = vec![0.0_f32];
    for c in &rt.frame().cmds {
        match c {
            Cmd::PushLayer(l) => dx.push(dx.last().copied().unwrap_or(0.0) + l.transform.m[4]),
            Cmd::PopLayer => {
                dx.pop();
            }
            Cmd::Path { transform, .. } => {
                return dx.last().copied().unwrap_or(0.0) + transform.m[4];
            }
            _ => {}
        }
    }
    panic!("the arrow is drawn");
}

/// How far the arrow moves when its card is reached, in a window set left to right.
fn reached_move(rtl_box: bool) -> f32 {
    let mut rt = Runtime::new(Ui { rtl_box }, view, (400.0, 300.0), 1.0, false);
    rt.set_direction(Direction::Ltr);
    rt.frame();
    let rest = arrow_x(&mut rt);
    let card = rt.rect_of("card").expect("the card");
    rt.pointer_move(card.x + 100.0, card.y + 50.0);
    rt.advance(2.0);
    arrow_x(&mut rt) - rest
}

#[test]
fn an_arrow_in_a_right_to_left_box_moves_the_way_it_points() {
    let ltr = reached_move(false);
    assert!(ltr > 1.0, "it nudges forward when reached: {ltr}");
    let boxed = reached_move(true);
    assert!(
        (boxed - ltr).abs() < 0.01,
        "a box set right to left in a left-to-right window moves it the same way it points: {boxed} vs {ltr}"
    );
}
