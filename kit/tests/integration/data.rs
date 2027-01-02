//! Tables, trees and the diff view: what is built, what the keys and the pointer do, and what a
//! tool is told.

use crate::common;

use common::{focused, key, rect};
use serde_json::Value;
use weft::{Cx, El, KeyEvent, Mods, Runtime, SortOrder, col, text, text_field};
use weft_kit::{Column, Table, TableEdit, TableModel, TableStyle, sort_rows};

const ROWS: usize = 100_000;

struct Ui {
    table: TableModel,
    /// The data's row shown at each place.
    order: Vec<usize>,
    /// What the column "n" says of each row of the data.
    names: Vec<String>,
    sorts: Vec<(usize, Option<SortOrder>)>,
    opened: Vec<u64>,
    selects: u32,
    style: TableStyle,
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("n", "Name").width(160.0).range(80.0, 300.0),
        Column::new("v", "Value").width(100.0).numeric(),
        Column::new("g", "Group").width(120.0),
    ]
}

impl Ui {
    fn new(rows: usize, multi: bool) -> Ui {
        Ui {
            table: TableModel::new(&columns(), multi),
            order: (0..rows).collect(),
            names: (0..rows).map(|i| format!("item {i}")).collect(),
            sorts: Vec::new(),
            opened: Vec::new(),
            selects: 0,
            style: TableStyle::default(),
        }
    }
}

fn value(row: usize) -> u64 {
    (row as u64 * 7919) % 1000
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let order = s.order.clone();
    let ids = s.order.clone();
    let table = Table::new(
        "t",
        "Items",
        &columns(),
        s.order.len(),
        move |i| ids[i] as u64,
        move |s: &Ui, _: &Cx, pos, c| {
            let r = order[pos];
            text(match c {
                0 => s.names[r].clone(),
                1 => value(r).to_string(),
                _ => format!("g{}", r % 3),
            })
        },
        &s.table,
        |s| &s.table,
        |s| &mut s.table,
    )
    .height(400.0)
    .style(s.style)
    .resize_label("Resize")
    .on_sort(|s: &mut Ui, _, c, o| {
        s.sorts.push((c, o));
        let model = s.table.sort();
        let (names, order) = (&s.names, &mut s.order);
        sort_rows(order, model, |a, b, c| match c {
            0 => names[a].cmp(&names[b]),
            1 => value(a).cmp(&value(b)),
            _ => (a % 3).cmp(&(b % 3)),
        });
    })
    .on_select(|s: &mut Ui, _| s.selects += 1)
    .on_activate(|s: &mut Ui, _, id| s.opened.push(id))
    .build(cx);
    col().pad(8.0).child(table)
}

fn runtime(rows: usize, multi: bool) -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(rows, multi), view, (700.0, 500.0), 1.0, false);
    rt.frame();
    rt
}

fn a11y<S: 'static>(rt: &mut Runtime<S>) -> Value {
    rt.set_a11y_active(true);
    rt.frame();
    rt.a11y_json().expect("a tool is attached")
}

fn find<'a>(n: &'a Value, key: &str) -> Option<&'a Value> {
    if n["key"] == key {
        return Some(n);
    }
    n["children"].as_array()?.iter().find_map(|c| find(c, key))
}

#[test]
fn a_hundred_thousand_rows_build_only_the_rows_in_view() {
    let mut rt = runtime(ROWS, false);
    let built = rt.stats().rows_built;
    assert!(built < 40, "{built} rows were built for a view of about 13");
    assert!(
        rt.stats().elements_alive < 600,
        "{} elements for 100000 rows",
        rt.stats().elements_alive
    );
    let sc = rt.scroll_state("t").expect("the table scrolls");
    assert_eq!(
        sc.content.h,
        (ROWS as f32 + 1.0) * rt.rect_of("t:head").unwrap().h
    );
    // Far down, only the rows there exist.
    rt.wheel(100.0, 200.0, 0.0, -2_000_000.0);
    rt.frame();
    assert!(rt.rect_of("t:r0").is_none(), "the rows at the top are gone");
    assert!(rt.stats().elements_alive < 600);
}

#[test]
fn wide_tables_build_only_nearby_columns_and_preserve_grid_positions_in_both_directions() {
    struct Wide {
        model: TableModel,
        columns: Vec<Column>,
        built: std::cell::Cell<usize>,
    }

    for rtl in [false, true] {
        let columns: Vec<_> = (0..1000)
            .map(|i| Column::new(i.to_string(), format!("Column {i}")).width(100.0))
            .collect();
        let mut rt = Runtime::new(
            Wide {
                model: TableModel::new(&columns, false),
                columns,
                built: std::cell::Cell::new(0),
            },
            |s, cx| {
                let table = Table::new(
                    "wide",
                    "Wide table",
                    &s.columns,
                    100_000,
                    |row| row as u64,
                    |s: &Wide, _, row, col| {
                        s.built.set(s.built.get() + 1);
                        if row == 0 && col == 3 {
                            text_field("wide-field")
                        } else {
                            text(format!("{row}:{col}"))
                        }
                    },
                    &s.model,
                    |s| &s.model,
                    |s| &mut s.model,
                )
                .height(300.0)
                .build(cx);
                col().child(table)
            },
            (440.0, 400.0),
            1.0,
            false,
        );
        if rtl {
            rt.set_direction(weft::Direction::Rtl);
        }
        rt.finish_rows();
        let scroll = rt.scroll_state("wide").unwrap();
        assert!(rt.rect_of("wide:h:0").is_some(), "rtl={rtl}: {scroll:?}");
        assert!(rt.rect_of("wide:h:500").is_none());
        assert!(rt.state().built.get() < 500);
        assert_eq!(scroll.content.w, 100_000.0);
        if !rtl {
            rt.focus("wide-field");
            assert_eq!(focused(&rt), "wide-field");
            assert!(rt.type_text("kept"));
            assert!(rt.scroll_by("wide", 300.0, 0.0));
            rt.finish_rows();
            assert!(rt.rect_of("wide-field").is_some());
            assert!((0.0..340.0).contains(&rt.rect_of("wide-field").unwrap().x));
            assert_eq!(focused(&rt), "wide-field");
            assert_eq!(find(&rt.tree(), "wide-field").unwrap()["value"], "kept");
            assert!(rt.scroll_by("wide", -300.0, 0.0));
            rt.finish_rows();
        }
        assert!(rt.scroll_by("wide", if rtl { -50_000.0 } else { 50_000.0 }, 0.0));
        rt.finish_rows();
        assert!(rt.rect_of("wide:h:0").is_none());
        assert!((0.0..340.0).contains(&rt.rect_of("wide:h:501").unwrap().x));
        let tree = a11y(&mut rt);
        assert_eq!(find(&tree, "wide").unwrap()["column_count"], 1000);
        assert_eq!(find(&tree, "wide:h:501").unwrap()["column_index"], 502);
        let row = find(&tree, "wide:r0").unwrap();
        assert!(
            row["children"]
                .as_array()
                .unwrap()
                .iter()
                .any(|cell| cell["column_index"] == 502)
        );
        assert!(rt.state().built.get() < 1000);
    }
}

fn chosen(rt: &Runtime<Ui>) -> Vec<u64> {
    rt.state().table.selection().iter().copied().collect()
}

fn press_row(rt: &mut Runtime<Ui>, id: u64, mods: Mods) {
    assert!(
        rt.press_key_with(&format!("t:r{id}"), mods),
        "row {id} is built"
    );
    rt.frame();
}

fn shift() -> Mods {
    Mods {
        shift: true,
        ..Mods::default()
    }
}

fn cmd() -> Mods {
    Mods {
        cmd: true,
        ..Mods::default()
    }
}

#[test]
fn a_tool_is_told_the_size_of_the_grid_and_the_place_of_each_row_and_cell() {
    let mut rt = runtime(ROWS, false);
    let tree = a11y(&mut rt);
    let grid = find(&tree, "t").expect("the table");
    assert_eq!(grid["role"], "grid");
    assert_eq!(grid["name"], "Items");
    assert_eq!(grid["row_count"], ROWS + 1, "the header is a row");
    assert_eq!(grid["column_count"], 3);
    let head = find(&tree, "t:head").expect("the header row");
    assert_eq!(head["role"], "row");
    assert_eq!(head["row_index"], 1);
    let title = find(&tree, "t:h:v").expect("a column header");
    assert_eq!(title["role"], "column-header");
    assert_eq!(title["column_index"], 2);
    let first = find(&tree, "t:r0").expect("row 0");
    assert_eq!(first["role"], "row");
    assert_eq!(first["row_index"], 2, "after the header");
    let cells = first["children"].as_array().expect("cells");
    let places: Vec<i64> = cells
        .iter()
        .map(|c| c["column_index"].as_i64().unwrap())
        .collect();
    assert_eq!(places, [1, 2, 3]);
    assert!(cells.iter().all(|c| c["role"] == "cell"));
    // A row far down says its own place, though the ones between are not built.
    rt.wheel(100.0, 200.0, 0.0, -1_000_000.0);
    let tree = a11y(&mut rt);
    let grid = find(&tree, "t").unwrap();
    let rows: Vec<&Value> = grid["children"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["role"] == "row")
        .collect();
    assert!(rows.len() < 40);
    let far = rows.last().unwrap()["row_index"].as_i64().unwrap();
    assert!(far > 20_000 && far <= ROWS as i64 + 1, "row index {far}");
}

#[test]
fn a_row_is_the_same_row_to_a_tool_in_every_style() {
    for style in TableStyle::ALL {
        let mut rt = runtime(1000, false);
        rt.update(|s, _| s.style = style);
        press_row(&mut rt, 1, Mods::default());
        let tree = a11y(&mut rt);
        let grid = find(&tree, "t").expect("the table");
        for (key, place) in [("t:r0", 2), ("t:r1", 3)] {
            let rows: Vec<&Value> = grid["children"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c["key"] == key)
                .collect();
            assert_eq!(rows.len(), 1, "{style:?}");
            assert_eq!(rows[0]["role"], "row", "{style:?}");
            assert_eq!(rows[0]["row_index"], place, "{style:?}");
            assert_eq!(rows[0]["children"][0]["role"], "cell", "{style:?}");
        }
        // Rows are one row height apart, whatever room the style leaves between them.
        let ys: Vec<f32> = (0..4)
            .map(|i| rect(&mut rt, &format!("t:r{i}")).y)
            .collect();
        let step = ys[1] - ys[0];
        assert!(
            (ys[3] - ys[0] - 3.0 * step).abs() < 0.01,
            "{style:?} {ys:?}"
        );
        assert!(step >= rect(&mut rt, "t:r0").h, "{style:?}");
    }
}

#[test]
fn a_press_chooses_a_row_shift_grows_the_range_and_the_shortcut_key_adds_one() {
    let mut rt = runtime(1000, true);
    press_row(&mut rt, 2, Mods::default());
    assert_eq!(chosen(&rt), [2]);
    press_row(&mut rt, 5, shift());
    assert_eq!(chosen(&rt), [2, 3, 4, 5]);
    press_row(&mut rt, 7, cmd());
    assert_eq!(chosen(&rt), [2, 3, 4, 5, 7]);
    press_row(&mut rt, 3, cmd());
    assert_eq!(chosen(&rt), [2, 4, 5, 7]);
    press_row(&mut rt, 1, Mods::default());
    assert_eq!(chosen(&rt), [1]);
    assert_eq!(rt.state().selects, 5);
    let tree = a11y(&mut rt);
    assert!(
        find(&tree, "t:r1").unwrap()["states"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == "selected")
    );
    assert!(
        find(&tree, "t").unwrap()["states"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == "multiselectable")
    );
}

#[test]
fn a_single_choice_holds_one_row() {
    let mut rt = runtime(1000, false);
    press_row(&mut rt, 2, Mods::default());
    press_row(&mut rt, 5, shift());
    assert_eq!(chosen(&rt), [5]);
    press_row(&mut rt, 6, cmd());
    assert_eq!(chosen(&rt), [6]);
    press_row(&mut rt, 6, cmd());
    assert!(chosen(&rt).is_empty());
}

#[test]
fn the_arrow_keys_walk_the_rows_and_the_view_follows() {
    let mut rt = runtime(ROWS, true);
    assert!(rt.focus("t"));
    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(rt.state().table.active(), Some(0));
    for _ in 0..30 {
        key(&mut rt, "ArrowDown");
    }
    rt.frame();
    assert_eq!(rt.state().table.active(), Some(30));
    assert_eq!(chosen(&rt), [30], "the choice follows the keys");
    let row = rect(&mut rt, "t:r30");
    let view = rect(&mut rt, "t");
    let head = rect(&mut rt, "t:head");
    assert!(
        row.y >= head.y + head.h - 0.5 && row.y + row.h <= view.y + view.h + 0.5,
        "row 30 is in view: {row:?} in {view:?}"
    );
    key(&mut rt, "ArrowUp");
    assert_eq!(rt.state().table.active(), Some(29));
    rt.key_down(&KeyEvent::new("ArrowDown").shift());
    rt.key_down(&KeyEvent::new("ArrowDown").shift());
    assert_eq!(chosen(&rt), [29, 30, 31]);
    key(&mut rt, "End");
    rt.frame();
    assert_eq!(rt.state().table.active(), Some(ROWS as u64 - 1));
    assert!(
        rt.rect_of(&format!("t:r{}", ROWS - 1)).is_some(),
        "the last row is built and shown"
    );
    key(&mut rt, "Home");
    rt.frame();
    assert_eq!(rt.state().table.active(), Some(0));
    let row = rect(&mut rt, "t:r0");
    let head = rect(&mut rt, "t:head");
    assert!(
        row.y >= head.y + head.h - 0.5,
        "the first row is not under the header"
    );
    // Page keys move by about a screenful.
    key(&mut rt, "PageDown");
    let at = rt.state().table.active().unwrap();
    assert!((5..=15).contains(&at), "a page is {at} rows");
    // Select all, and the shortcut key moves without choosing.
    rt.key_down(&KeyEvent::new("a").cmd());
    assert_eq!(chosen(&rt).len(), ROWS);
    rt.key_down(&KeyEvent::new("ArrowDown").cmd());
    assert_eq!(chosen(&rt).len(), ROWS, "Ctrl and an arrow only moves");
    assert_eq!(rt.state().table.active(), Some(at + 1));
}

#[test]
fn enter_opens_a_row_and_a_double_press_does_too() {
    let mut rt = runtime(100, false);
    rt.focus("t");
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowDown");
    assert!(key(&mut rt, "Enter"));
    assert_eq!(rt.state().opened, [1]);
}

#[test]
fn a_press_on_a_header_sorts_and_a_sort_keeps_equal_rows_in_the_order_of_the_data() {
    let mut rt = runtime(30, false);
    assert!(rt.press_key("t:h:g"));
    rt.frame();
    assert_eq!(rt.state().sorts, [(2, Some(SortOrder::Ascending))]);
    let o = rt.state().order.clone();
    assert_eq!(
        &o[..4],
        [0, 3, 6, 9],
        "the rows of group g0, in the order of the data"
    );
    assert!(rt.press_key("t:h:g"));
    assert_eq!(
        rt.state().order[0],
        2,
        "descending: g2 first, its rows still in the order of the data"
    );
    assert_eq!(&rt.state().order[..3], [2, 5, 8]);
    let tree = a11y(&mut rt);
    assert_eq!(find(&tree, "t:h:g").unwrap()["sort"], "descending");
    assert!(rt.press_key("t:h:g"));
    assert_eq!(
        rt.state().order,
        (0..30).collect::<Vec<_>>(),
        "no sort: the data's order"
    );
    assert!(find(&a11y(&mut rt), "t:h:g").unwrap().get("sort").is_none());
}

#[test]
fn enter_on_a_header_sorts_while_a_row_is_active() {
    let mut rt = runtime(30, false);
    rt.focus("t");
    rt.frame();
    assert!(key(&mut rt, "ArrowDown"));
    assert!(rt.focus("t:h:g"));
    rt.frame();
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert_eq!(rt.state().sorts, [(2, Some(SortOrder::Ascending))]);
    assert!(rt.state().opened.is_empty());
}

#[test]
fn the_choice_stays_with_the_rows_when_they_are_sorted() {
    let mut rt = runtime(30, false);
    press_row(&mut rt, 4, Mods::default());
    assert!(rt.press_key("t:h:v"));
    rt.frame();
    assert_eq!(chosen(&rt), [4]);
    let place = rt.state().order.iter().position(|&r| r == 4).unwrap();
    assert!(rt.rect_of("t:r4").is_some());
    // The keys go on from where the row is now.
    rt.focus("t");
    key(&mut rt, "ArrowDown");
    let next = rt.state().order[place + 1] as u64;
    assert_eq!(rt.state().table.active(), Some(next));
}

#[test]
fn a_column_is_resized_by_its_edge_and_stays_between_its_least_and_most() {
    let mut rt = runtime(30, false);
    let edge = rect(&mut rt, "t:h:n:resize");
    let (x, y) = (edge.x + edge.w / 2.0, edge.y + edge.h / 2.0);
    let before = rt.state().table.width(0);
    rt.pointer_down(x, y);
    rt.pointer_move(x + 30.0, y);
    rt.pointer_up(x + 30.0, y);
    rt.frame();
    assert!(
        (rt.state().table.width(0) - before - 30.0).abs() < 1.0,
        "{}",
        rt.state().table.width(0)
    );
    let edge = rect(&mut rt, "t:h:n:resize");
    let (x, y) = (edge.x + edge.w / 2.0, edge.y + edge.h / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_move(x - 900.0, y);
    rt.pointer_up(x - 900.0, y);
    rt.frame();
    assert_eq!(rt.state().table.width(0), 80.0, "least");
    // Alt+Shift and the arrows, from the keyboard, and a tool's steps.
    rt.focus("t:h:n");
    rt.key_down(&KeyEvent::new("ArrowRight").alt().shift());
    assert_eq!(rt.state().table.width(0), 96.0);
    for _ in 0..40 {
        rt.key_down(&KeyEvent::new("ArrowRight").alt().shift());
    }
    assert_eq!(rt.state().table.width(0), 300.0, "most");
    let tree = a11y(&mut rt);
    let edge = find(&tree, "t:h:n:resize").unwrap();
    assert_eq!(edge["name"], "Resize Name");
    assert_eq!(edge["now"], 300.0);
    assert_eq!(edge["min"], 80.0);
    assert_eq!(edge["max"], 300.0);
}

#[test]
fn a_column_is_moved_by_dragging_its_header_and_by_alt_and_the_arrows() {
    let mut rt = runtime(30, false);
    let a = rect(&mut rt, "t:h:n");
    let c = rect(&mut rt, "t:h:g");
    rt.pointer_down(a.x + 20.0, a.y + a.h / 2.0);
    rt.pointer_move(a.x + 60.0, a.y + a.h / 2.0);
    rt.pointer_move(c.x + c.w - 4.0, c.y + c.h / 2.0);
    rt.pointer_up(c.x + c.w - 4.0, c.y + c.h / 2.0);
    rt.frame();
    assert_eq!(rt.state().table.order(), [1, 2, 0]);
    assert!(rt.state().sorts.is_empty(), "a drag is not a press");
    rt.focus("t:h:n");
    rt.key_down(&KeyEvent::new("ArrowLeft").alt());
    assert_eq!(rt.state().table.order(), [1, 0, 2]);
    let tree = a11y(&mut rt);
    assert_eq!(
        find(&tree, "t:h:n").unwrap()["column_index"],
        2,
        "its place is its place now"
    );
    let first = find(&tree, "t:r0").unwrap()["children"][1].clone();
    assert_eq!(first["column_index"], 2);
}

// ---- Editing, and the habits of each platform ----

struct Ed {
    table: TableModel,
    names: Vec<String>,
    edits: Vec<TableEdit>,
    opened: Vec<u64>,
}

fn ed_columns() -> Vec<Column> {
    vec![
        Column::new("n", "Name").width(200.0).editable(true),
        Column::new("v", "Value").width(100.0).editable(true),
    ]
}

fn ed_view(s: &Ed, cx: &Cx) -> El<Ed> {
    let names = s.names.clone();
    col().pad(8.0).child(
        Table::new(
            "e",
            "Names",
            &ed_columns(),
            names.len(),
            |i| i as u64,
            move |_: &Ed, _: &Cx, pos, c| {
                text(if c == 0 {
                    names[pos].clone()
                } else {
                    pos.to_string()
                })
            },
            &s.table,
            |s| &s.table,
            |s| &mut s.table,
        )
        .height(300.0)
        .editor(|s: &Ed, _: &Cx, e| text_field("typed").value(&s.names[e.row]))
        .on_edit(|s: &mut Ed, _, ev| s.edits.push(ev))
        .on_activate(|s: &mut Ed, _, id| s.opened.push(id))
        .build(cx),
    )
}

fn ed_runtime() -> Runtime<Ed> {
    let ed = Ed {
        table: TableModel::new(&ed_columns(), false),
        names: (0..30).map(|i| format!("name {i}")).collect(),
        edits: Vec::new(),
        opened: Vec::new(),
    };
    let mut rt = Runtime::new(ed, ed_view, (500.0, 400.0), 1.0, false);
    rt.frame();
    rt
}

#[test]
fn f2_edits_the_cell_everywhere_and_escape_gives_the_keys_back() {
    let mut rt = ed_runtime();
    rt.focus("e");
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowDown");
    assert!(key(&mut rt, "F2"));
    rt.frame();
    assert_eq!(rt.state().edits, [TableEdit::Begin { row: 1, column: 0 }]);
    assert_eq!(rt.state().table.editing(), Some((1, 0)));
    assert_eq!(focused(&rt), "e:edit", "the editor has the keys");
    assert!(rt.rect_of("e:edit").is_some());
    assert!(key(&mut rt, "Escape"));
    rt.frame();
    assert_eq!(rt.state().edits[1], TableEdit::Cancel { row: 1, column: 0 });
    assert_eq!(rt.state().table.editing(), None);
    assert_eq!(focused(&rt), "e", "the table has them again");
    assert!(rt.rect_of("e:edit").is_none());
}

#[test]
fn keyboard_reveals_and_edits_a_column_beyond_the_viewport() {
    let mut rt = ed_runtime();
    rt.resize((175.0, 400.0), 1.0);
    rt.finish_rows();
    rt.focus("e");
    key(&mut rt, "ArrowDown");
    assert_eq!(rt.scroll_state("e").unwrap().offset.x, 0.0);
    assert!(key(&mut rt, "ArrowRight"));
    rt.finish_rows();
    assert!(rt.scroll_state("e").unwrap().offset.x > 0.0);
    assert!(key(&mut rt, "F2"));
    rt.finish_rows();
    assert_eq!(rt.state().table.editing(), Some((0, 1)));
    assert_eq!(focused(&rt), "e:edit");
}

#[test]
fn enter_opens_the_row_on_windows_and_linux_and_edits_it_on_apple_systems() {
    let mut rt = ed_runtime();
    rt.focus("e");
    key(&mut rt, "ArrowDown");
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert_eq!(rt.state().opened, [0]);
    assert!(rt.state().edits.is_empty());
    let mut rt = ed_runtime();
    rt.set_apple_keys(true);
    rt.focus("e");
    key(&mut rt, "ArrowDown");
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert!(rt.state().opened.is_empty());
    assert_eq!(rt.state().edits, [TableEdit::Begin { row: 0, column: 0 }]);
}

#[test]
fn the_shortcut_key_moves_without_choosing_on_windows_and_jumps_to_the_ends_on_apple_systems() {
    let mut rt = ed_runtime();
    rt.focus("e");
    key(&mut rt, "ArrowDown");
    assert!(rt.key_down(&KeyEvent::new("ArrowDown").cmd()));
    assert!(rt.key_down(&KeyEvent::new("ArrowDown").cmd()));
    rt.frame();
    assert_eq!(rt.state().table.active(), Some(2));
    assert_eq!(
        rt.state()
            .table
            .selection()
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [0],
        "still only the first"
    );
    assert!(rt.key_down(&KeyEvent::new("Space").cmd()));
    assert_eq!(
        rt.state().table.selection().len(),
        1,
        "a single choice takes the new row"
    );
    let mut rt = ed_runtime();
    rt.set_apple_keys(true);
    rt.focus("e");
    key(&mut rt, "ArrowDown");
    assert!(rt.key_down(&KeyEvent::new("ArrowDown").cmd()));
    rt.frame();
    assert_eq!(
        rt.state().table.active(),
        Some(29),
        "Command and Down goes to the last row"
    );
    assert!(rt.key_down(&KeyEvent::new("ArrowUp").cmd()));
    rt.frame();
    assert_eq!(rt.state().table.active(), Some(0));
}
