//! WCAG 2.2 SC 2.4.7 (Focus Visible) behavioral DisplayList tests for the final 11 `weft-kit`
//! modules audited in #235:
//! `filter_bar`, `toggle`, `dropzone`, `check_tree`, `table`, `split_button`, `code_block`,
//! `tag_input`, `dock`, `tree_table`, and `search`.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use weft::{Builtin, Color, Cx, El, KeyEvent, Rect, Runtime, col, text};
use weft_gfx::Cmd;
use weft_kit::{
    ButtonGroup, ButtonVariant, CheckTree, CheckTreeNode, CodeBlock, Column, Dock, DockItem,
    FileDropzone, FileDropzoneLabels, FilterBar, FilterFacet, SearchBar, SplitButton, Table,
    TableModel, TagInput, ToggleGroup, ToggleGroupItem, TreeTable, TreeTableRow, UploadFile,
};

struct State {
    table: TableModel,
    checked: BTreeSet<String>,
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("name", "Name").width(140.0),
        Column::new("kind", "Kind").width(120.0),
    ]
}

fn view(s: &State, cx: &Cx) -> El<State> {
    let t = cx.theme();
    let table_rows = [("alpha.rs", "Rust"), ("beta.rs", "Rust")];

    col()
        .fill(t.colors.page)
        .pad(12.0)
        .gap(10.0)
        .child(
            FilterBar::new("fb", [FilterFacet::new("status", "Status", ["Open"])])
                .on_toggle(|_: &mut State, _, _| {})
                .on_reset(|_: &mut State, _| {})
                .build(cx),
        )
        .child(
            ToggleGroup::new("tg", "Format", ["bold"])
                .variant(ButtonVariant::Outline)
                .item(ToggleGroupItem::new("bold", "Bold"))
                .item(ToggleGroupItem::new("italic", "Italic"))
                .on_toggle(|_: &mut State, _, _| {})
                .build(cx),
        )
        .child(
            ButtonGroup::new("bg", "Edit actions")
                .button(cx, "bg-cut", "Cut", None, |_: &mut State, _| {})
                .button(cx, "bg-copy", "Copy", None, |_: &mut State, _| {})
                .build(cx),
        )
        .child(
            FileDropzone::new(
                "dz",
                FileDropzoneLabels {
                    title: "Drop files".into(),
                    ..FileDropzoneLabels::default()
                },
            )
            .files([UploadFile::new("spec.pdf", "42 KB")])
            .on_browse(|_: &mut State, _| {})
            .on_remove(|_: &mut State, _, _| {})
            .build(cx),
        )
        .child(
            CheckTree::new(
                "ct",
                [CheckTreeNode::new("root", "Workspace")
                    .children([CheckTreeNode::new("leaf", "README.md")])],
                ["root"],
                &s.checked,
            )
            .on_toggle_expand(|_: &mut State, _, _| {})
            .on_change(|_: &mut State, _, _| {})
            .build(cx),
        )
        .child(
            Table::new(
                "tbl",
                "Files",
                &columns(),
                table_rows.len(),
                |i| i as u64,
                move |_, _, row_idx, col_idx| {
                    let (name, kind) = table_rows[row_idx];
                    text(if col_idx == 0 { name } else { kind })
                },
                &s.table,
                |s: &State| &s.table,
                |s: &mut State| &mut s.table,
            )
            .height(120.0)
            .build(cx),
        )
        .child(
            SplitButton::new("sb", "Merge")
                .on_press(|_: &mut State, _| {})
                .on_open(|_: &mut State, _| {})
                .build(cx),
        )
        .child(
            CodeBlock::new("cv", "rust", "fn main() {}\nlet x = 1;")
                .line_numbers(true)
                .on_select_line(|_: &mut State, _, _| {})
                .build(cx),
        )
        .child(
            Dock::new(
                "dock",
                [DockItem::app("home", "Home", Builtin::Folder).on_press(|_: &mut State, _| {})],
            )
            .build(cx),
        )
        .child(
            TreeTable::new(
                "tt",
                ["Name", "Lines"],
                [
                    TreeTableRow::new("core", "Core", ["420"]).children([TreeTableRow::new(
                        "paint",
                        "paint.rs",
                        ["120"],
                    )]),
                ],
                ["core"],
            )
            .on_toggle(|_: &mut State, _, _| {})
            .build(cx),
        )
        .child(
            TagInput::new("ti", "Tags", ["rust"], "")
                .on_draft(|_: &mut State, _, _| {})
                .on_add(|_: &mut State, _, _| {})
                .on_remove(|_: &mut State, _, _| {})
                .build(cx),
        )
        .child(
            SearchBar::new("srch", "Search files", "")
                .on_change(|_: &mut State, _, _| {})
                .build(cx),
        )
}

fn app() -> Runtime<State> {
    let mut rt = Runtime::new(
        State {
            table: TableModel::new(&columns(), false),
            checked: BTreeSet::new(),
        },
        view,
        (960.0, 1400.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

/// Counts painted focus rings (`Cmd::Border` with `widths.top >= 2.0` matching `ring`) in the GPU
/// `DisplayList`. Distinguishes a real 2px focus ring from 1px container borders.
fn painted_focus_rings<S: 'static>(rt: &mut Runtime<S>, ring: Color) -> usize {
    rt.frame()
        .cmds
        .iter()
        .filter(|cmd| {
            matches!(
                cmd,
                Cmd::Border {
                    widths,
                    colors,
                    ..
                } if widths.top >= 2.0 && colors.top == ring
            )
        })
        .count()
}

/// Returns whether a `Cmd::Border` matching `color` is painted at `expected` rect (within 1 px).
fn has_border_at<S: 'static>(rt: &mut Runtime<S>, expected: Rect, color: Color) -> bool {
    rt.frame().cmds.iter().any(|cmd| {
        matches!(
            cmd,
            Cmd::Border { rect, colors, .. }
                if colors.top == color
                    && (rect.x - expected.x).abs() <= 1.0
                    && (rect.y - expected.y).abs() <= 1.0
                    && (rect.w - expected.w).abs() <= 1.0
                    && (rect.h - expected.h).abs() <= 1.0
        )
    })
}

/// Enters keyboard-navigation mode (`focus_visible = true`) and moves keyboard focus to `key`.
fn keyboard_focus<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    rt.key_down(&KeyEvent::new("Tab"));
    assert!(
        rt.focus(key),
        "control {key:?} must be focusable via keyboard"
    );
    rt.frame();
}

#[test]
fn keyboard_focus_paints_visible_focus_ring_across_audited_controls() {
    let mut rt = app();
    let ring = rt.theme().colors.focus_ring;
    assert!(ring.a > 0.0, "theme focus_ring must be visible");

    // At rest (no keyboard focus), no focus ring is painted.
    assert_eq!(painted_focus_rings(&mut rt, ring), 0);

    let keys = [
        ("FilterBar facet pill", "fb:f:status"),
        ("FilterBar reset button", "fb:reset"),
        ("ToggleGroup attached item", "tg:bold"),
        ("ButtonGroup item", "bg-cut"),
        ("FileDropzone browse zone", "dz:zone"),
        ("FileDropzone file remove button", "dz:rm:0"),
        ("CheckTree checkbox", "ct:cb:root"),
        ("Table grid", "tbl"),
        ("Table column header", "tbl:h:name"),
        ("SplitButton primary action", "sb"),
        ("SplitButton menu trigger", "sb:trigger"),
        ("CodeBlock line number gutter cell", "cv:gutter:l:1"),
        ("Dock app tile", "dock:home"),
        ("TreeTable branch row", "tt:r:core"),
    ];

    let mut missing = Vec::new();
    for (label, key) in keys {
        keyboard_focus(&mut rt, key);
        let count = painted_focus_rings(&mut rt, ring);
        if count == 0 {
            missing.push(format!("{label} ({key})"));
        }
    }
    assert!(
        missing.is_empty(),
        "controls missing visible Cmd::Border focus ring when keyboard-focused: {missing:?}"
    );
}

#[test]
fn check_tree_expand_chevron_paints_visible_focus_ring_on_tab() {
    fn tree_only(_: &(), cx: &Cx) -> El<()> {
        let checked = BTreeSet::new();
        col().pad(12.0).child(
            CheckTree::new(
                "ct",
                [CheckTreeNode::new("root", "Workspace")
                    .children([CheckTreeNode::new("leaf", "README.md")])],
                ["root"],
                &checked,
            )
            .on_toggle_expand(|_: &mut (), _, _| {})
            .on_change(|_: &mut (), _, _| {})
            .build(cx),
        )
    }

    let mut rt = Runtime::new((), tree_only, (400.0, 200.0), 1.0, false);
    rt.frame();
    let ring = rt.theme().colors.focus_ring;

    // First Tab lands on the branch expand chevron (preceding the checkbox in row order).
    rt.key_down(&KeyEvent::new("Tab"));
    assert_eq!(
        painted_focus_rings(&mut rt, ring),
        1,
        "CheckTree branch expand chevron must paint a visible Cmd::Border focus ring on Tab"
    );

    // Second Tab moves to the checkbox.
    rt.key_down(&KeyEvent::new("Tab"));
    assert_eq!(
        rt.focused().map(|k| k.as_str().to_string()).as_deref(),
        Some("ct:cb:root")
    );
    assert_eq!(
        painted_focus_rings(&mut rt, ring),
        1,
        "CheckTree checkbox must paint a visible Cmd::Border focus ring on Tab"
    );
}

#[test]
fn wrapped_text_field_containers_paint_accent_border_without_double_ring() {
    let mut rt = app();
    let ring = rt.theme().colors.focus_ring;
    let accent = rt.theme().colors.accent;

    let ti_rect = rt.rect_of("ti").expect("TagInput shell rect");
    let srch_rect = rt.rect_of("srch").expect("SearchBar container rect");

    // At rest, neither container paints an accent focus border.
    assert!(!has_border_at(&mut rt, ti_rect, accent));
    assert!(!has_border_at(&mut rt, srch_rect, accent));

    // TagInput: inner text_field keeps Color::TRANSPARENT while outer shell switches border to c.accent.
    keyboard_focus(&mut rt, "ti:input");
    for _ in 0..30 {
        rt.advance(1.0 / 60.0);
    }
    assert!(
        has_border_at(&mut rt, ti_rect, accent),
        "TagInput outer shell must switch border to c.accent when inner text_field is focused"
    );
    assert_eq!(
        painted_focus_rings(&mut rt, ring),
        0,
        "TagInput inner text_field must keep Color::TRANSPARENT so it does not double-ring inside the accented shell"
    );

    // SearchBar: inner text_field keeps Color::TRANSPARENT while outer bar switches border to c.accent.
    keyboard_focus(&mut rt, "srch:input");
    for _ in 0..30 {
        rt.advance(1.0 / 60.0);
    }
    assert!(
        has_border_at(&mut rt, srch_rect, accent),
        "SearchBar outer container must switch border to c.accent when inner text_field is focused"
    );
    assert_eq!(
        painted_focus_rings(&mut rt, ring),
        0,
        "SearchBar inner text_field must keep Color::TRANSPARENT so it does not double-ring inside the accented bar"
    );
}

#[test]
fn focus_transitions_settle_to_zero_hz_idle_cpu() {
    let mut rt = app();

    keyboard_focus(&mut rt, "fb:f:status");
    keyboard_focus(&mut rt, "sb:trigger");
    keyboard_focus(&mut rt, "srch:input");
    rt.blur();

    for _ in 0..120 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();

    assert!(
        !rt.is_moving(),
        "focus transitions must settle cleanly with zero residual motion"
    );
    assert!(
        !rt.is_animating(),
        "focus transitions must not keep animations awake at idle"
    );
    assert!(
        rt.frame_delay().is_none(),
        "blurred runtime must reach 0 Hz idle CPU with no scheduled frame wakeups"
    );
}
