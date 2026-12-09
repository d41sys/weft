//! `show_on_hover`: a revealed element is drawn while the pointer is over its parent or over the
//! nearest pressable element it is in, or while the focus is on that pressable element, and not
//! for a pressable element further out.

use weft_core::{Color, Cx, El, Runtime, col, el, row};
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
fn a_revealed_mark_shows_while_its_card_has_the_focus() {
    let mut rt = cards();
    assert!(rt.focus("card"));
    assert!(mark_shows(&mut rt), "shown while the card has the focus");
    rt.blur();
    assert!(!mark_shows(&mut rt));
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
