//! InfoTip, HoverCard's cover and cursor placements, and EmojiPicker from a trigger.

mod common;

use common::{has, node, rect};
use weft::{Cx, El, Runtime, col, el, text};
use weft_kit::{
    EmojiCategory, EmojiPicker, HoverCard, HoverModel, HoverPlacement, InfoTip, TooltipModel,
    default_emojis,
};

#[derive(Default)]
struct Ui {
    tip: TooltipModel,
    cover: HoverModel,
    cursor: HoverModel,
    emoji_open: bool,
    picked: Option<String>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .size(800.0, 600.0)
        .pad(16.0)
        .gap(16.0)
        .child(
            InfoTip::new(
                "bitrate",
                "More information",
                "Higher bitrates keep more detail.",
            )
            .bind(&s.tip, |s: &mut Ui| &mut s.tip)
            .build(cx),
        )
        .child(
            HoverCard::new(
                "tile",
                "Tile actions",
                el().size(200.0, 120.0),
                text("Open").key("tile-open"),
            )
            .placement(HoverPlacement::Cover)
            .bind(&s.cover, |s: &mut Ui| &mut s.cover)
            .build(cx),
        )
        .child(
            HoverCard::new(
                "spot",
                "Spot details",
                el().size(200.0, 120.0),
                text("Details"),
            )
            .placement(HoverPlacement::Cursor)
            .bind(&s.cursor, |s: &mut Ui| &mut s.cursor)
            .build(cx),
        )
        .child(
            EmojiPicker::new("emoji", EmojiCategory::ALL[0], "")
                .trigger_icon("Add reaction")
                .open(s.emoji_open)
                .on_open(|s: &mut Ui, on| s.emoji_open = on)
                .on_select(|s: &mut Ui, _, g| s.picked = Some(g))
                .build(cx),
        )
}

#[test]
fn an_info_tip_is_a_named_icon_described_by_its_sentence() {
    let mut rt = Runtime::new(Ui::default(), view, (800.0, 600.0), 1.0, false);
    rt.advance(1.0);
    let icon = node(&mut rt, "bitrate:anchor");
    assert_eq!(icon["role"], "button");
    assert_eq!(icon["name"], "More information");
    assert_eq!(icon["description"], "Higher bitrates keep more detail.");

    rt.focus("bitrate:anchor");
    rt.advance(1.0);
    assert!(rt.state().tip.is_open(), "the keyboard opens it");
    assert_eq!(node(&mut rt, "bitrate:tip")["role"], "tooltip");
}

#[test]
fn a_cover_card_fills_the_box_of_its_trigger() {
    let mut rt = Runtime::new(Ui::default(), view, (800.0, 600.0), 1.0, false);
    rt.advance(1.0);
    let tile = rect(&mut rt, "tile");
    rt.pointer_move(tile.x + 20.0, tile.y + 20.0);
    rt.advance(2.0);
    assert!(rt.state().cover.is_open());
    rt.advance(1.0);
    let card = rect(&mut rt, "tile:card");
    assert_eq!(card, tile);
}

#[test]
fn a_cursor_card_follows_the_pointer_over_its_trigger() {
    let mut rt = Runtime::new(Ui::default(), view, (800.0, 600.0), 1.0, false);
    rt.advance(1.0);
    let spot = rect(&mut rt, "spot");
    rt.pointer_move(spot.x + 30.0, spot.y + 20.0);
    rt.advance(2.0);
    assert!(rt.state().cursor.is_open());
    rt.advance(1.0);
    let first = rect(&mut rt, "spot:card");
    rt.pointer_move(spot.x + 90.0, spot.y + 50.0);
    rt.advance(1.0);
    let moved = rect(&mut rt, "spot:card");
    assert!(
        (moved.x - first.x - 60.0).abs() < 0.5,
        "{first:?} -> {moved:?}"
    );
    assert!((moved.y - first.y - 30.0).abs() < 0.5);
    assert!(
        moved.x > spot.x + 90.0 && moved.y > spot.y + 50.0,
        "below and after the pointer"
    );
}

#[test]
fn an_emoji_picker_opens_from_its_trigger_and_a_pick_closes_it() {
    let mut rt = Runtime::new(Ui::default(), view, (800.0, 600.0), 1.0, false);
    rt.advance(1.0);
    let trig = node(&mut rt, "emoji:trigger");
    assert_eq!(trig["name"], "Add reaction");
    assert!(has(&trig, "collapsed"));
    assert!(
        rt.rect_of("emoji").is_none(),
        "the picker waits behind its trigger"
    );

    let r = rect(&mut rt, "emoji:trigger");
    rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.advance(1.0);
    assert!(rt.state().emoji_open);
    assert!(rt.rect_of("emoji").is_some());
    let name = default_emojis()
        .into_iter()
        .find(|e| e.category == EmojiCategory::ALL[0])
        .unwrap()
        .name;
    let first = rect(&mut rt, &format!("emoji:em-{name}"));
    rt.press_at(first.x + first.w / 2.0, first.y + first.h / 2.0);
    rt.advance(1.0);
    assert!(rt.state().picked.is_some());
    assert!(!rt.state().emoji_open, "a pick closes it");
}
