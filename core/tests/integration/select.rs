//! Selecting and copying text outside fields, with no window: what a person drags over is what
//! lands on the clipboard, across paragraphs and across the rows of a long list, rows that are not
//! built included.

use weft_core::motion::Motion;
use weft_core::{
    Act, Align, CopySep, Cx, El, KeyEvent, Mods, Runtime, col, el, list, row, text, text_field,
};
use weft_gfx::{Cmd, Paint};

struct Ui {
    count: usize,
}

const SHORT: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
    cmd: false,
};
const SHIFT: Mods = Mods {
    shift: true,
    ..SHORT
};
const CMD: Mods = Mods { cmd: true, ..SHORT };

/// How many rectangles of the selection colour the frame has: a line of selected text is one.
fn highlights(rt: &mut Runtime<Ui>) -> usize {
    let color = rt.theme().colors.selection;
    rt.frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Rect { paint: Paint::Solid(p), .. } if *p == color))
        .count()
}

fn chord(rt: &mut Runtime<Ui>, key: &str, mods: Mods) -> bool {
    rt.key_down(&KeyEvent {
        key: key.to_string(),
        mods,
        repeat: false,
    })
}

// ---- A page of paragraphs ----

const P1: &str = "First paragraph of the page";
const P2: &str = "Second paragraph here";
const P3: &str = "A third one at the end";

fn page(_: &Ui, _: &Cx) -> El<Ui> {
    col()
        .key("doc")
        .w(360.0)
        .pad(20.0)
        .gap(12.0)
        .align(Align::Start)
        .selectable()
        .child(text("A heading outside the scroller").key("out"))
        .child(
            col()
                .key("sc")
                .w(320.0)
                .h(200.0)
                .gap(12.0)
                .align(Align::Start)
                .scroll_y()
                .focusable()
                .child(text(P1).key("p1"))
                .child(text(P2).key("p2"))
                .child(text("Not for copying").key("skip").unselectable())
                .child(text(P3).key("p3")),
        )
}

fn runtime(view: fn(&Ui, &Cx) -> El<Ui>) -> Runtime<Ui> {
    Runtime::new(Ui { count: 0 }, view, (400.0, 600.0), 1.0, false)
}

/// The middle of the text with this key, vertically, and `at` of its width along.
fn spot<S: 'static>(rt: &mut Runtime<S>, key: &str, at: f32) -> (f32, f32) {
    let r = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("{key} is not built"));
    let x = if at >= 1.0 {
        r.right() - 0.5
    } else {
        r.x + r.w * at
    };
    (x, r.y + r.h / 2.0)
}

fn drag(rt: &mut Runtime<Ui>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_down(from.0, from.1);
    rt.pointer_move(to.0, to.1);
    rt.pointer_up(to.0, to.1);
}

#[test]
fn a_drag_across_two_paragraphs_selects_the_end_of_one_and_the_start_of_the_next() {
    let mut rt = runtime(page);
    let (from, to) = (spot(&mut rt, "p1", 0.5), spot(&mut rt, "p2", 0.5));
    drag(&mut rt, from, to);
    let got = rt.selected_text().expect("something is selected");
    let (a, b) = got
        .split_once("\n\n")
        .expect("a blank line between paragraphs");
    assert!(
        !a.is_empty() && a.len() < P1.len() && P1.ends_with(a),
        "{got:?}"
    );
    assert!(
        !b.is_empty() && b.len() < P2.len() && P2.starts_with(b),
        "{got:?}"
    );
    assert_eq!(highlights(&mut rt), 2, "a highlight on each paragraph");
    assert!(rt.copy_selection());
    assert_eq!(rt.clipboard().as_deref(), Some(got.as_str()));
    let tree = rt.tree();
    assert_eq!(
        tree["selection"]["anchor"]["offset"]
            .as_u64()
            .map(|o| o > 0),
        Some(true)
    );
    assert!(
        tree["selection"]["focus"]["path"]
            .as_str()
            .unwrap()
            .contains("p2")
    );
}

#[test]
fn a_drag_from_before_one_paragraph_to_past_the_next_takes_both_whole() {
    let mut rt = runtime(page);
    let (x, y) = spot(&mut rt, "p1", 0.0);
    let to = spot(&mut rt, "p2", 1.0);
    drag(&mut rt, (x + 0.5, y), to);
    assert_eq!(rt.selected_text().unwrap(), format!("{P1}\n\n{P2}"));
}

#[test]
fn text_marked_unselectable_is_skipped_and_a_drag_upwards_copies_in_document_order() {
    let mut rt = runtime(page);
    let from = spot(&mut rt, "p3", 1.0);
    let to = spot(&mut rt, "p2", 0.0);
    drag(&mut rt, from, (to.0 + 0.5, to.1));
    assert_eq!(rt.selected_text().unwrap(), format!("{P2}\n\n{P3}"));
}

#[test]
fn a_press_on_text_that_is_not_selectable_selects_nothing() {
    let mut rt = runtime(page);
    let (x, y) = spot(&mut rt, "skip", 0.5);
    drag(&mut rt, (x, y), (x + 5.0, y));
    assert_eq!(rt.selected_text(), None);
    assert!(!rt.copy_selection());
    assert!(rt.tree().get("selection").is_none());
}

#[test]
fn a_double_click_selects_a_word_and_a_triple_click_the_paragraph() {
    let mut rt = runtime(page);
    let (x, y) = spot(&mut rt, "p2", 0.0);
    // "Second paragraph here": the word under a point a little way in is "Second".
    rt.press_at_with(x + 6.0, y, 2, SHORT);
    assert_eq!(rt.selected_text().as_deref(), Some("Second"));
    rt.press_at_with(x + 6.0, y, 3, SHORT);
    assert_eq!(rt.selected_text().as_deref(), Some(P2));
}

#[test]
fn shift_click_grows_the_selection_from_where_it_began_and_a_press_elsewhere_clears_it() {
    let mut rt = runtime(page);
    let (x, y) = spot(&mut rt, "p1", 0.0);
    rt.press_at(x + 0.5, y);
    let to = spot(&mut rt, "p2", 1.0);
    rt.press_at_with(to.0, to.1, 1, SHIFT);
    assert_eq!(rt.selected_text().unwrap(), format!("{P1}\n\n{P2}"));
    // Shift again, back inside the first: the anchor stays at the start of the first.
    let mid = spot(&mut rt, "p1", 0.5);
    rt.press_at_with(mid.0, mid.1, 1, SHIFT);
    let got = rt.selected_text().unwrap();
    assert!(
        !got.is_empty() && P1.starts_with(&got) && got.len() < P1.len(),
        "{got:?}"
    );
    // A press where there is no text takes it away.
    rt.press_at(390.0, 590.0);
    assert_eq!(rt.selected_text(), None);
    assert!(rt.tree().get("selection").is_none());
    assert_eq!(highlights(&mut rt), 0, "and the highlight goes");
}

#[test]
fn cmd_a_selects_what_is_in_the_scroller_that_has_the_focus_and_cmd_c_copies_it() {
    let mut rt = runtime(page);
    // A press in the scroller's text gives the scroller the focus.
    let (x, y) = spot(&mut rt, "p1", 0.2);
    rt.press_at(x, y);
    assert!(chord(&mut rt, "a", CMD));
    assert_eq!(
        rt.selected_text().unwrap(),
        format!("{P1}\n\n{P2}\n\n{P3}"),
        "not the heading outside, not the text that is marked unselectable"
    );
    assert!(chord(&mut rt, "c", CMD));
    assert_eq!(rt.clipboard().unwrap(), format!("{P1}\n\n{P2}\n\n{P3}"));
}

#[test]
fn cmd_a_with_the_focus_elsewhere_selects_the_whole_window() {
    let mut rt = runtime(page);
    let (x, y) = spot(&mut rt, "out", 0.2);
    rt.press_at(x, y);
    assert!(chord(&mut rt, "a", CMD));
    assert_eq!(
        rt.selected_text().unwrap(),
        format!("A heading outside the scroller\n\n{P1}\n\n{P2}\n\n{P3}")
    );
}

// ---- With a field ----

fn with_field(_: &Ui, _: &Cx) -> El<Ui> {
    col()
        .w(360.0)
        .pad(20.0)
        .gap(12.0)
        .align(Align::Start)
        .selectable()
        .child(text(P1).key("p1"))
        .child(text_field("f").key("f").w(200.0).value("text in the field"))
}

#[test]
fn cmd_c_in_a_focused_field_copies_the_fields_selection_not_the_pages() {
    let mut rt = runtime(with_field);
    let (from, to) = (spot(&mut rt, "p1", 0.1), spot(&mut rt, "p1", 0.9));
    drag(&mut rt, from, to);
    assert!(rt.selected_text().is_some());
    assert!(rt.focus("f"));
    assert!(chord(&mut rt, "a", CMD));
    assert!(chord(&mut rt, "c", CMD));
    assert_eq!(rt.clipboard().as_deref(), Some("text in the field"));
}

#[test]
fn a_press_in_a_field_takes_the_selection_of_the_page_away() {
    let mut rt = runtime(with_field);
    let (from, to) = (spot(&mut rt, "p1", 0.1), spot(&mut rt, "p1", 0.9));
    drag(&mut rt, from, to);
    let (x, y) = spot(&mut rt, "f", 0.5);
    rt.press_at(x, y);
    assert_eq!(rt.selected_text(), None);
}

// ---- A long list ----

/// What row `i` says: in the row, and in `row_text` for a row that is not built.
fn row_says(i: usize) -> String {
    format!("Row number {i} says something")
}

fn rows(s: &Ui, _: &Cx) -> El<Ui> {
    col().w(380.0).h(400.0).pad(10.0).selectable().child(
        col()
            .key("sc")
            .w(360.0)
            .h(380.0)
            .scroll_y()
            .align(Align::Start)
            .child(
                list(
                    "l",
                    s.count,
                    |i| format!("r{i}"),
                    |_: &Ui, _: &Cx, i| {
                        row()
                            .h(30.0)
                            .copy_after(CopySep::Line)
                            .child(text(row_says(i)).key(format!("t{i}")))
                    },
                )
                .row_text(|_: &Ui, i| row_says(i)),
            ),
    )
}

fn long() -> Runtime<Ui> {
    Runtime::new(Ui { count: 5000 }, rows, (400.0, 400.0), 1.0, false)
}

fn lines(from: usize, to: usize) -> String {
    (from..=to).map(row_says).collect::<Vec<_>>().join("\n")
}

fn to_row(rt: &mut Runtime<Ui>, i: usize) {
    rt.scroll_by("sc", 0.0, (i as f32) * 30.0 - 120.0);
    rt.frame();
    assert!(rt.rect_of(&format!("t{i}")).is_some(), "row {i} is built");
}

#[test]
fn a_selection_from_row_ten_to_row_three_thousand_copies_the_rows_between_that_are_not_built() {
    let mut rt = long();
    let (x, y) = spot(&mut rt, "t10", 0.0);
    rt.press_at(x + 0.5, y);
    to_row(&mut rt, 3000);
    assert!(
        rt.rect_of("t100").is_none(),
        "the rows between are not built"
    );
    let end = spot(&mut rt, "t3000", 1.0);
    rt.press_at_with(end.0, end.1, 1, SHIFT);
    assert_eq!(rt.selected_text().unwrap(), lines(10, 3000));
    assert!(chord(&mut rt, "c", CMD));
    assert_eq!(rt.clipboard().unwrap(), lines(10, 3000));
}

#[test]
fn a_selection_that_ends_part_way_into_a_row_that_is_not_built_copies_only_that_part() {
    let mut rt = long();
    let (x, y) = spot(&mut rt, "t10", 0.0);
    rt.press_at(x + 0.5, y);
    to_row(&mut rt, 3000);
    let mid = spot(&mut rt, "t3000", 0.5);
    rt.press_at_with(mid.0, mid.1, 1, SHIFT);
    // Go away from the row, then ask.
    rt.scroll_by("sc", 0.0, -90_000.0);
    rt.frame();
    assert!(rt.rect_of("t3000").is_none());
    let got = rt.selected_text().unwrap();
    let last = got.rsplit('\n').next().unwrap();
    let full = row_says(3000);
    assert!(
        !last.is_empty() && last.len() < full.len() && full.starts_with(last),
        "{last:?}"
    );
    assert!(got.starts_with(&lines(10, 11)), "{}", &got[..80]);
}

#[test]
fn a_selection_survives_its_rows_scrolling_out_and_back() {
    let mut rt = long();
    let (from, to) = (spot(&mut rt, "t3", 0.0), spot(&mut rt, "t6", 1.0));
    drag(&mut rt, (from.0 + 0.5, from.1), to);
    let before = rt.selected_text().unwrap();
    assert_eq!(before, lines(3, 6));
    assert_eq!(highlights(&mut rt), 4);
    rt.scroll_by("sc", 0.0, 60_000.0);
    rt.frame();
    assert!(rt.rect_of("t3").is_none(), "the rows left");
    assert_eq!(
        rt.selected_text().unwrap(),
        before,
        "still selected, though not built"
    );
    assert!(rt.tree().get("selection").is_some());
    assert_eq!(highlights(&mut rt), 0, "nothing built is selected");
    rt.scroll_by("sc", 0.0, -60_000.0);
    rt.frame();
    assert!(rt.rect_of("t3").is_some(), "the rows are back");
    assert_eq!(highlights(&mut rt), 4, "and so is the highlight");
    assert_eq!(rt.selected_text().unwrap(), before);
}

#[test]
fn a_selection_whose_rows_come_back_as_placeholders_is_all_there_and_is_marked_once_they_are_built()
{
    let mut rt = long();
    rt.set_row_budget(2);
    rt.finish_rows();
    let (from, to) = (spot(&mut rt, "t3", 0.0), spot(&mut rt, "t6", 1.0));
    drag(&mut rt, (from.0 + 0.5, from.1), to);
    let before = rt.selected_text().unwrap();
    assert_eq!(before, lines(3, 6));
    rt.scroll_by("sc", 0.0, 60_000.0);
    rt.finish_rows();
    rt.scroll_by("sc", 0.0, -60_000.0);
    rt.frame();
    // One frame of a budget of two texts builds a few of the rows: the others are placeholders.
    assert!(
        (3..=6).any(|i| rt.rect_of(&format!("t{i}")).is_none()),
        "some of the selected rows wait"
    );
    assert_eq!(
        rt.selected_text().unwrap(),
        before,
        "a placeholder is a row that is not built: its words come from the list"
    );
    rt.finish_rows();
    assert_eq!(highlights(&mut rt), 4, "built, they are marked");
    assert_eq!(rt.selected_text().unwrap(), before);
}

#[test]
fn a_selection_that_reaches_rows_that_are_not_built_and_have_no_row_text_copies_what_is_built() {
    fn bare(s: &Ui, _: &Cx) -> El<Ui> {
        col().w(380.0).h(400.0).selectable().child(
            col().key("sc").w(360.0).h(380.0).scroll_y().child(list(
                "l",
                s.count,
                |i| format!("r{i}"),
                |_: &Ui, _: &Cx, i| {
                    row()
                        .h(30.0)
                        .copy_after(CopySep::Line)
                        .child(text(row_says(i)).key(format!("t{i}")))
                },
            )),
        )
    }
    let mut rt = Runtime::new(Ui { count: 5000 }, bare, (400.0, 400.0), 1.0, false);
    let (x, y) = spot(&mut rt, "t2", 0.0);
    rt.press_at(x + 0.5, y);
    to_row(&mut rt, 3000);
    let end = spot(&mut rt, "t3000", 1.0);
    rt.press_at_with(end.0, end.1, 1, SHIFT);
    let got = rt.selected_text().unwrap();
    assert!(got.contains(&row_says(3000)));
    assert!(
        !got.contains(&row_says(1500)),
        "a row that is not built cannot be copied"
    );
    assert!(got.lines().count() < 100);
}

#[test]
fn cmd_a_in_a_long_list_selects_the_first_row_to_the_last_even_though_they_are_not_built() {
    let mut rt = long();
    let (x, y) = spot(&mut rt, "t3", 0.3);
    rt.press_at(x, y);
    to_row(&mut rt, 2500);
    assert!(chord(&mut rt, "a", CMD));
    assert_eq!(rt.selected_text().unwrap(), lines(0, 4999));
}

/// The words of a list may be there for `find` alone: its rows show them and are not selectable.
#[test]
fn cmd_a_leaves_a_list_that_is_not_selectable_alone_though_it_has_row_text() {
    fn plain(s: &Ui, _: &Cx) -> El<Ui> {
        col().key("sc").w(360.0).h(380.0).scroll_y().child(
            list(
                "l",
                s.count,
                |i| format!("r{i}"),
                |_: &Ui, _: &Cx, i| row().h(30.0).child(text(row_says(i))),
            )
            .row_text(|_: &Ui, i| row_says(i)),
        )
    }
    let mut rt = Runtime::new(Ui { count: 5000 }, plain, (400.0, 400.0), 1.0, false);
    assert!(!rt.select_all_content());
    assert_eq!(rt.selected_text(), None);
}

#[test]
fn dragging_below_the_scroller_scrolls_it_on_the_clock_and_extends_the_selection() {
    let mut rt = long();
    let (x, y) = spot(&mut rt, "t2", 0.0);
    rt.pointer_down(x + 0.5, y);
    // The pointer is below the view: it is not moving, and the view goes on.
    rt.pointer_move(x + 40.0, 399.0);
    let start = rt.scroll_offset("sc").unwrap().1;
    assert!(rt.is_animating(), "a selection at the edge scrolls");
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
    }
    let end = rt.scroll_offset("sc").unwrap().1;
    assert!(end > start + 200.0, "scrolled {start} to {end}");
    rt.pointer_up(x + 40.0, 399.0);
    for _ in 0..30 {
        rt.advance(1.0 / 60.0);
    }
    assert_eq!(
        rt.scroll_offset("sc").unwrap().1,
        end,
        "it stops with the button"
    );
    let got = rt.selected_text().unwrap();
    assert!(got.lines().count() > 10, "{} lines", got.lines().count());
    assert!(got.starts_with(&row_says(2)));
}

#[test]
fn a_button_held_still_near_the_edge_of_a_view_neither_scrolls_it_nor_selects() {
    let mut rt = long();
    to_row(&mut rt, 100);
    let view = rt.rect_of("sc").unwrap();
    let start = rt.scroll_offset("sc").unwrap();
    rt.pointer_down(view.x + 40.0, view.y + 5.0);
    for _ in 0..12 {
        rt.advance(1.0 / 60.0);
    }
    assert_eq!(rt.scroll_offset("sc").unwrap(), start);
    assert!(rt.selected_text().is_none_or(|t| t.is_empty()));
}

// ---- Rows that come in front ----

struct Feed {
    count: usize,
    /// The id of row 0: rows added in front make it smaller.
    origin: i64,
}

fn said_id(id: i64) -> String {
    format!("Message {id} says something")
}

fn feed(s: &Feed, _: &Cx) -> El<Feed> {
    let origin = s.origin;
    col()
        .w(380.0)
        .h(400.0)
        .selectable()
        .child(
            weft_core::el()
                .key("prepend")
                .size(10.0, 10.0)
                .on_press(|s: &mut Feed| {
                    s.count += 50;
                    s.origin -= 50;
                }),
        )
        .child(
            col().key("sc").w(360.0).h(360.0).scroll_y().child(
                list(
                    "l",
                    s.count,
                    move |i| format!("m{}", i as i64 + origin),
                    move |_: &Feed, _: &Cx, i| {
                        let id = i as i64 + origin;
                        row()
                            .h(30.0)
                            .copy_after(CopySep::Line)
                            .child(text(said_id(id)).key(format!("t{id}")))
                    },
                )
                .row_text(move |_: &Feed, i| said_id(i as i64 + origin)),
            ),
        )
}

#[test]
fn a_selection_stays_on_the_same_rows_when_rows_are_added_in_front_of_them() {
    let mut rt = Runtime::new(
        Feed {
            count: 5000,
            origin: 0,
        },
        feed,
        (400.0, 400.0),
        1.0,
        false,
    );
    let r = |rt: &mut Runtime<Feed>, id: i64, at: f32| {
        let r = rt.rect_of(&format!("t{id}")).expect("built");
        (
            if at >= 1.0 {
                r.right() - 0.5
            } else {
                r.x + 0.5
            },
            r.y + r.h / 2.0,
        )
    };
    let (from, to) = (r(&mut rt, 3, 0.0), r(&mut rt, 5, 1.0));
    rt.pointer_down(from.0, from.1);
    rt.pointer_move(to.0, to.1);
    rt.pointer_up(to.0, to.1);
    let want = format!("{}\n{}\n{}", said_id(3), said_id(4), said_id(5));
    assert_eq!(rt.selected_text().as_deref(), Some(want.as_str()));
    // Rows come in front while the selected rows are out of view, then they are built again.
    rt.scroll_by("sc", 0.0, 90_000.0);
    rt.frame();
    assert!(rt.rect_of("t3").is_none());
    assert!(rt.press_key("prepend"));
    assert_eq!(
        rt.selected_text().as_deref(),
        Some(want.as_str()),
        "the same rows"
    );
    rt.scroll_by("sc", 0.0, -1_000_000.0);
    rt.frame();
    assert_eq!(rt.selected_text().as_deref(), Some(want.as_str()));
    // Row 3 has the place 53 now.
    rt.scroll_by("sc", 0.0, 53.0 * 30.0 - 60.0);
    rt.frame();
    assert!(rt.rect_of("t3").is_some());
    assert_eq!(rt.selected_text().as_deref(), Some(want.as_str()));
}

#[test]
fn copy_selection_strips_object_placeholder_from_plain_text_and_html() {
    use weft_core::{Picture, inline_box, inline_image, rich, span};

    struct InlineUi {
        pic: Picture,
    }
    fn v(s: &InlineUi, _: &Cx) -> El<InlineUi> {
        col().w(360.0).pad(10.0).selectable().child(
            rich([
                span("See "),
                inline_box(16.0, 12.0),
                inline_image(&s.pic, 14.0, 14.0),
                span("docs"),
            ])
            .key("p"),
        )
    }

    let mut rt = Runtime::new(
        InlineUi {
            pic: Picture::from_bytes(vec![0u8; 4]),
        },
        v,
        (400.0, 200.0),
        1.0,
        false,
    );
    assert!(rt.select_all_content());
    assert_eq!(rt.selected_text().as_deref(), Some("See docs"));
    assert!(rt.copy_selection());
    let item = rt.clipboard_item();
    assert_eq!(item.text.as_deref(), Some("See docs"));
    let html = item.html.expect("html copied");
    assert!(!html.contains('\u{FFFC}'), "{html:?}");
    assert!(html.contains("<p>See docs</p>"), "{html:?}");

    // A paragraph with only an inline box copies nothing.
    struct OnlyBox;
    fn v_only(_: &OnlyBox, _: &Cx) -> El<OnlyBox> {
        col()
            .w(360.0)
            .pad(10.0)
            .selectable()
            .child(rich([inline_box(16.0, 12.0)]).key("p"))
    }
    let mut rt_only = Runtime::new(OnlyBox, v_only, (400.0, 200.0), 1.0, false);
    assert!(rt_only.select_all_content());
    assert_eq!(rt_only.selected_text().as_deref(), Some(""));
    assert!(!rt_only.copy_selection());
}

#[test]
fn copy_selection_markdown_aligns_past_favicon_object_placeholder() {
    use std::rc::Rc;
    use weft_core::{Picture, inline_image, rich, span};

    struct MdUi {
        pic: Picture,
    }
    fn v(s: &MdUi, _: &Cx) -> El<MdUi> {
        let src_fav = Rc::<str>::from("See [docs](https://x.test) now");
        let src_plain = Rc::<str>::from("Plain **bold** tail");
        col()
            .w(400.0)
            .pad(10.0)
            .gap(12.0)
            .selectable()
            .child(
                rich([
                    span("See "),
                    inline_image(&s.pic, 14.0, 14.0).link("https://x.test"),
                    span("\u{2009}"),
                    span("docs").link("https://x.test"),
                    span(" now"),
                ])
                .key("fav")
                .markdown_source(Rc::clone(&src_fav), |s| format!("<p>{s}</p>")),
            )
            .child(
                rich([span("Plain "), span("bold").weight(700), span(" tail")])
                    .key("plain")
                    .markdown_source(Rc::clone(&src_plain), |s| format!("<p>{s}</p>")),
            )
    }

    let mut rt = Runtime::new(
        MdUi {
            pic: Picture::from_bytes(vec![0u8; 4]),
        },
        v,
        (420.0, 200.0),
        1.0,
        false,
    );
    let fav = rt.rect_of("fav").expect("fav built");
    let mut selected_now = false;
    for step in 0..80 {
        let x = fav.x + step as f32 * 2.0;
        if x >= fav.right() {
            break;
        }
        rt.press_at_with(x, fav.y + fav.h / 2.0, 2, SHORT);
        if rt.selected_text().as_deref() == Some("now") {
            selected_now = true;
            break;
        }
    }
    assert!(selected_now, "could double-click 'now'");
    assert!(rt.copy_selection_markdown());
    assert_eq!(rt.clipboard().as_deref(), Some("now"));

    let mut selected_docs = false;
    for step in 0..80 {
        let x = fav.x + step as f32 * 2.0;
        if x >= fav.right() {
            break;
        }
        rt.press_at_with(x, fav.y + fav.h / 2.0, 2, SHORT);
        if rt.selected_text().as_deref() == Some("docs") {
            selected_docs = true;
            break;
        }
    }
    assert!(selected_docs, "could double-click 'docs'");
    assert!(rt.copy_selection_markdown());
    assert_eq!(rt.clipboard().as_deref(), Some("docs"));

    // Normal blocks without OBJECT remain identical.
    let plain = rt.rect_of("plain").expect("plain built");
    let mut selected_tail = false;
    for step in 0..80 {
        let x = plain.x + step as f32 * 2.0;
        if x >= plain.right() {
            break;
        }
        rt.press_at_with(x, plain.y + plain.h / 2.0, 2, SHORT);
        if rt.selected_text().as_deref() == Some("tail") {
            selected_tail = true;
            break;
        }
    }
    assert!(selected_tail, "could double-click 'tail'");
    assert!(rt.copy_selection_markdown());
    assert_eq!(rt.clipboard().as_deref(), Some("tail"));
}

#[test]
fn selecting_ascii_crlf_text_preserves_whole_crlf_sequence() {
    fn crlf_view(_: &Ui, _: &Cx) -> El<Ui> {
        col()
            .w(200.0)
            .pad(10.0)
            .selectable()
            .child(text("a\r\nb").key("crlf"))
    }

    let mut rt = runtime(crlf_view);
    let r = rt.rect_of("crlf").expect("crlf is built");
    // Drag from the first line ("a") to the end of the second line ("b").
    drag(
        &mut rt,
        (r.x + 0.5, r.y + 4.0),
        (r.right() - 0.5, r.bottom() - 4.0),
    );
    assert_eq!(rt.selected_text().as_deref(), Some("a\r\nb"));

    // Selecting only "b" on the second line must anchor at grapheme offset 2 ("a" + "\r\n"),
    // not byte offset 3.
    drag(
        &mut rt,
        (r.x + 0.5, r.bottom() - 4.0),
        (r.right() - 0.5, r.bottom() - 4.0),
    );
    assert_eq!(rt.selected_text().as_deref(), Some("b"));
    assert_eq!(rt.tree()["selection"]["anchor"]["offset"].as_u64(), Some(2));
}

// ---- A drag in a view that sticks to its end ----

/// A log that sticks to its end: lines of 20 px, one of which may be taller, and something under
/// them that grows by itself.
struct Log {
    /// What each line says, by its number (`row_says`), which is its key too.
    lines: Vec<usize>,
    /// The line that is taller, and by how much.
    tall: (usize, f32),
    tail: f32,
    /// The lines are the rows of a list, or the view's own children.
    rows: bool,
}

impl Log {
    /// `n` more lines at the end, numbered on from the last.
    fn add(&mut self, n: usize) {
        let next = self.lines.last().map_or(0, |i| i + 1);
        self.lines.extend(next..next + n);
    }
}

fn log(s: &Log, _: &Cx) -> El<Log> {
    fn line(s: &Log, i: usize) -> El<Log> {
        let extra = if s.tall.0 == i { s.tall.1 } else { 0.0 };
        row()
            .key(format!("r{i}"))
            .h(20.0 + extra)
            .copy_after(CopySep::Line)
            .child(text(row_says(i)).key(format!("t{i}")))
    }
    let view = col()
        .key("log")
        .size(300.0, 200.0)
        .align(Align::Start)
        .stick_to_end();
    let view = if s.rows {
        let keys = s.lines.clone();
        let rows = list(
            "lines",
            s.lines.len(),
            move |i| format!("r{}", keys[i]),
            |s: &Log, _: &Cx, i| line(s, s.lines[i]),
        );
        view.child(rows.row_text(|s: &Log, i| row_says(s.lines[i])))
    } else {
        view.children(s.lines.iter().map(|&i| line(s, i)))
    };
    col()
        .pad(50.0)
        .selectable()
        .child(view.child(el().key("tail").w(10.0).h(s.tail)))
}

/// The log at its end with 30 lines: 20 to 29 are in view, each at a whole number of lines.
fn a_log(rows: bool) -> Runtime<Log> {
    let state = Log {
        lines: (0..30).collect(),
        tall: (0, 0.0),
        tail: 0.0,
        rows,
    };
    let mut rt = Runtime::new(state, log, (400.0, 300.0), 1.0, false);
    rt.finish_rows();
    assert!(rt.scroll_state("log").unwrap().at_end);
    assert_eq!(rt.rect_of("r20").unwrap().y, 50.0);
    rt
}

/// Presses at the start of line `from` and moves, with the button down, to the end of `to`.
fn drag_lines(rt: &mut Runtime<Log>, from: usize, to: usize) {
    let at = |rt: &mut Runtime<Log>, i: usize| rt.rect_of(&format!("t{i}")).expect("in view");
    let (a, b) = (at(rt, from), at(rt, to));
    rt.pointer_down(a.x + 0.5, a.y + 5.0);
    rt.pointer_move(b.right() - 0.5, b.y + 5.0);
    assert_eq!(rt.selected_text(), Some(lines(from, to)));
}

fn log_y(rt: &mut Runtime<Log>) -> f32 {
    rt.scroll_offset("log").unwrap().1
}

fn run<S: 'static>(rt: &mut Runtime<S>, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
}

#[test]
fn lines_added_under_a_drag_leave_the_text_under_the_pointer() {
    for rows in [false, true] {
        let mut rt = a_log(rows);
        drag_lines(&mut rt, 23, 24);
        let was = rt.rect_of("t24");
        rt.update(|s, _| s.add(20));
        run(&mut rt, 0.5);
        assert_eq!(rt.rect_of("t24"), was, "rows: {rows}");
        assert!(!rt.scroll_state("log").unwrap().at_end);
        assert_eq!(rt.selected_text(), Some(lines(23, 24)));

        // Let go of, it stays there; its end takes hold of it again when it is asked for.
        rt.pointer_up(200.0, 145.0);
        rt.update(|s, _| s.add(1));
        assert_eq!(rt.rect_of("t24"), was);
        assert!(rt.scroll_to_end("log"));
        rt.update(|s, _| s.add(5));
        assert!(rt.scroll_state("log").unwrap().at_end);
        assert_eq!(rt.selected_text(), Some(lines(23, 24)));
    }
}

/// The end of a view was asked for before text in it is dragged, or while it is, and the rows of
/// another view, or of its own, come faster than they are built.
#[test]
fn a_view_that_got_to_its_end_holds_what_is_dragged_while_rows_wait_to_be_built() {
    fn view(rows: &[usize; 2], _: &Cx) -> El<[usize; 2]> {
        let log = |n: usize| {
            let rows = list(
                format!("lines{n}"),
                rows[n],
                move |i| format!("{n}r{i}"),
                move |_: &[usize; 2], _: &Cx, i| {
                    let says = text(row_says(i)).key(format!("{n}t{i}"));
                    row().h(20.0).child(says)
                },
            );
            let log = col().key(format!("log{n}")).size(300.0, 200.0);
            let rows = rows.row_text(|_, i| row_says(i));
            log.align(Align::Start).stick_to_end().child(rows)
        };
        col().selectable().child(log(0)).child(log(1))
    }
    for (more, asked_under_the_drag) in [([1, 40], false), ([1, 40], true), ([3, 0], false)] {
        let mut rt = Runtime::new([60, 60], view, (400.0, 400.0), 1.0, false);
        rt.finish_rows();
        rt.set_row_budget(1);
        let step = |rt: &mut Runtime<[usize; 2]>, more: [usize; 2]| {
            rt.update(|rows, _| {
                rows[0] += more[0];
                rows[1] += more[1];
            });
            rt.advance(1.0 / 60.0);
            rt.frame();
        };
        let drag = |rt: &mut Runtime<[usize; 2]>| {
            let seen = |rt: &mut Runtime<_>, i| {
                let r = rt.rect_of(&format!("0t{i}"));
                r.is_some_and(|r| r.y > 60.0 && r.y < 140.0)
            };
            let row = (0..rt.state()[0]).find(|&i| seen(rt, i)).unwrap();
            let key = format!("0t{row}");
            let (x, y) = spot(rt, &key, 0.2);
            rt.pointer_down(x, y);
            rt.pointer_move(x + 40.0, y);
            key
        };
        // Rows wait to be built before the end is asked for, and all the time after.
        let before = if asked_under_the_drag {
            [0, more[1]]
        } else {
            more
        };
        (0..5).for_each(|_| step(&mut rt, before));
        let early = asked_under_the_drag.then(|| drag(&mut rt));
        rt.scroll_to_end("log0");
        (0..20).for_each(|_| step(&mut rt, before));
        let key = early.unwrap_or_else(|| drag(&mut rt));
        let was = rt.rect_of(&key);
        assert!(was.is_some());
        (0..30).for_each(|_| step(&mut rt, more));
        assert_eq!(rt.rect_of(&key), was, "{more:?} {asked_under_the_drag}");
    }
}

/// The rows that wait to be built are of a view inside the one whose end was asked for.
#[test]
fn a_view_that_got_to_its_end_does_not_wait_for_the_rows_of_one_inside_it() {
    fn view(rows: &[usize; 2], _: &Cx) -> El<[usize; 2]> {
        let lines = |n: usize| {
            list(
                format!("lines{n}"),
                rows[n],
                move |i| format!("{n}r{i}"),
                move |_: &[usize; 2], _: &Cx, i| {
                    let says = text(row_says(i)).key(format!("{n}t{i}"));
                    row().h(20.0).child(says)
                },
            )
            .row_text(|_, i| row_says(i))
        };
        let inner = col().key("inner").size(300.0, 100.0).shrink(0.0);
        let inner = inner.stick_to_end().child(lines(1));
        let outer = col().key("outer").size(300.0, 300.0).selectable();
        outer.stick_to_end().child(lines(0)).child(inner)
    }
    let mut rt = Runtime::new([60, 60], view, (400.0, 400.0), 1.0, false);
    rt.finish_rows();
    rt.set_row_budget(1);
    let step = |rt: &mut Runtime<[usize; 2]>, more: [usize; 2]| {
        rt.update(|rows, _| {
            rows[0] += more[0];
            rows[1] += more[1];
        });
        rt.advance(1.0 / 60.0);
        rt.frame();
    };
    (0..5).for_each(|_| step(&mut rt, [0, 40]));
    let (x, y) = spot(&mut rt, "0t55", 0.2);
    rt.pointer_down(x, y);
    rt.pointer_move(x + 40.0, y);
    rt.scroll_to_end("outer");
    (0..60).for_each(|_| step(&mut rt, [0, 40]));
    let was = rt.rect_of("0t55");
    assert!(was.is_some());
    (0..30).for_each(|_| step(&mut rt, [1, 40]));
    assert_eq!(rt.rect_of("0t55"), was);
}

/// The rows at the end are built over many frames, each a little taller than was guessed.
#[test]
fn a_view_asked_for_its_end_under_a_drag_gets_there_however_few_rows_a_frame_builds() {
    fn view(rows: &usize, _: &Cx) -> El<usize> {
        let rows = list(
            "lines",
            *rows,
            |i| format!("r{i}"),
            |_: &usize, _: &Cx, i| {
                let says = text(row_says(i)).key(format!("t{i}"));
                row().h(20.0 + (i * 7 % 5 * 13) as f32).child(says)
            },
        );
        let log = col().key("log").size(300.0, 200.0).align(Align::Start);
        let log = log.stick_to_end().child(rows.row_text(|_, i| row_says(i)));
        col().pad(50.0).selectable().child(log)
    }
    for budget in [1, 2, 5, 200] {
        for asked_by_the_app in [false, true] {
            let mut rt = Runtime::new(300, view, (400.0, 300.0), 1.0, false);
            rt.finish_rows();
            rt.set_row_budget(budget);
            let key = (0..300)
                .map(|i| format!("t{i}"))
                .find(|k| rt.rect_of(k).is_some_and(|r| r.y > 80.0))
                .unwrap();
            let (x, y) = spot(&mut rt, &key, 0.2);
            rt.pointer_down(x, y);
            rt.pointer_move(x + 40.0, y);
            rt.update(|rows, _| *rows += 200);
            run(&mut rt, 0.1);
            assert!(!rt.scroll_state("log").unwrap().at_end);
            if asked_by_the_app {
                rt.update(|_, a| a.scroll_to_end("log"));
            } else {
                rt.scroll_to_end("log");
            }
            run(&mut rt, 2.0);
            let end = rt.rect_of("r499").map(|r| r.bottom());
            assert_eq!(end, Some(250.0), "{budget} {asked_by_the_app}");

            // Once there, what comes in under the drag leaves it where it is again.
            let was = rt.rect_of("t499");
            rt.update(|rows, _| *rows += 20);
            run(&mut rt, 0.5);
            assert_eq!(rt.rect_of("t499"), was, "{budget} {asked_by_the_app}");
        }
    }
}

#[test]
fn lines_added_under_a_pointer_at_rest_near_the_end_do_not_scroll_to_it() {
    for rows in [false, true] {
        let mut rt = a_log(rows);
        drag_lines(&mut rt, 28, 29);
        let (x, _) = spot(&mut rt, "t29", 1.0);
        rt.pointer_move(x, 240.0);
        let y = log_y(&mut rt);
        rt.update(|s, _| s.add(20));
        run(&mut rt, 1.0);
        assert_eq!(log_y(&mut rt), y, "rows: {rows}");
        assert_eq!(rt.selected_text(), Some(lines(28, 29)));
        // Moved, it is there to scroll, as it is at the edge of any view.
        rt.pointer_move(x, 241.0);
        run(&mut rt, 0.2);
        assert!(log_y(&mut rt) > y + 20.0, "rows: {rows}");
    }
}

#[test]
fn a_drag_past_the_bottom_goes_on_through_the_lines_that_are_added() {
    let mut rt = a_log(true);
    drag_lines(&mut rt, 23, 24);
    rt.pointer_move(200.0, 290.0);
    rt.update(|s, _| s.add(20));
    run(&mut rt, 1.0);
    assert!(rt.scroll_state("log").unwrap().at_end);
    let got = rt.selected_text().unwrap();
    assert!(got.starts_with(&lines(23, 48)), "{got}");
}

#[test]
fn a_double_click_that_is_held_does_not_stop_a_view_from_following_its_end() {
    let mut rt = a_log(true);
    let (x, y) = spot(&mut rt, "t24", 0.0);
    rt.pointer_down_with(x + 6.0, y, 2, SHORT);
    // The hand is never quite still.
    rt.pointer_move(x + 7.0, y);
    assert_eq!(rt.selected_text().as_deref(), Some("Row"));
    rt.update(|s, _| s.add(20));
    assert!(rt.scroll_state("log").unwrap().at_end);
}

#[test]
fn a_line_above_that_grows_leaves_the_text_under_the_drag() {
    // Above what is in view; the first line in it; and one between that and the pointer.
    for tall in [18, 20, 22] {
        for rows in [false, true] {
            let mut rt = a_log(rows);
            drag_lines(&mut rt, 23, 24);
            let was = rt.rect_of("t24");
            // At its end, and once lines under the pointer made it let go.
            for (added, extra) in [(0, 35.0), (20, 35.0), (0, 80.0)] {
                rt.update(|s, _| {
                    s.add(added);
                    s.tall = (tall, extra);
                });
                run(&mut rt, 0.2);
                let now = rt.rect_of("t24");
                assert_eq!(now, was, "line {tall}, {extra} taller, rows: {rows}");
            }
        }
    }
}

#[test]
fn an_end_that_creeps_away_under_a_drag_does_not_pull_the_text_along() {
    let mut rt = a_log(true);
    drag_lines(&mut rt, 23, 24);
    let was = rt.rect_of("t24");
    for _ in 0..40 {
        rt.update(|s, _| s.tail += 0.3);
        run(&mut rt, 0.05);
        assert_eq!(rt.rect_of("t24"), was);
    }
    assert!(!rt.scroll_state("log").unwrap().at_end);
}

#[test]
fn a_window_that_loses_the_keys_ends_the_drag_and_keeps_what_it_selected() {
    let mut rt = a_log(true);
    drag_lines(&mut rt, 23, 24);
    rt.window_focus(false);
    rt.pointer_move(200.0, 290.0);
    run(&mut rt, 0.2);
    assert_eq!(rt.selected_text(), Some(lines(23, 24)));
    rt.update(|s, _| s.add(20));
    assert!(
        rt.scroll_state("log").unwrap().at_end,
        "with no drag it follows its end"
    );
}

#[test]
fn a_drag_that_scrolls_a_view_in_a_view_that_follows_its_end_moves_only_the_inner_one() {
    fn nested(s: &Log, _: &Cx) -> El<Log> {
        let inner = col()
            .key("inner")
            .size(280.0, 100.0)
            .align(Align::Start)
            .scroll_y()
            .children((0..20).map(|i| text(row_says(i)).key(format!("t{i}"))));
        col().selectable().child(
            col()
                .key("log")
                .size(300.0, 200.0)
                .stick_to_end()
                .child(el().h(300.0))
                .child(inner)
                .child(el().h(20.0 + s.tail)),
        )
    }
    let state = Log {
        lines: Vec::new(),
        tall: (0, 0.0),
        tail: 0.0,
        rows: false,
    };
    let mut rt = Runtime::new(state, nested, (400.0, 300.0), 1.0, false);
    let was = rt.rect_of("inner").unwrap();
    let from = rt.rect_of("t1").unwrap();
    rt.pointer_down(from.x + 0.5, from.y + 5.0);
    rt.pointer_move(from.right(), was.bottom() - 5.0);
    run(&mut rt, 0.2);
    assert!(rt.scroll_offset("inner").unwrap().1 > 20.0);
    assert_eq!(rt.rect_of("inner"), Some(was));
    rt.update(|s, _| s.tail += 100.0);
    run(&mut rt, 0.2);
    assert_eq!(rt.rect_of("inner"), Some(was));
}

/// The rows of a list come and go in front of the ones built, or among those built.
#[test]
fn rows_that_come_and_go_above_leave_the_text_under_the_drag() {
    type Change = fn(&mut Log);
    let changes: [(&str, Change); 10] = [
        ("one more far above", |s| s.lines.insert(5, 1000)),
        ("one more just above the view", |s| {
            let i = s.lines.iter().position(|&i| i == 70).unwrap();
            s.lines.insert(i, 1000);
        }),
        ("one less", |s| {
            s.lines.remove(5);
        }),
        ("the first five gone", |s| {
            s.lines.drain(..5);
        }),
        ("a page of older ones", |s| {
            s.lines.splice(0..0, 1000..1020);
        }),
        ("older and newer ones", |s| {
            s.lines.splice(0..0, 1000..1020);
            s.add(30);
        }),
        ("fewer above and newer ones", |s| {
            s.lines.drain(..5);
            s.add(30);
        }),
        ("a page among those built", |s| {
            let i = s.lines.iter().position(|&i| i == 88).unwrap();
            s.lines.splice(i..i, 1000..1020);
        }),
        ("a page among those in view", |s| {
            let i = s.lines.iter().position(|&i| i == 93).unwrap();
            s.lines.splice(i..i, 1000..1020);
        }),
        ("as many newer ones as go", |s| {
            s.lines.drain(..3);
            s.add(3);
        }),
    ];
    for (what, change) in changes {
        // At the end, let go of it under the drag, and scrolled away from it before.
        for start in ["at the end", "let go", "scrolled"] {
            let mut rt = a_log(true);
            rt.update(|s, _| s.add(70));
            rt.finish_rows();
            if start == "scrolled" {
                rt.scroll_by("log", 0.0, -100.0);
            }
            let from = if start == "scrolled" { 88 } else { 93 };
            drag_lines(&mut rt, from, from + 1);
            if start == "let go" {
                rt.update(|s, _| s.add(10));
            }
            let key = format!("t{}", from + 1);
            let was = rt.rect_of(&key).unwrap();
            rt.update(move |s, _| change(s));
            run(&mut rt, 0.2);
            assert_eq!(rt.rect_of(&key), Some(was), "{what}, {start}");
            let kept = Some(lines(from, from + 1));
            assert_eq!(rt.selected_text(), kept, "{what}, {start}");
            // The drag goes on from where it began.
            rt.pointer_move(was.right() - 1.0, was.y + 6.0);
            assert_eq!(rt.selected_text(), kept, "{what}, {start}, moved");
        }
    }
}

/// A frame builds few new rows; those on screen that are now further on in the list are not new.
#[test]
fn rows_on_screen_stay_built_when_many_come_among_them_under_a_drag() {
    for line in [91, 97] {
        let mut rt = a_log(true);
        rt.update(|s, _| s.add(70));
        rt.finish_rows();
        rt.set_row_budget(1);
        drag_lines(&mut rt, line, line + 1);
        let shown = |rt: &mut Runtime<Log>| {
            (90..100)
                .map(|i| rt.rect_of(&format!("t{i}")))
                .collect::<Vec<_>>()
        };
        let was = shown(&mut rt);
        assert!(was.iter().all(Option::is_some));
        rt.update(|s, _| {
            s.lines.splice(88..88, 1000..1040);
        });
        assert_eq!(shown(&mut rt), was, "{line}, at once");
        run(&mut rt, 0.5);
        assert_eq!(shown(&mut rt), was, "{line}, later");
        assert_eq!(rt.selected_text(), Some(lines(line, line + 1)));
    }
}

/// A view with lines, a list, lines, a list and lines in it, by their numbers.
struct Parts([Vec<usize>; 5]);

fn parts(s: &Parts, _: &Cx) -> El<Parts> {
    fn line(i: usize) -> El<Parts> {
        let row = row().key(format!("r{i}")).h(20.0 + (i % 5 * 13) as f32);
        let row = row.copy_after(CopySep::Line);
        row.child(text(row_says(i)).key(format!("t{i}")))
    }
    let mut view = col().key("log").size(300.0, 200.0).stick_to_end();
    for (k, part) in s.0.iter().enumerate() {
        if k % 2 == 0 {
            view = view.children(part.iter().map(|&i| line(i)));
        } else {
            let keys = part.clone();
            view = view.child(list(
                format!("list{k}"),
                part.len(),
                move |i| format!("r{}", keys[i]),
                move |s: &Parts, _: &Cx, i| line(s.0[k][i]),
            ));
        }
    }
    col().pad(50.0).selectable().child(view)
}

/// `Parts` scrolled up from its end until the line keyed `key` is well in view.
fn parts_at(key: &str) -> Runtime<Parts> {
    let state = Parts([
        (100..112).collect(),
        (200..260).collect(),
        (300..312).collect(),
        (400..460).collect(),
        (500..512).collect(),
    ]);
    let mut rt = Runtime::new(state, parts, (400.0, 300.0), 1.0, false);
    rt.finish_rows();
    for _ in 0..200 {
        let y = rt.rect_of(key).map(|r| r.y);
        if y.is_some_and(|y| (90.0..190.0).contains(&y)) {
            return rt;
        }
        rt.scroll_by("log", 0.0, -50.0);
        run(&mut rt, 0.1);
        rt.finish_rows();
    }
    panic!("{key} is not in view");
}

/// A line above the lists, in the first, between them, in the second, and under it.
const PART_LINES: [usize; 5] = [111, 257, 304, 402, 502];

type PartChange = (&'static str, fn(&mut Parts));

const PART_CHANGES: [PartChange; 5] = [
    ("one more in the first list", |s| s.0[1].insert(5, 1000)),
    ("a page of older ones", |s| {
        s.0[1].splice(0..0, 1000..1020);
    }),
    ("a page among the last of the first list", |s| {
        s.0[1].splice(53..53, 1000..1020);
    }),
    ("fewer in the first list", |s| {
        s.0[1].drain(..5);
    }),
    ("a page in front of the second list", |s| {
        s.0[3].splice(0..0, 1000..1020);
    }),
];

/// The drag is in or beside a list, and the rows of that list or another come and go.
#[test]
fn rows_of_any_list_in_the_view_leave_the_text_under_the_drag() {
    for (what, change) in PART_CHANGES {
        for line in PART_LINES {
            let key = format!("t{line}");
            let mut rt = parts_at(&key);
            let (x, y) = spot(&mut rt, &key, 0.2);
            rt.pointer_down(x, y);
            rt.pointer_move(x + 40.0, y);
            let (was, kept) = (rt.rect_of(&key).unwrap(), rt.selected_text());
            assert!(kept.is_some());
            rt.update(move |s, _| change(s));
            run(&mut rt, 0.2);
            let now = rt.rect_of(&key).unwrap_or_default();
            assert!(
                (now.y - was.y).abs() < 0.1,
                "{what}, {line}: {was:?} {now:?}"
            );
            rt.pointer_move(x + 40.0, y + 1.0);
            assert_eq!(rt.selected_text(), kept, "{what}, {line}, moved");
        }
    }
}

#[test]
fn a_selection_stays_on_its_rows_when_older_ones_come_as_it_goes_out_of_view() {
    let mut rt = a_log(true);
    drag_lines(&mut rt, 23, 24);
    rt.pointer_up(200.0, 145.0);
    rt.update(|s, _| {
        s.lines.splice(0..0, 1000..1020);
        s.add(100);
    });
    rt.frame();
    assert!(rt.rect_of("t24").is_none(), "the view followed its end");
    assert_eq!(rt.selected_text(), Some(lines(23, 24)));
}

/// As many rows come in as go, so that neither the length nor the first row built tells of it.
#[test]
fn a_selection_out_of_view_stays_on_its_rows_when_as_many_come_above_as_go_below() {
    let mut rt = a_log(true);
    rt.update(|s, _| s.add(170));
    rt.finish_rows();
    rt.scroll_by("log", 0.0, -2000.0);
    run(&mut rt, 0.2);
    let from = (0..200)
        .find(|i| rt.rect_of(&format!("t{i}")).is_some_and(|r| r.y >= 90.0))
        .unwrap();
    drag_lines(&mut rt, from, from + 1);
    rt.pointer_up(200.0, 145.0);
    // Up, until the rows selected are not built any more.
    rt.scroll_by("log", 0.0, -1000.0);
    run(&mut rt, 0.2);
    assert!(rt.rect_of(&format!("t{from}")).is_none());
    let seen = (0..200)
        .find(|i| rt.rect_of(&format!("t{i}")).is_some_and(|r| r.y >= 90.0))
        .unwrap();
    rt.update(move |s, _| {
        s.lines.splice(seen..seen, 1000..1003);
        let len = s.lines.len();
        s.lines.truncate(len - 3);
    });
    run(&mut rt, 0.2);
    assert_eq!(rt.selected_text(), Some(lines(from, from + 1)));
}

#[test]
fn a_drag_goes_on_from_where_it_began_in_a_row_that_is_not_built_any_more() {
    let mut rt = a_log(true);
    let (x, y) = spot(&mut rt, "t28", 0.5);
    rt.pointer_down(x, y);
    rt.pointer_move(x, y - 40.0);
    let began = rt.selected_text().unwrap();
    let began = began.rsplit('\n').next().unwrap().to_string();
    assert!(began.len() > 5 && began.len() < row_says(28).len());
    rt.update(|s, _| s.add(200));
    // Down past the edge until the row it began in is gone, with older rows coming meanwhile.
    rt.pointer_move(x, 290.0);
    run(&mut rt, 0.5);
    rt.update(|s, _| {
        s.lines.splice(0..0, 1000..1020);
    });
    run(&mut rt, 0.5);
    assert!(rt.rect_of("t28").is_none());
    let got = rt.selected_text().unwrap();
    let first = got.split('\n').next().unwrap();
    assert_eq!(format!("{began}{first}"), row_says(28));
    assert!(got.contains(&lines(29, 50)));
}

/// The button goes up, or the window loses the keys, and only then do rows come and go above.
#[test]
fn rows_that_come_and_go_above_after_a_drag_leave_the_text_in_place() {
    type Change = fn(&mut Log);
    let changes: [(&str, Change); 4] = [
        ("one older", |s| s.lines.insert(0, 1000)),
        ("a page of older ones", |s| {
            s.lines.splice(0..0, 1000..1020);
        }),
        ("the first five gone", |s| {
            s.lines.drain(..5);
        }),
        ("as many newer ones as go", |s| {
            s.lines.remove(0);
            s.add(1);
        }),
    ];
    for (what, change) in changes {
        for end in ["up", "up, a while ago", "keys lost"] {
            let mut rt = a_log(true);
            rt.update(|s, _| s.add(70));
            rt.finish_rows();
            rt.scroll_by("log", 0.0, -100.0);
            drag_lines(&mut rt, 88, 89);
            let was = rt.rect_of("t89").unwrap();
            if end == "keys lost" {
                rt.window_focus(false);
            } else {
                rt.pointer_up(was.right() - 0.5, was.y + 5.0);
            }
            if end == "up, a while ago" {
                rt.pointer_move(200.0, 200.0);
                run(&mut rt, 0.5);
            }
            for turn in 0..3 {
                rt.update(move |s, _| change(s));
                run(&mut rt, 0.2);
                assert_eq!(rt.rect_of("t89"), Some(was), "{what}, {end}, {turn}");
            }
            assert_eq!(rt.selected_text(), Some(lines(88, 89)), "{what}, {end}");
        }
    }
}

/// Once a drag is over the view goes where it goes when there never was one.
#[test]
fn a_drag_that_is_over_leaves_nothing_behind_in_the_view() {
    for (what, change) in PART_CHANGES {
        for line in PART_LINES {
            let key = format!("t{line}");
            let (mut dragged, mut plain) = (parts_at(&key), parts_at(&key));
            let (x, y) = spot(&mut dragged, &key, 0.2);
            dragged.pointer_down(x, y);
            dragged.pointer_move(x + 40.0, y);
            assert!(dragged.selected_text().is_some());
            dragged.pointer_up(x + 40.0, y);
            for rt in [&mut dragged, &mut plain] {
                rt.update(move |s, _| change(s));
                run(rt, 0.2);
            }
            let (d, p) = (dragged.scroll_offset("log"), plain.scroll_offset("log"));
            assert_eq!(d, p, "{what}, {line}");
        }
    }
}

/// The same when the window is what changes, so that the view does not run and lines only wrap.
#[test]
fn a_drag_that_is_over_leaves_nothing_behind_when_the_window_is_resized() {
    fn view(_: &(), _: &Cx) -> El<()> {
        let lines = (0..60).map(|i| {
            let says = row_says(i).repeat(1 + i % 2 * 5);
            text(says).key(format!("t{i}")).shrink(0.0)
        });
        let log = col().key("log").w_full().h(200.0).align(Align::Start);
        col()
            .w_full()
            .selectable()
            .child(log.stick_to_end().children(lines))
    }
    let made = || {
        let mut rt = Runtime::new((), view, (900.0, 400.0), 1.0, false);
        run(&mut rt, 0.2);
        rt.scroll_by("log", 0.0, -400.0);
        run(&mut rt, 0.5);
        rt
    };
    let (mut dragged, mut plain) = (made(), made());
    let key = (0..60)
        .map(|i| format!("t{i}"))
        .rfind(|k| plain.rect_of(k).is_some_and(|r| r.y > 60.0 && r.y < 140.0))
        .unwrap();
    let (x, y) = spot(&mut dragged, &key, 0.2);
    dragged.pointer_down(x, y);
    dragged.pointer_move(x + 40.0, y);
    assert!(dragged.selected_text().is_some());
    dragged.pointer_up(x + 40.0, y);
    for rt in [&mut dragged, &mut plain] {
        run(rt, 0.5);
        let was = rt.scroll_offset("log");
        rt.resize((300.0, 400.0), 1.0);
        run(rt, 0.5);
        assert_ne!(rt.scroll_offset("log"), was);
    }
    assert_eq!(dragged.scroll_offset("log"), plain.scroll_offset("log"));
}

/// Two views, and in the second a message over the lines whose height eases as it grows.
fn beside_a_message(lines: &usize, _: &Cx) -> El<usize> {
    fn line(key: String, i: usize) -> El<usize> {
        row().h(20.0).shrink(0.0).child(text(row_says(i)).key(key))
    }
    fn view(key: &str) -> El<usize> {
        let view = col().key(key).size(300.0, 150.0).shrink(0.0);
        view.align(Align::Start)
    }
    let message = col().shrink(0.0).ease_height(Motion::ease(0.3));
    let message = message.children((0..*lines).map(|i| line(format!("m{i}"), i)));
    let log = (0..40).map(|i| line(format!("t{i}"), i));
    let side = (0..30).map(|i| line(format!("s{i}"), i));
    col()
        .selectable()
        .child(view("log").stick_to_end().children(log))
        .child(view("side").scroll_y().child(message).children(side))
}

/// A timer makes a message grow, in the same step of the clock that its height eases in.
#[test]
fn a_drag_in_one_view_leaves_what_is_read_in_place_in_another() {
    fn grow(lines: &mut usize, a: &mut Act) {
        *lines += 1;
        if *lines < 25 {
            a.after("grow", 0.05, grow);
        }
    }
    for held in [true, false] {
        let mut rt = Runtime::new(5, beside_a_message, (400.0, 400.0), 1.0, false);
        run(&mut rt, 0.5);
        rt.scroll_by("side", 0.0, 200.0);
        run(&mut rt, 0.5);
        let was = rt.rect_of("s10").unwrap();
        let (x, y) = spot(&mut rt, "t36", 0.2);
        rt.update(|_, a| a.after("grow", 0.05, grow));
        rt.pointer_down(x, y);
        rt.pointer_move(x + 40.0, y);
        assert!(rt.selected_text().is_some());
        if !held {
            run(&mut rt, 0.4);
            rt.pointer_up(x + 40.0, y);
        }
        run(&mut rt, 2.0);
        assert_eq!(*rt.state(), 25);
        let now = rt.rect_of("s10").unwrap();
        assert!((now.y - was.y).abs() < 0.1, "{held}: {was:?} {now:?}");
    }
}
