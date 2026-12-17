//! InfoTip, HoverCard's cover and cursor placements, and EmojiPicker from a trigger.

use crate::common;

use common::{focused, has, key, node, rect};
use weft::{Cx, El, Rect, Runtime, col, el, text};
use weft_gfx::Cmd;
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

#[derive(Default)]
struct Clipped {
    cursor: HoverModel,
}

/// A cursor card on a tall trigger in a short view that clips and scrolls.
fn clipped_view(s: &Clipped, cx: &Cx) -> El<Clipped> {
    col().size(400.0, 300.0).pad(20.0).child(
        col().key("scroller").size(200.0, 100.0).scroll_y().child(
            HoverCard::new(
                "deep",
                "Deep details",
                el().size(180.0, 400.0),
                el().size(120.0, 60.0),
            )
            .placement(HoverPlacement::Cursor)
            .bind(&s.cursor, |s: &mut Clipped| &mut s.cursor)
            .build(cx),
        ),
    )
}

#[test]
fn a_cursor_card_in_a_clipping_scroller_is_an_overlay_past_its_edge() {
    let mut rt = Runtime::new(Clipped::default(), clipped_view, (400.0, 300.0), 1.0, false);
    rt.advance(1.0);
    let view = rect(&mut rt, "scroller");
    rt.wheel(view.x + 50.0, view.y + 50.0, 0.0, -40.0);
    rt.advance(1.0);
    assert!(rect(&mut rt, "deep").y < view.y, "the trigger scrolled up");
    let (px, py) = (view.x + 60.0, view.y + view.h - 10.0);
    rt.pointer_move(px, py);
    rt.advance(2.0);
    assert!(rt.state().cursor.is_open());
    rt.advance(1.0);
    fn find(n: &serde_json::Value, key: &str) -> Option<serde_json::Value> {
        if n["key"] == key {
            return Some(n.clone());
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    let tree = rt.tree();
    assert_eq!(find(&tree, "deep:card").expect("the card")["overlay"], true);
    let card = rect(&mut rt, "deep:card");
    assert!(
        (card.x - (px + 12.0)).abs() < 0.5 && (card.y - (py + 12.0)).abs() < 0.5,
        "by the pointer in the window: {card:?}"
    );
    assert!(
        card.y + card.h > view.y + view.h && card.w > 120.0 && card.h > 60.0,
        "whole, past the bottom of the view that clips: {card:?} in {view:?}"
    );
    // Drawn whole: no clip in force where its surface is painted cuts into it.
    let clips = clips_at_fill(&mut rt, card);
    assert!(
        clips.iter().all(|c| c.is_some_and(|c| c.x <= card.x
            && c.y <= card.y
            && c.x + c.w >= card.x + card.w
            && c.y + c.h >= card.y + card.h)),
        "the scroller's clip is not on the card: {clips:?} over {card:?}"
    );
    // Where the card is over the trigger, the pointer on it is still on the trigger: the card
    // does not take it, and goes on following it (the pointer was 12 px up and left of it).
    rt.pointer_move(view.x + 20.0, view.y + 20.0);
    rt.advance(1.0);
    let card = rect(&mut rt, "deep:card");
    rt.pointer_move(card.x + 4.0, card.y + 4.0);
    rt.advance(1.0);
    assert!(rt.state().cursor.is_open());
    let moved = rect(&mut rt, "deep:card");
    assert!(
        (moved.x - card.x - 16.0).abs() < 0.5,
        "{card:?} -> {moved:?}"
    );
}

/// The clips in force (`None` for a path clip) where the fill of the box `card` is drawn.
fn clips_at_fill<S: 'static>(rt: &mut Runtime<S>, card: Rect) -> Vec<Option<Rect>> {
    let near = |a: &Rect| {
        (a.x - card.x).abs() < 0.5
            && (a.y - card.y).abs() < 0.5
            && (a.w - card.w).abs() < 0.5
            && (a.h - card.h).abs() < 0.5
    };
    let mut clips = Vec::new();
    for c in &rt.frame().cmds {
        match c {
            Cmd::PushClip { rect, .. } => clips.push(Some(*rect)),
            Cmd::PushPathClip { .. } => clips.push(None),
            Cmd::PopClip | Cmd::PopPathClip => {
                clips.pop();
            }
            Cmd::Rect { rect, .. } if near(rect) => return clips,
            _ => {}
        }
    }
    panic!("no fill drawn at {card:?}");
}

#[derive(Default)]
struct Focused {
    cursor: HoverModel,
}

/// A cursor card on a short trigger that takes the focus, in a view that scrolls.
fn focus_view(s: &Focused, cx: &Cx) -> El<Focused> {
    col().size(400.0, 400.0).pad(20.0).child(
        col()
            .key("scroller")
            .size(200.0, 150.0)
            .scroll_y()
            .child(el().size(180.0, 60.0))
            .child(
                HoverCard::new(
                    "pin",
                    "Pin details",
                    el().key("pin-trigger").size(180.0, 50.0).focusable(),
                    el().size(120.0, 60.0),
                )
                .placement(HoverPlacement::Cursor)
                .bind(&s.cursor, |s: &mut Focused| &mut s.cursor)
                .build(cx),
            )
            .child(el().size(180.0, 300.0)),
    )
}

/// The card sits just under the trigger, its start edge on the trigger's.
fn under_trigger(rt: &mut Runtime<Focused>) {
    let trigger = rect(rt, "pin");
    let card = rect(rt, "pin:card");
    assert!(
        (card.x - trigger.x).abs() < 0.5 && (card.y - (trigger.y + trigger.h + 4.0)).abs() < 0.5,
        "under the trigger: {card:?} for {trigger:?}"
    );
}

/// Scrolls the view by a notch with the pointer on its edge, off the trigger.
fn scroll(rt: &mut Runtime<Focused>) {
    let view = rect(rt, "scroller");
    let before = rect(rt, "pin").y;
    rt.wheel(view.x + 195.0, view.y + 5.0, 0.0, -40.0);
    rt.advance(1.0);
    assert!(rect(rt, "pin").y < before, "the trigger scrolled up");
}

#[test]
fn a_cursor_card_opened_from_the_keyboard_after_a_hover_and_a_scroll_is_under_its_trigger() {
    let mut rt = Runtime::new(Focused::default(), focus_view, (400.0, 400.0), 1.0, false);
    rt.advance(1.0);
    let trigger = rect(&mut rt, "pin");
    rt.pointer_move(trigger.x + 100.0, trigger.y + 10.0);
    rt.advance(2.0);
    assert!(rt.state().cursor.is_open());
    rt.pointer_move(380.0, 380.0);
    rt.advance(2.0);
    assert!(!rt.state().cursor.is_open());
    scroll(&mut rt);
    key(&mut rt, "Tab");
    rt.advance(1.0);
    assert_eq!(focused(&rt), "pin-trigger");
    assert!(rt.state().cursor.is_open(), "the keyboard opens it");
    under_trigger(&mut rt);
}

#[test]
fn a_cursor_card_held_open_by_the_focus_goes_back_under_its_trigger_when_the_pointer_leaves() {
    let mut rt = Runtime::new(Focused::default(), focus_view, (400.0, 400.0), 1.0, false);
    rt.advance(1.0);
    key(&mut rt, "Tab");
    rt.advance(1.0);
    assert!(rt.state().cursor.is_open());
    assert_eq!(rt.state().cursor.pointer(), None);
    under_trigger(&mut rt);

    let trigger = rect(&mut rt, "pin");
    let (px, py) = (trigger.x + 100.0, trigger.y + 10.0);
    rt.pointer_move(px, py);
    rt.advance(1.0);
    let card = rect(&mut rt, "pin:card");
    assert!(
        (card.x - (px + 12.0)).abs() < 0.5 && (card.y - (py + 12.0)).abs() < 0.5,
        "by the pointer while it is on the trigger: {card:?}"
    );

    rt.pointer_move(380.0, 380.0);
    rt.advance(1.0);
    assert!(rt.state().cursor.is_open(), "the focus holds it open");
    under_trigger(&mut rt);
    scroll(&mut rt);
    under_trigger(&mut rt);
}
