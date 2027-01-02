//! The table's search, pages and column menu; the settings page; the scrollers (plain, arrows,
//! marquee), the carousel's modes, the feed that loads more, the scroll lock; and the motion
//! that plays on mount, on hover, by key and on scroll.

use crate::common;

use common::{key, rect};
use weft::{Cx, Direction, El, Runtime, col, el, text};
use weft_kit::{
    Animation, AnimationModel, AnimationPreset, AnimationTrigger, Button, Carousel, CarouselMode,
    Column, ContextualSaveBar, InfiniteScroll, RevealModel, RevealScroll, ScrollLock, Scroller,
    ScrollerModel, SettingsBlocks, SettingsCard, SettingsRow, Table, TableModel,
};

/// Presses the middle of the element keyed `key` (a disabled one takes nothing).
fn press<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let r = rect(rt, key);
    rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.frame();
}

// ---- Table: search, pages, columns ----

struct Grid {
    table: TableModel,
    names: Vec<String>,
}

fn grid_columns() -> Vec<Column> {
    vec![
        Column::new("n", "Name").width(160.0),
        Column::new("g", "Group").width(120.0),
    ]
}

fn grid_view(s: &Grid, cx: &Cx) -> El<Grid> {
    let table = Table::new(
        "t",
        "Items",
        &grid_columns(),
        s.names.len(),
        |i| i as u64,
        |s: &Grid, _: &Cx, r, c| {
            text(match c {
                0 => s.names[r].clone(),
                _ => format!("g{}", r % 3),
            })
        },
        &s.table,
        |s| &s.table,
        |s| &mut s.table,
    )
    .height(420.0)
    .search("Search items", "Search…")
    .filter(|q| {
        (0..s.names.len())
            .filter(|&i| s.names[i].contains(q))
            .collect()
    })
    .paginate(10)
    .column_menu("Columns")
    .empty_label("No items")
    .build(cx);
    col().pad(8.0).w_full().child(table)
}

fn grid() -> Runtime<Grid> {
    let state = Grid {
        table: TableModel::new(&grid_columns(), false),
        names: (0..25).map(|i| format!("item {i}")).collect(),
    };
    let mut rt = Runtime::new(state, grid_view, (700.0, 640.0), 1.0, false);
    rt.frame();
    rt
}

#[test]
fn a_table_shows_a_page_at_a_time_and_its_pages_move_through_the_rows() {
    let mut rt = grid();
    assert!(rt.rect_of("t:r0").is_some());
    assert!(rt.rect_of("t:r9").is_some());
    assert!(rt.rect_of("t:r10").is_none(), "row 11 is on the next page");
    press(&mut rt, "t:pages:p3");
    assert_eq!(rt.state().table.page(), 3);
    assert!(rt.rect_of("t:r20").is_some());
    assert!(rt.rect_of("t:r24").is_some());
    assert!(rt.rect_of("t:r9").is_none());
}

#[test]
fn typing_in_the_search_keeps_the_rows_the_filter_keeps_and_goes_back_to_the_first_page() {
    let mut rt = grid();
    press(&mut rt, "t:pages:p2");
    assert!(rt.focus("t:search:input"));
    rt.type_text("item 2");
    rt.frame();
    assert_eq!(rt.state().table.query(), "item 2");
    assert_eq!(
        rt.state().table.page(),
        1,
        "a new search starts on the first page"
    );
    // "item 2" and "item 20".."item 24": six rows, one page.
    for id in [2, 20, 24] {
        assert!(
            rt.rect_of(&format!("t:r{id}")).is_some(),
            "row {id} is kept"
        );
    }
    assert!(rt.rect_of("t:r0").is_none());
    assert!(rt.rect_of("t:r12").is_none());
    assert!(rt.rect_of("t:pages:p2").is_none(), "one page is left");

    rt.type_text("x");
    rt.frame();
    assert!(rt.rect_of("t:r2").is_none());
    assert!(rt.rect_of("t:empty").is_some(), "no rows says so");
}

#[test]
fn the_column_menu_hides_and_shows_a_column_and_keeps_the_last_one() {
    let mut rt = grid();
    assert!(rt.rect_of("t:columns:menu:0").is_none());
    press(&mut rt, "t:columns");
    assert!(rt.state().table.columns_menu_open());
    press(&mut rt, "t:columns:menu:1");
    assert!(!rt.state().table.is_visible(1), "Group is hidden");
    assert!(
        !rt.state().table.columns_menu_open(),
        "a choice closes the menu"
    );
    assert!(rt.rect_of("t:h:g").is_none());

    press(&mut rt, "t:columns");
    press(&mut rt, "t:columns:menu:0");
    assert!(
        rt.state().table.is_visible(0),
        "the last column shown cannot be hidden"
    );
    assert!(
        rt.state().table.columns_menu_open(),
        "a row that is off takes no press"
    );
    press(&mut rt, "t:columns:menu:1");
    assert!(rt.state().table.is_visible(1));
    assert!(rt.rect_of("t:h:g").is_some());
}

// ---- Settings page ----

struct Prefs {
    dirty: bool,
    saved: u32,
}

#[test]
fn a_settings_page_has_its_sections_a_danger_zone_and_a_save_bar_while_dirty() {
    let view = |s: &Prefs, cx: &Cx| -> El<Prefs> {
        SettingsBlocks::new("prefs")
            .height(400.0)
            .section(
                SettingsCard::new()
                    .key("profile")
                    .title("Profile")
                    .row(SettingsRow::new("Name", text("Ada"))),
            )
            .danger_zone(
                SettingsCard::new().key("danger").title("Danger zone").row(
                    SettingsRow::new(
                        "Delete account",
                        Button::new("delete", "Delete").danger(true).build(cx),
                    )
                    .danger(true),
                ),
            )
            .save_bar(
                ContextualSaveBar::new("save", s.dirty).on_save(|s: &mut Prefs, _| {
                    s.saved += 1;
                    s.dirty = false;
                }),
            )
            .build(cx)
    };
    let mut rt = Runtime::new(
        Prefs {
            dirty: true,
            saved: 0,
        },
        view,
        (700.0, 500.0),
        1.0,
        false,
    );
    rt.frame();
    let profile = rect(&mut rt, "profile");
    let danger = rect(&mut rt, "danger");
    assert!(danger.y > profile.y, "the danger zone comes last");
    let bar = rect(&mut rt, "save");
    assert!(
        bar.y >= danger.y + danger.h,
        "the save bar is under the sections"
    );
    press(&mut rt, "save:save");
    assert_eq!(rt.state().saved, 1);
    assert_eq!(rect(&mut rt, "save").h, 0.0, "a clean page has no bar");
}

// ---- Scroller ----

fn tile(_: &Cx, i: usize) -> El<Strip> {
    el().size(100.0, 60.0).child(text(format!("Tile {i}")))
}

struct Strip {
    marquee: ScrollerModel,
}

#[test]
fn the_arrows_of_a_scroller_page_through_it_and_grey_at_the_ends() {
    let view = |_: &Strip, cx: &Cx| -> El<Strip> {
        col().pad(8.0).w(500.0).child(
            Scroller::new("s", "Tiles", 12, tile)
                .gap(10.0)
                .arrows("Back", "Forward")
                .fade(true)
                .build(cx),
        )
    };
    let mut rt = Runtime::new(
        Strip {
            marquee: ScrollerModel::new(),
        },
        view,
        (600.0, 200.0),
        1.0,
        false,
    );
    rt.frame();
    rt.frame();
    assert_eq!(rt.scroll_offset("s:track"), Some((0.0, 0.0)));
    press(&mut rt, "s:prev");
    assert_eq!(
        rt.scroll_offset("s:track"),
        Some((0.0, 0.0)),
        "nothing is before the start"
    );
    press(&mut rt, "s:next");
    let view = rect(&mut rt, "s:track").w;
    // The step glides: on its way a frame in, at the page once it settles.
    rt.advance(1.0 / 60.0);
    rt.frame();
    let (on_the_way, _) = rt.scroll_offset("s:track").unwrap();
    assert!(
        on_the_way > 0.0 && on_the_way < view * 0.5,
        "the strip glides to the page: {on_the_way} a frame in"
    );
    settle(&mut rt);
    let (x, _) = rt.scroll_offset("s:track").unwrap();
    assert!(
        x > view * 0.5 && x <= view + 1.0,
        "a page is about a view: moved {x} in a view of {view}"
    );
    press(&mut rt, "s:prev");
    settle(&mut rt);
    assert_eq!(rt.scroll_offset("s:track").unwrap().0, 0.0, "and back");
}

/// Runs the frames until nothing moves.
fn settle<S: 'static>(rt: &mut Runtime<S>) {
    for _ in 0..240 {
        rt.advance(1.0 / 60.0);
        rt.frame();
        if !rt.is_animating() {
            return;
        }
    }
    panic!("still moving after 4 s");
}

#[test]
fn a_marquee_moves_on_its_own_and_holds_under_the_pointer_and_reduced_motion() {
    let view = |s: &Strip, cx: &Cx| -> El<Strip> {
        col().pad(8.0).w(400.0).child(
            Scroller::new("m", "Logos", 6, tile)
                .gap(10.0)
                .marquee(&s.marquee, |s| &mut s.marquee, 60.0)
                .build(cx),
        )
    };
    let mut rt = Runtime::new(
        Strip {
            marquee: ScrollerModel::new(),
        },
        view,
        (600.0, 200.0),
        1.0,
        false,
    );
    rt.frame();
    rt.frame();
    for _ in 0..30 {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
    let moved = rt.state().marquee.offset();
    assert!(moved > 20.0, "half a second at 60 px/s moved {moved}");
    assert!(
        rect(&mut rt, "m:copy:0").w > 0.0,
        "a copy follows the items"
    );

    let r = rect(&mut rt, "m");
    rt.pointer_move(r.x + 20.0, r.y + r.h / 2.0);
    rt.frame();
    assert!(rt.state().marquee.is_hovered());
    let held = rt.state().marquee.offset();
    for _ in 0..20 {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
    assert_eq!(
        rt.state().marquee.offset(),
        held,
        "it holds under the pointer"
    );

    rt.pointer_move(590.0, 190.0);
    rt.set_reduced_motion(true);
    rt.frame();
    for _ in 0..20 {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
    assert_eq!(rt.state().marquee.offset(), held, "reduced motion holds it");
    assert!(rt.rect_of("m:copy:0").is_none(), "and it is a plain strip");
}

// ---- Carousel ----

struct Slides {
    index: usize,
    mode: CarouselMode,
}

fn carousel(mode: CarouselMode) -> Runtime<Slides> {
    let view = |s: &Slides, cx: &Cx| -> El<Slides> {
        let slides = (0..4).map(|i| text(format!("Slide {i}"))).collect();
        col().pad(8.0).w(500.0).child(
            Carousel::new("c", "Photos", slides, s.index)
                .mode(s.mode)
                .on_change(|s: &mut Slides, _, i| s.index = i)
                .build(cx),
        )
    };
    let mut rt = Runtime::new(Slides { index: 0, mode }, view, (600.0, 400.0), 1.0, false);
    rt.frame();
    rt.frame();
    rt
}

#[test]
fn a_cross_fading_carousel_lays_the_slides_on_one_another() {
    let mut rt = carousel(CarouselMode::Fade);
    let first = rect(&mut rt, "c:slide:0");
    press(&mut rt, "c:next");
    assert_eq!(rt.state().index, 1);
    let second = rect(&mut rt, "c:slide:1");
    assert_eq!(
        (second.x, second.y),
        (first.x, first.y),
        "the next one is in its place"
    );
}

#[test]
fn a_snapping_carousel_that_tells_no_one_rests_where_it_is_scrolled() {
    let view = |_: &(), cx: &Cx| -> El<()> {
        let slides = (0..4).map(|i| text(format!("Slide {i}"))).collect();
        col().pad(8.0).w(500.0).child(
            Carousel::new("c", "Photos", slides, 0)
                .mode(CarouselMode::Snap)
                .build(cx),
        )
    };
    let mut rt = Runtime::new((), view, (600.0, 400.0), 1.0, false);
    rt.frame();
    rt.frame();
    let width = rect(&mut rt, "c:track").w;
    rt.scroll_by("c:track", width * 1.2, 0.0);
    for _ in 0..90 {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
    let (x, _) = rt.scroll_offset("c:track").unwrap();
    assert!((x - width).abs() < 1.0, "{x} of {width}");
}

#[test]
fn a_snapping_carousel_glides_to_a_slide_and_follows_a_scroll() {
    let mut rt = carousel(CarouselMode::Snap);
    let width = rect(&mut rt, "c:track").w;
    press(&mut rt, "c:next");
    assert_eq!(rt.state().index, 1);
    for _ in 0..90 {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
    let (x, _) = rt.scroll_offset("c:track").unwrap();
    assert!(
        (x - width).abs() < 1.0,
        "the strip is on slide 1: {x} of {width}"
    );

    rt.scroll_by("c:track", width * 1.2, 0.0);
    rt.frame();
    assert_eq!(
        rt.state().index,
        2,
        "a scroll past the middle is the next slide"
    );
    for _ in 0..90 {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
    let (x, _) = rt.scroll_offset("c:track").unwrap();
    assert!(
        (x - 2.0 * width).abs() < 1.0,
        "once still it settles on slide 2: {x}"
    );
}

/// A carousel that snaps, and every slide it told the app of.
struct Tour {
    index: usize,
    told: Vec<usize>,
}

fn tour(index: usize, direction: Direction) -> Runtime<Tour> {
    let view = |s: &Tour, cx: &Cx| -> El<Tour> {
        let slides = (0..4).map(|i| text(format!("Slide {i}"))).collect();
        col().pad(8.0).w(500.0).child(
            Carousel::new("c", "Photos", slides, s.index)
                .mode(CarouselMode::Snap)
                .on_change(|s: &mut Tour, _, i| {
                    s.index = i;
                    s.told.push(i);
                })
                .build(cx),
        )
    };
    let state = Tour {
        index,
        told: Vec::new(),
    };
    let mut rt = Runtime::new(state, view, (600.0, 400.0), 1.0, false);
    rt.set_direction(direction);
    come_to_rest(&mut rt);
    rt
}

fn come_to_rest(rt: &mut Runtime<Tour>) {
    for _ in 0..120 {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
}

/// The slide that fills the strip.
fn slide_shown(rt: &mut Runtime<Tour>) -> Option<usize> {
    let track = rect(rt, "c:track");
    (0..4).find(|i| (rect(rt, &format!("c:slide:{i}")).x - track.x).abs() < 1.0)
}

#[test]
fn a_snapping_carousel_shows_the_slide_of_the_app() {
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut rt = tour(2, direction);
        assert_eq!(
            slide_shown(&mut rt),
            Some(2),
            "{direction:?}: from the start"
        );
        for index in [0, 3] {
            rt.update(|s, _| s.index = index);
            come_to_rest(&mut rt);
            assert_eq!(slide_shown(&mut rt), Some(index), "{direction:?}");
        }
        assert!(
            rt.state().told.is_empty(),
            "{direction:?}: the app chose them"
        );
    }
}

#[test]
fn a_dot_of_a_snapping_carousel_says_its_slide_once_on_the_way_past_others() {
    let mut rt = tour(0, Direction::Ltr);
    press(&mut rt, "c:dot3");
    come_to_rest(&mut rt);
    assert_eq!(rt.state().told, [3_usize]);
    assert_eq!(slide_shown(&mut rt), Some(3));
}

#[test]
fn a_snapping_carousel_stays_on_its_slide_when_the_window_changes_size() {
    let mut rt = tour(2, Direction::Ltr);
    rt.resize((380.0, 400.0), 1.0);
    come_to_rest(&mut rt);
    assert_eq!(slide_shown(&mut rt), Some(2));
    assert!(rt.state().told.is_empty());
}

#[test]
fn the_arrows_of_a_carousel_follow_the_way_its_slides_run() {
    for (direction, next, previous) in [
        (Direction::Ltr, "ArrowRight", "ArrowLeft"),
        (Direction::Rtl, "ArrowLeft", "ArrowRight"),
    ] {
        let mut rt = tour(1, direction);
        rt.focus("c:next");
        for (name, index) in [(next, 2), (previous, 1)] {
            assert!(key(&mut rt, name));
            come_to_rest(&mut rt);
            assert_eq!(rt.state().index, index, "{direction:?} {name}");
        }
    }
}

// ---- InfiniteScroll ----

struct Feed {
    items: usize,
    loading: bool,
    asked: u32,
}

fn feed_view(s: &Feed, cx: &Cx) -> El<Feed> {
    let items = (0..s.items)
        .map(|i| {
            el().key(format!("post{i}"))
                .h(50.0)
                .child(text(format!("Post {i}")))
        })
        .collect();
    col().pad(8.0).w_full().child(
        InfiniteScroll::new("feed", "Posts", "Loading more", items)
            .height(300.0)
            .threshold(40.0)
            .loading(s.loading)
            .done(s.items >= 30)
            .done_label("That's all")
            .on_load_more(|s: &mut Feed, _| {
                s.asked += 1;
                s.loading = true;
            })
            .build(cx),
    )
}

#[test]
fn a_feed_asks_for_more_near_its_end_once_while_loading_and_not_when_done() {
    let mut rt = Runtime::new(
        Feed {
            items: 10,
            loading: false,
            asked: 0,
        },
        feed_view,
        (500.0, 400.0),
        1.0,
        false,
    );
    rt.frame();
    rt.frame();
    assert_eq!(
        rt.state().asked,
        0,
        "the top of a long feed asks for nothing"
    );
    rt.scroll_by("feed", 0.0, 10_000.0);
    rt.frame();
    assert_eq!(rt.state().asked, 1);
    assert!(
        rt.rect_of("feed:spinner").is_some(),
        "a spinner shows while loading"
    );
    rt.scroll_by("feed", 0.0, -5.0);
    rt.frame();
    assert_eq!(rt.state().asked, 1, "no more is asked while loading");

    rt.update(|s, _| {
        s.items = 30;
        s.loading = false;
    });
    rt.frame();
    rt.scroll_by("feed", 0.0, 10_000.0);
    rt.frame();
    assert_eq!(rt.state().asked, 1, "a done feed asks for nothing");
    assert!(rt.rect_of("feed:done").is_some());
}

// ---- ScrollLock ----

struct Page {
    locked: bool,
}

#[test]
fn a_locked_page_holds_still_while_a_region_in_it_scrolls() {
    let view = |s: &Page, _: &Cx| -> El<Page> {
        let region = col()
            .key("region")
            .h(100.0)
            .w(200.0)
            .scroll_y()
            .children((0..10).map(|i| el().h(40.0).child(text(format!("Line {i}")))));
        let content = col()
            .w_full()
            .child(region)
            .children((0..20).map(|i| el().h(60.0).child(text(format!("Row {i}")))));
        col()
            .key("page")
            .w_full()
            .h(400.0)
            .scroll_y()
            .child(ScrollLock::new(content).locked(s.locked).build())
    };
    let mut rt = Runtime::new(Page { locked: true }, view, (400.0, 400.0), 1.0, false);
    rt.frame();
    rt.wheel(300.0, 300.0, 0.0, -200.0);
    rt.frame();
    assert_eq!(rt.scroll_offset("page").unwrap().1, 0.0, "the page holds");
    let r = rect(&mut rt, "region");
    rt.wheel(r.x + 10.0, r.y + 10.0, 0.0, -60.0);
    rt.frame();
    assert!(
        rt.scroll_offset("region").unwrap().1 > 0.0,
        "the region scrolls"
    );
    rt.wheel(r.x + 10.0, r.y + 10.0, 0.0, -2000.0);
    rt.frame();
    assert_eq!(
        rt.scroll_offset("page").unwrap().1,
        0.0,
        "a region at its end does not hand the wheel to the page"
    );

    rt.update(|s, _| s.locked = false);
    rt.frame();
    rt.wheel(300.0, 300.0, 0.0, -200.0);
    rt.frame();
    assert!(
        rt.scroll_offset("page").unwrap().1 > 0.0,
        "unlocked, it scrolls"
    );
}

// ---- Motion ----

struct Anim {
    model: AnimationModel,
    trigger: AnimationTrigger,
    delay: f32,
}

fn anim(trigger: AnimationTrigger, delay: f32) -> Runtime<Anim> {
    let view = |s: &Anim, cx: &Cx| -> El<Anim> {
        col().pad(8.0).child(
            Animation::new("a", el().size(80.0, 40.0), &s.model, |s: &mut Anim| {
                &mut s.model
            })
            .preset(AnimationPreset::Scale)
            .duration(0.2)
            .delay(s.delay)
            .trigger(s.trigger)
            .build(cx),
        )
    };
    let mut rt = Runtime::new(
        Anim {
            model: AnimationModel::new(),
            trigger,
            delay,
        },
        view,
        (300.0, 200.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

fn run<S: 'static>(rt: &mut Runtime<S>, seconds: f32) {
    let frames = (seconds * 60.0).ceil() as usize;
    for _ in 0..frames {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
}

#[test]
fn an_animation_plays_in_after_its_delay_when_it_mounts() {
    let mut rt = anim(AnimationTrigger::Mount, 0.3);
    run(&mut rt, 0.2);
    assert!(
        !rt.state().model.is_shown(AnimationTrigger::Mount),
        "it waits out its delay"
    );
    run(&mut rt, 0.2);
    assert!(rt.state().model.is_shown(AnimationTrigger::Mount));
}

#[test]
fn an_animation_plays_again_for_a_new_key_and_follows_the_pointer_on_hover() {
    let mut rt = anim(AnimationTrigger::Key(0), 0.0);
    run(&mut rt, 0.1);
    assert!(rt.state().model.is_shown(AnimationTrigger::Key(0)));
    rt.update(|s, _| s.trigger = AnimationTrigger::Key(1));
    rt.frame();
    assert!(rt.rect_of("a:1").is_some(), "a new key is a new element");
    assert!(!rt.state().model.is_shown(AnimationTrigger::Key(1)));
    run(&mut rt, 0.1);
    assert!(rt.state().model.is_shown(AnimationTrigger::Key(1)));

    let mut rt = anim(AnimationTrigger::Hover, 0.0);
    run(&mut rt, 0.1);
    assert!(!rt.state().model.is_shown(AnimationTrigger::Hover));
    let r = rect(&mut rt, "a");
    rt.pointer_move(r.x + 5.0, r.y + 5.0);
    rt.frame();
    run(&mut rt, 0.1);
    assert!(rt.state().model.is_shown(AnimationTrigger::Hover));
    rt.pointer_move(290.0, 190.0);
    rt.frame();
    assert!(!rt.state().model.is_shown(AnimationTrigger::Hover));
}

struct Story {
    reveal: RevealModel,
}

#[test]
fn a_reveal_scroll_marks_what_comes_into_view_and_only_that() {
    let view = |_: &Story, cx: &Cx| -> El<Story> {
        RevealScroll::new(
            "story",
            40,
            |_: &Story, _: &Cx, i| el().h(100.0).child(text(format!("Part {i}"))),
            |s| &s.reveal,
            |s| &mut s.reveal,
        )
        .height(300.0)
        .item_height(100.0)
        .build(cx)
    };
    let mut rt = Runtime::new(
        Story {
            reveal: RevealModel::new(),
        },
        view,
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.frame();
    rt.frame();
    assert!(rt.state().reveal.is_revealed(0));
    assert!(rt.state().reveal.is_revealed(2));
    assert!(
        !rt.state().reveal.is_revealed(5),
        "a part below the view has not come in"
    );
    rt.scroll_by("story", 0.0, 400.0);
    rt.frame();
    rt.frame();
    assert!(
        rt.state().reveal.is_revealed(5),
        "scrolled into view, it is revealed"
    );
    assert!(!rt.state().reveal.is_revealed(20));
}

thread_local! {
    static STORY_VIEWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn a_reveal_scroll_of_uneven_items_reveals_what_shows_and_scrolling_within_it_runs_no_view() {
    // Parts of 40 and 160 px in turn: the first four show in 300 px, where an even guess of
    // 100 px a part would take three.
    let view = |_: &Story, cx: &Cx| -> El<Story> {
        STORY_VIEWS.with(|n| n.set(n.get() + 1));
        RevealScroll::new(
            "story",
            40,
            |_: &Story, _: &Cx, i| {
                el().h(if i % 2 == 0 { 40.0 } else { 160.0 })
                    .child(text(format!("Part {i}")))
            },
            |s| &s.reveal,
            |s| &mut s.reveal,
        )
        .height(300.0)
        .build(cx)
    };
    let mut rt = Runtime::new(
        Story {
            reveal: RevealModel::new(),
        },
        view,
        (400.0, 300.0),
        1.0,
        false,
    );
    for _ in 0..4 {
        rt.frame();
    }
    assert!(
        rt.state().reveal.is_revealed(3),
        "a part that shows comes in"
    );
    assert!(
        !rt.state().reveal.is_revealed(4),
        "a part below the view has not come in"
    );
    let before = STORY_VIEWS.with(std::cell::Cell::get);
    rt.scroll_by("story", 0.0, 5.0);
    rt.frame();
    rt.frame();
    assert_eq!(
        STORY_VIEWS.with(std::cell::Cell::get),
        before,
        "the same parts show: the view does not run"
    );
}
