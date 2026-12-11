//! One light per list or bar: the chosen item has the fill at rest, the item under the pointer
//! or the keyboard takes it while it is there, and nothing moves or resizes for it.

mod common;

use common::{key, rect};
use weft::{Builtin, Cx, El, Rect, Runtime, col};
use weft_gfx::{Cmd, Paint};
use weft_kit::{Nav, NavGroup, NavItem, NavModel, Select, ToggleGroup, ToggleGroupItem};

struct Ui {
    path: String,
    groups: NavModel,
    open: bool,
}

fn ui(path: &str) -> Ui {
    Ui {
        path: path.into(),
        groups: NavModel::new(),
        open: false,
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
        for _ in 0..12 {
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
fn a_toggle_group_holds_one_light_too() {
    let keys = ["align:start", "align:center", "align:end"];
    let mut rt = Runtime::new(ui("/"), group, (400.0, 200.0), 1.0, false);
    rt.advance(1.0);
    assert_eq!(lit(&mut rt, &keys), ["align:center"]);
    hover(&mut rt, "align:end");
    rt.advance(1.0);
    assert_eq!(lit(&mut rt, &keys), ["align:end"]);
    rt.pointer_leave();
    rt.advance(1.0);
    assert_eq!(lit(&mut rt, &keys), ["align:center"]);
}
