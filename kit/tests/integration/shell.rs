//! Tabs, toolbar, breadcrumb, split view, sidebar, hover card, dialog and sheet: keys, focus,
//! what a tool is told, and where things are.

use crate::common;

use common::{alt, focused, has, key, node, rect};
use weft::{Align, Builtin, Cx, El, Role, Runtime, Side, col, el, move_item, row, text};
use weft_kit::{
    Breadcrumb, Dialog, Edge, HoverCard, HoverModel, Sheet, Sidebar, SidebarModel, SidebarRow,
    SidebarSection, Split, SplitModel, TabItem, Tabs, Toolbar, ToolbarItem,
};

struct Ui {
    tab: usize,
    tabs: Vec<&'static str>,
    moves: Vec<(usize, usize)>,
    reorder: bool,
    path: Vec<&'static str>,
    bold: bool,
    pressed: Vec<&'static str>,
    split: SplitModel,
    hover: HoverModel,
    rail: SidebarModel,
    rows: Vec<(String, String)>,
    open_row: Option<String>,
    renamed: Vec<(String, String)>,
    sidebar_moves: Vec<(String, usize, usize)>,
    dialog: bool,
    sheet: Option<Edge>,
    confirmed: u32,
}

impl Ui {
    fn new() -> Ui {
        Ui {
            tab: 0,
            tabs: vec!["One", "Two", "Three"],
            moves: Vec::new(),
            reorder: false,
            path: vec!["Home", "Projects", "Weft"],
            bold: false,
            pressed: Vec::new(),
            split: SplitModel::new(240.0).range(100.0, 500.0),
            hover: HoverModel::new(),
            rail: SidebarModel::new(),
            rows: vec![
                ("inbox".into(), "Inbox".into()),
                ("drafts".into(), "Drafts".into()),
                ("sent".into(), "Sent".into()),
            ],
            open_row: None,
            renamed: Vec::new(),
            sidebar_moves: Vec::new(),
            dialog: false,
            sheet: None,
            confirmed: 0,
        }
    }
}

fn button(key: &'static str, f: fn(&mut Ui)) -> El<Ui> {
    el().key(key)
        .role(Role::Button)
        .label(key)
        .focusable()
        .size(80.0, 28.0)
        .on_press(f)
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let items = s.tabs.iter().enumerate().map(|(i, n)| {
        TabItem::new(*n)
            .id(n.to_lowercase())
            .disabled(*n == "Two" && !s.reorder)
            .id(format!("t{i}"))
    });
    let mut strip = Tabs::new("tabs", "Sections", items.collect::<Vec<_>>())
        .selected(s.tab)
        .on_select(|s: &mut Ui, _, i| s.tab = i);
    if s.reorder {
        strip = strip.on_move(|s: &mut Ui, from, to| {
            s.moves.push((from, to));
            move_item(&mut s.tabs, from, to);
        });
    }
    let mut root = col()
        .key("root")
        .w(600.0)
        .gap(10.0)
        .child(button("opener", |s| s.dialog = true))
        .child(button("sheeter", |s| s.sheet = Some(Edge::Right)))
        .child(button("bottomer", |s| s.sheet = Some(Edge::Bottom)))
        .child(button("pre", |_| {}))
        .child(strip.build(cx))
        .child(Tabs::panel("tabs", s.tabs[s.tab], text("Body").key("body")))
        .child(button("post", |_| {}))
        .child(
            Toolbar::new(
                "toolbar",
                "Formatting",
                [
                    ToolbarItem::button("tb-bold", "Bold")
                        .toggled(s.bold)
                        .on_press(|s: &mut Ui, _| {
                            s.bold = !s.bold;
                            s.pressed.push("bold");
                        }),
                    ToolbarItem::button("tb-gone", "Gone").disabled(true),
                    ToolbarItem::separator(),
                    ToolbarItem::button("tb-copy", "Copy")
                        .icon(Builtin::Copy)
                        .show_label(false)
                        .on_press(|s: &mut Ui, _| s.pressed.push("copy")),
                ],
            )
            .build(cx),
        )
        .child(
            Breadcrumb::new("crumbs", "You are here", s.path.clone())
                .on_select(|s: &mut Ui, _, i| s.path.truncate(i + 1))
                .build(cx),
        )
        .child(
            HoverCard::new(
                "person",
                "About Ada",
                text("@ada").key("link").focusable(),
                col().w(200.0).child(text("Ada Lovelace")),
            )
            .side(Side::Bottom)
            .bind(&s.hover, |s: &mut Ui| &mut s.hover)
            .build(cx),
        )
        .child(
            col().key("split-box").h(120.0).child(
                Split::new(
                    "split",
                    "Resize the panes",
                    col().key("pane-a").child(text("A")),
                    col().key("pane-b").child(text("B")),
                )
                .min_second(150.0)
                .bind(&s.split, |s: &mut Ui| &mut s.split)
                .build(cx),
            ),
        )
        .child(
            col().key("side-box").h(260.0).child(
                Sidebar::new(
                    "side",
                    "Mailboxes",
                    "Toggle the sidebar",
                    [SidebarSection::new(
                        "mail",
                        "Mail",
                        s.rows.iter().map(|(id, l)| {
                            SidebarRow::new(id.clone(), l.clone()).icon(Builtin::Folder)
                        }),
                    )],
                )
                .selected(s.open_row.as_deref())
                .bind(&s.rail, |s: &mut Ui| &mut s.rail)
                .on_select(|s: &mut Ui, _, id| s.open_row = Some(id.to_string()))
                .on_rename(|s: &mut Ui, _, id, to| s.renamed.push((id.into(), to.into())))
                .on_move(|s: &mut Ui, section, from, to| {
                    s.sidebar_moves.push((section.into(), from, to));
                    move_item(&mut s.rows, from, to);
                })
                .build(cx),
            ),
        );
    if s.dialog {
        let [dim, panel] = Dialog::new("dialog", "Delete this project?")
            .description("The files stay on disk.")
            .close_label("Close")
            .child(
                row()
                    .gap(8.0)
                    .align(Align::Center)
                    .child(button("cancel", |s| s.dialog = false))
                    .child(button("confirm", |s| {
                        s.confirmed += 1;
                        s.dialog = false;
                    })),
            )
            .initial_focus("confirm")
            .on_dismiss(|s: &mut Ui, _| s.dialog = false)
            .build(cx);
        root = root.child(dim).child(panel);
    }
    if let Some(edge) = s.sheet {
        let [dim, panel] = Sheet::new("sheet", "Details", edge)
            .size(240.0)
            .close_label("Close")
            .child(button("in-sheet", |_| {}))
            .on_dismiss(|s: &mut Ui, _| s.sheet = None)
            .build(cx);
        root = root.child(dim).child(panel);
    }
    root
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (600.0, 1000.0), 1.0, false);
    rt.advance(1.0);
    rt
}

// ---- Tabs ----

#[test]
fn without_reordering_only_the_open_tab_is_a_tab_stop_and_arrows_skip_the_disabled_tab() {
    let mut rt = runtime();
    assert!(rt.focus("pre"));
    key(&mut rt, "Tab");
    assert_eq!(focused(&rt), "tabs:t0");
    key(&mut rt, "Tab");
    assert_eq!(focused(&rt), "post", "the other tabs are reached by arrows");
    rt.focus("tabs:t0");
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().tab, 2, "Two is disabled");
    assert_eq!(focused(&rt), "tabs:t2");
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().tab, 0, "and the last goes round to the first");
    key(&mut rt, "End");
    assert_eq!(rt.state().tab, 2);
    key(&mut rt, "Home");
    assert_eq!(rt.state().tab, 0);
}

#[test]
fn a_tool_is_told_the_tabs_the_one_open_and_the_panel_it_shows() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "tabs")["role"], "tab-list");
    let t0 = node(&mut rt, "tabs:t0");
    assert_eq!(t0["role"], "tab");
    assert!(has(&t0, "selected"));
    assert!(!has(&node(&mut rt, "tabs:t2"), "selected"));
    assert!(has(&node(&mut rt, "tabs:t1"), "disabled"));
    let panel = node(&mut rt, "tabs:panel");
    assert_eq!(panel["role"], "tab-panel");
    assert_eq!(panel["name"], "One");
    // A disabled tab is not pressed.
    assert!(!rt.press_key("tabs:t1"));
    assert_eq!(rt.state().tab, 0);
}

#[test]
fn tabs_that_can_be_moved_are_all_tab_stops_and_alt_arrows_move_the_focused_one() {
    let mut rt = runtime();
    rt.update(|s, _| s.reorder = true);
    rt.advance(0.0);
    rt.focus("pre");
    key(&mut rt, "Tab");
    key(&mut rt, "Tab");
    assert_eq!(focused(&rt), "tabs:t1", "every tab takes the focus");
    alt(&mut rt, "ArrowRight");
    assert_eq!(rt.state().moves, [(1, 2)]);
    assert_eq!(rt.state().tabs, ["One", "Three", "Two"]);
}

// ---- Toolbar and breadcrumb ----

#[test]
fn arrows_in_a_toolbar_skip_what_is_disabled_and_a_toggle_tells_it_is_on() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "toolbar")["role"], "toolbar");
    rt.focus("tb-bold");
    key(&mut rt, "ArrowRight");
    assert_eq!(
        focused(&rt),
        "tb-copy",
        "Gone is disabled and the line is not a stop"
    );
    assert!(!rt.focus("tb-gone"));
    key(&mut rt, "ArrowLeft");
    assert_eq!(focused(&rt), "tb-bold");
    key(&mut rt, "Space");
    assert!(rt.state().bold);
    assert!(has(&node(&mut rt, "tb-bold"), "checked"));
    // With its words hidden a button is still named.
    assert_eq!(node(&mut rt, "tb-copy")["name"], "Copy");
    assert!(rect(&mut rt, "tb-copy").w < rect(&mut rt, "tb-bold").w);
}

#[test]
fn the_last_crumb_is_where_you_are_and_the_others_go_back() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "crumbs")["role"], "navigation");
    let last = node(&mut rt, "crumbs:2");
    assert!(has(&last, "current"));
    assert!(!rt.press_key("crumbs:2"));
    assert!(rt.press_key("crumbs:1"));
    assert_eq!(rt.state().path, ["Home", "Projects"]);
}

// ---- Split ----

#[test]
fn a_divider_dragged_to_either_end_keeps_the_first_pane_in_range_and_the_second_its_least() {
    let mut rt = runtime();
    let before = rect(&mut rt, "split:divider");
    let y = before.y + before.h / 2.0;
    rt.pointer_move(before.x + 1.0, y);
    rt.pointer_down(before.x + 1.0, y);
    rt.pointer_move(590.0, y);
    rt.advance(0.0);
    let (a, b) = (rect(&mut rt, "pane-a"), rect(&mut rt, "pane-b"));
    assert!(a.w <= 500.5, "the range tops at 500: {a:?}");
    assert!(b.w >= 150.0 - 0.5, "the second keeps its least: {b:?}");
    rt.pointer_move(2.0, y);
    rt.advance(0.0);
    assert!(rect(&mut rt, "pane-a").w >= 99.5);
    rt.pointer_up(2.0, y);
    assert!(!rt.state().split.is_dragging());
}

#[test]
fn a_window_too_narrow_for_both_panes_takes_from_the_first() {
    let mut rt = runtime();
    rt.resize((300.0, 1000.0), 1.0);
    rt.advance(0.0);
    let (a, b) = (rect(&mut rt, "pane-a"), rect(&mut rt, "pane-b"));
    assert!(b.w >= 149.5, "{b:?}");
    assert!(a.w + b.w <= 300.5);
}

#[test]
fn the_divider_tells_tools_its_place_and_keys_move_it() {
    let mut rt = runtime();
    let n = node(&mut rt, "split:divider");
    assert_eq!(n["role"], "splitter");
    assert_eq!(n["name"], "Resize the panes");
    assert_eq!(n["now"].as_f64(), Some(240.0));
    rt.focus("split:divider");
    key(&mut rt, "ArrowRight");
    assert!(rt.state().split.size() > 240.0);
    key(&mut rt, "Home");
    assert_eq!(rt.state().split.size(), 100.0);
    key(&mut rt, "End");
    assert!(rt.state().split.size() <= 500.0);
}

// ---- Sidebar ----

#[test]
fn a_row_is_chosen_by_a_press_and_tells_it_is_selected() {
    let mut rt = runtime();
    assert!(rt.press_key("side:row:drafts"));
    assert_eq!(rt.state().open_row.as_deref(), Some("drafts"));
    assert!(has(&node(&mut rt, "side:row:drafts"), "selected"));
    assert!(!has(&node(&mut rt, "side:row:inbox"), "selected"));
}

#[test]
fn the_rail_is_narrow_and_its_rows_keep_their_names_for_tools() {
    let mut rt = runtime();
    let open = rect(&mut rt, "side").w;
    assert!(rt.press_key("side:toggle"));
    rt.advance(1.0);
    let rail = rect(&mut rt, "side").w;
    assert!(rail < open / 2.0, "{open} -> {rail}");
    assert!(rt.state().rail.is_collapsed());
    assert_eq!(node(&mut rt, "side:row:inbox")["name"], "Inbox");
    assert!(rt.press_key("side:toggle"));
    rt.advance(1.0);
    assert_eq!(rect(&mut rt, "side").w, open);
}

#[test]
fn a_section_that_is_folded_hides_its_rows_and_says_so() {
    let mut rt = runtime();
    assert!(has(&node(&mut rt, "side:section:mail"), "expanded"));
    assert!(rt.press_key("side:section:mail"));
    rt.advance(1.0);
    assert!(has(&node(&mut rt, "side:section:mail"), "collapsed"));
    assert!(rt.rect_of("side:row:inbox").is_none_or(|r| r.h < 1.0));
}

#[test]
fn f2_renames_in_place_enter_keeps_the_name_and_escape_drops_it() {
    let mut rt = runtime();
    assert!(rt.focus("side:row:drafts"));
    key(&mut rt, "F2");
    rt.advance(0.0);
    assert_eq!(focused(&rt), "side:rename");
    rt.select_all();
    rt.type_text("Ideas");
    key(&mut rt, "Enter");
    assert_eq!(
        rt.state().renamed,
        [("drafts".to_string(), "Ideas".to_string())]
    );
    assert!(rt.state().rail.renaming().is_none());
    assert!(rt.focus("side:row:sent"));
    key(&mut rt, "F2");
    rt.advance(0.0);
    rt.select_all();
    rt.type_text("Nope");
    key(&mut rt, "Escape");
    assert_eq!(rt.state().renamed.len(), 1);
    assert!(rt.state().rail.renaming().is_none());
}

// ---- Hover card ----

#[test]
fn the_card_opens_after_the_pointer_rests_and_lingers_after_it_leaves() {
    let mut rt = runtime();
    let link = rect(&mut rt, "link");
    rt.pointer_move(link.x + 4.0, link.y + 4.0);
    rt.advance(0.1);
    assert!(rt.rect_of("person:card").is_none(), "not at once");
    rt.advance(1.0);
    assert!(rt.rect_of("person:card").is_some());
    let card = rect(&mut rt, "person:card");
    assert!(
        card.y >= link.y + link.h - 0.5,
        "below the trigger: {card:?}"
    );
    // On the card keeps it open.
    rt.pointer_move(card.x + 10.0, card.y + 10.0);
    rt.advance(2.0);
    assert!(rt.rect_of("person:card").is_some());
    rt.pointer_leave();
    rt.advance(0.05);
    assert!(
        rt.rect_of("person:card").is_some(),
        "it does not go the instant it is left"
    );
    rt.advance(1.0);
    rt.advance(1.0); // and its fade out
    assert!(rt.rect_of("person:card").is_none());
}

#[test]
fn the_focus_opens_the_card_at_once_and_escape_closes_it_at_once() {
    let mut rt = runtime();
    assert!(rt.focus("link"));
    rt.advance(0.0);
    assert!(rt.rect_of("person:card").is_some());
    key(&mut rt, "Escape");
    assert!(!rt.state().hover.is_open());
    rt.advance(1.0);
    assert!(rt.rect_of("person:card").is_none());
}

// ---- Dialog and sheet ----

#[test]
fn a_dialog_takes_the_focus_keeps_it_inside_and_gives_it_back() {
    let mut rt = runtime();
    assert!(rt.focus("opener"));
    key(&mut rt, "Enter");
    rt.advance(1.0);
    assert!(rt.state().dialog);
    assert_eq!(focused(&rt), "confirm");
    let mut seen = Vec::new();
    for _ in 0..8 {
        key(&mut rt, "Tab");
        seen.push(focused(&rt));
    }
    for k in &seen {
        assert!(
            ["cancel", "confirm", "dialog:close"].contains(&k.as_str()),
            "the focus left the dialog for {k}: {seen:?}"
        );
    }
    assert!(seen.iter().any(|k| k == "cancel") && seen.iter().any(|k| k == "dialog:close"));
    key(&mut rt, "Escape");
    rt.advance(1.0);
    assert!(!rt.state().dialog);
    assert_eq!(focused(&rt), "opener", "back to what opened it");
}

#[test]
fn a_press_on_the_page_behind_a_dialog_closes_it_and_does_not_reach_the_page() {
    let mut rt = runtime();
    rt.update(|s, _| s.dialog = true);
    rt.advance(1.0);
    let behind = rect(&mut rt, "post");
    rt.press_at(behind.x + 5.0, behind.y + 5.0);
    rt.advance(1.0);
    assert!(!rt.state().dialog);
    assert_eq!(rt.state().confirmed, 0);
}

#[test]
fn a_dialog_is_modal_named_by_its_title_and_in_the_middle_of_a_window_with_a_scrim_over_all() {
    let mut rt = runtime();
    rt.update(|s, _| s.dialog = true);
    rt.advance(1.0);
    let n = node(&mut rt, "dialog");
    assert_eq!(n["role"], "dialog");
    assert_eq!(n["name"], "Delete this project?");
    assert_eq!(n["description"], "The files stay on disk.");
    assert!(has(&n, "modal"));
    let scrim = rect(&mut rt, "dialog:scrim");
    assert_eq!(
        (scrim.x, scrim.y, scrim.w, scrim.h),
        (0.0, 0.0, 600.0, 1000.0)
    );
    let d = rect(&mut rt, "dialog");
    assert!(
        (d.x + d.w / 2.0 - 300.0).abs() < 1.0 && (d.y + d.h / 2.0 - 500.0).abs() < 1.0,
        "{d:?}"
    );
}

#[test]
fn a_sheet_is_against_its_edge_the_size_asked_for_and_the_whole_other_way() {
    let mut rt = runtime();
    rt.update(|s, _| s.sheet = Some(Edge::Right));
    rt.advance(1.0);
    let r = rect(&mut rt, "sheet");
    assert_eq!((r.x + r.w, r.y, r.w, r.h), (600.0, 0.0, 240.0, 1000.0));
    rt.update(|s, _| s.sheet = Some(Edge::Bottom));
    rt.advance(1.0);
    let b = rect(&mut rt, "sheet");
    assert_eq!((b.x, b.y + b.h, b.w, b.h), (0.0, 1000.0, 600.0, 240.0));
    rt.update(|s, _| s.sheet = Some(Edge::Left));
    rt.advance(1.0);
    let l = rect(&mut rt, "sheet");
    assert_eq!((l.x, l.y, l.w), (0.0, 0.0, 240.0));
    assert!(has(&node(&mut rt, "sheet"), "modal"));
    key(&mut rt, "Escape");
    assert!(rt.state().sheet.is_none());
}
