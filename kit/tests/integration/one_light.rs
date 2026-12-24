//! One light per list or bar: the chosen item has the fill at rest, the item under the pointer
//! or the keyboard takes it while it is there, and nothing moves or resizes for it.

use crate::common;

use common::{key, rect};
use weft::{Builtin, Cx, El, Rect, Runtime, col};
use weft_gfx::{Cmd, Paint};
use weft_kit::{
    Dropdown, DropdownModel, MenuOption, Menubar, MenubarMenu, MenubarModel, Nav, NavGroup,
    NavItem, NavModel, Select, ToggleGroup, ToggleGroupItem,
};

struct Ui {
    path: String,
    groups: NavModel,
    open: bool,
    menu: DropdownModel,
    bar: MenubarModel,
}

fn ui(path: &str) -> Ui {
    Ui {
        path: path.into(),
        groups: NavModel::new(),
        open: false,
        menu: DropdownModel::new(),
        bar: MenubarModel::new(),
    }
}

fn nav(s: &Ui, cx: &Cx) -> El<Ui> {
    col().size(300.0, 600.0).child(
        Nav::new("nav", "Main")
            .path(s.path.clone())
            .item(NavItem::new("/", "Home").icon(Builtin::Home))
            .item(NavItem::new("/inbox", "Inbox").icon(Builtin::Bell))
            .item(NavItem::new("/updates", "Updates").icon(Builtin::Bell))
            .group(
                NavGroup::new("projects", "Projects")
                    .icon(Builtin::Folder)
                    .item(NavItem::new("/projects/atlas", "Atlas"))
                    .item(NavItem::new("/projects/beacon", "Beacon")),
            )
            .bind(&s.groups, |s: &mut Ui| &mut s.groups)
            .on_navigate(|s: &mut Ui, _, href| s.path = href.to_string())
            .build(cx),
    )
}

/// The rows of `keys` that are drawn with a fill that shows, as it is drawn now.
fn lit<S: 'static>(rt: &mut Runtime<S>, keys: &[&str]) -> Vec<String> {
    let rows: Vec<(String, Rect)> = keys.iter().map(|k| (k.to_string(), rect(rt, k))).collect();
    let near = |a: Rect, b: Rect| {
        (a.x - b.x).abs() < 0.5
            && (a.y - b.y).abs() < 0.5
            && (a.w - b.w).abs() < 0.5
            && (a.h - b.h).abs() < 0.5
    };
    let fills: Vec<Rect> = rt
        .frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: Paint::Solid(p),
                ..
            } if p.a > 0.01 => Some(*rect),
            _ => None,
        })
        .collect();
    rows.into_iter()
        .filter(|(_, r)| fills.iter().any(|f| near(*f, *r)))
        .map(|(k, _)| k)
        .collect()
}

fn hover<S: 'static>(rt: &mut Runtime<S>, k: &str) {
    let r = rect(rt, k);
    rt.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
}

const ROWS: [&str; 4] = ["nav:/", "nav:/inbox", "nav:/updates", "nav:group:projects"];

#[test]
fn hovering_another_link_takes_the_one_fill_and_leaving_gives_it_back() {
    let mut rt = Runtime::new(ui("/inbox"), nav, (300.0, 600.0), 1.0, false);
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &ROWS),
        ["nav:/inbox"],
        "at rest the chosen link is lit"
    );

    hover(&mut rt, "nav:/");
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &ROWS),
        ["nav:/"],
        "one fill, on the link under the pointer"
    );

    // Over the gap between two links the light stays where it was.
    let (home, inbox) = (rect(&mut rt, "nav:/"), rect(&mut rt, "nav:/inbox"));
    rt.pointer_move(home.x + 20.0, (home.y + home.h + inbox.y) / 2.0);
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &ROWS),
        ["nav:/"],
        "a gap does not hand the light back"
    );

    rt.pointer_move(290.0, 590.0);
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &ROWS),
        ["nav:/inbox"],
        "leaving gives the fill back"
    );

    hover(&mut rt, "nav:group:projects");
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &ROWS),
        ["nav:group:projects"],
        "a group heading takes it too"
    );
    rt.pointer_leave();
    rt.advance(1.0);
    assert_eq!(lit(&mut rt, &ROWS), ["nav:/inbox"]);
}

#[test]
fn the_fill_fades_across_in_place() {
    let mut rt = Runtime::new(ui("/inbox"), nav, (300.0, 600.0), 1.0, false);
    rt.advance(1.0);
    let before: Vec<Rect> = ROWS.iter().map(|k| rect(&mut rt, k)).collect();
    hover(&mut rt, "nav:/updates");
    rt.advance(0.03);
    let mid = lit(&mut rt, &ROWS);
    assert!(
        mid.contains(&"nav:/inbox".to_string()) && mid.contains(&"nav:/updates".to_string()),
        "midway the one fades out as the other fades in: {mid:?}"
    );
    let after: Vec<Rect> = ROWS.iter().map(|k| rect(&mut rt, k)).collect();
    assert_eq!(before, after, "the rows stay where they are");
}

#[test]
fn the_keyboard_takes_the_light_as_the_pointer_does() {
    let mut rt = Runtime::new(ui("/inbox"), nav, (300.0, 600.0), 1.0, false);
    rt.advance(1.0);
    key(&mut rt, "Tab");
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &ROWS),
        ["nav:/"],
        "the focused link has the light"
    );
}

#[test]
fn the_fill_of_a_nested_link_spans_the_whole_row() {
    let mut rt = Runtime::new(ui("/projects/atlas"), nav, (300.0, 600.0), 1.0, false);
    rt.advance(1.0);
    let (top, nested) = (rect(&mut rt, "nav:/"), rect(&mut rt, "nav:/projects/atlas"));
    assert_eq!(
        (nested.x, nested.w),
        (top.x, top.w),
        "a nested row is as wide as the others"
    );
    assert_eq!(
        lit(&mut rt, &["nav:/", "nav:/projects/atlas"]),
        ["nav:/projects/atlas"],
        "its fill is drawn over the whole row"
    );
    hover(&mut rt, "nav:/projects/beacon");
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &["nav:/projects/atlas", "nav:/projects/beacon"]),
        ["nav:/projects/beacon"]
    );
}

fn select(s: &Ui, cx: &Cx) -> El<Ui> {
    col().size(400.0, 400.0).child(
        Select::new("region", "Region")
            .option("Europe")
            .option("Asia")
            .option("Africa")
            .option("Oceania")
            .selected(Some(1))
            .open(s.open)
            .on_open(|s: &mut Ui, open| s.open = open)
            .build(cx),
    )
}

const OPTIONS: [&str; 4] = [
    "region:list:0",
    "region:list:1",
    "region:list:2",
    "region:list:3",
];

#[test]
fn nothing_in_an_open_dropdown_moves_or_resizes_on_hover() {
    let mut rt = Runtime::new(ui("/"), select, (400.0, 400.0), 1.0, false);
    rt.update(|s, _| s.open = true);
    rt.advance(1.0);
    let parts = [
        "region",
        "region:list",
        OPTIONS[0],
        OPTIONS[1],
        OPTIONS[2],
        OPTIONS[3],
    ];
    let at_rest: Vec<Rect> = parts.iter().map(|k| rect(&mut rt, k)).collect();
    assert_eq!(
        lit(&mut rt, &OPTIONS),
        ["region:list:1"],
        "the chosen option is lit"
    );
    for k in [OPTIONS[0], OPTIONS[2], OPTIONS[3], OPTIONS[1]] {
        hover(&mut rt, k);
        // To the end of the light's slide.
        for _ in 0..24 {
            rt.advance(1.0 / 60.0);
            let now: Vec<Rect> = parts.iter().map(|k| rect(&mut rt, k)).collect();
            assert_eq!(now, at_rest, "hovering {k} moved or resized something");
        }
        assert_eq!(lit(&mut rt, &OPTIONS), [k], "one fill, on {k}");
    }
    hover(&mut rt, OPTIONS[3]);
    rt.advance(1.0);
    rt.pointer_move(390.0, 390.0);
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &OPTIONS),
        ["region:list:1"],
        "it goes back to the chosen one"
    );
    assert!(rt.state().open, "hovering does not close it");
}

fn group(_: &Ui, cx: &Cx) -> El<Ui> {
    col().size(400.0, 200.0).child(
        ToggleGroup::new("align", "Align", ["center"])
            .item(ToggleGroupItem::new("start", "Start"))
            .item(ToggleGroupItem::new("center", "Center"))
            .item(ToggleGroupItem::new("end", "End"))
            .on_toggle(|_: &mut Ui, _, _| {})
            .build(cx),
    )
}

#[test]
fn a_toggle_that_is_on_keeps_its_fill_while_another_is_hovered() {
    let keys = ["align:start", "align:center", "align:end"];
    let mut rt = Runtime::new(ui("/"), group, (400.0, 200.0), 1.0, false);
    rt.advance(1.0);
    assert_eq!(lit(&mut rt, &keys), ["align:center"]);
    hover(&mut rt, "align:end");
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &keys),
        ["align:center", "align:end"],
        "being on is a state, not a light: it never looks off"
    );
    rt.pointer_leave();
    rt.advance(1.0);
    assert_eq!(lit(&mut rt, &keys), ["align:center"]);
}

#[test]
fn the_keys_move_the_light_while_the_pointer_rests_in_the_list() {
    let mut rt = Runtime::new(ui("/"), select, (400.0, 400.0), 1.0, false);
    rt.update(|s, _| s.open = true);
    rt.advance(1.0);
    hover(&mut rt, OPTIONS[0]);
    rt.advance(1.0);
    assert_eq!(lit(&mut rt, &OPTIONS), [OPTIONS[0]]);
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowDown");
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &OPTIONS),
        [OPTIONS[2]],
        "the keyboard's row is lit, not the pointer's"
    );
    hover(&mut rt, OPTIONS[3]);
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &OPTIONS),
        [OPTIONS[3]],
        "moving the pointer takes it back"
    );
}

#[test]
fn a_select_opened_by_key_gives_the_light_back_when_the_pointer_leaves() {
    let mut rt = Runtime::new(ui("/"), select, (400.0, 400.0), 1.0, false);
    rt.advance(1.0);
    rt.focus("region");
    key(&mut rt, "ArrowDown");
    rt.advance(1.0);
    assert!(rt.state().open);
    assert_eq!(
        lit(&mut rt, &OPTIONS),
        [OPTIONS[1]],
        "it opens on the chosen option"
    );
    key(&mut rt, "ArrowDown");
    rt.advance(1.0);
    assert_eq!(lit(&mut rt, &OPTIONS), [OPTIONS[2]]);
    hover(&mut rt, OPTIONS[3]);
    rt.advance(1.0);
    assert_eq!(lit(&mut rt, &OPTIONS), [OPTIONS[3]]);
    rt.pointer_move(390.0, 390.0);
    rt.advance(1.0);
    assert_eq!(
        lit(&mut rt, &OPTIONS),
        [OPTIONS[1]],
        "the chosen option has it again"
    );
}

/// The boxes of `keys` now.
fn boxes<S: 'static>(rt: &mut Runtime<S>, keys: &[&str]) -> Vec<Rect> {
    keys.iter().map(|k| rect(rt, k)).collect()
}

#[test]
fn a_pointer_that_comes_in_while_the_panel_enters_moves_nothing() {
    let parts = [
        "region",
        "region:list",
        OPTIONS[0],
        OPTIONS[1],
        OPTIONS[2],
        OPTIONS[3],
    ];
    // Where the option is once the panel has come in.
    let mut settled = Runtime::new(ui("/"), select, (400.0, 400.0), 1.0, false);
    settled.update(|s, _| s.open = true);
    settled.advance(1.0);
    let target = rect(&mut settled, OPTIONS[2]);
    let (mut still, mut moved) = (
        Runtime::new(ui("/"), select, (400.0, 400.0), 1.0, false),
        Runtime::new(ui("/"), select, (400.0, 400.0), 1.0, false),
    );
    for rt in [&mut still, &mut moved] {
        rt.advance(1.0);
        rt.update(|s, _| s.open = true);
        rt.advance(0.05);
    }
    moved.pointer_move(target.x + target.w / 2.0, target.y + target.h / 2.0);
    for _ in 0..30 {
        still.advance(1.0 / 60.0);
        moved.advance(1.0 / 60.0);
        assert_eq!(
            boxes(&mut moved, &parts),
            boxes(&mut still, &parts),
            "the pointer changed where something is"
        );
    }
    assert_eq!(lit(&mut moved, &OPTIONS), [OPTIONS[2]]);
}

fn menus(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .size(600.0, 400.0)
        .pad(16.0)
        .gap(16.0)
        .child(
            Menubar::new(
                "mb",
                vec![
                    MenubarMenu::new(
                        "File",
                        vec![MenuOption::new("New"), MenuOption::new("Open")],
                    ),
                    MenubarMenu::new(
                        "Edit",
                        vec![MenuOption::new("Undo"), MenuOption::new("Redo")],
                    ),
                ],
            )
            .bind(&s.bar, |s: &mut Ui| &mut s.bar)
            .build(cx),
        )
        .child(
            Dropdown::new("more", "More")
                .items(vec![
                    MenuOption::new("Rename"),
                    MenuOption::new("Move to")
                        .submenu(vec![MenuOption::new("Inbox"), MenuOption::new("Archive")]),
                    MenuOption::new("Delete"),
                ])
                .bind(&s.menu, |s: &mut Ui| &mut s.menu)
                .build(cx),
        )
}

#[test]
fn a_submenu_that_opens_on_hover_moves_nothing_in_its_menu() {
    let mut rt = Runtime::new(ui("/"), menus, (600.0, 400.0), 1.0, false);
    rt.update(|s, _| s.menu.open());
    rt.advance(1.0);
    let parts = [
        "more",
        "more:menu",
        "more:menu:0",
        "more:menu:1",
        "more:menu:2",
    ];
    let before = boxes(&mut rt, &parts);
    hover(&mut rt, "more:menu:1");
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
        assert_eq!(
            boxes(&mut rt, &parts),
            before,
            "opening the submenu moved its menu"
        );
    }
    assert_eq!(
        lit(&mut rt, &["more:menu:0", "more:menu:1", "more:menu:2"]),
        ["more:menu:1"]
    );
}

#[test]
fn switching_menus_along_the_bar_moves_neither_the_bar_nor_the_menu() {
    let bar = ["mb:m:0", "mb:m:1"];
    let mut direct = Runtime::new(ui("/"), menus, (600.0, 400.0), 1.0, false);
    direct.advance(1.0);
    let (r, _) = (rect(&mut direct, "mb:m:1"), ());
    direct.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    direct.pointer_leave();
    direct.advance(1.0);
    let want = boxes(&mut direct, &["mb:m:0", "mb:m:1", "mb:list:1"]);

    let mut rt = Runtime::new(ui("/"), menus, (600.0, 400.0), 1.0, false);
    rt.advance(1.0);
    let at_rest = boxes(&mut rt, &bar);
    let r = rect(&mut rt, "mb:m:0");
    rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.advance(1.0);
    // With a menu open, the pointer going over another button of the bar opens its menu.
    hover(&mut rt, "mb:m:1");
    for _ in 0..30 {
        rt.advance(1.0 / 60.0);
        assert_eq!(boxes(&mut rt, &bar), at_rest, "switching moved the bar");
    }
    assert!(rt.rect_of("mb:list:0").is_none(), "the first menu closed");
    rt.pointer_leave();
    rt.advance(1.0);
    assert_eq!(boxes(&mut rt, &["mb:m:0", "mb:m:1", "mb:list:1"]), want);
    // Under the open menu, what is not the bar still does not answer the pointer.
    let page = rect(&mut rt, "more");
    rt.pointer_move(page.x + page.w / 2.0, page.y + page.h / 2.0);
    rt.advance(1.0);
    assert!(
        rt.rect_of("mb:list:1").is_some(),
        "hovering the page leaves the menu open"
    );
}
