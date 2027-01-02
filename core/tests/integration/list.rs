//! Long lists with no window: only the rows in and around the view exist, what is read stays where
//! it is while rows come, are measured and go, and the work does not grow with the count.

use serde_json::Value;
use weft_core::script::{self, Options};
use weft_core::{Align, Cx, El, Runtime, col, el, list, text};

struct Ui {
    count: usize,
    /// The id of row 0 is `origin`: rows added in front make it smaller.
    origin: i64,
    /// What the last row has grown by, px.
    tail: f32,
    stick: bool,
    /// What the list says a row not built is, px (the average measured when 0).
    estimate: f32,
    /// A word in row 3, to change one row.
    word: u32,
}

impl Ui {
    fn new(count: usize) -> Ui {
        Ui {
            count,
            origin: 0,
            tail: 0.0,
            stick: false,
            estimate: 0.0,
            word: 0,
        }
    }
}

/// A list in the rows of a list has its rows from the first frame and they follow the state, as
/// those of any other list do: the outer rows and the inner are built again together.
#[test]
fn a_list_in_a_row_of_a_list_is_built_and_built_again_with_it() {
    fn nested(s: &Ui, _: &Cx) -> El<Ui> {
        let rows = list(
            "outer",
            s.count,
            |i| format!("o{i}"),
            |s: &Ui, _: &Cx, i| {
                let last = i + 1 == s.count;
                let inner = last.then(|| {
                    list(
                        "inner",
                        4 + s.word as usize,
                        |k| format!("i{k}"),
                        |s: &Ui, _: &Cx, k| {
                            col()
                                .h(20.0)
                                .child(text(format!("inner {k} {}", s.word)).key(format!("t{k}")))
                        },
                    )
                    .h(80.0)
                    .scroll_y()
                    .selectable()
                });
                col().min_h(40.0).children(inner)
            },
        )
        .estimate(|_| 44.0);
        col().child(
            col()
                .key("sc")
                .size(300.0, 400.0)
                .scroll_y()
                .stick_to_end()
                .child(rows),
        )
    }
    for count in [1, 5, 30, 200] {
        let mut rt = Runtime::new(Ui::new(count), nested, (300.0, 400.0), 1.0, false);
        assert!(rt.select_all_content(), "{count} rows");
        let all = |word: u32| {
            let lines: Vec<String> = (0..4).map(|k| format!("inner {k} {word}")).collect();
            lines.join("\n\n")
        };
        assert_eq!(rt.selected_text(), Some(all(0)), "{count} rows");
        rt.update(|s, _| s.word = 1);
        rt.frame();
        let got = rt.selected_text().unwrap_or_default();
        assert_eq!(got, all(1), "{count} rows");
        assert!(rt.rect_of("t4").is_some(), "{count} rows");
    }
}

/// Between 20 and 60 px, 40 on average.
fn height(id: i64) -> f32 {
    20.0 + id.rem_euclid(5) as f32 * 10.0
}

fn view(s: &Ui, _: &Cx) -> El<Ui> {
    let origin = s.origin;
    let mut rows = list(
        "l",
        s.count,
        move |i| format!("r{}", i as i64 + origin),
        |s: &Ui, _: &Cx, i| {
            let id = i as i64 + s.origin;
            let mut h = height(id);
            if i + 1 == s.count {
                h += s.tail;
            }
            col()
                .h(h)
                .child(text(format!(
                    "row {id} {}",
                    if id == 3 { s.word } else { 0 }
                )))
                .child(el().key(format!("b{id}")).size(20.0, 10.0).focusable())
        },
    );
    if s.estimate > 0.0 {
        let e = s.estimate;
        rows = rows.estimate(move |_| e);
    }
    let mut sc = col().key("sc").size(300.0, 400.0).scroll_y();
    if s.stick {
        sc = sc.stick_to_end();
    }
    col()
        .child(sc.child(rows))
        .child(el().key("prepend").size(10.0, 10.0).on_press(|s: &mut Ui| {
            s.count += 50;
            s.origin -= 50;
        }))
        .child(
            el().key("append")
                .size(10.0, 10.0)
                .on_press(|s: &mut Ui| s.count += 1),
        )
        .child(
            el().key("grow")
                .size(10.0, 10.0)
                .on_press(|s: &mut Ui| s.tail += 15.0),
        )
        .child(
            el().key("word")
                .size(10.0, 10.0)
                .on_press(|s: &mut Ui| s.word += 1),
        )
        .child(
            el().key("jump")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_to_row("l", 7000, Align::Stretch)),
        )
        .child(
            el().key("near")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_to_row("l", 4_000, Align::Stretch)),
        )
        .child(
            el().key("far")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_to_row("l", 40_000, Align::Stretch)),
        )
        .child(
            el().key("jump end")
                .size(10.0, 10.0)
                .on_press_with(|s: &mut Ui, a| a.scroll_to_row("l", s.count - 1, Align::Stretch)),
        )
}

fn runtime(count: usize) -> Runtime<Ui> {
    Runtime::new(Ui::new(count), view, (400.0, 600.0), 1.0, false)
}

/// What the runtime has done as of a finished frame.
fn stats(rt: &mut Runtime<Ui>) -> weft_core::Stats {
    rt.frame();
    rt.stats()
}

fn alive(rt: &mut Runtime<Ui>) -> u64 {
    stats(rt).elements_alive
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

fn y_of(rt: &mut Runtime<Ui>, key: &str) -> f32 {
    rt.frame();
    rt.rect_of(key)
        .unwrap_or_else(|| panic!("{key} is not built"))
        .y
}

/// The first row that is built and wholly in view (in a 400 px view at the top), by its id.
fn first_in_view(rt: &mut Runtime<Ui>) -> (String, f32) {
    rt.frame();
    let tree = rt.tree();
    let l = find(&tree, "l").unwrap();
    for r in l["children"].as_array().unwrap() {
        let y = r["bounds"]["y"].as_f64().unwrap() as f32;
        if y >= 0.0 && r["placeholder"] != true {
            return (r["key"].as_str().unwrap().to_string(), y);
        }
    }
    panic!("no row in view");
}

fn scroll(rt: &mut Runtime<Ui>, dy: f32) {
    rt.wheel(150.0, 200.0, 0.0, dy);
}

#[test]
fn ten_thousand_rows_are_a_few_hundred_elements_at_the_top_in_the_middle_and_at_the_end() {
    let mut rt = runtime(10_000);
    let top = alive(&mut rt);
    assert!(top < 300, "{top} at the top");
    let first_rows = stats(&mut rt).rows_built;
    assert!(first_rows < 100, "{first_rows} rows for a 400 px view");
    assert_eq!(rt.rect_of("r0").unwrap().y, 0.0);
    // 10,000 rows of about 40 px: 400,000 px.
    let (_, max) = rt.scroll_extent("sc").unwrap();
    assert!((350_000.0..450_000.0).contains(&max), "{max}");

    rt.scroll_by("sc", 0.0, max / 2.0);
    let mid = alive(&mut rt);
    assert!(mid < 300, "{mid} in the middle");
    let tree = rt.tree();
    let list = &find(&tree, "l").unwrap()["list"];
    assert_eq!(list["count"], 10_000);
    assert!(list["first"].as_u64().unwrap() > 3_000, "{list}");

    rt.scroll_to_end("sc");
    let end = alive(&mut rt);
    assert!(end < 300, "{end} at the end");
    let r = rt.rect_of("r9999").expect("the last row is built");
    assert!(
        (r.bottom() - 400.0).abs() < 0.01,
        "the last row ends at the view's end: {r:?}"
    );
    assert!(
        r.y > 400.0 - 61.0 && r.h == 20.0 + 4.0 * 10.0 - 0.0,
        "{r:?}"
    );
    let (y, max) = rt
        .scroll_extent("sc")
        .map(|(_, m)| (rt.scroll_offset("sc").unwrap().1, m))
        .unwrap();
    assert!((y - max).abs() < 0.01, "at the end: {y} of {max}");
    let tree = rt.tree();
    assert_eq!(find(&tree, "l").unwrap()["list"]["last"], 9_999);
    assert_eq!(find(&tree, "sc").unwrap()["scroll"]["at_end"], true);
}

#[test]
fn the_tree_gives_each_row_its_place_in_the_list() {
    let mut rt = runtime(1_000);
    rt.scroll_by("sc", 0.0, 5_000.0);
    let tree = rt.tree();
    let l = find(&tree, "l").unwrap();
    let first = l["list"]["first"].as_u64().unwrap();
    let last = l["list"]["last"].as_u64().unwrap();
    let rows = l["children"].as_array().unwrap();
    assert_eq!(rows.len() as u64, last - first + 1);
    for (k, r) in rows.iter().enumerate() {
        assert_eq!(r["index"].as_u64().unwrap(), first + k as u64);
        assert_eq!(r["key"], format!("r{}", first + k as u64));
    }
    // The rows have their places where they are drawn.
    let y = rows[0]["bounds"]["y"].as_f64().unwrap();
    assert!(
        (-300.0 - 60.0..=0.0).contains(&y),
        "the first row built is a margin above the view: {y}"
    );
}

#[test]
fn rows_that_are_measured_above_the_view_do_not_move_what_is_in_view() {
    for estimate in [0.0, 100.0, 5.0] {
        let mut rt = Runtime::new(
            Ui {
                estimate,
                ..Ui::new(10_000)
            },
            view,
            (400.0, 600.0),
            1.0,
            false,
        );
        rt.scroll_by("sc", 0.0, 200_000.0);
        // Read upward in steps of 37 px: a row that was in view moves by what was scrolled, even
        // as the rows above it are built, measured and the estimate gives way to them.
        for step in 0..400 {
            let (key, y) = first_in_view(&mut rt);
            scroll(&mut rt, 37.0);
            let moved = 37.0;
            let after = y_of(&mut rt, &key);
            assert!(
                (after - (y + moved)).abs() < 0.05,
                "step {step} (estimate {estimate}): {key} was at {y}, scrolled by {moved}, is at {after}"
            );
        }
        assert!(alive(&mut rt) < 300);
    }
}

#[test]
fn rows_measured_in_the_view_make_the_rest_follow_not_the_view_move() {
    let mut rt = runtime(10_000);
    rt.scroll_by("sc", 0.0, 100_000.0);
    let (key, y) = first_in_view(&mut rt);
    // Scroll down and back by the same distance: the same row is where it was.
    scroll(&mut rt, -500.0);
    scroll(&mut rt, 500.0);
    // (The rows below were measured on the way, and the extent changed; the offset did not.)
    let y2 = y_of(&mut rt, &key);
    assert!((y - y2).abs() < 0.01, "{y} then {y2}");
}

#[test]
fn rows_added_in_front_keep_the_one_being_read_where_it_is() {
    let mut rt = runtime(10_000);
    rt.scroll_by("sc", 0.0, 100_000.0);
    let (key, y) = first_in_view(&mut rt);
    let first = find(&rt.tree(), "l").unwrap()["list"]["first"]
        .as_u64()
        .unwrap();
    assert!(rt.press_key("prepend"));
    assert_eq!(rt.state().count, 10_050);
    assert!(
        (y_of(&mut rt, &key) - y).abs() < 0.01,
        "the row did not move"
    );
    let tree = rt.tree();
    let list = &find(&tree, "l").unwrap()["list"];
    assert_eq!(list["count"], 10_050);
    assert_eq!(
        list["first"].as_u64().unwrap(),
        first + 50,
        "the same rows, 50 further on"
    );
    // Again, and a few times: it holds.
    for _ in 0..3 {
        rt.press_key("prepend");
    }
    assert!((y_of(&mut rt, &key) - y).abs() < 0.01);
    // Reading up through the new rows: the heights of the old ones carried over, those of the new
    // ones are measured, and nothing jumps.
    for _ in 0..50 {
        let (k, y) = first_in_view(&mut rt);
        scroll(&mut rt, 100.0);
        let moved = 100.0;
        assert!((y_of(&mut rt, &k) - (y + moved)).abs() < 0.05);
    }
}

#[test]
fn prepending_at_the_very_top_shows_the_new_rows_without_moving_the_view() {
    let mut rt = runtime(100);
    assert_eq!(rt.scroll_offset("sc").unwrap().1, 0.0);
    rt.press_key("prepend");
    // At the top, what is read is the first row; it keeps its place, so the view moves on to
    // keep it: the new rows are above, one scroll up away.
    assert!(rt.scroll_offset("sc").unwrap().1 > 0.0);
    assert!((y_of(&mut rt, "r0") - 0.0).abs() < 0.01);
    scroll(&mut rt, 10_000.0);
    assert_eq!(rt.scroll_offset("sc").unwrap().1, 0.0);
    assert!(rt.rect_of("r-50").is_some());
}

#[test]
fn scroll_to_row_shows_a_row_far_from_the_view() {
    let mut rt = runtime(10_000);
    assert!(rt.press_key("jump"));
    let r = rt.rect_of("r7000").expect("row 7000 is built");
    let margin = rt.theme().spacing.s2;
    assert!(
        (r.y - margin).abs() < 0.05,
        "{r:?} is at the top of the view, a margin below it"
    );
    assert!(alive(&mut rt) < 300);
    let tree = rt.tree();
    let list = &find(&tree, "l").unwrap()["list"];
    let (first, last) = (
        list["first"].as_u64().unwrap(),
        list["last"].as_u64().unwrap(),
    );
    assert!(first <= 7000 && 7000 <= last);
    // The row stays where it is while the rows around it are measured.
    let at = r.y;
    rt.frame();
    assert_eq!(y_of(&mut rt, "r7000"), at);
    // The end of the list.
    assert!(rt.press_key("jump end"));
    let r = rt.rect_of("r9999").unwrap();
    assert!(
        (r.bottom() - 400.0).abs() < 0.01 || r.bottom() < 400.0,
        "{r:?}"
    );
    assert!(r.y >= 0.0);
}

#[test]
fn a_list_that_sticks_to_its_end_follows_rows_added_and_a_row_growing() {
    let mut rt = Runtime::new(
        Ui {
            stick: true,
            ..Ui::new(500)
        },
        view,
        (400.0, 600.0),
        1.0,
        false,
    );
    let at_end = |rt: &mut Runtime<Ui>| {
        let (_, y) = rt.scroll_offset("sc").unwrap();
        let (_, max) = rt.scroll_extent("sc").unwrap();
        (max - y).abs() < 0.01
    };
    // Open at the end of the content it knows: the rows are measured on the way.
    rt.frame();
    rt.scroll_to_end("sc");
    assert!(at_end(&mut rt));
    for _ in 0..5 {
        rt.press_key("append");
        assert!(at_end(&mut rt), "the new row is at the bottom");
        let last = rt.state().count - 1;
        let r = rt.rect_of(&format!("r{last}")).unwrap();
        assert!((r.bottom() - 400.0).abs() < 0.01, "{r:?}");
    }
    for _ in 0..5 {
        rt.press_key("grow");
        assert!(at_end(&mut rt), "the row grew and the end went with it");
        let last = rt.state().count - 1;
        assert!((rt.rect_of(&format!("r{last}")).unwrap().bottom() - 400.0).abs() < 0.01);
    }
    // Read back up 100 px: growth does not move what is read.
    scroll(&mut rt, 100.0);
    assert!(!at_end(&mut rt));
    let (key, y) = first_in_view(&mut rt);
    for _ in 0..3 {
        rt.press_key("grow");
        rt.press_key("append");
    }
    assert!(
        (y_of(&mut rt, &key) - y).abs() < 0.01,
        "{key} stayed at {y}"
    );
    // Back to the end: it holds on again.
    scroll(&mut rt, -10_000.0);
    assert!(at_end(&mut rt));
    rt.press_key("append");
    assert!(at_end(&mut rt));
}

#[test]
fn an_edit_to_one_row_costs_the_same_with_a_few_hundred_rows_and_with_sixty_thousand() {
    let cost = |count: usize| {
        let mut rt = runtime(count);
        rt.frame();
        let idle = stats(&mut rt);
        rt.frame();
        rt.frame();
        let again = stats(&mut rt);
        assert_eq!(
            again.rows_built, idle.rows_built,
            "a frame with nothing new builds no rows"
        );
        assert_eq!(again.texts_shaped, idle.texts_shaped);
        assert_eq!(again.layouts_run, idle.layouts_run);
        let before = stats(&mut rt);
        assert!(rt.press_key("word"));
        let after = stats(&mut rt);
        // And the same when it is in the middle.
        rt.scroll_by("sc", 0.0, count as f32 * 20.0);
        // The rows that came into view are all built, so the edit is the only thing left to do.
        rt.finish_rows();
        let before_mid = stats(&mut rt);
        assert!(rt.press_key("word"));
        let after_mid = stats(&mut rt);
        (
            after.rows_built - before.rows_built,
            after.texts_shaped - before.texts_shaped,
            after_mid.rows_built - before_mid.rows_built,
            after_mid.texts_shaped - before_mid.texts_shaped,
            stats(&mut rt).elements_alive,
        )
    };
    let small = cost(600);
    let big = cost(60_000);
    assert_eq!(
        (small.0, small.1, small.3),
        (big.0, big.1, big.3),
        "(rows built, texts shaped) for the edit does not depend on the count"
    );
    // In the middle the rows in view are the ones the heights say, a row or two apart.
    assert!(small.2.abs_diff(big.2) <= 4, "{small:?} {big:?}");
    assert!(big.0 < 100, "{big:?}");
    assert!(big.4 < 300, "{big:?}");
}

#[test]
fn scrolling_builds_only_what_comes_into_view() {
    let mut rt = runtime(60_000);
    let before = stats(&mut rt).rows_built;
    // 1,000 steps of 10 px: 10,000 px, about 250 rows. Rows are built as they come.
    for _ in 0..1000 {
        scroll(&mut rt, -10.0);
    }
    let built = stats(&mut rt).rows_built - before;
    assert!(
        built < 1_000,
        "{built} rows built for 250 rows scrolled past"
    );
    assert!(alive(&mut rt) < 300);
}

#[test]
fn a_focused_row_stays_built_when_the_view_is_far_away_and_goes_when_it_loses_the_focus() {
    let mut rt = runtime(10_000);
    assert!(rt.focus("b2"));
    rt.scroll_by("sc", 0.0, 100_000.0);
    assert!(rt.rect_of("b2").is_some(), "the focused row is still built");
    assert_eq!(rt.focused().unwrap().as_str(), "b2");
    assert!(alive(&mut rt) < 300);
    let tree = rt.tree();
    assert_eq!(find(&tree, "l").unwrap()["list"]["pinned"], 2);
    // Back to where it is: it is in the list as any row.
    rt.scroll_by("sc", 0.0, -1_000_000.0);
    let tree = rt.tree();
    assert!(find(&tree, "l").unwrap()["list"].get("pinned").is_none());
    assert_eq!(
        rt.rect_of("r2").unwrap().y,
        50.0,
        "rows 0 and 1 are 20 and 30 px"
    );
    // And once the focus is gone from a row far away, the row is gone.
    rt.scroll_by("sc", 0.0, 100_000.0);
    assert!(rt.rect_of("b2").is_some());
    rt.blur();
    assert!(rt.rect_of("b2").is_none());
    assert!(rt.rect_of("r2").is_none());
}

#[test]
fn a_custom_estimate_gives_the_extent_before_rows_are_measured() {
    let mut rt = Runtime::new(
        Ui {
            estimate: 50.0,
            ..Ui::new(1_000)
        },
        view,
        (400.0, 600.0),
        1.0,
        false,
    );
    let (_, max) = rt.scroll_extent("sc").unwrap();
    // 50 px for each of the rows not built, the real height for those that are.
    assert!((max + 400.0 - 50_000.0).abs() < 25.0 * 20.0, "{max}");
}

#[test]
fn a_list_with_a_height_of_its_own_scrolls_by_itself() {
    struct Own;
    fn own(_: &Own, _: &Cx) -> El<Own> {
        col().child(
            list(
                "l",
                5_000,
                |i| i,
                |_: &Own, _: &Cx, i| el().h(20.0 + (i % 3) as f32 * 10.0),
            )
            .size(200.0, 300.0)
            .scroll_y(),
        )
    }
    let mut rt = Runtime::new(Own, own, (400.0, 600.0), 1.0, false);
    let (_, max) = rt.scroll_extent("l").unwrap();
    assert!((max + 300.0 - 5_000.0 * 30.0).abs() < 7_500.0, "{max}");
    assert!(rt.wheel(100.0, 100.0, 0.0, -2_000.0));
    assert!(rt.scroll_offset("l").unwrap().1 >= 2_000.0);
    rt.frame();
    assert!(rt.stats().elements_alive < 100);
}

// ---- A jump does not stall a frame ----

/// The rows built, in order, as the tree has them.
fn rows_of(rt: &mut Runtime<Ui>) -> Vec<Value> {
    let tree = rt.tree();
    find(&tree, "l").unwrap()["children"]
        .as_array()
        .unwrap()
        .clone()
}

fn is_placeholder(row: &Value) -> bool {
    row["placeholder"] == true
}

fn placeholders(rt: &mut Runtime<Ui>) -> usize {
    rows_of(rt).iter().filter(|r| is_placeholder(r)).count()
}

/// Whether a row of the tree is at least in part in the 400 px view (the view is at the top of
/// the window).
fn shows(row: &Value) -> bool {
    let y = row["bounds"]["y"].as_f64().unwrap();
    let h = row["bounds"]["h"].as_f64().unwrap();
    y + h > 0.0 && y < 400.0
}

/// Texts shaped by one frame.
fn shaped_by_frame(rt: &mut Runtime<Ui>) -> u64 {
    let before = rt.stats().texts_shaped;
    rt.frame();
    rt.stats().texts_shaped - before
}

const BUDGET: usize = 8;

/// A runtime with a small budget whose first screen is built: the next thing to happen is the jump.
fn small_budget() -> Runtime<Ui> {
    let mut rt = runtime(60_000);
    rt.set_row_budget(BUDGET);
    rt.finish_rows();
    rt.frame();
    assert_eq!(placeholders(&mut rt), 0);
    rt
}

#[test]
fn a_jump_to_row_forty_thousand_shapes_no_more_than_the_budget_in_its_frame() {
    let mut rt = small_budget();
    let before = stats(&mut rt);
    assert!(rt.press_key("far"));
    let after = stats(&mut rt);
    let shaped = after.texts_shaped - before.texts_shaped;
    assert!(
        (1..=BUDGET as u64).contains(&shaped),
        "{shaped} texts shaped for the jump"
    );
    // What is not built waits as a placeholder of the height the list guesses.
    let rows = rows_of(&mut rt);
    assert!(rows.iter().any(is_placeholder));
    assert!(rows.iter().any(|r| !is_placeholder(r)));
    for r in rows.iter().filter(|r| is_placeholder(r)) {
        assert!(r["bounds"]["h"].as_f64().unwrap() > 1.0);
        assert!(r.get("text").is_none() && r.get("children").is_none());
    }
}

#[test]
fn the_rows_nearest_the_middle_of_the_view_are_built_first_and_those_that_show_before_overscan() {
    let mut rt = small_budget();
    rt.press_key("far");
    rt.frame();
    let rows = rows_of(&mut rt);
    let middle = rows
        .iter()
        .find(|r| {
            let y = r["bounds"]["y"].as_f64().unwrap();
            y <= 200.0 && 200.0 < y + r["bounds"]["h"].as_f64().unwrap()
        })
        .expect("a row is in the middle of the view");
    assert!(!is_placeholder(middle), "the row in the middle is built");
    let built_outside = rows.iter().any(|r| !is_placeholder(r) && !shows(r));
    let waiting_inside = rows.iter().any(|r| is_placeholder(r) && shows(r));
    assert!(
        !(built_outside && waiting_inside),
        "a row that shows is built before one that only lies near the view"
    );
}

#[test]
fn the_frames_after_a_jump_build_the_rest_within_the_budget_until_the_view_is_whole() {
    let mut rt = small_budget();
    rt.press_key("far");
    rt.frame();
    let mut frames = 1;
    while placeholders(&mut rt) > 0 {
        assert!(rt.is_moving(), "the window keeps drawing while rows wait");
        let shaped = shaped_by_frame(&mut rt);
        assert!(shaped <= BUDGET as u64, "{shaped} texts in frame {frames}");
        frames += 1;
        assert!(frames < 40, "the rows never all came");
    }
    assert!(frames > 2, "it took {frames} frames");
    let rows = rows_of(&mut rt);
    assert!(rows.iter().filter(|r| shows(r)).count() >= 8);
    assert!(rows.iter().all(|r| r["text"].is_null()));
    assert!(rt.stats().elements_alive < 300);
}

#[test]
fn a_visible_row_does_not_move_when_a_placeholder_above_it_is_built() {
    // A shorter list: a row far down a list of millions of px is placed by the drawing only to
    // within a few hundredths of a px, which is not what this test is about.
    let mut rt = runtime(10_000);
    rt.set_row_budget(BUDGET);
    rt.finish_rows();
    rt.press_key("near");
    rt.frame();
    let mut replaced = 0;
    for _ in 0..40 {
        let rows = rows_of(&mut rt);
        let waiting_above = |rows: &[Value], key: &Value| {
            rows.iter()
                .take_while(|r| r["key"] != *key)
                .filter(|r| is_placeholder(r))
                .count()
        };
        // The rows that show, from the first that is built on to the first that is not: they are
        // what is being read.
        let Some(top) = rows.iter().position(|r| shows(r) && !is_placeholder(r)) else {
            break;
        };
        let read: Vec<(String, f64)> = rows[top..]
            .iter()
            .take_while(|r| !is_placeholder(r) && shows(r))
            .map(|r| {
                (
                    r["key"].as_str().unwrap().to_string(),
                    r["bounds"]["y"].as_f64().unwrap(),
                )
            })
            .collect();
        let above = waiting_above(&rows, &rows[top]["key"]);
        rt.frame();
        let now = rows_of(&mut rt);
        replaced += above.saturating_sub(waiting_above(&now, &rows[top]["key"]));
        for (key, y) in read {
            let at = now.iter().find(|r| r["key"] == key.as_str()).unwrap();
            assert!(
                (at["bounds"]["y"].as_f64().unwrap() - y).abs() < 0.05,
                "{key} was at {y} and is at {}",
                at["bounds"]["y"]
            );
        }
        if placeholders(&mut rt) == 0 {
            break;
        }
    }
    assert!(replaced > 0, "no placeholder above what is read was built");
}

#[test]
fn a_script_settle_after_a_jump_leaves_no_placeholder() {
    let mut rt = small_budget();
    let opts = Options::new("jump.weft", std::env::temp_dir());
    script::run(&mut rt, "press far", &opts).unwrap();
    assert!(placeholders(&mut rt) > 0, "rows wait after the jump");
    script::run(&mut rt, "settle", &opts).unwrap();
    assert_eq!(placeholders(&mut rt), 0);
    assert!(rt.rect_of("r40000").is_some());
}

#[test]
fn a_jump_with_no_limit_builds_the_view_in_one_frame() {
    let mut rt = runtime(60_000);
    rt.set_row_budget(usize::MAX);
    rt.frame();
    rt.press_key("far");
    rt.frame();
    assert_eq!(placeholders(&mut rt), 0);
}

#[test]
fn removing_many_rows_from_the_front_keeps_built_window_bounded_and_drops_removed_pinned_row() {
    let mut rt = runtime(3_000);
    rt.finish_rows();
    assert!(rt.focus("b2"), "focus row 2 before scrolling away");
    rt.scroll_by("sc", 0.0, 60_000.0);
    rt.finish_rows();

    let tree = rt.tree();
    let l = find(&tree, "l").unwrap();
    let before_first = l["list"]["first"].as_u64().unwrap();
    assert!(before_first > 1_400, "scrolled past 1400: {before_first}");
    assert_eq!(l["list"]["pinned"], 2, "row 2 is pinned while focused");

    // Remove 1400 rows from the front (including the pinned row 2).
    rt.update(|s, _| {
        s.count -= 1_400;
        s.origin += 1_400;
    });
    rt.finish_rows();

    let tree = rt.tree();
    let l = find(&tree, "l").unwrap();
    let first = l["list"]["first"].as_u64().unwrap();
    let last = l["list"]["last"].as_u64().unwrap();
    let span = last - first + 1;
    assert!(span < 100, "built window stayed bounded: {first}..={last}");
    assert_eq!(
        l["list"]["pinned"],
        Value::Null,
        "removed pinned row was dropped, not saturated to 0"
    );
    assert!(
        l["children"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["index"].as_u64() != Some(0)),
        "no stale row collided at index 0"
    );
    assert!(alive(&mut rt) < 300);
}

#[test]
fn prepending_rows_shifts_built_range_without_dropping_rows() {
    let mut rt = runtime(1_000);
    rt.scroll_by("sc", 0.0, 2_000.0);
    rt.finish_rows();
    let (key, y) = first_in_view(&mut rt);
    let before = find(&rt.tree(), "l").unwrap()["list"].clone();
    let before_first = before["first"].as_u64().unwrap();
    let before_last = before["last"].as_u64().unwrap();

    rt.press_key("prepend");
    rt.finish_rows();

    let after = find(&rt.tree(), "l").unwrap()["list"].clone();
    assert_eq!(after["first"].as_u64().unwrap(), before_first + 50);
    assert_eq!(after["last"].as_u64().unwrap(), before_last + 50);
    assert!(
        (y_of(&mut rt, &key) - y).abs() < 0.05,
        "visible row stayed put after prepend"
    );
}

/// A row that is a bare text stays what it is while the rows around it are built, a few in each
/// frame, and when a scroll asks for others.
#[test]
fn rows_that_are_bare_texts_stay_while_others_are_built() {
    let view = |_: &(), _: &Cx| {
        col().key("sc").size(300.0, 400.0).scroll_y().child(list(
            "l",
            10_000,
            |i| format!("r{i}"),
            |_: &(), _: &Cx, i| text(format!("row {i}")).pad(8.0),
        ))
    };
    let mut rt = Runtime::new((), view, (400.0, 500.0), 1.0, false);
    rt.set_row_budget(BUDGET);
    for i in 0..60 {
        if i % 15 == 14 {
            rt.wheel(100.0, 100.0, 0.0, 200.0);
        }
        rt.frame();
        rt.advance(0.016);
    }
    rt.frame();
    let tree = rt.tree();
    let rows = find(&tree, "l").unwrap()["children"].as_array().unwrap();
    assert!(rows.len() < 100, "{} rows for a view of 400 px", rows.len());
    for r in rows {
        assert_eq!(
            r["text"],
            format!("row {}", &r["key"].as_str().unwrap()[1..])
        );
        assert!(r["bounds"]["h"].as_f64().unwrap() > 16.0, "{r}");
    }
}

/// What a row costs is known from the frame before: the rows a scroll brings in are built together
/// and laid out once, with none of them a placeholder first.
#[test]
fn the_rows_a_scroll_brings_in_are_laid_out_once() {
    fn even(_: &Ui, _: &Cx) -> El<Ui> {
        let rows = list(
            "l",
            1_000,
            |i| i,
            |_: &Ui, _: &Cx, i| col().h(30.0).child(text(format!("row {i}"))),
        );
        col().child(col().h(400.0).scroll_y().child(rows.estimate(|_| 30.0)))
    }
    let mut rt = Runtime::new(Ui::new(0), even, (400.0, 600.0), 1.0, false);
    rt.finish_rows();
    rt.frame();
    let mut brought = 0;
    for _ in 0..12 {
        let before = rt.stats();
        rt.wheel(100.0, 100.0, 0.0, -120.0);
        rt.frame();
        let after = rt.stats();
        brought += after.rows_built - before.rows_built;
        assert!(after.layouts_run - before.layouts_run <= 1);
        assert_eq!(placeholders(&mut rt), 0);
    }
    assert!(brought > 12, "{brought} rows");
}

/// More rows than may be built are near the view: the ones in it are among those that are.
#[test]
fn the_rows_in_view_are_built_when_more_are_near_it_than_may_be() {
    fn view(overscan: &f32, _: &Cx) -> El<f32> {
        let rows = list(
            "l",
            5000,
            |i| format!("r{i}"),
            |_: &f32, _: &Cx, i| el().h(if i < 100 { 0.0 } else { 40.0 }),
        )
        .overscan(*overscan);
        col().child(col().key("sc").size(300.0, 400.0).scroll_y().child(rows))
    }
    for overscan in [240.0, 25_000.0] {
        let mut rt = Runtime::new(overscan, view, (400.0, 600.0), 1.0, false);
        rt.frame();
        for _ in 0..4 {
            rt.scroll_by("sc", 0.0, 30_000.0);
            rt.finish_rows();
            let tree = rt.tree();
            let rows = find(&tree, "l").unwrap()["children"].as_array().unwrap();
            let seen = rows.iter().any(|r| {
                let y = r["bounds"]["y"].as_f64().unwrap();
                r["placeholder"] != true && (0.0..400.0).contains(&y)
            });
            assert!(seen, "overscan {overscan}: no row in view");
        }
    }
}
