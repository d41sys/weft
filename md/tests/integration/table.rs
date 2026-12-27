//! Tables: columns as wide as their content, shrinking toward the longest word, then clipped
//! in the table's own box; alignment; cells that wrap and carry marks.

use crate::common;

use common::*;
use weft::Runtime;
use weft_gfx::Cmd;

const WORD: &str = "supercalifragilisticexpialidocious";

fn table() -> String {
    format!(
        "| id | description | unit |\n|----|-------------|------|\n\
| 1 | a description with quite a few words in it to wrap when narrow | {WORD} |\n\
| 2 | short | x |\n"
    )
}

fn cell(rt: &mut Runtime<Doc>, r: usize, c: usize) -> (f32, f32, f32, f32) {
    let tree = rt.tree();
    bounds(find(&tree, &format!("md/b1/r{r}c{c}")).expect("a cell"))
}

fn the_box(rt: &mut Runtime<Doc>) -> (f32, f32, f32, f32) {
    let tree = rt.tree();
    bounds(find(&tree, "md/b1/box").expect("the box"))
}

#[test]
fn a_wide_table_is_as_wide_as_its_content_and_does_not_wrap() {
    let mut rt = from_text(&table(), 1600.0);
    let b = the_box(&mut rt);
    assert!(b.2 < 1000.0, "the box hugs the columns: {}", b.2);
    let (_, _, _, h1) = cell(&mut rt, 1, 1);
    let (_, _, _, h2) = cell(&mut rt, 2, 1);
    assert_eq!(h1, h2, "both rows are one line");
}

#[test]
fn a_table_shrinks_to_the_room_by_wrapping_its_cells() {
    let mut wide = from_text(&table(), 1600.0);
    let (_, _, wide_w, wide_h) = cell(&mut wide, 1, 1);
    let mut rt = from_text(&table(), 520.0);
    let b = the_box(&mut rt);
    assert!(b.2 <= 520.0 - 16.0 + 0.5, "inside its room: {}", b.2);
    let (_, _, w, h) = cell(&mut rt, 1, 1);
    assert!(w < wide_w, "the long column gave way: {w} < {wide_w}");
    assert!(h > wide_h, "and its words wrapped: {h} > {wide_h}");
    // The longest word keeps its whole width.
    let (_, _, unit_w, _) = cell(&mut rt, 1, 2);
    let (_, _, unit_wide, _) = cell(&mut wide, 1, 2);
    assert_eq!(unit_w, unit_wide);
}

#[test]
fn a_table_narrower_than_its_longest_words_is_clipped_in_its_own_box() {
    let mut wide = from_text(&table(), 1600.0);
    let (_, _, unit_wide, _) = cell(&mut wide, 1, 2);
    let mut rt = from_text(&table(), 150.0);
    let tree = rt.tree();
    let outer = bounds(find(&tree, "md/b1").unwrap());
    let b = bounds(find(&tree, "md/b1/box").unwrap());
    assert_eq!(
        outer.2,
        150.0 - 16.0,
        "the table's own box is as wide as the room"
    );
    assert!(
        b.2 > outer.2,
        "the columns do not fit: {} > {}",
        b.2,
        outer.2
    );
    let (_, _, unit_w, _) = cell(&mut rt, 1, 2);
    assert_eq!(unit_w, unit_wide, "a word is never broken");
    // The rest of the page is not pushed wider by it.
    let root = bounds(&tree);
    assert!(bounds(find(&tree, "md").unwrap()).2 <= root.2);
    // The box scrolls along x, so the columns that do not fit are reached by scrolling it.
}

#[test]
fn rows_are_as_tall_as_their_tallest_cell_and_the_header_is_apart() {
    let mut rt = from_text(&table(), 520.0);
    let (_, y0, _, h0) = cell(&mut rt, 0, 0);
    let (_, y1, _, h1) = cell(&mut rt, 1, 0);
    let (_, _, _, h1b) = cell(&mut rt, 1, 1);
    assert_eq!(h1, h1b, "cells of a row are equally tall");
    assert!(h1 > h0);
    assert!(y1 >= y0 + h0, "the header sits above the body");
}

#[test]
fn cells_carry_marks_and_links() {
    let mut rt = from_text(
        "| a | b |\n|---|---|\n| **bold** `code` | [x](http://example.org) |\n",
        600.0,
    );
    let tree = rt.tree();
    assert!(texts(&tree).contains(&"bold code".to_string()));
    let link = find(&tree, "md/b1/r1c1/t/link-0").expect("a link in a cell");
    assert_eq!(link["url"], "http://example.org");
}

#[test]
fn a_row_with_fewer_or_more_cells_fits_the_columns() {
    let mut rt = from_text("| a | b |\n|---|---|\n| only |\n| 1 | 2 | 3 |\n", 600.0);
    let tree = rt.tree();
    for r in 0..3 {
        assert!(find(&tree, &format!("md/b1/r{r}c0")).is_some());
        assert!(find(&tree, &format!("md/b1/r{r}c1")).is_some());
    }
}

/// How far in from the left of its element the first glyph of a text starts, and the room
/// the text has.
fn ink_start(rt: &mut Runtime<Doc>, key: &str) -> (f32, f32) {
    let tree = rt.tree();
    let n = bounds(find(&tree, key).expect("the text"));
    let ink = rt
        .frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Text { origin, layout, .. }
                if (origin.x - n.0).abs() < 0.5 && (origin.y - n.1).abs() < 8.0 =>
            {
                layout.glyphs.first().map(|g| origin.x + g.x - n.0)
            }
            _ => None,
        })
        .expect("drawn");
    (ink, n.2)
}

#[test]
fn columns_align_their_text() {
    let text = "| left | middle | right |\n|:--|:-:|--:|\n\
| a long long left cell | a long middle cell | a long right cell |\n| x | x | x |\n";
    let mut rt = from_text(text, 900.0);
    let (left, _) = ink_start(&mut rt, "md/b1/r2c0/t");
    let (mid, mw) = ink_start(&mut rt, "md/b1/r2c1/t");
    let (right, rw) = ink_start(&mut rt, "md/b1/r2c2/t");
    assert!(left < 1.0, "left: {left}");
    assert!(
        (mid - (mw - 8.0) / 2.0).abs() < 3.0 && mid > 20.0,
        "middle: {mid} of {mw}"
    );
    assert!(right > rw - 16.0 && right > 20.0, "right: {right} of {rw}");
}

#[test]
fn the_header_and_body_have_their_own_looks() {
    let mut rt = from_text(&table(), 900.0);
    let t = rt.theme().clone();
    let head = cell(&mut rt, 0, 0);
    let body = cell(&mut rt, 1, 0);
    let fill_at = |rt: &mut Runtime<Doc>, r: (f32, f32, f32, f32)| {
        rt.frame().cmds.iter().rev().find_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: weft_gfx::Paint::Solid(col),
                ..
            } if (rect.x - r.0).abs() < 0.5
                && (rect.y - r.1).abs() < 0.5
                && (rect.w - r.2).abs() < 0.5 =>
            {
                Some(*col)
            }
            _ => None,
        })
    };
    assert_eq!(fill_at(&mut rt, head), Some(t.colors.sunken));
    assert_eq!(fill_at(&mut rt, body), Some(t.colors.raised));
}

fn two_texts() -> String {
    "| id | description | notes |\n|----|-------------|-------|\n\
| 1 | the first column holds a long description with many words in it, enough to run over a very wide window by itself | a short note of a few words |\n"
        .to_string()
}

#[test]
fn a_table_that_must_narrow_takes_the_room_from_its_widest_column_first() {
    let widths = |width: f32| {
        let mut rt = from_text(&two_texts(), width);
        (
            cell(&mut rt, 1, 0).2,
            cell(&mut rt, 1, 1).2,
            cell(&mut rt, 1, 2).2,
        )
    };
    let wide = widths(2400.0);
    assert!(
        wide.1 > wide.2 * 2.0,
        "one column is much the wider: {wide:?}"
    );
    // Room for all but a part of the wide column: it gives way, and the others are as they were.
    let some = widths(wide.0 + wide.1 + wide.2 + 60.0 - 250.0);
    assert!(
        some.1 < wide.1 - 100.0,
        "the wide one gave way: {some:?} from {wide:?}"
    );
    assert!(
        (some.0 - wide.0).abs() < 1.0 && (some.2 - wide.2).abs() < 1.0,
        "the others did not: {some:?} from {wide:?}"
    );
    // Less room: the wide one goes on giving, and the narrower one starts to wrap too only
    // when they would be as wide as each other.
    let less = widths(300.0);
    assert!(less.1 < some.1 && less.1 <= less.2 + 40.0, "{less:?}");
    assert!(less.2 < wide.2, "{less:?}");
}

#[test]
fn a_sparse_wide_table_builds_at_most_the_cell_cap() {
    // 5_000 columns over 15_000 one-cell rows: each row is padded to 5_000 cells, so the
    // table is bounded by the cell cap (20_000: the header and three rows), and the rows after
    // the parser ends the table are a paragraph.
    let cols = 5_000;
    let mut text = format!("|{}\n|{}\n", "a|".repeat(cols), "-|".repeat(cols));
    text.push_str(&"|x|\n".repeat(15_000));
    let t0 = std::time::Instant::now();
    let mut rt = from_text(&text, 600.0);
    let tree = rt.tree();
    let grids: Vec<_> = all(&tree)
        .into_iter()
        .filter(|n| n["key"].as_str().is_some_and(|k| k.ends_with("/grid")))
        .collect();
    assert_eq!(grids.len(), 1);
    let cells = grids[0]["children"].as_array().map_or(0, Vec::len);
    assert!(
        cells > 0 && cells <= 20_000,
        "{cells} cells, more than the cap"
    );
    // A backstop only: the bound is the count above. Laying out 20_000 cells takes about 2 s
    // in a debug build here and three times that on a slow CI runner.
    assert!(t0.elapsed().as_secs() < 30, "took {:?}", t0.elapsed());
}
