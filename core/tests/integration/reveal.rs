//! `show_on_hover`: a revealed element is drawn while the pointer is over its parent or over the
//! nearest pressable element it is in, or while that pressable element has the focus from the
//! keyboard, and not for a pressable element further out or after a click has left.

use weft_core::motion::Motion;
use weft_core::{Color, Cx, El, KeyEvent, Repeat, Runtime, Transition, col, el, row};
use weft_gfx::{Cmd, Paint};

const MARK: Color = Color::new(0.1, 0.2, 0.9, 1.0);

struct Cards;

/// A card that is pressed as a whole, with the revealed mark deep in a row at its top, and an
/// outer pressable panel around it that is larger than the card.
fn view(_: &Cards, _: &Cx) -> El<Cards> {
    col().pad(20.0).child(
        col()
            .key("panel")
            .size(300.0, 200.0)
            .pad(10.0)
            .on_press(|_: &mut Cards| {})
            .child(
                col()
                    .key("card")
                    .size(200.0, 100.0)
                    .focusable()
                    .on_press(|_: &mut Cards| {})
                    .child(
                        row()
                            .key("row")
                            .h(20.0)
                            .child(el().key("words").size(40.0, 20.0))
                            .child(el().key("mark").size(20.0, 20.0).fill(MARK).show_on_hover()),
                    ),
            ),
    )
}

/// Whether the mark is drawn with any opacity.
fn mark_shows(rt: &mut Runtime<Cards>) -> bool {
    let mut opacity = vec![1.0_f32];
    for c in &rt.frame().cmds {
        match c {
            Cmd::PushLayer(l) => opacity.push(opacity.last().copied().unwrap_or(1.0) * l.opacity),
            Cmd::PopLayer => {
                opacity.pop();
            }
            Cmd::Rect {
                paint: Paint::Solid(c),
                ..
            } if *c == MARK => return opacity.last().copied().unwrap_or(1.0) > 0.0,
            _ => {}
        }
    }
    false
}

fn cards() -> Runtime<Cards> {
    let mut rt = Runtime::new(Cards, view, (400.0, 300.0), 1.0, false);
    rt.frame();
    rt
}

#[test]
fn a_revealed_mark_shows_while_its_card_is_hovered_not_only_its_parent() {
    let mut rt = cards();
    assert!(!mark_shows(&mut rt), "hidden with the pointer away");
    let card = rt.rect_of("card").expect("the card");
    let row = rt.rect_of("row").expect("the row");
    // Over the card, below the row the mark is in.
    let (x, y) = (card.x + 150.0, card.y + 80.0);
    assert!(y > row.y + row.h);
    rt.pointer_move(x, y);
    assert!(mark_shows(&mut rt), "shown while the card is hovered");
    rt.pointer_leave();
    assert!(!mark_shows(&mut rt), "hidden again when the pointer leaves");
}

#[test]
fn a_revealed_mark_shows_while_its_card_has_the_keyboard_focus() {
    let mut rt = cards();
    for _ in 0..4 {
        if rt.focused().is_some_and(|k| k.as_str() == "card") {
            break;
        }
        rt.key_down(&KeyEvent::new("Tab"));
        rt.frame();
    }
    assert!(
        rt.focused().is_some_and(|k| k.as_str() == "card"),
        "Tab reaches the card"
    );
    assert!(mark_shows(&mut rt), "shown while the card has the focus");
    rt.blur();
    assert!(!mark_shows(&mut rt));
}

#[test]
fn a_click_that_focuses_the_card_does_not_keep_the_mark_once_the_pointer_leaves() {
    let mut rt = cards();
    let card = rt.rect_of("card").expect("the card");
    let (x, y) = (card.x + 150.0, card.y + 80.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    assert!(
        rt.focused().is_some_and(|k| k.as_str() == "card"),
        "the click focuses the card"
    );
    assert!(mark_shows(&mut rt), "shown while hovered");
    rt.pointer_leave();
    assert!(
        !mark_shows(&mut rt),
        "a focus from the pointer does not keep it"
    );
}

#[test]
fn only_the_nearest_pressable_reveals() {
    let mut rt = cards();
    let panel = rt.rect_of("panel").expect("the panel");
    let card = rt.rect_of("card").expect("the card");
    // Over the panel, outside the card.
    let (x, y) = (panel.x + panel.w - 20.0, panel.y + panel.h - 20.0);
    assert!(x > card.x + card.w && y > card.y + card.h);
    rt.pointer_move(x, y);
    assert!(
        !mark_shows(&mut rt),
        "a pressable further out than the card does not reveal it"
    );
}

struct Arrowed;

/// A card holding a head that sits 10 px back until the card is reached (over a slow second),
/// and steps 6 px on while the card is held (in a quick tenth of one).
fn arrowed(_: &Arrowed, _: &Cx) -> El<Arrowed> {
    col().pad(20.0).child(
        col()
            .key("card")
            .size(200.0, 100.0)
            .on_press(|_: &mut Arrowed| {})
            .child(
                el().key("head")
                    .size(20.0, 20.0)
                    .fill(MARK)
                    .until_reached(Transition::new(Motion::linear(1.0)).offset(-10.0, 0.0))
                    .while_held(Transition::new(Motion::linear(0.1)).offset(6.0, 0.0)),
            ),
    )
}

/// How far the head is drawn from its place along x: the sum of the moves of the layers it is in.
fn head_dx(rt: &mut Runtime<Arrowed>) -> f32 {
    let mut dx = vec![0.0_f32];
    for c in &rt.frame().cmds {
        match c {
            Cmd::PushLayer(l) => dx.push(dx.last().copied().unwrap_or(0.0) + l.transform.m[4]),
            Cmd::PopLayer => {
                dx.pop();
            }
            Cmd::Rect {
                paint: Paint::Solid(c),
                ..
            } if *c == MARK => return dx.last().copied().unwrap_or(0.0),
            _ => {}
        }
    }
    panic!("the head is drawn");
}

#[test]
fn a_pose_until_reached_moves_on_hover_and_on_a_held_press() {
    let mut rt = Runtime::new(Arrowed, arrowed, (400.0, 300.0), 1.0, false);
    rt.frame();
    assert!((head_dx(&mut rt) + 10.0).abs() < 0.01, "back at rest");
    let card = rt.rect_of("card").expect("the card");
    let (x, y) = (card.x + 150.0, card.y + 80.0);
    rt.pointer_move(x, y);
    rt.advance(0.5);
    let halfway = head_dx(&mut rt);
    assert!(
        halfway < -1.0 && halfway > -9.0,
        "on its way on the slow motion: {halfway}"
    );
    rt.advance(1.0);
    assert!(head_dx(&mut rt).abs() < 0.01, "at its place while reached");
    rt.pointer_down(x, y);
    rt.advance(0.15);
    assert!(
        (head_dx(&mut rt) - 6.0).abs() < 0.01,
        "on while held, on the held pose's own quick motion"
    );
    rt.pointer_up(x, y);
    rt.advance(1.5);
    assert!(head_dx(&mut rt).abs() < 0.01, "back when let go");
    rt.pointer_leave();
    rt.advance(1.5);
    assert!(
        (head_dx(&mut rt) + 10.0).abs() < 0.01,
        "back at rest when left"
    );
}

#[test]
fn a_pose_does_not_move_under_reduced_motion() {
    let mut rt = Runtime::new(Arrowed, arrowed, (400.0, 300.0), 1.0, false);
    rt.set_reduced_motion(true);
    rt.frame();
    assert!(head_dx(&mut rt).abs() < 0.01, "still at its place");
    let card = rt.rect_of("card").expect("the card");
    rt.pointer_move(card.x + 150.0, card.y + 80.0);
    rt.advance(0.5);
    assert!(head_dx(&mut rt).abs() < 0.01);
}

#[test]
fn reduced_motion_puts_a_mark_that_sways_until_reached_in_its_place() {
    fn v(_: &Cards, _: &Cx) -> El<Cards> {
        let sway = Motion::linear(1.0).repeat(Repeat::Forever, true);
        col().key("card").size(100.0, 40.0).child(
            el().key("mark")
                .size(20.0, 20.0)
                .fill(MARK)
                .until_reached(Transition::new(sway).offset(40.0, 0.0)),
        )
    }
    let mut rt = Runtime::new(Cards, v, (200.0, 100.0), 1.0, false);
    rt.frame();
    assert_eq!(rt.rect_of("mark").expect("the mark").x, 40.0);
    rt.set_reduced_motion(true);
    rt.frame();
    assert_eq!(rt.rect_of("mark").expect("the mark").x, 0.0);
    assert!(!rt.is_animating());
}
