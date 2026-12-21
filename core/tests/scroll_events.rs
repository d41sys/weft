//! What an app can know of a scroll view (`on_scroll`, `Cx::scroll`, `Runtime::scroll_state`) and
//! where `Act::scroll_to_row` puts a row, with exact numbers.

use serde_json::Value;
use weft_core::{Align, Cx, El, Point, Runtime, ScrollState, Size, col, el, list, row, text};

#[derive(Default)]
struct Ui {
    /// How many 30 px items the vertical scroller holds.
    n: usize,
    heard: Vec<ScrollState>,
    sideways: Vec<ScrollState>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let seen = cx.scroll("v").map_or("none".to_string(), |st| {
        format!("{} of {}", st.offset.y, st.content.h)
    });
    col()
        .child(
            col()
                .key("v")
                .size(200.0, 100.0)
                .scroll_y()
                .on_scroll(|s: &mut Ui, e| s.heard.push(e))
                .children((0..s.n).map(|i| el().key(format!("item {i}")).h(30.0))),
        )
        .child(text(seen).key("seen"))
        .child(
            row()
                .key("h")
                .size(100.0, 40.0)
                .scroll_x()
                .on_scroll(|s: &mut Ui, e| s.sideways.push(e))
                .child(el().key("wide").size(250.0, 20.0).shrink(0.0)),
        )
        .child(
            el().key("add")
                .size(20.0, 20.0)
                .on_press(|s: &mut Ui| s.n += 1),
        )
}

fn runtime(n: usize) -> Runtime<Ui> {
    Runtime::new(Ui { n, ..Ui::default() }, view, (400.0, 400.0), 1.0, false)
}

fn state(x: f32, y: f32, content: (f32, f32), viewport: (f32, f32), at_end: bool) -> ScrollState {
    ScrollState {
        offset: Point::new(x, y),
        content: Size::new(content.0, content.1),
        viewport: Size::new(viewport.0, viewport.1),
        at_end,
    }
}

#[test]
fn on_scroll_is_told_the_numbers_once_at_first_and_at_every_change() {
    let mut rt = runtime(10);
    rt.frame();
    assert_eq!(
        rt.state().heard,
        [state(0.0, 0.0, (200.0, 300.0), (200.0, 100.0), false)],
        "told when first laid out"
    );
    // Nothing changed: nothing is told.
    rt.frame();
    rt.advance(0.5);
    assert_eq!(rt.state().heard.len(), 1);

    assert!(rt.wheel(100.0, 50.0, 0.0, -50.0));
    assert!(rt.wheel(100.0, 50.0, 0.0, -50.0));
    assert!(rt.wheel(100.0, 50.0, 0.0, -500.0));
    assert!(
        !rt.wheel(100.0, 50.0, 0.0, -500.0),
        "at the end: it cannot move"
    );
    let heard: Vec<(f32, bool)> = rt
        .state()
        .heard
        .iter()
        .map(|e| (e.offset.y, e.at_end))
        .collect();
    assert_eq!(
        heard,
        [(0.0, false), (50.0, false), (100.0, false), (200.0, true)]
    );
    // What it is told is what the scroll view shows.
    assert_eq!(
        rt.state().heard.last().copied(),
        rt.scroll_state("v"),
        "the same numbers as are read from the view"
    );
    assert_eq!(
        rt.scroll_state("v"),
        Some(state(0.0, 200.0, (200.0, 300.0), (200.0, 100.0), true))
    );

    // More content: the size is told, and the view is no longer at its end.
    rt.press_key("add");
    rt.frame();
    let last = rt.state().heard.last().copied().unwrap();
    assert_eq!(
        last,
        state(0.0, 200.0, (200.0, 330.0), (200.0, 100.0), false)
    );
}

#[test]
fn a_view_that_scrolls_sideways_is_at_its_end_on_its_own_axis() {
    let mut rt = runtime(1);
    rt.frame();
    assert_eq!(
        rt.state().sideways,
        [state(0.0, 0.0, (250.0, 20.0), (100.0, 40.0), false)]
    );
    assert!(rt.scroll_by("h", 1000.0, 0.0));
    let last = rt.state().sideways.last().copied().unwrap();
    assert_eq!(last, state(150.0, 0.0, (250.0, 20.0), (100.0, 40.0), true));
}

#[test]
fn a_view_can_read_where_a_scroll_view_is_and_is_built_again_when_it_moves() {
    let mut rt = runtime(10);
    let said = |rt: &mut Runtime<Ui>| {
        let tree = rt.tree();
        find(&tree, "seen").expect("the text")["text"]
            .as_str()
            .unwrap()
            .to_string()
    };
    // The first run saw no scroll view; the layout told it, and it was built again.
    assert_eq!(said(&mut rt), "0 of 300");
    let runs = rt.stats().views_run;
    rt.frame();
    assert_eq!(rt.stats().views_run, runs, "nothing moved: no new run");
    assert!(rt.wheel(100.0, 50.0, 0.0, -75.0));
    assert_eq!(said(&mut rt), "75 of 300");
}

#[test]
fn a_view_that_asks_about_no_scroll_view_is_not_run_again_for_scrolling() {
    struct Plain;
    fn plain(_: &Plain, _: &Cx) -> El<Plain> {
        col().child(
            col()
                .key("v")
                .size(100.0, 50.0)
                .scroll_y()
                .child(el().size(100.0, 400.0)),
        )
    }
    let mut rt = Runtime::new(Plain, plain, (200.0, 200.0), 1.0, false);
    rt.frame();
    let runs = rt.stats().views_run;
    assert!(rt.wheel(50.0, 25.0, 0.0, -30.0));
    assert_eq!(rt.stats().views_run, runs);
}

// ---- Rows ----

struct Rows {
    count: usize,
}

const ROW: f32 = 30.0;
const VIEW: f32 = 300.0;

fn rows_view(s: &Rows, _: &Cx) -> El<Rows> {
    col().child(col().key("sc").size(200.0, VIEW).scroll_y().child(list(
        "l",
        s.count,
        |i| format!("r{i}"),
        |_: &Rows, _: &Cx, i| el().h(ROW).child(text(format!("row {i}"))),
    )))
}

fn rows(count: usize) -> Runtime<Rows> {
    let mut rt = Runtime::new(Rows { count }, rows_view, (400.0, 600.0), 1.0, false);
    rt.set_row_budget(usize::MAX);
    rt
}

fn go(rt: &mut Runtime<Rows>, row: usize, align: Align) -> f32 {
    rt.update(|_, a| a.scroll_to_row("l", row, align));
    rt.finish_rows();
    rt.advance(0.0);
    rt.scroll_offset("sc").unwrap().1
}

#[test]
fn scroll_to_row_puts_a_row_at_the_start_the_middle_or_the_end() {
    let mut rt = rows(1000);
    let top = |row: usize| row as f32 * ROW;
    // From the start, to a row that is not built.
    assert_eq!(go(&mut rt, 500, Align::Start), top(500));
    assert_eq!(
        go(&mut rt, 500, Align::Center),
        top(500) + ROW / 2.0 - VIEW / 2.0
    );
    assert_eq!(go(&mut rt, 500, Align::End), top(500) + ROW - VIEW);
    // To a row that is built (the view is where the last one put it).
    assert_eq!(
        go(&mut rt, 495, Align::Center),
        top(495) + ROW / 2.0 - VIEW / 2.0
    );
    assert_eq!(go(&mut rt, 495, Align::Start), top(495));
    // And far again, the other way and the same way.
    assert_eq!(
        go(&mut rt, 20, Align::Center),
        top(20) + ROW / 2.0 - VIEW / 2.0
    );
    assert_eq!(go(&mut rt, 900, Align::End), top(900) + ROW - VIEW);
}

#[test]
fn scroll_to_row_stops_at_the_ends_of_the_list() {
    let mut rt = rows(1000);
    let max = 1000.0 * ROW - VIEW;
    assert_eq!(go(&mut rt, 0, Align::Center), 0.0, "no room above row 0");
    assert_eq!(go(&mut rt, 0, Align::End), 0.0);
    assert_eq!(
        go(&mut rt, 999, Align::Start),
        max,
        "no room below the last row"
    );
    assert_eq!(go(&mut rt, 999, Align::Center), max);
    assert_eq!(
        go(&mut rt, 5000, Align::Start),
        max,
        "past the end is the last row"
    );
}

#[test]
fn the_row_placed_is_where_the_tree_says_it_is() {
    let mut rt = rows(1000);
    go(&mut rt, 700, Align::Center);
    let r = rt.rect_of("r700").expect("the row is built");
    let sc = rt.rect_of("sc").unwrap();
    // Its middle is the middle of the view.
    assert!(
        (r.center().y - sc.center().y).abs() < 0.01,
        "{r:?} in {sc:?}"
    );
    go(&mut rt, 300, Align::End);
    let r = rt.rect_of("r300").unwrap();
    assert!((r.bottom() - sc.bottom()).abs() < 0.01, "{r:?} in {sc:?}");
    go(&mut rt, 100, Align::Start);
    let r = rt.rect_of("r100").unwrap();
    assert!((r.y - sc.y).abs() < 0.01, "{r:?} in {sc:?}");
}

#[test]
fn stretch_is_the_least_movement_as_it_was() {
    let mut rt = rows(1000);
    // Far and not built: at the top of the view, a margin below it.
    let margin = rt.theme().spacing.s2;
    assert_eq!(go(&mut rt, 400, Align::Stretch), 400.0 * ROW - margin);
    // Built, and in view: it stays where it is.
    let at = rt.scroll_offset("sc").unwrap().1;
    assert_eq!(go(&mut rt, 405, Align::Stretch), at);
}

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

#[derive(Default)]
struct Late {
    shown: bool,
    heard: usize,
}

fn late_view(s: &Late, _cx: &Cx) -> El<Late> {
    let page = col().key("page").child(
        el().key("show")
            .size(20.0, 20.0)
            .on_press(|s: &mut Late| s.shown = true),
    );
    if s.shown {
        page.child(
            col()
                .key("v")
                .size(200.0, 100.0)
                .scroll_y()
                .on_scroll(|s: &mut Late, _| s.heard += 1)
                .children((0..10).map(|i| el().key(format!("item {i}")).h(30.0))),
        )
    } else {
        page
    }
}

#[test]
fn a_scroll_view_that_comes_in_with_a_later_view_is_told_its_numbers() {
    let mut rt = Runtime::new(Late::default(), late_view, (400.0, 400.0), 1.0, false);
    rt.frame();
    assert_eq!(rt.state().heard, 0);
    rt.press_key("show");
    rt.frame();
    assert_eq!(rt.state().heard, 1, "told when first laid out");
    assert!(rt.wheel(100.0, 50.0, 0.0, -50.0));
    assert_eq!(rt.state().heard, 2);
}
