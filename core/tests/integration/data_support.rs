//! What tables and trees need of the core: the keys held during a press and the habits of the
//! platform's keys, what a tool is told of a grid and a tree, a tool's expand and collapse, the
//! sticky header that a keyboard scroll must clear, and the third of a row a drop lands in.

use accesskit::{Action, ActionRequest, NodeId, TreeId};
use serde_json::Value;
use weft_core::script::{self, Options};
use weft_core::{
    Align, Cx, El, KeyEvent, Mods, Role, Runtime, SortOrder, col, el, list, row, text,
};

#[derive(Default)]
struct Ui {
    pressed: Vec<(Mods, bool)>,
    keyed: Vec<bool>,
    expanded: Vec<bool>,
    chosen: u32,
    drops: Vec<u8>,
    open: bool,
}

fn grid(_: &Ui, _: &Cx) -> El<Ui> {
    let rows = list(
        "g",
        6,
        |i| format!("g:r{i}"),
        |_: &Ui, _: &Cx, i| {
            if i == 0 {
                row()
                    .key("g:r0")
                    .role(Role::Row)
                    .a11y_row_index(0)
                    .child(
                        row()
                            .key("g:h0")
                            .role(Role::ColumnHeader)
                            .label("Name")
                            .a11y_column_index(0)
                            .sort_order(SortOrder::Ascending)
                            .w(100.0)
                            .child(text("Name")),
                    )
                    .child(
                        row()
                            .key("g:h1")
                            .role(Role::ColumnHeader)
                            .label("Size")
                            .a11y_column_index(1)
                            .w(100.0)
                            .child(text("Size")),
                    )
            } else {
                row().role(Role::Row).a11y_row_index(i).child(
                    row()
                        .key(format!("g:r{i}c1"))
                        .role(Role::Cell)
                        .a11y_column_index(1)
                        .w(100.0)
                        .child(text("cell")),
                )
            }
        },
    )
    .role(Role::Grid)
    .label("Files")
    .a11y_grid(6, 2)
    .multiselectable()
    .active_descendant("g:r2")
    .estimate(|_| 30.0);
    col().child(
        el().key("scroller")
            .size(300.0, 200.0)
            .scroll_y()
            .child(rows),
    )
}

fn tree(s: &Ui, _: &Cx) -> El<Ui> {
    col()
        .child(
            list(
                "t",
                3,
                |i| format!("t:i{i}"),
                move |_: &Ui, _: &Cx, i| {
                    let mut item = row()
                        .role(Role::TreeItem)
                        .label(format!("item {i}"))
                        .tree_level(2)
                        .a11y_position(i, 3)
                        .h(24.0)
                        .on_press(|s: &mut Ui| s.chosen += 1)
                        .child(text("x"));
                    if i == 0 {
                        item = item.expanded(false).on_expand(|s: &mut Ui, open| {
                            s.expanded.push(open);
                            s.open = open;
                        });
                    }
                    item
                },
            )
            .role(Role::Tree)
            .label("Outline")
            .estimate(|_| 24.0),
        )
        .child(
            el().key("act")
                .size(20.0, 20.0)
                .focusable()
                .on_press_with(|s: &mut Ui, a| s.pressed.push((a.mods(), a.apple_keys())))
                .on_key_with(|s: &mut Ui, a, _: &KeyEvent| {
                    s.keyed.push(a.apple_keys());
                    true
                }),
        )
        .child(
            col()
                .key("dest")
                .size(100.0, 30.0)
                .on_item_drop(|s: &mut Ui, d| s.drops.push(d.y_third())),
        )
        .child(el().key("src").size(40.0, 20.0).draggable("x"))
        .child(text(if s.open { "open" } else { "shut" }).key("state"))
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().child(grid(s, cx)).child(tree(s, cx))
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::default(), view, (400.0, 700.0), 1.0, false);
    rt.frame();
    rt
}

fn node(rt: &mut Runtime<Ui>, key: &str) -> Value {
    fn find(n: &Value, key: &str) -> Option<Value> {
        if n["key"] == key {
            return Some(n.clone());
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    rt.set_a11y_active(true);
    rt.frame();
    let tree = rt.a11y_json().expect("a tool is attached");
    find(&tree, key).unwrap_or_else(|| panic!("no node with the key {key}"))
}

#[test]
fn a_grid_tells_a_tool_its_size_and_the_place_of_each_row_and_cell_from_one() {
    let mut rt = runtime();
    let g = node(&mut rt, "g");
    assert_eq!(g["role"], "grid");
    assert_eq!(g["row_count"], 6);
    assert_eq!(g["column_count"], 2);
    assert_eq!(g["active"], "g:r2");
    assert!(
        g["states"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == "multiselectable")
    );
    assert_eq!(node(&mut rt, "g:r0")["row_index"], 1);
    assert_eq!(node(&mut rt, "g:r2")["row_index"], 3);
    assert_eq!(node(&mut rt, "g:h1")["column_index"], 2);
    assert_eq!(node(&mut rt, "g:h0")["sort"], "ascending");
    assert_eq!(node(&mut rt, "g:h0")["role"], "column-header");
    let cell = node(&mut rt, "g:r2c1");
    assert_eq!(
        (cell["role"].as_str(), cell["column_index"].as_i64()),
        (Some("cell"), Some(2))
    );
    // A row of a grid has its place as a row, not as an item of a set.
    assert!(
        node(&mut rt, "g:r2")
            .get("set_size")
            .is_none_or(Value::is_null)
    );
}

#[test]
fn an_item_of_a_tree_tells_its_level_its_place_and_whether_it_is_open() {
    let mut rt = runtime();
    let t = node(&mut rt, "t");
    assert_eq!(t["role"], "tree");
    let item = node(&mut rt, "t:i1");
    assert_eq!(item["role"], "tree-item");
    assert_eq!(item["level"], 2);
    assert_eq!(item["position"], 2);
    assert_eq!(item["set_size"], 3);
    let first = node(&mut rt, "t:i0");
    assert!(
        first["states"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == "collapsed")
    );
}

#[test]
fn a_tools_expand_runs_the_handler_that_says_what_it_does_and_not_the_press() {
    let mut rt = runtime();
    let id = NodeId(node(&mut rt, "t:i0")["id"].as_u64().unwrap());
    assert!(
        node(&mut rt, "t:i0")["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "expand"),
        "offered although a press does something else"
    );
    let ask = |rt: &mut Runtime<Ui>, action| {
        rt.a11y_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: id,
            data: None,
        })
    };
    assert!(ask(&mut rt, Action::Expand));
    assert_eq!(rt.state().expanded, [true]);
    assert_eq!(
        rt.state().chosen,
        0,
        "an item that is expanded is not chosen"
    );
    // It says it is shut still (the view did not make it open), so shutting is not asked of it.
    assert!(!ask(&mut rt, Action::Collapse));
}

#[test]
fn a_press_is_told_the_keys_held_and_the_habits_of_the_platform() {
    let mut rt = runtime();
    assert!(rt.press_key("act"));
    assert_eq!(rt.state().pressed[0], (Mods::default(), false));
    let held = Mods {
        shift: true,
        cmd: true,
        ..Mods::default()
    };
    assert!(rt.press_key_with("act", held));
    assert_eq!(rt.state().pressed[1], (held, false));
    rt.set_apple_keys(true);
    assert!(rt.press_key("act"));
    assert!(
        rt.state().pressed[2].1,
        "the press knows it is on an Apple system"
    );
    rt.focus("act");
    rt.key_down(&KeyEvent::new("a"));
    assert_eq!(rt.state().keyed, [true], "so does a key");
    rt.set_apple_keys(false);
    rt.key_down(&KeyEvent::new("a"));
    assert_eq!(rt.state().keyed, [true, false]);
}

#[test]
fn a_script_presses_with_keys_held_and_chooses_the_keys_of_a_platform() {
    let mut rt = runtime();
    let opts = Options::new("keys.weft", std::env::temp_dir());
    script::run(
        &mut rt,
        "keys apple\npress-with act shift cmd\nkeys pc\npress act\n",
        &opts,
    )
    .unwrap();
    let p = &rt.state().pressed;
    assert_eq!(p.len(), 2);
    assert!(p[0].0.shift && p[0].0.cmd && p[0].1);
    assert!(!p[1].0.shift && !p[1].1);
    let err = script::run(&mut rt, "press-with act hyper\n", &opts)
        .unwrap_err()
        .to_string();
    assert!(err.contains("hyper"), "{err}");
    let err = script::run(&mut rt, "keys amiga\n", &opts)
        .unwrap_err()
        .to_string();
    assert!(err.contains("amiga"), "{err}");
}

#[test]
fn a_drop_says_which_third_of_the_target_it_was_in() {
    let mut rt = runtime();
    let dest = rt.rect_of("dest").unwrap();
    let src = rt.rect_of("src").unwrap();
    for (frac, want) in [(0.1_f32, 0_u8), (0.5, 1), (0.9, 2)] {
        let from = (src.x + 5.0, src.y + 5.0);
        let to = (dest.x + 20.0, dest.y + dest.h * frac);
        rt.pointer_down(from.0, from.1);
        rt.pointer_move(from.0 + 8.0, from.1 + 8.0);
        rt.pointer_move(to.0, to.1);
        rt.frame();
        rt.pointer_up(to.0, to.1);
        rt.frame();
        assert_eq!(
            *rt.state().drops.last().unwrap(),
            want,
            "at {frac} of the height"
        );
    }
}

// ---- A header that stays put must not cover the row a key goes to ----

struct Rows;

fn sticky(_: &Rows, _: &Cx) -> El<Rows> {
    let rows = list(
        "l",
        1000,
        |i| format!("r{i}"),
        |_: &Rows, _: &Cx, i| {
            if i == 0 {
                col().h(40.0).child(text("header"))
            } else {
                col().h(30.0).child(text(format!("row {i}")))
            }
        },
    )
    .estimate(|i| if i == 0 { 40.0 } else { 30.0 })
    .sticky_header_rows(1, |_| 0);
    col().child(el().key("sc").size(300.0, 200.0).scroll_y().child(rows))
}

fn visible_below_header(rt: &mut Runtime<Rows>, row: usize) {
    rt.frame();
    rt.frame();
    let sc = rt.rect_of("sc").unwrap();
    let r = rt
        .rect_of(&format!("r{row}"))
        .unwrap_or_else(|| panic!("row {row} is built"));
    assert!(
        r.y >= sc.y + 40.0 - 0.5,
        "row {row} at {} is under the header",
        r.y - sc.y
    );
    assert!(
        r.y + r.h <= sc.y + sc.h + 0.5,
        "row {row} is below the view"
    );
}

#[test]
fn a_row_that_a_key_scrolls_to_clears_the_header_at_the_top_of_the_view() {
    let mut rt = Runtime::new(Rows, sticky, (400.0, 400.0), 1.0, false);
    rt.frame();
    for to in [30_usize, 500, 999, 12] {
        rt.update(|_, a| a.scroll_to_row("l", to, Align::Stretch));
        visible_below_header(&mut rt, to);
    }
    // Brought in from below the view, and then back up, a row that is built: still clear.
    for to in [14_usize, 13, 12, 11, 10] {
        rt.update(|_, a| a.scroll_to_row("l", to, Align::Stretch));
        visible_below_header(&mut rt, to);
    }
    rt.update(|_, a| a.scroll_to_row("l", 400, Align::Start));
    rt.frame();
    rt.frame();
    let (sc, r) = (rt.rect_of("sc").unwrap(), rt.rect_of("r400").unwrap());
    assert!(
        (r.y - (sc.y + 40.0)).abs() < 0.5,
        "a row put at the start is just under the header"
    );
}
