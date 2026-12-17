//! Arrow: its motion goes forward, whichever way the box around it is set.

use weft::{Cx, Direction, El, Point, Runtime, col};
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

/// Where the arrow's tip and tail are drawn along x: its path's right and left ends, through
/// its own transform and those of the layers it is in.
fn arrow_ends(rt: &mut Runtime<Ui>) -> (f32, f32) {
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
            Cmd::Path {
                path, transform, ..
            } => {
                let p = weft::Projective::from(*transform);
                let to_screen = layers.last().map_or(p, |o| p.then(o));
                let b = path.bounds();
                let y = b.y + b.h * 0.5;
                let tip = to_screen.apply(Point::new(b.x + b.w, y)).expect("in front");
                let tail = to_screen.apply(Point::new(b.x, y)).expect("in front");
                return (tip.x, tail.x);
            }
            _ => {}
        }
    }
    panic!("the arrow is drawn");
}

/// Which way the arrow points (1 right, -1 left), and how far its tip moves when its card is
/// reached, in a window set left to right.
fn reached(rtl_box: bool) -> (f32, f32) {
    let mut rt = Runtime::new(Ui { rtl_box }, view, (400.0, 300.0), 1.0, false);
    rt.set_direction(Direction::Ltr);
    rt.frame();
    let (tip, tail) = arrow_ends(&mut rt);
    let card = rt.rect_of("card").expect("the card");
    rt.pointer_move(card.x + 100.0, card.y + 50.0);
    rt.advance(2.0);
    ((tip - tail).signum(), arrow_ends(&mut rt).0 - tip)
}

#[test]
fn an_arrow_in_a_right_to_left_box_turns_about_and_moves_the_way_it_points() {
    let (points, moves) = reached(false);
    assert_eq!(points, 1.0, "it points right in a left-to-right layout");
    assert!(moves > 1.0, "it nudges forward when reached: {moves}");
    let (boxed_points, boxed_moves) = reached(true);
    assert_eq!(
        boxed_points, -1.0,
        "a box set right to left in a left-to-right window turns it about"
    );
    assert!(
        (boxed_moves + moves).abs() < 0.01,
        "and it moves the way it points: {boxed_moves} vs {moves}"
    );
}
