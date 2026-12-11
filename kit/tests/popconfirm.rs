//! The Popconfirm panel looks like the cards of the page: a raised card's frame and room, a card
//! header's type, the mark on the title's first line and the actions of a card's body at the end
//! of the row. It lines up with its anchor's start edge.

#![forbid(unsafe_code)]

mod common;

use common::rect;
use weft::{Cx, El, Rect, Runtime, Theme, col, text};
use weft_gfx::{Cmd, Paint};
use weft_kit::{Button, Card, Popconfirm};

struct Ui {
    open: bool,
    confirm: &'static str,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let mut root = col()
        .w_full()
        .h_full()
        .pad(240.0)
        .gap(16.0)
        .child(
            Button::new("anchor", "Revoke key")
                .on_press(|s: &mut Ui, _| s.open = true)
                .build(cx),
        )
        .child(
            Card::new()
                .key("card")
                .child(text("A card of the page").key("card-body"))
                .build(cx),
        );
    if s.open {
        root = root.child(
            Popconfirm::new("pc", "anchor", "Revoke the production key?")
                .description("Clients using it get 401 at once.")
                .confirm_label(s.confirm)
                .on_cancel(|s: &mut Ui, _| s.open = false)
                .build(cx),
        );
    }
    root
}

fn open(dark: bool) -> Runtime<Ui> {
    open_with(dark, "Revoke")
}

fn open_with(dark: bool, confirm: &'static str) -> Runtime<Ui> {
    let ui = Ui {
        open: true,
        confirm,
    };
    let mut rt = Runtime::new(ui, view, (720.0, 600.0), 1.0, false);
    rt.set_theme(if dark { Theme::dark() } else { Theme::light() });
    rt.frame();
    rt.advance(1.0);
    rt.frame();
    rt
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

fn same(a: Rect, b: Rect) -> bool {
    near(a.x, b.x) && near(a.y, b.y) && near(a.w, b.w) && near(a.h, b.h)
}

/// The fill, the line colour, the line width and the corners (top start, bottom end) drawn for
/// the box `at`.
fn frame_of(cmds: &[Cmd], at: Rect) -> (weft::Color, weft::Color, f32, [f32; 2]) {
    let fill = cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: Paint::Solid(fill),
                ..
            } if same(*rect, at) => Some(*fill),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a fill for {at:?}"));
    let (line, width, radii) = cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Border {
                rect,
                radii,
                widths,
                colors,
                ..
            } if same(*rect, at) => Some((colors.top, widths.top, [radii.tl, radii.br])),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a line round {at:?}"));
    (fill, line, width, radii)
}

#[test]
fn popconfirm_is_framed_like_a_card() {
    for dark in [false, true] {
        let mut rt = open(dark);
        let t = rt.theme().clone();
        let panel = rect(&mut rt, "pc");
        let card = rect(&mut rt, "card");
        let body = rect(&mut rt, "card-body");
        let lead = rect(&mut rt, "pc:leading");
        let cmds = rt.frame().cmds.clone();

        let (fill, line, width, radii) = frame_of(&cmds, panel);
        let (card_fill, card_line, card_width, card_radii) = frame_of(&cmds, card);
        assert_eq!(fill, card_fill, "dark={dark}: the card's fill");
        assert_eq!(line, card_line, "dark={dark}: the card's line");
        assert!(
            near(width, card_width),
            "dark={dark}: the card's line width"
        );
        assert!(
            near(radii[0], card_radii[0]) && near(radii[1], card_radii[1]),
            "dark={dark}: the card's corners, {card_radii:?}, not {radii:?}"
        );
        assert!(
            near(radii[0], t.radii.large),
            "dark={dark}: the large radius"
        );
        assert!(
            near(lead.x - panel.x, body.x - card.x),
            "dark={dark}: the card's room inside"
        );
    }
}

#[test]
fn popconfirm_insets_mark_and_actions_follow_the_card() {
    for dark in [false, true] {
        let mut rt = open(dark);
        let t = rt.theme().clone();
        let card = rect(&mut rt, "card");
        let room = rect(&mut rt, "card-body").x - card.x;
        let anchor = rect(&mut rt, "anchor");
        let panel = rect(&mut rt, "pc");
        let lead = rect(&mut rt, "pc:leading");
        let icon = rect(&mut rt, "pc:icon");
        let title = rect(&mut rt, "pc:title");
        let desc = rect(&mut rt, "pc:description");
        let cancel = rect(&mut rt, "pc:cancel");
        let confirm = rect(&mut rt, "pc:confirm");

        // The card's room on every side.
        assert!(near(title.y - panel.y, room), "dark={dark}: top inset");
        assert!(
            near(panel.x + panel.w - (confirm.x + confirm.w), room),
            "dark={dark}: end inset"
        );
        assert!(
            near(panel.y + panel.h - (confirm.y + confirm.h), room),
            "dark={dark}: bottom inset"
        );

        // A card header's type: the title on the md line, the words under it on the sm line.
        assert!(near(title.h, t.text.md.line), "dark={dark}: one title line");
        assert!(
            near(desc.h, t.text.sm.line),
            "dark={dark}: one line of words"
        );
        assert!(
            near(desc.x, title.x),
            "dark={dark}: description under the title"
        );

        // The mark sits on the middle of the title's first line.
        assert!(
            near(icon.y + icon.h / 2.0, title.y + t.text.md.line / 2.0),
            "dark={dark}: icon {icon:?} centred on the title's line {title:?}"
        );
        assert!(
            near(title.x - (lead.x + lead.w), t.spacing.s2),
            "dark={dark}: mark to title"
        );

        // The actions: as tall as the page's own button, a small step apart, at the end, a
        // section's gap below the words.
        assert!(
            near(cancel.h, anchor.h) && near(confirm.h, anchor.h),
            "dark={dark}: the size of a card body's actions"
        );
        assert!(near(cancel.y, confirm.y), "dark={dark}: one row");
        assert!(
            near(confirm.x - (cancel.x + cancel.w), t.spacing.s2),
            "dark={dark}: gap"
        );
        assert!(
            near(cancel.y - (desc.y + desc.h), t.spacing.s4),
            "dark={dark}: words to actions"
        );

        // It opens from the anchor's start edge, never back past it.
        assert!(
            near(panel.x, anchor.x),
            "dark={dark}: start-aligned with the anchor"
        );
    }
}

#[test]
fn a_long_action_widens_the_panel_and_stays_inside_it() {
    for dark in [false, true] {
        let mut rt = open(dark);
        let short = rect(&mut rt, "pc");
        let mut rt = open_with(dark, "Delete the key permanently");
        let card = rect(&mut rt, "card");
        let room = rect(&mut rt, "card-body").x - card.x;
        let panel = rect(&mut rt, "pc");
        let cancel = rect(&mut rt, "pc:cancel");
        let confirm = rect(&mut rt, "pc:confirm");
        assert!(panel.w > short.w, "dark={dark}: wider than {short:?}");
        assert!(panel.w <= 360.5, "dark={dark}: bounded, {panel:?}");
        assert!(
            cancel.x >= panel.x + room - 0.5,
            "dark={dark}: Cancel {cancel:?} inside {panel:?}"
        );
        assert!(
            near(panel.x + panel.w - (confirm.x + confirm.w), room),
            "dark={dark}: the action {confirm:?} keeps the room at the end of {panel:?}"
        );
        assert!(near(cancel.y, confirm.y), "dark={dark}: one row");
    }
}
