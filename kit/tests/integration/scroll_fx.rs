//! The parts of `scroll_fx`: what a person sees and can do with them.

use weft::{Builtin, Cx, El, KeyEvent, Picture, Runtime, col, el, text};
use weft_kit::{
    BorderBeam, CornerRibbon, CursorSparks, DismissWay, DragDismiss, DragDismissModel,
    DropdownModel, InfiniteLoader, LoaderLabels, LoaderState, Magnetic, Magnifier, MenuOption,
    OverflowList, PointerSpot, PullLabels, PullModel, PullToRefresh, ScratchCard, ScratchModel,
    ScrollSpot, ScrollTimeline, ScrollToTop, SectionStack, SwipeAction, SwipeActions, SwipeConfirm,
    SwipeConfirmModel, SwipeDeck, SwipeDeckLabels, SwipeDeckModel, SwipeModel, SwipeWay, Tone,
    TrailModel, Watermark,
};

#[derive(Default)]
struct Ui {
    log: Vec<String>,
    row: SwipeModel,
    deck: SwipeDeckModel,
    pay: SwipeConfirmModel,
    paid: bool,
    pull: PullModel,
    sheet: DragDismissModel,
    closed: bool,
    menu: DropdownModel,
    spot: PointerSpot,
    read: ScrollSpot,
    trail: TrailModel,
    scratch: ScratchModel,
    loader: LoaderState,
}

fn run(view: fn(&Ui, &Cx) -> El<Ui>) -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::default(), view, (400.0, 600.0), 1.0, false);
    rt.frame();
    rt
}

/// A drag with the moves a hand makes on the way.
fn drag(rt: &mut Runtime<Ui>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_move(from.0, from.1);
    rt.pointer_down(from.0, from.1);
    for step in 1..=4 {
        let at = step as f32 / 4.0;
        rt.pointer_move(from.0 + (to.0 - from.0) * at, from.1 + (to.1 - from.1) * at);
        rt.frame();
    }
    rt.pointer_up(to.0, to.1);
    rt.advance(1.0);
}

fn middle(rt: &mut Runtime<Ui>, key: &str) -> (f32, f32) {
    let r = rt.rect_of(key).unwrap_or_else(|| panic!("no `{key}`"));
    (r.x + r.w * 0.5, r.y + r.h * 0.5)
}

fn key(rt: &mut Runtime<Ui>, on: &str, name: &str) {
    assert!(rt.focus(on), "{on} takes the focus");
    rt.key_down(&KeyEvent::new(name));
    rt.advance(1.0);
}

// ---- Swiped rows ----

fn inbox(s: &Ui, cx: &Cx) -> El<Ui> {
    let action = |name: &'static str| {
        SwipeAction::new(name, Builtin::Trash, Tone::Danger, move |s: &mut Ui, _| {
            s.log.push(name.into())
        })
    };
    col().child(
        SwipeActions::new(
            "row",
            "Mail",
            el().h(60.0).child(text("Mina")),
            &s.row,
            |s: &mut Ui| &mut s.row,
        )
        .leading([action("Pin")])
        .trailing([action("Flag"), action("Delete")])
        .build(cx),
    )
}

#[test]
fn a_short_swipe_opens_a_side_and_a_long_one_does_its_outer_action() {
    let mut rt = run(inbox);
    let (x, y) = middle(&mut rt, "row:face");
    drag(&mut rt, (x, y), (x - 100.0, y));
    assert!(rt.state().log.is_empty());
    assert_eq!(rt.rect_of("row:end:1").unwrap().w, 76.0, "both show");
    // Pressing an action does it and closes the row.
    assert!(rt.press_key("row:end:0"));
    assert_eq!(rt.state().log, ["Flag"]);
    assert!(rt.state().row.open_side().is_none());
    rt.advance(1.0);
    drag(&mut rt, (x + 150.0, y), (x - 190.0, y));
    assert_eq!(rt.state().log, ["Flag", "Delete"]);
}

#[test]
fn the_arrows_open_and_close_a_row() {
    let mut rt = run(inbox);
    key(&mut rt, "row", "ArrowRight");
    assert_eq!(rt.rect_of("row:start:0").unwrap().w, 76.0);
    key(&mut rt, "row", "Escape");
    assert!(rt.state().row.open_side().is_none());
}

// ---- The pile of cards ----

fn deck(s: &Ui, cx: &Cx) -> El<Ui> {
    let labels = SwipeDeckLabels {
        left: "Pass".into(),
        right: "Keep".into(),
        up: "Later".into(),
        undo: "Undo".into(),
        empty: "None left".into(),
    };
    col().child(
        SwipeDeck::new(
            "deck",
            "Walks",
            2,
            |_, i| el().child(text(format!("Card {i}"))),
            labels,
            &s.deck,
            |s: &mut Ui| &mut s.deck,
        )
        .on_swipe(|s, _, (i, way)| s.log.push(format!("{i} {way:?}")))
        .build(cx),
    )
}

#[test]
fn cards_are_thrown_by_drag_key_and_button_and_come_back() {
    let mut rt = run(deck);
    let at = middle(&mut rt, "deck:card:0");
    drag(&mut rt, at, (at.0 + 40.0, at.1));
    assert!(rt.state().deck.thrown().is_empty(), "too near");
    drag(&mut rt, at, (at.0 + 150.0, at.1));
    assert_eq!(rt.state().deck.thrown(), [SwipeWay::Right]);
    key(&mut rt, "deck", "ArrowLeft");
    assert_eq!(rt.state().log, ["0 Right", "1 Left"]);
    // Nothing is left: another throw does nothing.
    key(&mut rt, "deck", "ArrowLeft");
    assert_eq!(rt.state().deck.thrown().len(), 2);
    key(&mut rt, "deck", "Backspace");
    assert_eq!(rt.state().deck.thrown(), [SwipeWay::Right]);
    assert!(rt.press_key("deck:undo"));
    assert!(rt.state().deck.thrown().is_empty());
}

// ---- Sliding to confirm ----

fn pay(s: &Ui, cx: &Cx) -> El<Ui> {
    col().child(
        SwipeConfirm::new("pay", "Slide to pay", "Paid", &s.pay, |s: &mut Ui| {
            &mut s.pay
        })
        .confirmed(s.paid)
        .on_confirm(|s, _| {
            s.paid = true;
            s.log.push("paid".into());
        })
        .build(cx),
    )
}

#[test]
fn only_the_thumb_taken_to_the_end_confirms() {
    let mut rt = run(pay);
    let track = rt.rect_of("pay").unwrap();
    let thumb = middle(&mut rt, "pay:thumb");
    drag(&mut rt, thumb, (thumb.0 + 100.0, thumb.1));
    assert_eq!(rt.state().pay.share(), 0.0, "springs back");
    // A swipe that does not start on the thumb does nothing.
    drag(
        &mut rt,
        (track.x + 200.0, thumb.1),
        (track.x + 600.0, thumb.1),
    );
    assert!(!rt.state().paid);
    drag(&mut rt, thumb, (track.x + 400.0, thumb.1));
    assert_eq!(rt.state().log, ["paid"]);
}

#[test]
fn the_keyboard_confirms_too_and_only_once() {
    let mut rt = run(pay);
    for _ in 0..3 {
        key(&mut rt, "pay", "ArrowRight");
    }
    assert!(!rt.state().paid);
    key(&mut rt, "pay", "ArrowRight");
    assert!(rt.state().paid);
    key(&mut rt, "pay", "End");
    assert_eq!(rt.state().log, ["paid"]);
}

// ---- Pulling and dragging away ----

fn list(s: &Ui, cx: &Cx) -> El<Ui> {
    col().child(
        PullToRefresh::new(
            "pull",
            "Inbox",
            PullLabels {
                refresh: "Refresh".into(),
                busy: "Refreshing".into(),
            },
            300.0,
            col().children((0..30).map(|i| text(format!("Message {i}")))),
            &s.pull,
            |s: &mut Ui| &mut s.pull,
        )
        .on_refresh(|s, _| s.log.push("refresh".into()))
        .build(cx),
    )
}

#[test]
fn a_long_pull_or_f5_refreshes() {
    let mut rt = run(list);
    drag(&mut rt, (100.0, 40.0), (100.0, 100.0));
    assert!(rt.state().log.is_empty(), "too short");
    drag(&mut rt, (100.0, 40.0), (100.0, 200.0));
    assert_eq!(rt.state().log, ["refresh"]);
    assert_eq!(rt.state().pull.pulled(), 0.0);
    key(&mut rt, "pull", "F5");
    assert_eq!(rt.state().log.len(), 2);
}

fn sheet(s: &Ui, cx: &Cx) -> El<Ui> {
    let mut page = col();
    if !s.closed {
        page = page.child(
            DragDismiss::new(
                "sheet",
                "Share",
                "Close",
                el().h(80.0),
                &s.sheet,
                |s: &mut Ui| &mut s.sheet,
            )
            .way(DismissWay::Down)
            .on_dismiss(|s, _| s.closed = true)
            .build(cx),
        );
    }
    page
}

#[test]
fn a_sheet_goes_when_dragged_far_or_on_escape() {
    let mut rt = run(sheet);
    let at = middle(&mut rt, "sheet");
    drag(&mut rt, at, (at.0, at.1 + 40.0));
    assert!(!rt.state().closed);
    drag(&mut rt, at, (at.0, at.1 + 140.0));
    assert!(rt.state().closed);
    rt.update(|s, _| s.closed = false);
    key(&mut rt, "sheet", "Escape");
    assert!(rt.state().closed);
}

// ---- What does not fit ----

fn topics(s: &Ui, cx: &Cx) -> El<Ui> {
    col().child(
        col().w(200.0).child(
            OverflowList::new(
                "topics",
                "Topics",
                8,
                |_, i| el::<Ui>().key(format!("topic:{i}")).size(50.0, 20.0),
                |i| MenuOption::new(format!("Topic {i}")),
                |n| format!("{n} more"),
            )
            .gap(4.0)
            .bind(&s.menu, |s| &mut s.menu)
            .build(cx),
        ),
    )
}

#[test]
fn a_narrow_row_folds_the_rest_into_a_menu() {
    let mut rt = run(topics);
    rt.advance(0.1);
    rt.frame();
    let more = rt.rect_of("topics:more").expect("folded");
    assert!(more.x + more.w <= 200.5, "{more:?}");
    assert!(more.h >= 24.0);
    assert!(rt.press_key("topics:more"));
    assert!(rt.rect_of("topics:more:menu:0").is_some());
}

// ---- Scrolling ----

fn pile(_: &Ui, cx: &Cx) -> El<Ui> {
    let section = |i: usize| el().key(format!("section:{i}")).child(text("x"));
    col().child(SectionStack::new("stack", "Chapters", 200.0, (0..3).map(section)).build(cx))
}

#[test]
fn a_section_holds_still_while_the_next_slides_over_it() {
    let mut rt = run(pile);
    let top = rt.rect_of("section:0").unwrap().y;
    assert!(rt.scroll_by("stack", 0.0, 120.0));
    rt.advance(1.0);
    assert_eq!(rt.rect_of("section:0").unwrap().y, top);
    assert!(rt.rect_of("section:1").unwrap().y < top + 198.0);
}

fn timeline(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .child(
            ScrollTimeline::new(
                "time",
                "Year",
                200.0,
                (0..6).map(|i| text(format!("Month {i}"))),
                &s.read,
                |s: &mut Ui| &mut s.read,
            )
            .build(cx),
        )
        .child(
            ScrollToTop::new("top", "Back to top", "time", "first")
                .ring(true)
                .build(cx),
        )
}

#[test]
fn the_line_follows_the_scrolling_and_the_button_back_shows() {
    let mut rt = run(timeline);
    assert!(rt.rect_of("top").is_none(), "not at the top");
    rt.scroll_by("time", 0.0, 10_000.0);
    rt.advance(1.0);
    assert_eq!(rt.state().read.value(), 6.0 * 96.0);
    let button = rt.rect_of("top").expect("shows once down");
    assert_eq!((button.w, button.h), (40.0, 40.0));
    assert_eq!(crate::common::node(&mut rt, "top")["value"], "100%");
}

fn loading(s: &Ui, cx: &Cx) -> El<Ui> {
    let labels = LoaderLabels {
        more: "Load more".into(),
        loading: "Loading".into(),
        failed: "Could not load".into(),
        retry: "Try again".into(),
        end: "That is all".into(),
    };
    col()
        .child(
            InfiniteLoader::new("more", s.loader, labels)
                .on_load(|s: &mut Ui, _| s.log.push("load".into()))
                .build(cx),
        )
        .child(el().key("after").h(10.0))
}

#[test]
fn every_state_of_the_loader_takes_the_same_room_and_two_ask_for_more() {
    let mut rt = run(loading);
    let y = rt.rect_of("after").unwrap().y;
    assert!(rt.press_key("more:load"));
    for state in [LoaderState::Loading, LoaderState::Failed, LoaderState::End] {
        rt.update(|s, _| s.loader = state);
        rt.advance(1.0);
        assert_eq!(rt.rect_of("after").unwrap().y, y, "{state:?}");
        assert_eq!(
            rt.rect_of("more:load").is_some(),
            state == LoaderState::Failed
        );
    }
    assert_eq!(rt.state().log, ["load"]);
}

// ---- The pointer ----

fn pointed(s: &Ui, cx: &Cx) -> El<Ui> {
    let dot = Picture::from_rgba(1, 1, vec![255; 4]);
    col()
        .gap(40.0)
        .pad(40.0)
        .child(
            Magnetic::new(
                "magnet",
                el().key("pill").size(60.0, 30.0),
                &s.spot,
                |s: &mut Ui| &mut s.spot,
            )
            .build(cx),
        )
        .child(
            CursorSparks::new("sparks", el().size(300.0, 100.0), &s.trail, |s: &mut Ui| {
                &mut s.trail
            })
            .build(cx),
        )
        .child(
            Magnifier::new(
                "loupe",
                "A dot",
                dot,
                200.0,
                120.0,
                &s.spot,
                |s: &mut Ui| &mut s.spot,
            )
            .build(cx),
        )
}

#[test]
fn what_follows_the_pointer_comes_and_goes() {
    let mut rt = run(pointed);
    let home = rt.rect_of("pill").unwrap().x;
    rt.pointer_move(home + 70.0, 55.0);
    rt.advance(1.0);
    assert!(rt.rect_of("pill").unwrap().x > home, "leans towards it");
    let sparks = middle(&mut rt, "sparks");
    for step in 0..8 {
        rt.pointer_move(sparks.0 - 100.0 + step as f32 * 30.0, sparks.1);
    }
    assert!(!rt.state().trail.is_empty());
    rt.advance(1.0);
    assert!(rt.state().trail.is_empty(), "each goes after a moment");
}

#[test]
fn under_reduced_motion_nothing_trails_the_pointer() {
    let mut rt = run(pointed);
    rt.set_reduced_motion(true);
    rt.frame();
    let home = rt.rect_of("pill").unwrap().x;
    let sparks = middle(&mut rt, "sparks");
    for step in 0..8 {
        rt.pointer_move(sparks.0 - 100.0 + step as f32 * 30.0, sparks.1);
    }
    rt.pointer_move(home + 70.0, 55.0);
    rt.advance(1.0);
    assert!(rt.state().trail.is_empty());
    assert_eq!(rt.rect_of("pill").unwrap().x, home);
}

#[test]
fn the_keyboard_moves_the_lens() {
    let mut rt = run(pointed);
    assert!(rt.rect_of("loupe:lens").is_none());
    key(&mut rt, "loupe", "Enter");
    let first = rt.rect_of("loupe:lens").unwrap();
    key(&mut rt, "loupe", "ArrowRight");
    assert_eq!(rt.rect_of("loupe:lens").unwrap().x, first.x + 16.0);
    key(&mut rt, "loupe", "Escape");
    assert!(rt.state().spot.at().is_none());
}

fn card(s: &Ui, cx: &Cx) -> El<Ui> {
    col().child(
        ScratchCard::new(
            "scratch",
            "Scratch here",
            el().child(text("A prize")),
            300.0,
            180.0,
            &s.scratch,
            |s: &mut Ui| &mut s.scratch,
        )
        .on_reveal(|s, _| s.log.push("revealed".into()))
        .build(cx),
    )
}

#[test]
fn wiping_most_of_a_cover_takes_it_all_and_so_does_enter() {
    let mut rt = run(card);
    drag(&mut rt, (20.0, 30.0), (280.0, 30.0));
    let share = rt.state().scratch.share();
    assert!(share > 0.1 && share < 0.5, "{share}");
    for y in [70.0, 110.0, 150.0] {
        drag(&mut rt, (20.0, y), (280.0, y));
    }
    assert!(rt.state().scratch.revealed());
    assert_eq!(rt.state().log, ["revealed"]);
    rt.update(|s, _| s.scratch.reset());
    key(&mut rt, "scratch:cover", "Enter");
    assert_eq!(rt.state().log.len(), 2);
}

#[test]
fn a_tool_is_told_what_was_under_the_cover() {
    let mut rt = run(card);
    rt.set_a11y_active(true);
    let _ = rt.a11y_tree_update();
    let before = rt.stats().a11y_announced;
    key(&mut rt, "scratch:cover", "Enter");
    let _ = rt.a11y_update();
    rt.advance(1.0);
    let _ = rt.a11y_update();
    assert!(rt.stats().a11y_announced > before);
}

// ---- Edges ----

fn odd(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .child(
            BorderBeam::new("beam", el().size(f32::NAN, 40.0))
                .width(f32::INFINITY)
                .period(0.0)
                .build(cx),
        )
        .child(
            Watermark::new("mark", "", el().h(40.0))
                .angle(f32::NAN)
                .build(cx),
        )
        .child(CornerRibbon::new("ribbon", "", el()).radius(1e30).build(cx))
        .child(SectionStack::new("none", "None", f32::NAN, Vec::new()).build(cx))
        .child(
            OverflowList::new(
                "empty",
                "Empty",
                0,
                |_, _| el::<Ui>(),
                |_| MenuOption::new("x"),
                |n| n.to_string(),
            )
            .bind(&s.menu, |s| &mut s.menu)
            .build(cx),
        )
}

#[test]
fn numbers_that_make_no_sense_do_not_stop_a_part_from_drawing() {
    let mut rt = run(odd);
    rt.advance(0.5);
    rt.frame();
    assert!(rt.rect_of("beam").is_some());
}
