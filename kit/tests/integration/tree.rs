//! Trees: what is built, the keys of each platform, lazy children, moving by dragging, and what a
//! tool is told.

use crate::common;

use accesskit::{Action, ActionRequest, NodeId, TreeId};
use common::{key, node, rect};
use serde_json::Value;
use weft::{Cx, Direction, El, KeyEvent, Runtime, col};
use weft_kit::{CheckTree, CheckTreeNode, FileKind, FileTree, Load, TreeModel, TreeMove, TreeNode};

struct Ui {
    tree: TreeModel,
    loads: Vec<String>,
    moves: Vec<TreeMove>,
    activated: Vec<String>,
    own_activate: bool,
    rtl: bool,
}

fn files() -> Vec<TreeNode> {
    vec![
        FileTree::folder("src", "src"),
        FileTree::folder("docs", "docs"),
        FileTree::file("README.md", "README.md"),
        FileTree::file("logo.png", "logo.png"),
    ]
}

impl Ui {
    fn new() -> Ui {
        let mut tree = TreeModel::new(true);
        tree.set_roots(files());
        tree.set_children(
            "src",
            [
                FileTree::file("src/main.rs", "main.rs"),
                FileTree::folder("src/util", "util"),
                FileTree::file("src/lib.rs", "lib.rs"),
            ],
        );
        tree.set_children("src/util", [FileTree::file("src/util/io.rs", "io.rs")]);
        Ui {
            tree,
            loads: Vec::new(),
            moves: Vec::new(),
            activated: Vec::new(),
            own_activate: false,
            rtl: false,
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let mut tree = FileTree::tree(
        "tr",
        "Files",
        &s.tree,
        |s: &Ui| &s.tree,
        |s: &mut Ui| &mut s.tree,
    )
    .height(300.0)
    .loading_label("Loading")
    .on_load(|s: &mut Ui, _, id| s.loads.push(id))
    .on_move(|s: &mut Ui, _, mv| {
        s.tree.apply_move(&mv);
        s.moves.push(mv);
    });
    if s.own_activate {
        tree = tree.on_activate(|s: &mut Ui, _, id| s.activated.push(id));
    }
    col()
        .pad(8.0)
        .dir(if s.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .child(tree.build(cx))
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (400.0, 400.0), 1.0, false);
    rt.frame();
    rt
}

fn walk(n: &Value, out: &mut Vec<Value>) {
    out.push(n.clone());
    for c in n["children"].as_array().into_iter().flatten() {
        walk(c, out);
    }
}

fn press(rt: &mut Runtime<Ui>, name: &str) -> bool {
    let handled = key(rt, name);
    rt.frame();
    handled
}

fn active(rt: &Runtime<Ui>) -> String {
    rt.state().tree.active().unwrap_or("").to_string()
}

#[test]
fn a_tree_of_a_hundred_thousand_open_items_builds_only_the_rows_in_view() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.tree.set_children(
            "docs",
            (0..100_000).map(|i| TreeNode::leaf(format!("docs/{i}"), format!("note {i}"))),
        );
        s.tree.expand("docs");
    });
    rt.frame();
    assert!(rt.state().tree.rows() > 100_000);
    let built = rt.stats().rows_built;
    assert!(built < 40, "{built} rows built");
    assert!(
        rt.stats().elements_alive < 800,
        "{} elements",
        rt.stats().elements_alive
    );
    rt.wheel(100.0, 100.0, 0.0, -2_000_000.0);
    rt.frame();
    assert!(rt.rect_of("tr:docs").is_none());
}

#[test]
fn right_opens_and_goes_in_and_left_goes_out_and_shuts() {
    let mut rt = runtime();
    rt.focus("tr");
    assert!(press(&mut rt, "ArrowDown"));
    assert_eq!(active(&rt), "src");
    assert!(press(&mut rt, "ArrowRight"));
    assert!(rt.state().tree.is_expanded("src"));
    assert_eq!(active(&rt), "src", "opening does not move");
    assert!(press(&mut rt, "ArrowRight"));
    assert_eq!(active(&rt), "src/main.rs", "an open item is gone into");
    assert!(!press(&mut rt, "ArrowRight"), "nothing is under a file");
    assert!(press(&mut rt, "ArrowLeft"));
    assert_eq!(active(&rt), "src", "Left goes to the item it is in");
    assert!(press(&mut rt, "ArrowLeft"));
    assert!(!rt.state().tree.is_expanded("src"));
    assert!(!press(&mut rt, "ArrowLeft"), "the top has nowhere to go");
    assert_eq!(
        rt.state().tree.selection().iter().collect::<Vec<_>>(),
        ["src"]
    );
}

#[test]
fn in_a_layout_from_the_right_the_arrows_turn_round() {
    let mut rt = runtime();
    rt.update(|s, _| s.rtl = true);
    rt.frame();
    rt.focus("tr");
    press(&mut rt, "ArrowDown");
    assert!(press(&mut rt, "ArrowLeft"));
    assert!(rt.state().tree.is_expanded("src"));
    assert!(press(&mut rt, "ArrowRight"));
    assert!(!rt.state().tree.is_expanded("src"));
}

#[test]
fn children_are_asked_for_once_when_an_item_is_first_opened() {
    let mut rt = runtime();
    rt.focus("tr");
    press(&mut rt, "ArrowDown");
    press(&mut rt, "ArrowDown");
    assert_eq!(active(&rt), "docs");
    let before = rt.state().tree.rows();
    press(&mut rt, "ArrowRight");
    assert_eq!(rt.state().loads, ["docs"]);
    assert_eq!(rt.state().tree.load_state("docs"), Some(Load::Loading));
    assert_eq!(rt.state().tree.rows(), before, "nothing to show yet");
    assert!(
        rt.rect_of("tr:docs:loading").is_some(),
        "a spinner shows it is coming"
    );
    // The answer comes.
    rt.update(|s, _| {
        s.tree.set_children(
            "docs",
            [
                FileTree::file("docs/a.md", "a.md"),
                FileTree::file("docs/b.md", "b.md"),
            ],
        );
    });
    rt.frame();
    assert_eq!(rt.state().tree.rows(), before + 2);
    rt.advance(1.0);
    assert!(rt.rect_of("tr:docs:loading").is_none());
    press(&mut rt, "ArrowLeft");
    press(&mut rt, "ArrowRight");
    assert_eq!(rt.state().loads, ["docs"], "it is not asked twice");
    // A failed load is asked again.
    rt.update(|s, _| {
        s.tree.set_roots(files());
    });
    rt.frame();
    rt.focus("tr");
    press(&mut rt, "ArrowDown");
    press(&mut rt, "ArrowDown");
    press(&mut rt, "ArrowRight");
    rt.update(|s, _| s.tree.load_failed("docs"));
    rt.frame();
    assert_eq!(rt.state().tree.load_state("docs"), Some(Load::Unloaded));
    press(&mut rt, "ArrowDown");
    press(&mut rt, "ArrowUp");
    press(&mut rt, "ArrowRight");
    assert_eq!(rt.state().loads, ["docs", "docs", "docs"]);
}

#[test]
fn a_press_on_the_triangle_opens_an_item_and_a_press_on_the_row_chooses_it() {
    let mut rt = runtime();
    let row = rect(&mut rt, "tr:src");
    rt.pointer_down(row.x + 10.0, row.y + row.h / 2.0);
    rt.pointer_up(row.x + 10.0, row.y + row.h / 2.0);
    rt.frame();
    assert!(rt.state().tree.is_expanded("src"), "single click opens it");
    assert_eq!(rt.state().tree.active(), Some("src"));
    assert!(rt.state().tree.selection().contains(&"src".to_string()));
    rt.pointer_down(row.x + 120.0, row.y + row.h / 2.0);
    rt.pointer_up(row.x + 120.0, row.y + row.h / 2.0);
    rt.frame();
    assert!(rt.state().tree.selection().contains(&"src".to_string()));
    assert!(
        !rt.state().tree.is_expanded("src"),
        "a single press on the branch row toggles it shut"
    );
}

#[test]
fn apple_keys_and_the_others_differ_where_the_platforms_do() {
    // Windows, Linux, the web: * opens everything under an item, + and - open and shut it.
    let mut rt = runtime();
    rt.focus("tr");
    press(&mut rt, "ArrowDown");
    assert!(press(&mut rt, "*"));
    assert!(rt.state().tree.is_expanded("src"));
    assert!(rt.state().tree.is_expanded("src/util"));
    assert!(press(&mut rt, "-"));
    assert!(!rt.state().tree.is_expanded("src"));
    assert!(press(&mut rt, "+"));
    assert!(rt.state().tree.is_expanded("src"));
    let mut rt = runtime();
    rt.set_apple_keys(true);
    rt.focus("tr");
    press(&mut rt, "ArrowDown");
    assert!(!press(&mut rt, "*"), "no such key on Apple's systems");
    // Option and Right opens everything under; Option and Left shuts it all.
    assert!(rt.key_down(&KeyEvent::new("ArrowRight").alt()));
    rt.frame();
    assert!(rt.state().tree.is_expanded("src/util"));
    assert!(rt.key_down(&KeyEvent::new("ArrowLeft").alt()));
    rt.frame();
    assert!(!rt.state().tree.is_expanded("src"));
    // Command and Up goes to the item this is in; Command and Down opens (Enter would not).
    rt.key_down(&KeyEvent::new("ArrowRight"));
    rt.key_down(&KeyEvent::new("ArrowRight"));
    rt.frame();
    assert_eq!(active(&rt), "src/main.rs");
    assert!(rt.key_down(&KeyEvent::new("ArrowUp").cmd()));
    rt.frame();
    assert_eq!(active(&rt), "src");
    assert!(rt.key_down(&KeyEvent::new("ArrowDown").cmd()));
    rt.frame();
    assert!(
        !rt.state().tree.is_expanded("src"),
        "it was open and opening shut it"
    );
}

#[test]
fn enter_runs_what_the_app_says_and_else_opens_and_shuts() {
    let mut rt = runtime();
    rt.focus("tr");
    press(&mut rt, "ArrowDown");
    assert!(press(&mut rt, "Enter"));
    assert!(rt.state().tree.is_expanded("src"));
    assert!(press(&mut rt, "Enter"));
    assert!(!rt.state().tree.is_expanded("src"));
    rt.update(|s, _| s.own_activate = true);
    rt.frame();
    assert!(press(&mut rt, "Enter"));
    assert_eq!(rt.state().activated, ["src"]);
    assert!(!rt.state().tree.is_expanded("src"));
}

#[test]
fn typing_a_letter_goes_to_the_next_item_that_starts_with_it() {
    let mut rt = runtime();
    rt.focus("tr");
    assert!(press(&mut rt, "l"));
    assert_eq!(active(&rt), "logo.png");
    assert!(press(&mut rt, "r"));
    assert_eq!(active(&rt), "README.md", "any case");
    assert!(!press(&mut rt, "q"));
    assert_eq!(active(&rt), "README.md");
}

#[test]
fn shift_grows_the_choice_and_the_shortcut_key_moves_without_choosing() {
    let mut rt = runtime();
    rt.focus("tr");
    press(&mut rt, "ArrowDown");
    rt.key_down(&KeyEvent::new("ArrowDown").shift());
    rt.key_down(&KeyEvent::new("ArrowDown").shift());
    rt.frame();
    let chosen =
        |rt: &Runtime<Ui>| -> Vec<String> { rt.state().tree.selection().iter().cloned().collect() };
    assert_eq!(chosen(&rt), ["README.md", "docs", "src"]);
    rt.key_down(&KeyEvent::new("ArrowUp"));
    rt.frame();
    assert_eq!(chosen(&rt), ["docs"]);
    rt.key_down(&KeyEvent::new("ArrowDown").cmd());
    rt.frame();
    assert_eq!(active(&rt), "README.md");
    assert_eq!(
        chosen(&rt),
        ["docs"],
        "Control and an arrow moves only the keys"
    );
    assert!(rt.key_down(&KeyEvent::new("Space").cmd()));
    assert_eq!(chosen(&rt), ["README.md", "docs"]);
}

fn drag(rt: &mut Runtime<Ui>, from: &str, to: &str, frac: f32) {
    let a = rect(rt, from);
    let b = rect(rt, to);
    let (x, y) = (b.x + 60.0, b.y + b.h * frac);
    rt.pointer_down(a.x + 60.0, a.y + a.h / 2.0);
    rt.pointer_move(a.x + 60.0, a.y + a.h / 2.0 + 12.0);
    rt.pointer_move(x, y);
    rt.frame();
    rt.pointer_move(x, y + 0.5);
    rt.pointer_up(x, y + 0.5);
    rt.frame();
}

#[test]
fn an_item_dropped_on_the_edge_of_a_row_goes_beside_it_and_on_a_branch_goes_in() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.tree.expand("src");
        s.tree.expand("src/util");
    });
    rt.frame();
    // The opened rows unfold; drops land on the rows where they rest.
    rt.advance(1.0);
    // Onto the middle of a branch: into it, at the end.
    drag(&mut rt, "tr:src/lib.rs", "tr:src/util", 0.5);
    assert_eq!(
        rt.state().moves,
        [TreeMove {
            id: "src/lib.rs".into(),
            parent: Some("src/util".into()),
            index: 1
        }]
    );
    assert_eq!(
        rt.state().tree.children("src/util").unwrap(),
        ["src/util/io.rs", "src/lib.rs"]
    );
    // The top of a row: before it, at the top level.
    drag(&mut rt, "tr:src/main.rs", "tr:README.md", 0.1);
    assert_eq!(
        rt.state().moves[1],
        TreeMove {
            id: "src/main.rs".into(),
            parent: None,
            index: 2
        }
    );
    assert_eq!(
        rt.state().tree.top(),
        ["src", "docs", "src/main.rs", "README.md", "logo.png"]
    );
    // The bottom of a row: after it.
    drag(&mut rt, "tr:logo.png", "tr:src", 0.9);
    assert_eq!(rt.state().tree.top()[1], "logo.png");
}

#[test]
fn an_item_cannot_be_dropped_into_itself_or_where_it_already_is() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.tree.expand("src");
        s.tree.expand("src/util");
    });
    rt.frame();
    // The opened rows unfold; drops land on the rows where they rest.
    rt.advance(1.0);
    drag(&mut rt, "tr:src", "tr:src/util", 0.5);
    assert!(
        rt.state().moves.is_empty(),
        "a branch does not go into what is under it"
    );
    drag(&mut rt, "tr:src/main.rs", "tr:src/util", 0.1);
    assert!(
        rt.state().moves.is_empty(),
        "before the item after it is where it is"
    );
}

#[test]
fn alt_and_the_arrows_move_the_item_the_keys_are_on() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.tree.expand("src");
        s.tree.set_active("src/util");
    });
    rt.frame();
    rt.focus("tr");
    assert!(rt.key_down(&KeyEvent::new("ArrowUp").alt()));
    rt.frame();
    assert_eq!(
        rt.state().tree.children("src").unwrap(),
        ["src/util", "src/main.rs", "src/lib.rs"]
    );
    assert!(
        !rt.key_down(&KeyEvent::new("ArrowRight").alt()),
        "no item before it to go into"
    );
    rt.update(|s, _| {
        s.tree.set_active("src/main.rs");
    });
    assert!(
        rt.key_down(&KeyEvent::new("ArrowRight").alt()),
        "into the one before it"
    );
    rt.frame();
    assert_eq!(
        rt.state().tree.children("src/util").unwrap(),
        ["src/util/io.rs", "src/main.rs"]
    );
    assert!(
        rt.key_down(&KeyEvent::new("ArrowLeft").alt()),
        "out, to just after what it was in"
    );
    rt.frame();
    assert_eq!(
        rt.state().tree.children("src").unwrap(),
        ["src/util", "src/main.rs", "src/lib.rs"]
    );
    assert_eq!(rt.state().moves.len(), 3);
}

#[test]
fn a_tool_is_told_the_level_the_place_and_whether_an_item_is_open() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.tree.expand("src");
        s.tree.set_active("src/util");
    });
    rt.frame();
    let tree = node(&mut rt, "tr");
    assert_eq!(tree["role"], "tree");
    assert_eq!(tree["name"], "Files");
    assert_eq!(tree["active"], "tr:src/util");
    let src = node(&mut rt, "tr:src");
    assert_eq!(src["role"], "tree-item");
    assert_eq!(src["level"], 1);
    assert_eq!(src["position"], 1);
    assert_eq!(src["set_size"], 4);
    assert!(common::has(&src, "expanded"));
    let util = node(&mut rt, "tr:src/util");
    assert_eq!(util["level"], 2);
    assert_eq!(util["position"], 2);
    assert_eq!(util["set_size"], 3);
    assert!(common::has(&util, "collapsed"));
    let docs = node(&mut rt, "tr:docs");
    assert!(common::has(&docs, "collapsed"));
    let readme = node(&mut rt, "tr:README.md");
    assert!(!common::has(&readme, "expanded") && !common::has(&readme, "collapsed"));
    let mut all = Vec::new();
    walk(&tree, &mut all);
    assert!(all.iter().any(|n| n["key"] == "tr:src/lib.rs"));
}

#[test]
fn a_tool_that_expands_an_item_opens_it_without_choosing_it() {
    let mut rt = runtime();
    let id = NodeId(node(&mut rt, "tr:src")["id"].as_u64().unwrap());
    assert!(rt.a11y_action(ActionRequest {
        action: Action::Expand,
        target_tree: TreeId::ROOT,
        target_node: id,
        data: None,
    }));
    rt.frame();
    assert!(rt.state().tree.is_expanded("src"));
    assert!(rt.state().tree.selection().is_empty());
}

#[test]
fn files_are_drawn_by_their_kind_and_listed_folders_first_with_numbers_in_order() {
    assert_eq!(FileKind::of("a.png"), FileKind::Image);
    let mut nodes = vec![
        FileTree::file("f10", "file10.txt"),
        FileTree::file("f2", "File2.txt"),
        FileTree::folder("z", "zeta"),
        FileTree::file("f1", "file1.txt"),
        FileTree::folder("a", "Alpha"),
    ];
    FileTree::sort(&mut nodes);
    let ids: Vec<&str> = nodes.iter().map(TreeNode::id).collect();
    assert_eq!(ids, ["a", "z", "f1", "f2", "f10"]);
    assert_eq!(nodes[0].file_kind(), Some(FileKind::Folder));
}

// ---- CheckTree ----

struct ReadOnly {
    open: Vec<String>,
}

fn read_only(s: &ReadOnly, cx: &Cx) -> El<ReadOnly> {
    let roots = [CheckTreeNode::new("ui", "UI").children([CheckTreeNode::new("a", "Buttons")])];
    col().child(
        CheckTree::new("ct", roots, s.open.clone(), &Default::default())
            .on_toggle_expand(|s: &mut ReadOnly, _, id| {
                if let Some(at) = s.open.iter().position(|o| *o == id) {
                    s.open.remove(at);
                } else {
                    s.open.push(id);
                }
            })
            .build(cx),
    )
}

#[test]
fn a_read_only_check_tree_box_does_nothing_and_its_branch_stays_open() {
    let mut rt = Runtime::new(
        ReadOnly {
            open: vec!["ui".into()],
        },
        read_only,
        (400.0, 400.0),
        1.0,
        false,
    );
    rt.frame();
    let target_node = NodeId(node(&mut rt, "ct:cb:ui")["id"].as_u64().unwrap());
    assert!(
        !rt.a11y_action(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node,
            data: None,
        }),
        "a tool can't click a box that can't change"
    );
    let at = rect(&mut rt, "ct:cb:ui");
    let (x, y) = (at.x + at.w / 2.0, at.y + at.h / 2.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    assert_eq!(
        rt.state().open,
        ["ui"],
        "a press on the box doesn't fold the branch"
    );
    assert!(rt.press_key("ct:row:ui"));
    assert!(rt.state().open.is_empty(), "a press on the row does");
}

#[test]
fn new_items_forget_the_branch_that_was_being_opened() {
    let mut tree = TreeModel::new(false);
    tree.set_roots(files());
    tree.expand("docs");
    tree.set_roots([FileTree::file("a", "a")]);
    assert_eq!(tree.rows(), 1);
}
