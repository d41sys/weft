//! The Content pages that hold many items: Table, Tree (and FileTree), TreeTable and CheckTree.

use std::cmp::Ordering;

use weft::{Builtin, Cx, El, col, row};
use weft_kit::{
    ButtonSize, CheckTree, CheckTreeNode, Column, FileTree, InputSize, Segmented, Table, TableEdit,
    TableStyle, Text, TextInk, TextInput, Tone, Tree, TreeModel, TreeNode, TreeTable, TreeTableRow,
    TypeSize, TypeWeight, sort_rows,
};

use super::ContentState;
use crate::App;
use crate::doc::{DocPage, Example, readout};

/// A row of the crates table.
pub struct Crate {
    name: String,
    layer: &'static str,
    lines: u32,
    deps: u32,
}

pub fn crates() -> Vec<Crate> {
    [
        ("weft-core", "Core", 18_400, 6),
        ("weft-kit", "Kit", 24_600, 9),
        ("weft-text", "Text", 9_100, 4),
        ("weft-gfx", "Graphics", 14_200, 7),
        ("weft-md", "Markdown", 6_300, 3),
        ("weft-anim", "Motion", 3_800, 1),
        ("weft-edit", "Editing", 7_900, 5),
        ("weft-platform", "Platform", 21_700, 12),
        ("weft-cli", "Tools", 2_400, 8),
        ("weft-mobile", "Platform", 5_600, 6),
    ]
    .into_iter()
    .map(|(name, layer, lines, deps)| Crate {
        name: name.into(),
        layer,
        lines,
        deps,
    })
    .collect()
}

pub fn crate_columns() -> Vec<Column> {
    vec![
        Column::new("name", "Name")
            .width(220.0)
            .range(120.0, 360.0)
            .editable(true),
        Column::new("layer", "Layer").width(150.0),
        Column::new("lines", "Lines").width(120.0).numeric(),
        Column::new("deps", "Dependencies").width(140.0).numeric(),
    ]
}

const CUSTOMERS: [&str; 8] = [
    "Northwind",
    "Acme",
    "Globex",
    "Initech",
    "Umbrella",
    "Hooli",
    "Stark",
    "Wayne",
];
const STATUSES: [&str; 4] = ["Paid", "Pending", "Refunded", "Shipped"];
const ORDERS: usize = 48;

pub fn order_columns() -> Vec<Column> {
    vec![
        Column::new("order", "Order").width(120.0).sortable(false),
        Column::new("customer", "Customer")
            .width(200.0)
            .sortable(false),
        Column::new("status", "Status").width(140.0).sortable(false),
        Column::new("total", "Total")
            .width(120.0)
            .numeric()
            .sortable(false),
    ]
}

/// The words of a cell of the orders table: made from the row's number, so there is nothing to
/// keep.
fn order_cell(row: usize, column: usize) -> String {
    match column {
        0 => format!("#{}", 1001 + row),
        1 => CUSTOMERS[(row * 5 + 3) % CUSTOMERS.len()].into(),
        2 => STATUSES[(row * 7 + 1) % STATUSES.len()].into(),
        _ => format!("${}.{:02}", 40 + (row * 37) % 900, (row * 13) % 100),
    }
}

fn outline() -> Vec<TreeNode> {
    vec![
        TreeNode::branch("intro", "Introduction").detail("2"),
        TreeNode::branch("parts", "Parts").detail("3"),
        TreeNode::branch("later", "Later chapters").detail("loads"),
        TreeNode::leaf("index", "Index"),
    ]
}

fn outline_children(id: &str) -> Vec<TreeNode> {
    match id {
        "intro" => vec![
            TreeNode::leaf("intro/why", "Why this book"),
            TreeNode::leaf("intro/how", "How to read it"),
        ],
        "parts" => vec![
            TreeNode::branch("parts/one", "Part one"),
            TreeNode::leaf("parts/two", "Part two"),
            TreeNode::leaf("parts/three", "Part three"),
        ],
        "parts/one" => vec![
            TreeNode::leaf("parts/one/a", "First steps"),
            TreeNode::leaf("parts/one/b", "Second steps"),
        ],
        "later" => vec![
            TreeNode::leaf("later/a", "Seven"),
            TreeNode::leaf("later/b", "Eight"),
            TreeNode::leaf("later/c", "Nine"),
        ],
        _ => Vec::new(),
    }
}

pub fn outline_model() -> TreeModel {
    let mut m = TreeModel::new(false);
    m.set_roots(outline());
    for id in ["intro", "parts", "parts/one"] {
        m.set_children(id, outline_children(id));
    }
    m.expand("parts");
    m
}

fn file_children(id: &str) -> Vec<TreeNode> {
    let mut kids = match id {
        "src" => vec![
            FileTree::file("src/main.rs", "main.rs").detail("3 KB"),
            FileTree::file("src/lib.rs", "lib.rs").detail("12 KB"),
            FileTree::folder("src/ui", "ui"),
            FileTree::file("src/data.json", "data.json").detail("48 KB"),
        ],
        "src/ui" => vec![
            FileTree::file("src/ui/button.rs", "button.rs").detail("5 KB"),
            FileTree::file("src/ui/table.rs", "table.rs").detail("31 KB"),
        ],
        "assets" => vec![
            FileTree::file("assets/logo.png", "logo.png").detail("18 KB"),
            FileTree::file("assets/intro.mp4", "intro.mp4").detail("2.4 MB"),
            FileTree::file("assets/theme.toml", "theme.toml").detail("1 KB"),
            FileTree::file("assets/chime.wav", "chime.wav").detail("220 KB"),
        ],
        _ => Vec::new(),
    };
    FileTree::sort(&mut kids);
    kids
}

pub fn files_model() -> TreeModel {
    let mut top = vec![
        FileTree::folder("src", "src"),
        FileTree::folder("assets", "assets"),
        FileTree::file("README.md", "README.md").detail("4 KB"),
        FileTree::file("Cargo.toml", "Cargo.toml").detail("1 KB"),
    ];
    FileTree::sort(&mut top);
    let mut m = TreeModel::new(true);
    m.set_roots(top);
    m.set_children("src", file_children("src"));
    m.expand("src");
    m
}

fn sort_crates(st: &mut ContentState) {
    let sort = st.crates_table.sort();
    let rows = &st.crates;
    sort_rows(&mut st.crates_order, sort, |a, b, col| match col {
        0 => rows[a].name.cmp(&rows[b].name),
        1 => rows[a].layer.cmp(rows[b].layer),
        2 => rows[a].lines.cmp(&rows[b].lines),
        3 => rows[a].deps.cmp(&rows[b].deps),
        _ => Ordering::Equal,
    });
}

fn cell_text(cx: &Cx, words: String, column: usize) -> El<App> {
    match column {
        0 => Text::new(words)
            .size(TypeSize::Sm)
            .weight(TypeWeight::Medium)
            .ink(TextInk::Strong)
            .build(cx),
        1 => Text::new(words).size(TypeSize::Sm).build(cx),
        _ => Text::new(words)
            .size(TypeSize::Xs)
            .ink(TextInk::Muted)
            .mono(true)
            .build(cx),
    }
}

pub fn table(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    let ids = st.crates_order.clone();
    let crates = Table::new(
        "table-crates-grid",
        "Crates",
        &crate_columns(),
        st.crates_order.len(),
        move |pos| ids[pos] as u64,
        |s: &App, cx: &Cx, pos, column| {
            let st = &s.foundation_layout.content;
            let c = &st.crates[st.crates_order[pos]];
            let words = match column {
                0 => c.name.clone(),
                1 => c.layer.to_string(),
                2 => c.lines.to_string(),
                _ => c.deps.to_string(),
            };
            cell_text(cx, words, column)
        },
        &st.crates_table,
        |s: &App| &s.foundation_layout.content.crates_table,
        |s: &mut App| &mut s.foundation_layout.content.crates_table,
    )
    .height(300.0)
    .resize_label("Resize")
    .editor(|s: &App, cx: &Cx, _| {
        TextInput::new(
            "table-crates-edit",
            "Name",
            s.foundation_layout.content.crates_edit.clone(),
        )
        .size(InputSize::Small)
        .on_change(|s: &mut App, _, v| s.foundation_layout.content.crates_edit = v)
        .on_submit(|s: &mut App, a| {
            let st = &mut s.foundation_layout.content;
            if let Some((id, 0)) = st.crates_table.end_edit() {
                st.crates[id as usize].name = st.crates_edit.clone();
                st.crates_note = format!("Renamed to {}", st.crates_edit);
            }
            a.focus("table-crates-grid");
        })
        .build(cx)
    })
    .on_edit(|s: &mut App, _, ev| {
        let st = &mut s.foundation_layout.content;
        if let TableEdit::Begin { row, .. } = ev {
            st.crates_edit = st.crates[row as usize].name.clone();
        }
    })
    .on_sort(|s: &mut App, _, _, _| sort_crates(&mut s.foundation_layout.content))
    .on_select(|s: &mut App, _| {
        let st = &mut s.foundation_layout.content;
        st.crates_note = format!("{} chosen", st.crates_table.selection().len());
    })
    .on_activate(|s: &mut App, _, id| {
        let st = &mut s.foundation_layout.content;
        st.crates_note = format!("Opened {}", st.crates[id as usize].name);
    })
    .build(cx);

    let orders = Table::new(
        "table-orders-grid",
        "Orders",
        &order_columns(),
        ORDERS,
        |pos| pos as u64,
        |_: &App, cx: &Cx, pos, column| cell_text(cx, order_cell(pos, column), column),
        &st.orders_table,
        |s: &App| &s.foundation_layout.content.orders_table,
        |s: &mut App| &mut s.foundation_layout.content.orders_table,
    )
    .height(260.0)
    .search("Search orders", "Customer or status")
    .filter(|query| {
        let q = query.to_lowercase();
        (0..ORDERS)
            .filter(|&r| (1..3).any(|c| order_cell(r, c).to_lowercase().contains(&q)))
            .collect()
    })
    .paginate(8)
    .page_labels("Previous", "Next")
    .column_menu("Columns")
    .empty_label("No orders match")
    .build(cx);

    let style = TableStyle::ALL[st.table_style];
    let styled = Table::new(
        "table-styled-grid",
        "Recent orders",
        &order_columns(),
        6,
        |pos| pos as u64,
        |_: &App, cx: &Cx, pos, column| cell_text(cx, order_cell(pos, column), column),
        &st.styled_table,
        |s: &App| &s.foundation_layout.content.styled_table,
        |s: &mut App| &mut s.foundation_layout.content.styled_table,
    )
    .style(style)
    .height(268.0)
    .build(cx);
    let styles = Segmented::new(
        "table-style",
        "Style",
        TableStyle::ALL.map(|s| format!("{s:?}")),
    )
    .size(ButtonSize::Small)
    .selected(Some(st.table_style))
    .on_select(|s: &mut App, _, i| s.foundation_layout.content.table_style = i)
    .build(cx);

    DocPage::of("table")
        .example(
            Example::new(
                "table-styles",
                "Styles",
                col().w_full().gap(t.spacing.s3).child(styles).child(styled),
            )
            .description("Eight ways to draw the same table, each from the colours of the theme.")
            .code(
                r#"Table::new("orders", "Orders", &columns, rows, id, cell, &s.table, get, get_mut)
    .style(TableStyle::Striped)
    .build(cx)"#,
            )
            .note("Plain has no frame, for a table inside a card; Cards sets the rows apart.")
            .note("TreeTable takes the same style."),
        )
        .example(
            Example::new(
                "table-crates",
                "Sort, choose, resize and edit",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(crates)
                    .child(readout(cx, "table-crates-note", st.crates_note.clone())),
            )
            .description(
                "Press a title to sort, drag its edge to resize and the title to move it; \
                 Shift and Cmd or Ctrl choose more rows, F2 or a double press edits a name.",
            )
            .code(
                r#"Table::new(
    "crates", "Crates", &columns, s.order.len(),
    move |pos| ids[pos] as u64,
    |s: &App, cx: &Cx, pos, column| cell(s, cx, pos, column),
    &s.table, |s: &App| &s.table, |s: &mut App| &mut s.table,
)
.height(300.0)
.editor(|s: &App, cx: &Cx, _| TextInput::new("edit", "Name", s.edit.clone()).build(cx))
.on_sort(|s: &mut App, _, _, _| sort_rows(&mut s.order, s.table.sort(), compare))
.on_select(|s: &mut App, _| s.note = format!("{} chosen", s.table.selection().len()))
.build(cx)"#,
            )
            .note("The app owns the rows and their order; the TableModel keeps widths, sort and choice.")
            .note("Only rows in view are built, so a table of 100,000 rows costs what one of 20 does."),
        )
        .example(
            Example::new(
                "table-orders",
                "Search, pages and a column menu",
                orders,
            )
            .description("A search field, eight rows a page and a menu to hide columns, all kept in the model.")
            .code(
                r#"Table::new("orders", "Orders", &columns, 48, |pos| pos as u64, cell, &s.orders, get, get_mut)
    .search("Search orders", "Customer or status")
    .filter(|query| rows_that_match(query))
    .paginate(8)
    .page_labels("Previous", "Next")
    .column_menu("Columns")
    .empty_label("No orders match")
    .build(cx)"#,
            )
            .note("filter is asked only while the field holds something."),
        )
        .build(s, cx)
}

pub fn tree(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    let outline = Tree::new(
        "tree-outline-tree",
        "Outline",
        &st.outline,
        |s: &App| &s.foundation_layout.content.outline,
        |s: &mut App| &mut s.foundation_layout.content.outline,
    )
    .height(240.0)
    .loading_label("Loading")
    .on_load(|s: &mut App, _, id| {
        let st = &mut s.foundation_layout.content;
        st.outline.set_children(&id, outline_children(&id));
        st.tree_note = format!("Loaded {id}");
    })
    .on_move(|s: &mut App, _, mv| {
        let st = &mut s.foundation_layout.content;
        st.tree_note = format!("Moved {}", mv.id);
        st.outline.apply_move(&mv);
    })
    .on_activate(|s: &mut App, _, id| {
        s.foundation_layout.content.tree_note = format!("Opened {id}")
    })
    .build(cx);
    let files = FileTree::tree(
        "tree-files-tree",
        "Project files",
        &st.files,
        |s: &App| &s.foundation_layout.content.files,
        |s: &mut App| &mut s.foundation_layout.content.files,
    )
    .height(240.0)
    .loading_label("Loading")
    .on_load(|s: &mut App, _, id| {
        s.foundation_layout
            .content
            .files
            .set_children(&id, file_children(&id));
    })
    .on_move(|s: &mut App, _, mv| {
        let st = &mut s.foundation_layout.content;
        st.tree_note = format!("Moved {}", mv.id);
        st.files.apply_move(&mv);
    })
    .on_select(|s: &mut App, _| {
        let st = &mut s.foundation_layout.content;
        st.tree_note = format!("Files chosen: {}", st.files.selection().len());
    })
    .build(cx);
    DocPage::of("tree")
        .example(
            Example::new(
                "tree-outline",
                "Tree",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(outline)
                    .child(readout(cx, "tree-note", st.tree_note.clone())),
            )
            .description(
                "Branches open on a press or Right; \"Later chapters\" asks the app for its items the first time.",
            )
            .code(
                r#"Tree::new("outline", "Outline", &s.outline, |s: &App| &s.outline, |s: &mut App| &mut s.outline)
    .height(240.0)
    .loading_label("Loading")
    .on_load(|s: &mut App, _, id| s.fetch_children(id))
    .on_move(|s: &mut App, _, mv| { s.outline.apply_move(&mv); })
    .build(cx)"#,
            )
            .note("on_load may answer later: the branch shows a spinner until set_children gives it items.")
            .note("Drag a row, or Alt with Up and Down, to move it."),
        )
        .example(
            Example::new("tree-files", "FileTree", files)
                .description(
                    "A tree that draws its items as files and folders, with several chosen at once.",
                )
                .code(
                    r#"let mut m = TreeModel::new(true);
m.set_roots([FileTree::folder("src", "src"), FileTree::file("README.md", "README.md")]);

FileTree::tree("files", "Project files", &s.files, |s: &App| &s.files, |s: &mut App| &mut s.files)
    .on_load(|s: &mut App, _, id| s.files.set_children(&id, list_dir(&id)))
    .build(cx)"#,
                )
                .note("FileTree::sort puts folders first and orders names as people read them."),
        )
        .build(s, cx)
}

pub fn tree_table(s: &App, cx: &Cx) -> El<App> {
    let st = &s.foundation_layout.content;
    let rows = [
        TreeTableRow::new("core", "weft-core", ["24", "18.4k"])
            .icon(Builtin::Folder)
            .badge("0 unsafe", Tone::Success)
            .children([
                TreeTableRow::new("paint", "paint.rs", ["1", "2.1k"]).icon(Builtin::CodeXml),
                TreeTableRow::new("layout", "layout.rs", ["1", "1.9k"]).icon(Builtin::CodeXml),
            ]),
        TreeTableRow::new("kit", "weft-kit", ["78", "24.6k"])
            .icon(Builtin::Blocks)
            .badge("300+ parts", Tone::Accent)
            .children([
                TreeTableRow::new("table", "table.rs", ["1", "1.6k"]).icon(Builtin::CodeXml),
                TreeTableRow::new("tree", "tree.rs", ["1", "1.4k"]).icon(Builtin::CodeXml),
            ]),
        TreeTableRow::new("md", "weft-md", ["14", "9.8k"]).icon(Builtin::BookOpen),
    ];
    DocPage::of("tree-table")
        .example(
            Example::new(
                "tree-table-basic",
                "Nested rows",
                TreeTable::new(
                    "tree-table-grid",
                    ["Module", "Files", "Lines"],
                    rows,
                    st.tree_table_open.iter().cloned(),
                )
                .on_toggle(|s: &mut App, _, id| {
                    let open = &mut s.foundation_layout.content.tree_table_open;
                    if let Some(i) = open.iter().position(|x| *x == id) {
                        open.remove(i);
                    } else {
                        open.push(id);
                    }
                })
                .build(cx),
            )
            .description(
                "A press on a row with children opens or closes it; the app keeps which are open.",
            )
            .code(
                r#"TreeTable::new(
    "modules",
    ["Module", "Files", "Lines"],
    [TreeTableRow::new("kit", "weft-kit", ["78", "24.6k"])
        .icon(Builtin::Blocks)
        .badge("300+ parts", Tone::Accent)
        .children([TreeTableRow::new("table", "table.rs", ["1", "1.6k"])])],
    s.open.iter().cloned(),
)
.on_toggle(|s: &mut App, _, id| s.toggle_open(id))
.build(cx)"#,
            )
            .note("For thousands of rows, sorting or editing, use Table or Tree."),
        )
        .build(s, cx)
}

fn check_nodes() -> Vec<CheckTreeNode> {
    vec![
        CheckTreeNode::new("crates", "Workspace crates")
            .icon(Builtin::Folder)
            .children([
                CheckTreeNode::new("core", "weft-core").icon(Builtin::CodeXml),
                CheckTreeNode::new("kit", "weft-kit").icon(Builtin::Blocks),
                CheckTreeNode::new("md", "weft-md").icon(Builtin::BookOpen),
            ]),
        CheckTreeNode::new("targets", "Targets")
            .icon(Builtin::Compass)
            .children([
                CheckTreeNode::new("metal", "macOS Metal").icon(Builtin::Zap),
                CheckTreeNode::new("vulkan", "Linux Vulkan").icon(Builtin::SquareTerminal),
                CheckTreeNode::new("web", "Web").icon(Builtin::Globe),
            ]),
    ]
}

pub fn check_tree(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    let mut picked: Vec<&str> = st.checked.iter().map(String::as_str).collect();
    picked.sort_unstable();
    DocPage::of("check-tree")
        .example(
            Example::new(
                "check-tree-basic",
                "Tri-state checks",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        CheckTree::new(
                            "check-tree-tree",
                            check_nodes(),
                            st.check_open.iter().cloned(),
                            &st.checked,
                        )
                        .on_toggle_expand(|s: &mut App, _, id| {
                            let open = &mut s.foundation_layout.content.check_open;
                            if let Some(i) = open.iter().position(|x| *x == id) {
                                open.remove(i);
                            } else {
                                open.push(id);
                            }
                        })
                        .on_change(|s: &mut App, _, next| s.foundation_layout.content.checked = next)
                        .build(cx),
                    )
                    .child(
                        row().child(readout(
                            cx,
                            "check-tree-note",
                            format!("Checked: {}", if picked.is_empty() { "none".into() } else { picked.join(", ") }),
                        )),
                    ),
            )
            .description("A branch is on, off or mixed from its leaves; checking it checks them all.")
            .code(
                r#"CheckTree::new(
    "build",
    [CheckTreeNode::new("crates", "Workspace crates").children([
        CheckTreeNode::new("core", "weft-core"),
        CheckTreeNode::new("kit", "weft-kit"),
    ])],
    s.open.iter().cloned(),
    &s.checked,
)
.on_toggle_expand(|s: &mut App, _, id| s.toggle_open(id))
.on_change(|s: &mut App, _, next| s.checked = next)
.build(cx)"#,
            )
            .note("The app keeps the checked leaves; toggle_check_node works out the next set without a tree.")
            .note("A row is one rounded fill under the pointer; a press anywhere on a branch's row but its checkbox opens or closes it."),
        )
        .build(s, cx)
}
