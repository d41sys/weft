//! `Board`: choosing, moving and resizing what is on a canvas, as a person does it.

#![forbid(unsafe_code)]

mod common;

use common::{key, rect};
use weft::{Cx, El, Mods, Runtime, col};
use weft_kit::{Board, BoardItem, BoardModel, BoardTool, CanvasBox};

struct Ui {
    board: BoardModel,
    changes: usize,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().key("root").child(
        Board::new("b", "Sketch", &s.board, |s: &mut Ui| &mut s.board)
            .size(400.0, 300.0)
            .on_change(|s, _| s.changes += 1)
            .tools("Select", "Hand")
            .build(cx),
    )
}

fn app() -> Runtime<Ui> {
    Runtime::new(
        Ui {
            board: BoardModel::new(vec![
                BoardItem::new("a", "Card A", CanvasBox::new(40.0, 40.0, 80.0, 60.0)),
                BoardItem::new("b", "Card B", CanvasBox::new(220.0, 160.0, 80.0, 60.0)),
            ]),
            changes: 0,
        },
        view,
        (480.0, 400.0),
        1.0,
        false,
    )
}

fn drag(rt: &mut Runtime<Ui>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_down(from.0, from.1);
    rt.pointer_move((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    rt.pointer_move(to.0, to.1);
    rt.pointer_up(to.0, to.1);
}

#[test]
fn a_marquee_on_the_empty_board_chooses_what_it_touches() {
    let mut rt = app();
    let b = rect(&mut rt, "b");
    drag(&mut rt, (b.x + 10.0, b.y + 10.0), (b.x + 60.0, b.y + 60.0));
    assert_eq!(rt.state().board.selection, ["a"]);
    assert_eq!(rt.state().changes, 1);
    drag(
        &mut rt,
        (b.x + 10.0, b.y + 10.0),
        (b.x + 390.0, b.y + 290.0),
    );
    assert_eq!(rt.state().board.selection, ["a", "b"]);
    assert!(
        rt.rect_of("b:marquee").is_none(),
        "the marquee goes when the drag ends"
    );
}

#[test]
fn dragging_an_item_moves_it_and_its_handles_resize_it() {
    let mut rt = app();
    let a = rect(&mut rt, "b:item:a");
    drag(&mut rt, (a.x + 20.0, a.y + 20.0), (a.x + 70.0, a.y + 50.0));
    let f = rt.state().board.items[0].frame;
    assert_eq!((f.x, f.y), (90.0, 70.0));
    assert_eq!(rt.state().board.selection, ["a"]);

    let h = rect(&mut rt, "b:handle:se");
    drag(&mut rt, (h.x + 5.0, h.y + 5.0), (h.x + 25.0, h.y + 15.0));
    let f = rt.state().board.items[0].frame;
    assert_eq!((f.x, f.y, f.w, f.h), (90.0, 70.0, 100.0, 70.0));
    assert_eq!(rt.state().changes, 2);
}

#[test]
fn shift_and_a_click_add_an_item_to_the_choice_or_take_it_out() {
    let mut rt = app();
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    let (a, b) = (rect(&mut rt, "b:item:a"), rect(&mut rt, "b:item:b"));
    rt.press_at(a.x + 5.0, a.y + 5.0);
    assert_eq!(rt.state().board.selection, ["a"]);
    rt.press_at_with(b.x + 5.0, b.y + 5.0, 1, shift);
    assert_eq!(rt.state().board.selection, ["a", "b"]);
    rt.press_at_with(a.x + 5.0, a.y + 5.0, 1, shift);
    assert_eq!(rt.state().board.selection, ["b"]);
}

#[test]
fn keys_nudge_and_delete_the_choice() {
    let mut rt = app();
    rt.update(|s, _| s.board.select("b", false));
    assert!(rt.focus("b"));
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().board.items[1].frame.x, 221.0);
    key(&mut rt, "Delete");
    assert_eq!(rt.state().board.items.len(), 1);
    assert!(rt.state().board.selection.is_empty());
    assert_eq!(rt.state().changes, 2);
}

#[test]
fn the_hand_tool_pans_instead_of_choosing() {
    let mut rt = app();
    assert!(rt.press_key("b:tool:hand"));
    assert_eq!(rt.state().board.tool, BoardTool::Hand);
    let b = rect(&mut rt, "b");
    drag(
        &mut rt,
        (b.x + 10.0, b.y + 250.0),
        (b.x + 40.0, b.y + 270.0),
    );
    assert!(rt.state().board.selection.is_empty());
    assert_eq!(
        (rt.state().board.view.pan_x, rt.state().board.view.pan_y),
        (30.0, 20.0)
    );
}
