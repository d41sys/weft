//! A grid with no window: columns are as wide as their content, then shrink to their longest
//! word, and the rows are as tall as their tallest cell.

use weft_core::{Cx, El, Runtime, Track, col, text};

struct Cells(Vec<Track>, Vec<&'static str>);

fn view(s: &Cells, _: &Cx) -> El<Cells> {
    col().child(
        col().key("grid").grid(s.0.clone()).gap(1.0).children(
            s.1.iter()
                .enumerate()
                .map(|(i, t)| text(*t).key(format!("c{i}")).font_size(14.0)),
        ),
    )
}

fn run(width: f32, tracks: Vec<Track>) -> Runtime<Cells> {
    let cells = vec![
        "id",
        "a rather long description that wants room",
        "7",
        "short",
        "8",
        "a rather long description that wants room",
    ];
    Runtime::new(Cells(tracks, cells), view, (width, 400.0), 1.0, false)
}

fn x_of(rt: &mut Runtime<Cells>, key: &str) -> (f32, f32) {
    let r = rt.rect_of(key).expect("the cell");
    (r.x, r.w)
}

#[test]
fn cells_fill_rows_of_columns() {
    let mut rt = run(600.0, vec![Track::Auto, Track::Auto]);
    let a = rt.rect_of("c0").unwrap();
    let b = rt.rect_of("c1").unwrap();
    let c = rt.rect_of("c2").unwrap();
    assert_eq!(a.y, b.y, "the first row's cells share a top");
    assert!(b.x > a.x + a.w, "the second column is right of the first");
    assert_eq!(c.x, a.x, "a row full, the next cell starts the next row");
    assert!(c.y >= a.y + a.h, "and sits below it");
}

#[test]
fn a_column_is_as_wide_as_its_text_when_there_is_room() {
    let mut rt = run(900.0, vec![Track::Auto, Track::Auto]);
    let (_, first) = x_of(&mut rt, "c0");
    let (_, second) = x_of(&mut rt, "c1");
    assert!(first < 60.0, "the narrow column hugs `short`, got {first}");
    assert!(
        second > 250.0,
        "the wide one keeps its line whole, got {second}"
    );
    let a = rt.rect_of("c1").unwrap();
    let b = rt.rect_of("c3").unwrap();
    assert!(a.h < 24.0, "one line, got {}", a.h);
    assert!(
        b.y >= a.y + a.h + 1.0,
        "the next row is below the tall cell"
    );
}

#[test]
fn a_column_shrinks_towards_its_longest_word_when_the_grid_is_narrow() {
    let mut wide = run(900.0, vec![Track::Auto, Track::Auto]);
    let mut narrow = run(200.0, vec![Track::Auto, Track::Auto]);
    let (_, w) = x_of(&mut wide, "c1");
    let (_, n) = x_of(&mut narrow, "c1");
    assert!(n < w, "{n} < {w}");
    let r = narrow.rect_of("c1").unwrap();
    assert!(r.x + r.w <= 200.0 + 0.5, "the grid fits its box: {r:?}");
    let tall = narrow.rect_of("c1").unwrap().h;
    let one = wide.rect_of("c1").unwrap().h;
    assert!(tall > one, "the text wrapped in the narrow column");
}

#[test]
fn fixed_and_fractional_columns() {
    let mut rt = run(400.0, vec![Track::Px(100.0), Track::Fr(1.0)]);
    let (x0, w0) = x_of(&mut rt, "c0");
    let (x1, w1) = x_of(&mut rt, "c1");
    assert_eq!(w0, 100.0);
    assert!((x1 - x0 - 101.0).abs() < 0.01, "a gap of 1 px");
    assert!((w1 - 299.0).abs() < 0.01, "the rest of the width: {w1}");
}

#[test]
fn a_word_wider_than_the_grid_stays_whole_and_the_grid_runs_over() {
    let cells = vec!["id", "supercalifragilisticexpialidocious", "7", "x"];
    let mut rt = Runtime::new(
        Cells(vec![Track::Auto, Track::Auto], cells),
        view,
        (100.0, 400.0),
        1.0,
        false,
    );
    let word = rt.rect_of("c1").unwrap();
    assert!(word.w > 150.0, "the word has its whole width: {word:?}");
    assert!(word.h < 24.0, "on one line: {word:?}");
    let grid = rt.rect_of("grid").unwrap();
    assert_eq!(grid.w, 100.0, "the box it is in stays as wide as it was");
}
