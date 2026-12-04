//! Least and most sizes, a box's aspect, and several shadows on one box.

use weft_core::{Align, Color, Cx, El, Runtime, Shadow, col, el, row, text};
use weft_gfx::Cmd;

struct Page {
    narrow: bool,
}

fn column_view(s: &Page, _: &Cx) -> El<Page> {
    // A page whose column fills the room up to 300 px and sits in the middle.
    col().align(Align::Center).child(
        col()
            .key("column")
            .w_full()
            .max_w(if s.narrow { 120.0 } else { 300.0 })
            .child(text(
                "a column of words that would run on and on if nothing held it",
            ))
            .child(el().key("rule").h(2.0).fill(Color::BLACK)),
    )
}

fn runtime(view: fn(&Page, &Cx) -> El<Page>, width: f32) -> Runtime<Page> {
    Runtime::new(Page { narrow: false }, view, (width, 400.0), 1.0, false)
}

fn rect(rt: &mut Runtime<Page>, key: &str) -> weft_core::Rect {
    rt.rect_of(key)
        .unwrap_or_else(|| panic!("no element {key}"))
}

#[test]
fn max_w_clamps_a_column_and_the_parent_centres_it() {
    let mut rt = runtime(column_view, 800.0);
    let r = rect(&mut rt, "column");
    assert_eq!(r.w, 300.0);
    assert_eq!(r.x, 250.0, "centred in 800");
    assert_eq!(
        rect(&mut rt, "rule").w,
        300.0,
        "what is in it takes the width it has"
    );
}

#[test]
fn a_room_narrower_than_the_limit_is_filled_and_the_limit_is_no_floor() {
    let mut rt = runtime(column_view, 200.0);
    let r = rect(&mut rt, "column");
    assert_eq!((r.x, r.w), (0.0, 200.0));
}

#[test]
fn the_limit_follows_the_view_and_the_column_is_laid_out_again() {
    let mut rt = runtime(column_view, 800.0);
    let before = rt.stats().layouts_run;
    let tall = rect(&mut rt, "column").h;
    rt.update(|s, _| s.narrow = true);
    let r = rect(&mut rt, "column");
    assert_eq!((r.x, r.w), (340.0, 120.0));
    assert!(r.h > tall, "the words wrap in less room: {} > {tall}", r.h);
    assert!(rt.stats().layouts_run > before);
}

fn minimum_view(_: &Page, _: &Cx) -> El<Page> {
    let pair = |first: El<Page>| {
        row()
            .w(150.0)
            .align(Align::Start)
            .child(first)
            .child(el().w(300.0).h(10.0))
    };
    col()
        .child(pair(el().key("kept").w(300.0).h(10.0).min_w(200.0)))
        .child(pair(el().key("free").w(300.0).h(10.0)))
}

#[test]
fn min_w_stops_a_box_from_shrinking_past_it() {
    let mut rt = runtime(minimum_view, 400.0);
    assert_eq!(rect(&mut rt, "kept").w, 200.0);
    let free = rect(&mut rt, "free").w;
    assert!(free < 200.0, "without the limit it gives way: {free}");
}

fn heights_view(_: &Page, _: &Cx) -> El<Page> {
    col()
        .align(Align::Start)
        .child(el().key("capped").w(50.0).h(500.0).max_h(100.0).shrink(0.0))
        .child(el().key("raised").w(50.0).h(10.0).min_h(40.0))
}

#[test]
fn max_h_and_min_h_hold_a_height() {
    let mut rt = runtime(heights_view, 400.0);
    assert_eq!(rect(&mut rt, "capped").h, 100.0);
    assert_eq!(rect(&mut rt, "raised").h, 40.0);
}

fn aspect_view(_: &Page, _: &Cx) -> El<Page> {
    col()
        .align(Align::Start)
        .child(el().key("wide").w(200.0).aspect(2.0))
        .child(el().key("tall").h(60.0).aspect(0.5))
}

#[test]
fn aspect_gives_the_other_side_of_a_box() {
    let mut rt = runtime(aspect_view, 400.0);
    let wide = rect(&mut rt, "wide");
    assert_eq!((wide.w, wide.h), (200.0, 100.0));
    let tall = rect(&mut rt, "tall");
    assert_eq!((tall.w, tall.h), (30.0, 60.0));
}

// ---- shadows ----

struct Card {
    many: bool,
    faded: bool,
}

fn card_view(s: &Card, _: &Cx) -> El<Card> {
    let edge = Shadow::new(0.0, 1.0, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));
    let lift = Shadow::new(0.0, 12.0, 24.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.2));
    let mut card = el()
        .key("card")
        .size(100.0, 60.0)
        .radius(8.0)
        .fill(Color::WHITE);
    card = if s.many {
        card.shadows([edge, lift])
    } else {
        card.shadow(edge)
    };
    if s.faded {
        card = card.opacity(0.5);
    }
    col().pad(40.0).child(card)
}

fn shadows(rt: &mut Runtime<Card>) -> Vec<(f32, f32)> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Shadow { offset, blur, .. } => Some((offset.y, *blur)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_box_with_several_shadows_draws_all_with_the_first_on_top() {
    let mut rt = Runtime::new(
        Card {
            many: true,
            faded: false,
        },
        card_view,
        (200.0, 200.0),
        1.0,
        false,
    );
    // Drawn from the bottom up: the wide lift first, the tight edge over it.
    assert_eq!(shadows(&mut rt), [(12.0, 24.0), (1.0, 2.0)]);
    rt.update(|s, _| s.many = false);
    assert_eq!(shadows(&mut rt), [(1.0, 2.0)], "`shadow` is one");
}

#[test]
fn the_layer_of_a_faded_box_reaches_the_widest_shadow() {
    let mut rt = Runtime::new(
        Card {
            many: true,
            faded: true,
        },
        card_view,
        (200.0, 200.0),
        1.0,
        false,
    );
    let bounds = rt
        .frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::PushLayer(l) => Some(l.bounds),
            _ => None,
        })
        .expect("a faded box is a layer");
    // The card is at (40, 40), 100 x 60: the lift reaches 12 + 24 below it.
    assert!(
        bounds.y + bounds.h >= 40.0 + 60.0 + 12.0 + 24.0,
        "{bounds:?}"
    );
    assert!(bounds.x <= 40.0 - 24.0, "{bounds:?}");
}

fn ratio_in_a_column(_: &Page, _: &Cx) -> El<Page> {
    col().child(
        col().key("around").align(Align::Center).child(
            el().key("picture")
                .w_full()
                .max_w(160.0)
                .aspect(4.0)
                .fill(Color::BLACK),
        ),
    )
}

#[test]
fn a_ratio_with_a_most_is_as_tall_as_the_clamped_width_gives_and_so_is_what_is_around_it() {
    let mut rt = runtime(ratio_in_a_column, 400.0);
    let picture = rect(&mut rt, "picture");
    assert_eq!(picture.w, 160.0);
    assert!((picture.h - 40.0).abs() < 0.01, "{}", picture.h);
    assert!(
        (rect(&mut rt, "around").h - 40.0).abs() < 0.01,
        "the column is not as tall as 400 wide would have made it"
    );

    // And the other way: a most on the height limits the width the ratio gives.
    fn by_height(_: &Page, _: &Cx) -> El<Page> {
        col().child(
            col().key("around").align(Align::Center).child(
                el().key("picture")
                    .w_full()
                    .max_h(30.0)
                    .aspect(4.0)
                    .fill(Color::BLACK),
            ),
        )
    }
    let mut rt = runtime(by_height, 400.0);
    let picture = rect(&mut rt, "picture");
    assert_eq!(picture.h, 30.0);
    assert!((picture.w - 120.0).abs() < 0.01, "{}", picture.w);
    assert!((rect(&mut rt, "around").h - 30.0).abs() < 0.01);
}
