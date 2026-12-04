//! A wrapping row: children flow to the next line when they do not fit, with a gap between
//! items and a gap between lines.

use weft_core::{Color, Cx, El, Rect, Runtime, col, el, row, wrap_row};

struct Page {
    width: f32,
    gap: f32,
    line_gap: Option<f32>,
    /// Widths of the items, in order.
    items: Vec<f32>,
    plain_row: bool,
}

fn view(s: &Page, _: &Cx) -> El<Page> {
    let mut flow = if s.plain_row { row() } else { wrap_row() }
        .key("flow")
        .w(s.width)
        .gap(s.gap);
    if let Some(g) = s.line_gap {
        flow = flow.line_gap(g);
    }
    let items = s
        .items
        .iter()
        .enumerate()
        .map(|(i, w)| el().key(format!("i{i}")).size(*w, 20.0).fill(Color::BLACK));
    col()
        .fill(Color::WHITE)
        .child(flow.children(items))
        .child(el().key("after").size(10.0, 10.0))
}

fn page(width: f32, gap: f32, items: &[f32]) -> Runtime<Page> {
    let mut rt = Runtime::new(
        Page {
            width,
            gap,
            line_gap: None,
            items: items.to_vec(),
            plain_row: false,
        },
        view,
        (400.0, 400.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

fn at(rt: &mut Runtime<Page>, key: &str) -> Rect {
    rt.rect_of(key).unwrap_or_else(|| panic!("no {key}"))
}

/// Where each item is, from the top left of the row.
fn places(rt: &mut Runtime<Page>, n: usize) -> Vec<(f32, f32)> {
    let origin = at(rt, "flow");
    (0..n)
        .map(|i| {
            let r = at(rt, &format!("i{i}"));
            (r.x - origin.x, r.y - origin.y)
        })
        .collect()
}

#[test]
fn items_that_fit_stay_on_one_line_with_the_gap_between_them() {
    let mut rt = page(200.0, 10.0, &[40.0; 4]);
    // 4 × 40 and three gaps of 10 are 190.
    assert_eq!(
        places(&mut rt, 4),
        [(0.0, 0.0), (50.0, 0.0), (100.0, 0.0), (150.0, 0.0)]
    );
    assert_eq!(at(&mut rt, "flow").h, 20.0);
}

#[test]
fn an_item_that_does_not_fit_starts_the_next_line() {
    // 90 fits two (40 + 10 + 40), and the third would end at 140.
    let mut rt = page(100.0, 10.0, &[40.0; 5]);
    assert_eq!(
        places(&mut rt, 5),
        [
            (0.0, 0.0),
            (50.0, 0.0),
            (0.0, 30.0),
            (50.0, 30.0),
            (0.0, 60.0)
        ],
        "two to a line, and the gap between lines is the gap"
    );
    assert_eq!(
        at(&mut rt, "flow").h,
        3.0 * 20.0 + 2.0 * 10.0,
        "tall as its lines"
    );
    let flow = at(&mut rt, "flow");
    assert_eq!(
        at(&mut rt, "after").y,
        flow.y + flow.h,
        "what follows is below the last line"
    );
}

#[test]
fn an_item_that_just_fits_stays_and_one_more_pixel_wraps() {
    // Three of 40 and two gaps of 10 are exactly 140.
    let mut rt = page(140.0, 10.0, &[40.0; 6]);
    let p = places(&mut rt, 6);
    assert_eq!(p[2], (100.0, 0.0));
    assert_eq!(p[3], (0.0, 30.0));
    let mut rt = page(139.0, 10.0, &[40.0; 6]);
    let p = places(&mut rt, 6);
    assert_eq!(p[2], (0.0, 30.0), "one px less and the third goes down");
}

#[test]
fn the_line_gap_is_its_own_when_it_is_given() {
    let mut rt = page(100.0, 10.0, &[40.0; 4]);
    rt.update(|s, _| s.line_gap = Some(4.0));
    rt.frame();
    assert_eq!(
        places(&mut rt, 4),
        [(0.0, 0.0), (50.0, 0.0), (0.0, 24.0), (50.0, 24.0)],
        "between items 10, between lines 4"
    );
    rt.update(|s, _| s.line_gap = Some(0.0));
    rt.frame();
    assert_eq!(places(&mut rt, 4)[2], (0.0, 20.0), "a line gap of nothing");
}

#[test]
fn the_lines_flow_again_when_the_width_changes() {
    let mut rt = page(100.0, 10.0, &[40.0; 4]);
    assert_eq!(places(&mut rt, 4)[2].1, 30.0);
    rt.update(|s, _| s.width = 190.0);
    rt.frame();
    assert_eq!(places(&mut rt, 4)[3], (150.0, 0.0), "all on one line");
    assert_eq!(at(&mut rt, "flow").h, 20.0);
    rt.update(|s, _| s.width = 40.0);
    rt.frame();
    assert_eq!(
        places(&mut rt, 4),
        [(0.0, 0.0), (0.0, 30.0), (0.0, 60.0), (0.0, 90.0)],
        "one to a line"
    );
}

#[test]
fn items_of_different_widths_fill_each_line_in_order() {
    // 60 + 10 + 30 = 100 fits; the 50 does not; 50 + 10 + 20 = 80, then 70 does not.
    let mut rt = page(100.0, 10.0, &[60.0, 30.0, 50.0, 20.0, 70.0]);
    assert_eq!(
        places(&mut rt, 5),
        [
            (0.0, 0.0),
            (70.0, 0.0),
            (0.0, 30.0),
            (60.0, 30.0),
            (0.0, 60.0)
        ]
    );
}

#[test]
fn a_line_is_as_tall_as_its_tallest_item() {
    let mut rt = Runtime::new(
        Page {
            width: 100.0,
            gap: 10.0,
            line_gap: None,
            items: vec![40.0; 3],
            plain_row: false,
        },
        |s: &Page, _: &Cx| {
            col().child(
                wrap_row()
                    .key("flow")
                    .w(s.width)
                    .gap(s.gap)
                    .child(el().key("i0").size(40.0, 20.0))
                    .child(el().key("i1").size(40.0, 50.0))
                    .child(el().key("i2").size(40.0, 20.0)),
            )
        },
        (400.0, 400.0),
        1.0,
        false,
    );
    rt.frame();
    let flow = at(&mut rt, "flow");
    assert_eq!(
        at(&mut rt, "i2").y - flow.y,
        60.0,
        "below the 50 px item and the gap"
    );
    assert_eq!(flow.h, 80.0);
}

#[test]
fn an_empty_one_has_no_height_and_one_item_is_one_line() {
    let mut rt = page(100.0, 10.0, &[]);
    assert_eq!(at(&mut rt, "flow").h, 0.0);
    let mut rt = page(100.0, 10.0, &[300.0]);
    assert_eq!(
        places(&mut rt, 1),
        [(0.0, 0.0)],
        "wider than the row: alone on its line"
    );
}

#[test]
fn a_plain_row_does_not_wrap() {
    let mut rt = page(100.0, 10.0, &[40.0; 3]);
    rt.update(|s, _| s.plain_row = true);
    rt.frame();
    let p = places(&mut rt, 3);
    assert!(p.iter().all(|&(_, y)| y == 0.0), "one line: {p:?}");
}
