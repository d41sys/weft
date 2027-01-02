//! What the gallery found wrong: names and states tools hear, keys that collide or are missing,
//! counts, and handlers a component did not offer.

use crate::common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::{has, node, rect};
use serde_json::Value;
use weft::{Builtin, Cx, El, Role, Runtime, col, el, text};
use weft_kit::{
    Alarm, AlarmFilter, AlarmList, AlarmPriority, AlarmState, CheckTree, CheckTreeNode, CodeBlock,
    CodeTab, FileDropzone, FileDropzoneLabels, FunnelChart, FunnelStage, Nav, NavItem, OptionRow,
    ReactionBar, ReactionItem, Split, SplitModel, StackedBar, StackedBarChart, StackedSeries,
    TokenGroup, TokenParityTable, TokenVariable, Tone,
};

/// Every word drawn in the node and under it.
fn words(n: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(t) = n["text"].as_str() {
        out.push(t.to_string());
    }
    for c in n["children"].as_array().into_iter().flatten() {
        out.extend(words(c));
    }
    out
}

/// The element with this key in the tree of what is drawn.
fn drawn(n: &Value, key: &str) -> Value {
    fn find(n: &Value, key: &str) -> Option<Value> {
        if n["key"] == key {
            return Some(n.clone());
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    find(n, key).unwrap_or_else(|| panic!("no element has the key {key}"))
}

#[test]
fn a_nav_link_shows_its_label_and_count_and_says_both() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col().w(300.0).child(
            Nav::new("nav", "Main")
                .item(NavItem::new("/inbox", "Inbox").badge(12))
                .item(NavItem::new("/spam", "Spam").badge(250))
                .build(cx),
        )
    }
    let mut rt = Runtime::new((), view, (300.0, 300.0), 1.0, false);
    assert_eq!(node(&mut rt, "nav:/inbox")["name"], "Inbox, 12");
    let tree = rt.tree();
    let shown = words(&drawn(&tree, "nav:/inbox"));
    assert_eq!(shown, ["Inbox", "12"]);
    assert_eq!(words(&drawn(&tree, "nav:/spam")), ["Spam", "99+"]);
}

#[test]
fn two_reaction_bars_with_the_same_reactions_have_keys_of_their_own() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        let items = || {
            [ReactionItem::new(
                "rocket",
                "Rocket",
                Builtin::Rocket,
                2,
                false,
            )]
        };
        col()
            .child(ReactionBar::new("a", items()).build(cx))
            .child(ReactionBar::new("b", items()).build(cx))
    }
    let mut rt = Runtime::new((), view, (300.0, 200.0), 1.0, false);
    rt.frame();
    let (a, b) = (rt.rect_of("a:rocket"), rt.rect_of("b:rocket"));
    assert!(a.is_some() && b.is_some());
    assert_ne!(a, b);
}

#[test]
fn two_funnels_have_row_keys_of_their_own() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        let stages = || {
            [
                FunnelStage::new("Visitors", 100.0, Tone::Accent),
                FunnelStage::new("Signups", 40.0, Tone::Success),
            ]
        };
        col()
            .w(400.0)
            .child(FunnelChart::new("a", "A", stages()).build(cx))
            .child(FunnelChart::new("b", "B", stages()).build(cx))
    }
    let mut rt = Runtime::new((), view, (400.0, 600.0), 1.0, false);
    rt.frame();
    for i in 0..2 {
        let a = rt.rect_of(&format!("a:row:{i}"));
        let b = rt.rect_of(&format!("b:row:{i}"));
        assert!(
            a.is_some() && b.is_some(),
            "row {i} of each funnel is drawn"
        );
        assert_ne!(a, b);
    }
}

#[test]
fn a_splits_second_pane_takes_what_the_first_leaves_however_wide_its_content() {
    struct Ui {
        split: SplitModel,
    }
    fn view(s: &Ui, cx: &Cx) -> El<Ui> {
        col().w(400.0).h(100.0).child(
            Split::new(
                "split",
                "Resize the panes",
                col().key("a").child(text("A")),
                col().key("b").child(el().w(900.0).h(10.0)),
            )
            .bind(&s.split, |s: &mut Ui| &mut s.split)
            .build(cx),
        )
    }
    let split = SplitModel::new(150.0);
    let mut rt = Runtime::new(Ui { split }, view, (400.0, 100.0), 1.0, false);
    let a = rt.rect_of("a").expect("first pane");
    let b = rt.rect_of("b").expect("second pane");
    assert!(
        (a.w - 150.0).abs() < 0.5,
        "the first pane keeps its size: {}",
        a.w
    );
    assert!(b.x >= a.x + a.w, "the second pane follows the first");
    assert!(
        b.x + b.w <= 400.5,
        "the second pane ends at the split, not at its content: {} to {}",
        b.x,
        b.x + b.w
    );
}

#[test]
fn a_checked_option_row_is_selected_in_a_list_and_checked_elsewhere() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col()
            .w(240.0)
            .child(OptionRow::new("opt", "Rust").check(true).build(cx))
            .child(
                OptionRow::new("item", "Wrap")
                    .role(Role::MenuItem)
                    .check(true)
                    .build(cx),
            )
            .child(
                OptionRow::new("off", "Bold")
                    .role(Role::MenuItem)
                    .check(false)
                    .build(cx),
            )
    }
    let mut rt = Runtime::new((), view, (240.0, 200.0), 1.0, false);
    assert!(has(&node(&mut rt, "opt"), "selected"));
    assert!(has(&node(&mut rt, "item"), "checked"));
    assert!(!has(&node(&mut rt, "off"), "checked"));
}

#[test]
fn the_shown_tab_of_a_code_block_is_selected_for_tools() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col().w(500.0).child(
            CodeBlock::tabs(
                "code",
                "Files",
                [
                    CodeTab::new("Cargo", "toml", "[package]"),
                    CodeTab::new("main.rs", "rust", "fn main() {}"),
                ],
                1,
            )
            .build(cx),
        )
    }
    let mut rt = Runtime::new((), view, (500.0, 300.0), 1.0, false);
    let shown = node(&mut rt, "code:tab:1");
    assert_eq!(shown["role"], "tab");
    assert_eq!(shown["name"], "main.rs");
    assert!(has(&shown, "selected"), "{shown}");
    assert!(!has(&node(&mut rt, "code:tab:0"), "selected"));
}

#[test]
fn the_filters_of_an_alarm_list_are_named_by_their_words() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col()
            .w(900.0)
            .child(AlarmList::new("alarms", "Alarms", []).build(cx))
    }
    let mut rt = Runtime::new((), view, (900.0, 600.0), 1.0, false);
    for f in AlarmFilter::ALL {
        let n = node(&mut rt, &format!("alarms:filter-{}", f.id()));
        assert_eq!(n["name"], format!("{} (0)", f.label()));
    }
}

/// A page with the padding of an app, and the one part on it.
struct Page(fn(&Cx) -> El<Page>);

impl Page {
    /// The page in a window `w` px wide.
    fn at(w: f32, part: fn(&Cx) -> El<Page>) -> Runtime<Page> {
        fn view(page: &Page, cx: &Cx) -> El<Page> {
            col().w_full().pad(16.0).child((page.0)(cx))
        }
        let mut rt = Runtime::new(Page(part), view, (w, 600.0), 1.0, false);
        rt.frame();
        rt
    }
}

/// The last column of a table is in sight in half a laptop's screen, and a phone scrolls to it.
/// `columns` is the area the table scrolls in, `last` something in the last column.
fn the_last_column_is_reached(part: fn(&Cx) -> El<Page>, columns: &str, last: &str) {
    let mut rt = Page::at(700.0, part);
    let (room, cell) = (rect(&mut rt, columns), rect(&mut rt, last));
    let gap = room.right() - cell.right();
    assert!(
        (0.0..=16.0).contains(&gap),
        "at 700 px the last column ends {gap} px before the side of the table"
    );

    let mut rt = Page::at(390.0, part);
    let (room, cell) = (rect(&mut rt, columns), rect(&mut rt, last));
    assert!(cell.right() > room.right(), "a phone has no room for it");
    assert!(rt.wheel(room.x + 20.0, room.y + 20.0, -2000.0, 0.0));
    rt.frame();
    let cell = rect(&mut rt, last);
    assert!(
        cell.x >= room.x && cell.right() <= room.right(),
        "scrolled to the end it is in sight: {cell:?} in {room:?}"
    );
}

#[test]
fn the_acknowledge_button_of_an_alarm_is_reached_in_a_small_window() {
    fn part(cx: &Cx) -> El<Page> {
        let alarm = Alarm::new(
            "pt",
            "PT-101",
            "Reactor pressure high",
            AlarmPriority::Emergency,
            AlarmState::ActiveUnack,
        )
        .area("Reactor")
        .value("18.4 bar");
        AlarmList::new("alarms", "Alarms", [alarm]).build(cx)
    }
    the_last_column_is_reached(part, "alarms:columns", "alarms:ack-pt");
}

#[test]
fn the_parity_of_a_token_is_reached_in_a_small_window() {
    fn part(cx: &Cx) -> El<Page> {
        let token = TokenVariable::new("radius.control", TokenGroup::Radius, "6 px", "6 px", true);
        TokenParityTable::new("parity", [token], None).build(cx)
    }
    the_last_column_is_reached(part, "parity-columns", "parity-tok-radius.control");
}

#[test]
fn a_selectable_stacked_bar_chart_keeps_its_legend_and_selects_a_column() {
    struct Ui {
        picked: Option<usize>,
    }
    fn view(s: &Ui, cx: &Cx) -> El<Ui> {
        col().w(500.0).child(
            StackedBarChart::new(
                "sb",
                "Load",
                [
                    StackedSeries::new("Web", weft_kit::Tone::Accent),
                    StackedSeries::new("Jobs", weft_kit::Tone::Success),
                ],
                [
                    StackedBar::new("Mon", [2.0, 3.0]),
                    StackedBar::new("Tue", [4.0, 1.0]),
                ],
            )
            .active(s.picked)
            .on_select(|s: &mut Ui, _, i| s.picked = Some(i))
            .build(cx),
        )
    }
    let mut rt = Runtime::new(Ui { picked: None }, view, (500.0, 400.0), 1.0, false);
    rt.frame();
    assert!(rt.rect_of("sb:legend").is_some());
    let tue = node(&mut rt, "sb:sb1");
    assert_eq!(tue["role"], "button");
    assert_eq!(tue["name"], "Tue");
    assert!(rt.press_key("sb:sb1"));
    assert_eq!(rt.state().picked, Some(1));
    assert!(has(&node(&mut rt, "sb:sb1"), "selected"));
}

#[test]
fn a_check_tree_branch_opens_from_its_keyed_chevron() {
    struct Ui {
        open: Vec<String>,
    }
    fn view(s: &Ui, cx: &Cx) -> El<Ui> {
        col().w(300.0).child(
            CheckTree::new(
                "tree",
                [
                    CheckTreeNode::new("src", "src")
                        .children([CheckTreeNode::new("lib", "lib.rs")]),
                ],
                s.open.clone(),
                &BTreeSet::new(),
            )
            .on_toggle_expand(|s: &mut Ui, _, id| s.open.push(id))
            .build(cx),
        )
    }
    let mut rt = Runtime::new(Ui { open: Vec::new() }, view, (300.0, 300.0), 1.0, false);
    let chevron = node(&mut rt, "tree:toggle:src");
    assert_eq!(chevron["name"], "src");
    assert!(has(&chevron, "collapsed"), "{chevron}");
    assert!(rt.press_key("tree:toggle:src"));
    assert_eq!(rt.state().open, ["src"]);
    assert!(rt.rect_of("tree:label:src").is_some());
}

#[test]
fn a_dropzone_lights_while_files_are_over_it_and_hears_the_drop() {
    #[derive(Default)]
    struct Ui {
        over: bool,
        dropped: Vec<PathBuf>,
    }
    fn view(s: &Ui, cx: &Cx) -> El<Ui> {
        col().w(400.0).child(
            FileDropzone::new(
                "dz",
                FileDropzoneLabels {
                    title: "Drop files".into(),
                    ..FileDropzoneLabels::default()
                },
            )
            .active(s.over)
            .on_drag(|s: &mut Ui, over| s.over = over)
            .on_drop(|s: &mut Ui, _, paths| s.dropped = paths)
            .build(cx),
        )
    }
    let mut rt = Runtime::new(Ui::default(), view, (400.0, 300.0), 1.0, false);
    rt.frame();
    let z = rt.rect_of("dz:zone").expect("the zone");
    assert!(rt.drop_files(vec!["/tmp/a.png".into()], z.x + 10.0, z.y + 10.0));
    assert_eq!(rt.state().dropped, [PathBuf::from("/tmp/a.png")]);
    assert!(!rt.state().over, "the drop ends the hover");
}
