//! Data: a table of a hundred thousand rows, two trees (one of files, one that loads a branch when it
//! is opened), and a diff with its comments.

use std::cmp::Ordering;

use weft::{Align, Cx, El, Family, col, row, text, text_field};
use weft_kit::{
    Column, Comment, Diff, DiffLabels, DiffMode, DiffModel, FileTree, Segmented, Side, Table,
    TableEdit, TableModel, Tree, TreeModel, TreeNode, sort_rows,
};

use super::{readout, specimen};
use crate::Kit;

const ROWS: usize = 100_000;

/// A row of the table: what the person sees of a file.
pub struct Item {
    name: String,
    kind: &'static str,
    size: u64,
    /// Days since 2024-01-01.
    day: u32,
}

const WORDS: [&str; 12] = [
    "alpha", "bridge", "canvas", "delta", "ember", "forest", "garden", "harbor", "island",
    "jungle", "kernel", "lantern",
];
const KINDS: [&str; 4] = ["Document", "Image", "Archive", "Code"];

fn items() -> Vec<Item> {
    (0..ROWS)
        .map(|i| {
            // Numbers that look scattered and are the same every time.
            let h = (i as u64).wrapping_mul(2_654_435_761) % 1_000_003;
            Item {
                name: format!("{}-{i:05}", WORDS[(h % 12) as usize]),
                kind: KINDS[(h / 12 % 4) as usize],
                size: (h * 37) % 9_000_000 + 1_000,
                day: (h % 700) as u32,
            }
        })
        .collect()
}

fn size_text(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0)
    } else {
        format!("{} KB", bytes.div_ceil(1000))
    }
}

/// The date of a day number, as `2024-03-09`.
fn date_text(day: u32) -> String {
    const MONTHS: [u32; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let (mut year, mut left) = (2024, day);
    loop {
        let leap = year % 4 == 0;
        let len = if leap { 366 } else { 365 };
        if left < len {
            break;
        }
        left -= len;
        year += 1;
    }
    let mut month = 0;
    while month < 11 {
        let mut len = MONTHS[month];
        if month == 1 && year % 4 != 0 {
            len -= 1;
        }
        if left < len {
            break;
        }
        left -= len;
        month += 1;
    }
    format!("{year}-{:02}-{:02}", month + 1, left + 1)
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("name", "Name")
            .width(300.0)
            .range(110.0, 460.0)
            .editable(true),
        Column::new("kind", "Kind").width(150.0),
        Column::new("size", "Size").width(130.0).numeric(),
        Column::new("modified", "Modified").width(180.0),
    ]
}

const OLD: &str = "\
use std::collections::HashMap;

/// A cache of the lines of a file.
pub struct Cache {
    lines: HashMap<usize, String>,
    hits: u32,
}

impl Cache {
    pub fn new() -> Cache {
        Cache {
            lines: HashMap::new(),
            hits: 0,
        }
    }

    pub fn get(&mut self, n: usize) -> Option<&String> {
        let found = self.lines.get(&n);
        if found.is_some() {
            self.hits += 1;
        }
        found
    }

    pub fn put(&mut self, n: usize, line: String) {
        self.lines.insert(n, line);
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.hits = 0;
    }

    pub fn ratio(&self, asked: u32) -> f32 {
        self.hits as f32 / asked as f32
    }
}
";

const NEW: &str = "\
use std::collections::HashMap;

/// A cache of the lines of a file, with a limit.
pub struct Cache {
    lines: HashMap<usize, String>,
    hits: u32,
    limit: usize,
}

impl Cache {
    pub fn new(limit: usize) -> Cache {
        Cache {
            lines: HashMap::new(),
            hits: 0,
            limit,
        }
    }

    pub fn get(&mut self, n: usize) -> Option<&String> {
        let found = self.lines.get(&n);
        if found.is_some() {
            self.hits += 1;
        }
        found
    }

    pub fn put(&mut self, n: usize, line: String) {
        if self.lines.len() >= self.limit {
            self.lines.clear();
        }
        self.lines.insert(n, line);
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.hits = 0;
    }

    pub fn ratio(&self, asked: u32) -> f32 {
        if asked == 0 {
            return 0.0;
        }
        self.hits as f32 / asked as f32
    }
}
";

fn outline() -> Vec<TreeNode> {
    vec![
        TreeNode::branch("intro", "Introduction").detail("2"),
        TreeNode::branch("parts", "Parts").detail("3"),
        TreeNode::branch("later", "Later chapters").detail("loads"),
        TreeNode::leaf("index", "Index"),
    ]
}

fn files() -> Vec<TreeNode> {
    let mut top = vec![
        FileTree::folder("src", "src"),
        FileTree::folder("assets", "assets"),
        FileTree::folder("vendor", "vendor"),
        FileTree::file("README.md", "README.md").detail("4 KB"),
        FileTree::file("Cargo.toml", "Cargo.toml").detail("1 KB"),
        FileTree::file("notes.txt", "notes.txt").detail("2 KB"),
    ];
    FileTree::sort(&mut top);
    top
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
            FileTree::file("assets/pack.zip", "pack.zip").detail("1.1 MB"),
        ],
        "vendor" => vec![
            FileTree::file("vendor/font.ttf", "font.ttf").detail("310 KB"),
            FileTree::file("vendor/LICENSE", "LICENSE").detail("2 KB"),
            FileTree::folder("vendor/extra", "extra"),
        ],
        "vendor/extra" => vec![FileTree::file("vendor/extra/a.csv", "a.csv").detail("9 KB")],
        _ => Vec::new(),
    };
    FileTree::sort(&mut kids);
    kids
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

/// What the page keeps.
pub struct DataState {
    pub table: TableModel,
    items: Vec<Item>,
    /// The item shown in each row.
    order: Vec<usize>,
    edit: String,
    table_note: String,
    pub outline: TreeModel,
    pub files: TreeModel,
    /// The branches that were asked for and have not come: (the tree, the branch).
    loads: Vec<(bool, String)>,
    tree_note: String,
    pub diff: DiffModel,
    diff_note: String,
    next_comment: u64,
}

impl DataState {
    pub fn new() -> DataState {
        let cols = columns();
        let mut chapters = TreeModel::new(false);
        chapters.set_roots(outline());
        for id in ["intro", "parts", "parts/one"] {
            chapters.set_children(id, outline_children(id));
        }
        chapters.expand("parts");
        let mut files_tree = TreeModel::new(true);
        files_tree.set_roots(files());
        for id in ["src", "src/ui", "assets"] {
            files_tree.set_children(id, file_children(id));
        }
        files_tree.expand("src");
        let mut diff = DiffModel::new(OLD, NEW).language("rs");
        diff.add_comment(Comment {
            id: 1,
            side: Side::New,
            line: 13,
            author: "Mara".into(),
            body: "Should a cache with a limit of 0 hold nothing?".into(),
        });
        DataState {
            table: TableModel::new(&cols, true),
            items: items(),
            order: (0..ROWS).collect(),
            edit: String::new(),
            table_note: "Nothing opened yet".into(),
            outline: chapters,
            files: files_tree,
            loads: Vec::new(),
            tree_note: "Nothing moved yet".into(),
            diff,
            diff_note: String::new(),
            next_comment: 2,
        }
    }

    /// The branches asked for arrive.
    pub fn finish_loads(&mut self) {
        for (outline, id) in std::mem::take(&mut self.loads) {
            if outline {
                self.outline.set_children(&id, outline_children(&id));
            } else {
                self.files.set_children(&id, file_children(&id));
            }
        }
    }

    pub fn has_loads(&self) -> bool {
        !self.loads.is_empty()
    }
}

fn sort_items(d: &mut DataState) {
    let sort = d.table.sort();
    let items = &d.items;
    sort_rows(&mut d.order, sort, |a, b, col| match col {
        0 => items[a].name.cmp(&items[b].name),
        1 => items[a].kind.cmp(items[b].kind),
        2 => items[a].size.cmp(&items[b].size),
        3 => items[a].day.cmp(&items[b].day),
        _ => Ordering::Equal,
    });
}

fn table(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let d = &s.data;
    let order = d.order.clone();
    let ids = d.order.clone();
    let table = Table::new(
        "files-table",
        "Files",
        &columns(),
        d.order.len(),
        move |pos| ids[pos] as u64,
        move |s: &Kit, cx: &Cx, pos, c| {
            let t = cx.theme();
            let item = &s.data.items[order[pos]];
            match c {
                0 => text(item.name.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(t.colors.text_strong),
                1 => text(item.kind.to_string())
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_body),
                2 => text(size_text(item.size))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(t.colors.text_muted),
                _ => text(date_text(item.day))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(t.colors.text_muted),
            }
        },
        &d.table,
        |s: &Kit| &s.data.table,
        |s: &mut Kit| &mut s.data.table,
    )
    .height(300.0)
    .resize_label("Resize")
    .editor(|s: &Kit, cx: &Cx, _| {
        let t = cx.theme();
        text_field("cell-edit")
            .value(&s.data.edit)
            .focus_ring(weft::Color::TRANSPARENT)
            .font_size(t.text.sm.size)
            .color(t.colors.text_strong)
            .on_change(|s: &mut Kit, _, v: &str| s.data.edit = v.to_string())
            .on_submit(|s: &mut Kit, a| {
                if let Some((id, 0)) = s.data.table.end_edit() {
                    s.data.items[id as usize].name = s.data.edit.clone();
                    s.data.table_note = format!("Renamed to {}", s.data.edit);
                }
                a.focus("files-table");
            })
    })
    .on_edit(|s: &mut Kit, _, ev| {
        if let TableEdit::Begin { row, .. } = ev {
            s.data.edit = s.data.items[row as usize].name.clone();
        }
    })
    .on_sort(|s: &mut Kit, _, _, _| sort_items(&mut s.data))
    .on_select(|s: &mut Kit, _| {
        s.data.table_note = format!("{} chosen", s.data.table.selection().len());
    })
    .on_activate(|s: &mut Kit, _, id| {
        s.data.table_note = format!("Opened {}", s.data.items[id as usize].name);
    })
    .build(cx);
    specimen(
        t,
        "Table: 100,000 rows",
        col()
            .gap(t.spacing.s3)
            .child(table)
            .child(readout(t, "table-note", d.table_note.clone()))
            .child(
                text(
                    "Click a title to sort, drag its edge to resize it and the title itself to move it. Shift and Cmd or Ctrl choose more rows; F2 edits the name.",
                )
                .font_size(t.text.sm.size)
                .color(t.colors.text_muted),
            ),
    )
    .w_full()
}

fn outline_tree(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let tree = Tree::new(
        "outline",
        "Outline",
        &s.data.outline,
        |s: &Kit| &s.data.outline,
        |s: &mut Kit| &mut s.data.outline,
    )
    .height(268.0)
    .loading_label("Loading")
    .on_load(|s: &mut Kit, _, id| s.data.loads.push((true, id)))
    .on_move(|s: &mut Kit, _, mv| {
        s.data.tree_note = format!("Moved {}", mv.id);
        s.data.outline.apply_move(&mv);
    })
    .build(cx);
    specimen(t, "Tree", tree).w(0.0).grow(1.0)
}

fn file_tree(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let tree = FileTree::tree(
        "files-tree",
        "Project files",
        &s.data.files,
        |s: &Kit| &s.data.files,
        |s: &mut Kit| &mut s.data.files,
    )
    .height(268.0)
    .loading_label("Loading")
    .on_load(|s: &mut Kit, _, id| s.data.loads.push((false, id)))
    .on_move(|s: &mut Kit, _, mv| {
        s.data.tree_note = format!("Moved {}", mv.id);
        s.data.files.apply_move(&mv);
    })
    .on_activate(|s: &mut Kit, _, id| s.data.tree_note = format!("Opened {id}"))
    .build(cx);
    specimen(t, "File tree", tree).w(0.0).grow(1.0)
}

fn diff(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let d = &s.data;
    let (added, removed) = d.diff.counts();
    let mode = Segmented::new("diff-mode", "Layout", ["One column", "Two columns"])
        .selected(Some(d.diff.mode() as usize))
        .on_select(|s: &mut Kit, _, i| {
            s.data.diff.set_mode(if i == 0 {
                DiffMode::Unified
            } else {
                DiffMode::Split
            });
        })
        .build(cx);
    let view = Diff::new("diff", "Changes to cache.rs", &d.diff, |s: &mut Kit| {
        &mut s.data.diff
    })
    .height(420.0)
    .labels(DiffLabels {
        added: "Added".into(),
        removed: "Removed".into(),
        unchanged: String::new(),
        comment: "Comment on this line".into(),
        folded: std::rc::Rc::new(|n| format!("{n} unchanged lines")),
    })
    .on_comment(|s: &mut Kit, _, (side, line)| {
        let id = s.data.next_comment;
        s.data.next_comment += 1;
        s.data.diff_note = format!("Comment {id} on {side:?} line {}", line + 1);
        s.data.diff.add_comment(Comment {
            id,
            side,
            line,
            author: "You".into(),
            body: "Looks right to me.".into(),
        });
    })
    .build(cx);
    specimen(
        t,
        "Diff",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s4)
                    .align(Align::Center)
                    .child(mode)
                    .child(readout(t, "diff-counts", format!("+{added} -{removed}")))
                    .child(readout(t, "diff-note", d.diff_note.clone())),
            )
            .child(view),
    )
    .w_full()
}

pub fn data(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let gap = t.spacing.s4;
    let mut page = col()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(gap)
        .pad_xy(0.0, t.spacing.s2)
        .child(table(s, cx))
        .child(
            row()
                .gap(gap)
                .child(outline_tree(s, cx))
                .child(file_tree(s, cx)),
        )
        .child(diff(s, cx))
        .child(readout(t, "tree-note", s.data.tree_note.clone()));
    if s.data.has_loads() {
        // The branches asked for arrive after a moment, as they would from a disk or a server.
        page = page.child(
            weft::el()
                .key("loads")
                .on_interval(0.6, |s: &mut Kit| s.data.finish_loads()),
        );
    }
    page
}
