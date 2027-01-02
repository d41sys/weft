//! `Board`: choosing, moving and resizing what is on a canvas, as a person does it.

use crate::common;

use common::{key, rect};
use weft::{Cx, El, KeyEvent, Mods, Point, Runtime, col};
use weft_kit::{
    Board, BoardItem, BoardModel, BoardPort, BoardTool, BoardWire, CanvasBox, ContextMenuModel,
    JoinRule, MenuOption, PortFlow, PortSide, WireEnd,
};

struct Ui {
    board: BoardModel,
    changes: usize,
    menu: ContextMenuModel,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().key("root").child(
        Board::new("b", "Sketch", &s.board, |s: &mut Ui| &mut s.board)
            .size(400.0, 300.0)
            .on_change(|s, _| s.changes += 1)
            .tools("Select", "Hand")
            .context_menu(
                &s.menu,
                |s| &mut s.menu,
                vec![
                    MenuOption::new("Straighten").on_press(|s: &mut Ui, _| {
                        s.board.straighten();
                    }),
                    MenuOption::new("Delete").on_press(|s: &mut Ui, _| {
                        s.board.delete_selection();
                    }),
                ],
            )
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
            menu: ContextMenuModel::new(),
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

/// A source over two sinks, the first of them wired to it.
fn wired() -> Runtime<Ui> {
    let mut rt = app();
    let output = || BoardPort::new("out", PortSide::Bottom).flow(PortFlow::Out);
    let input = || BoardPort::new("in", PortSide::Top).flow(PortFlow::In);
    let item = |id: &str, x, y| BoardItem::new(id, id, CanvasBox::new(x, y, 80.0, 40.0));
    rt.update(move |s, _| {
        s.board = BoardModel::wired(
            vec![
                item("s", 160.0, 40.0).ports([output()]),
                item("l", 40.0, 200.0).ports([input()]),
                item("r", 280.0, 200.0).ports([input()]),
            ],
            vec![BoardWire::new(
                "w",
                WireEnd::new("s", "out"),
                WireEnd::new("l", "in"),
            )],
        );
    });
    rt
}

/// The wires as `from>to` ends.
fn joins(rt: &Runtime<Ui>) -> Vec<String> {
    let wires = rt.state().board.wires.iter();
    wires
        .map(|w| {
            format!(
                "{}.{}>{}.{}",
                w.from.item, w.from.port, w.to.item, w.to.port
            )
        })
        .collect()
}

fn click(rt: &mut Runtime<Ui>, name: &str) {
    let r = rect(rt, name);
    rt.pointer_down(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.pointer_up(r.x + r.w / 2.0, r.y + r.h / 2.0);
    for _ in 0..30 {
        rt.advance(0.016);
        rt.frame();
    }
}

/// The key `name` with Cmd held.
fn command(rt: &mut Runtime<Ui>, name: &str) {
    assert!(rt.key_down(&KeyEvent::new(name).cmd()));
}

#[test]
fn a_wire_is_pulled_from_a_port_and_jumps_to_one_it_may_go_to() {
    let mut rt = wired();
    let b = rect(&mut rt, "b");
    // The bottom of the source is at 200,80; let go 15 px short of the second sink's port.
    drag(
        &mut rt,
        (b.x + 200.0, b.y + 80.0),
        (b.x + 310.0, b.y + 190.0),
    );
    assert_eq!(joins(&rt), ["s.out>l.in", "s.out>r.in"]);
    assert_eq!(rt.state().changes, 1);
    // Pulled backwards from a sink it still starts at the source; the two are joined already.
    drag(
        &mut rt,
        (b.x + 320.0, b.y + 199.0),
        (b.x + 200.0, b.y + 82.0),
    );
    // Two sinks do not join, and nor does a wire let go on nothing.
    drag(
        &mut rt,
        (b.x + 320.0, b.y + 199.0),
        (b.x + 80.0, b.y + 199.0),
    );
    drag(
        &mut rt,
        (b.x + 200.0, b.y + 80.0),
        (b.x + 200.0, b.y + 150.0),
    );
    assert_eq!(joins(&rt).len(), 2);
    let frames: Vec<f32> = rt.state().board.items.iter().map(|i| i.frame.x).collect();
    assert_eq!(frames, [160.0, 40.0, 280.0], "no item moved");
}

#[test]
fn the_app_can_refuse_a_join() {
    let mut rt = wired();
    rt.update(|s, _| s.board.may_join = JoinRule(|_, _, to| to.item != "r"));
    let b = rect(&mut rt, "b");
    drag(
        &mut rt,
        (b.x + 200.0, b.y + 80.0),
        (b.x + 320.0, b.y + 200.0),
    );
    assert_eq!(joins(&rt), ["s.out>l.in"]);
}

#[test]
fn a_press_on_a_wire_chooses_it_and_delete_removes_it() {
    let mut rt = wired();
    let b = rect(&mut rt, "b");
    // It crosses at half height, 140, from 200 to 80.
    rt.press_at(b.x + 110.0, b.y + 144.0);
    assert_eq!(rt.state().board.wire.as_deref(), Some("w"));
    assert!(rt.state().board.selection.is_empty());
    // An item takes the choice from it, and gives it back to none.
    rt.press_at(b.x + 60.0, b.y + 225.0);
    assert_eq!(rt.state().board.wire, None);
    rt.press_at(b.x + 110.0, b.y + 140.0);
    assert!(rt.focus("b"));
    key(&mut rt, "Delete");
    assert!(joins(&rt).is_empty());
    assert_eq!(rt.state().board.items.len(), 3);
    command(&mut rt, "z");
    assert_eq!(joins(&rt), ["s.out>l.in"]);
}

#[test]
fn an_item_goes_with_its_wires_and_comes_back_with_them() {
    let mut rt = wired();
    rt.update(|s, _| s.board.select("l", false));
    assert!(rt.focus("b"));
    key(&mut rt, "Delete");
    assert!(joins(&rt).is_empty());
    command(&mut rt, "z");
    assert_eq!(rt.state().board.items.len(), 3);
    assert_eq!(joins(&rt), ["s.out>l.in"]);
}

#[test]
fn a_chosen_wire_bends_where_its_dot_is_dragged_and_straightens_when_put_back() {
    let mut rt = wired();
    let b = rect(&mut rt, "b");
    rt.press_at(b.x + 110.0, b.y + 140.0);
    let dot = rect(&mut rt, "b:bend-new:0");
    let from = (dot.x + dot.w / 2.0, dot.y + dot.h / 2.0);
    drag(&mut rt, from, (b.x + 60.0, b.y + 120.0));
    let bends = |rt: &Runtime<Ui>| rt.state().board.wires[0].bends.clone();
    assert_eq!(bends(&rt).len(), 1);
    assert!((bends(&rt)[0].x - 60.0).abs() < 0.5 && (bends(&rt)[0].y - 120.0).abs() < 0.5);
    // Half way between the two ports is on the straight line.
    drag(
        &mut rt,
        (b.x + 60.0, b.y + 120.0),
        (b.x + 140.0, b.y + 141.0),
    );
    assert!(bends(&rt).is_empty());
    command(&mut rt, "z");
    assert_eq!(bends(&rt).len(), 1, "undo brings the bend back");
}

#[test]
fn a_move_a_resize_and_a_run_of_nudges_are_each_undone_at_once() {
    let mut rt = app();
    let x_w = |rt: &Runtime<Ui>| {
        let f = rt.state().board.items[0].frame;
        (f.x, f.w)
    };
    let a = rect(&mut rt, "b:item:a");
    drag(&mut rt, (a.x + 20.0, a.y + 20.0), (a.x + 70.0, a.y + 20.0));
    let h = rect(&mut rt, "b:handle:e");
    drag(&mut rt, (h.x + 5.0, h.y + 5.0), (h.x + 25.0, h.y + 5.0));
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowRight");
    assert_eq!(x_w(&rt), (92.0, 100.0));
    command(&mut rt, "z");
    assert_eq!(x_w(&rt), (90.0, 100.0));
    command(&mut rt, "z");
    assert_eq!(x_w(&rt), (90.0, 80.0));
    command(&mut rt, "z");
    assert_eq!(x_w(&rt), (40.0, 80.0));
    command(&mut rt, "y");
    assert_eq!(x_w(&rt), (90.0, 80.0));
}

#[test]
fn an_item_shows_its_ports_under_the_pointer_only() {
    let mut rt = wired();
    let b = rect(&mut rt, "b");
    assert!(rt.rect_of("b:port:s:out").is_none());
    rt.pointer_move(b.x + 180.0, b.y + 55.0);
    let p = rect(&mut rt, "b:port:s:out");
    let i = rect(&mut rt, "b:item:s");
    let off = (
        p.x + p.w / 2.0 - (i.x + i.w / 2.0),
        p.y + p.h / 2.0 - (i.y + i.h),
    );
    assert!(off.0.abs() < 0.5 && off.1.abs() < 0.5, "{off:?}");
    rt.pointer_move(b.x + 20.0, b.y + 280.0);
    assert!(rt.rect_of("b:port:s:out").is_none());
}

#[test]
fn a_secondary_click_chooses_what_is_under_it_and_opens_the_menu_for_it() {
    let mut rt = wired();
    let b = rect(&mut rt, "b");
    let secondary = |rt: &mut Runtime<Ui>, x: f32, y: f32| {
        rt.pointer_move(b.x + x, b.y + y);
        rt.context_click(b.x + x, b.y + y);
        for _ in 0..30 {
            rt.advance(0.016);
            rt.frame();
        }
    };
    // On nothing there is no menu, and nothing stays chosen.
    rt.update(|s, _| s.board.select("s", false));
    secondary(&mut rt, 20.0, 280.0);
    assert!(!rt.state().menu.is_open() && rt.state().board.selection.is_empty());

    // The wire goes half way across at 140,140.
    secondary(&mut rt, 140.0, 140.0);
    let wire = rt.state().board.wires[0].id.clone();
    assert_eq!(rt.state().board.wire.as_ref(), Some(&wire));
    let first = rect(&mut rt, "b:menu:0");
    assert!(
        first.x >= b.x + 139.0 && first.y >= b.y + 139.0,
        "{first:?}"
    );
    rt.update(|s, _| s.board.wires[0].bends = vec![Point::new(100.0, 100.0)]);
    click(&mut rt, "b:menu:0");
    assert!(rt.state().board.wires[0].bends.is_empty() && !rt.state().menu.is_open());
    command(&mut rt, "z");
    assert_eq!(rt.state().board.wires[0].bends.len(), 1, "undone");
    rt.update(|s, _| s.board.wires[0].bends.clear());

    secondary(&mut rt, 140.0, 140.0);
    click(&mut rt, "b:menu:1");
    assert!(rt.state().board.wires.is_empty());
    assert_eq!(rt.state().board.items.len(), 3, "only the wire goes");

    // An item among the chosen keeps the others chosen; another is chosen alone.
    rt.update(|s, _| s.board.selection = vec!["s".into(), "l".into()]);
    secondary(&mut rt, 180.0, 55.0);
    assert_eq!(rt.state().board.selection, ["s", "l"]);
    key(&mut rt, "Escape");
    for _ in 0..30 {
        rt.advance(0.016);
        rt.frame();
    }
    secondary(&mut rt, 300.0, 225.0);
    assert_eq!(rt.state().board.selection, ["r"]);
    assert!(rt.state().menu.is_open());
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

#[test]
fn an_item_removed_under_a_drag_leaves_the_held_one_under_the_pointer() {
    let mut rt = app();
    let b = rect(&mut rt, "b:item:b");
    let (x, y) = (b.x + 20.0, b.y + 20.0);
    rt.pointer_down(x, y);
    rt.pointer_move(x + 20.0, y);
    rt.update(|s, _| {
        s.board.items.remove(0);
    });
    rt.frame();
    rt.pointer_move(x + 40.0, y);
    rt.pointer_up(x + 40.0, y);
    let items = &rt.state().board.items;
    assert_eq!(items.len(), 1);
    assert_eq!((items[0].id.as_str(), items[0].frame.x), ("b", 260.0));
}
