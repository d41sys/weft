//! Overlays written inside a row of a `list` or a part kept by `memo`: they are placed in the
//! window, above what is around them, and live as long as the row or the part does.

use serde_json::Value;
use weft_core::{Cx, El, KeyEvent, MenuItem, Runtime, col, el, list, memo, menu, row, text};

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

#[derive(Default)]
struct App {
    /// The row whose menu is open.
    open: Option<usize>,
    /// Bumped to make the view, and so the rows, run again.
    again: u32,
    log: Vec<String>,
    dismissed: u32,
    /// The part kept by `memo`: whether its menu is open.
    part_open: bool,
}

const ROW_H: f32 = 40.0;

fn view(s: &App, cx: &Cx) -> El<App> {
    let _ = s.again;
    col()
        .key("root")
        .pad(8.0)
        .gap(8.0)
        .child(col().key("view").h(240.0).scroll_y().child(list(
            "rows",
            100,
            |i| i,
            |s: &App, cx: &Cx, i| {
                let more = format!("more-{i}");
                let mut b = el()
                    .key(more.clone())
                    .size(60.0, 24.0)
                    .focusable()
                    .tooltip(format!("More about {i}"))
                    .on_press(move |s: &mut App| s.open = Some(i));
                if s.open == Some(i) {
                    b = b.child(menu(
                        cx,
                        format!("menu-{i}"),
                        more.clone(),
                        vec![
                            MenuItem::new("Rename")
                                .on_press(move |s: &mut App| s.log.push(format!("rename {i}"))),
                            MenuItem::new("Delete"),
                        ],
                        |s: &mut App| {
                            s.open = None;
                            s.dismissed += 1;
                        },
                    ));
                }
                row()
                    .h(ROW_H)
                    .child(text(format!("row {i}")).grow(1.0))
                    .child(b)
            },
        )))
        .child(part(s, cx))
        .child(
            el().key("below")
                .size(80.0, 24.0)
                .focusable()
                .on_press(|s: &mut App| s.log.push("below".into())),
        )
}

/// A small box that clips, with a part kept by `memo` in it: a button with a tooltip and, when
/// open, a menu that is taller than the box.
fn part(s: &App, cx: &Cx) -> El<App> {
    let open = s.part_open;
    let shown = open.then(|| {
        menu(
            cx,
            "tray-menu",
            "tray",
            vec![
                MenuItem::new("One"),
                MenuItem::new("Two"),
                MenuItem::new("Three"),
                MenuItem::new("Four"),
            ],
            |s: &mut App| s.part_open = false,
        )
    });
    el().key("box")
        .size(200.0, 30.0)
        .clip()
        .child(memo("tray-part", u64::from(open), move || {
            let mut b = el()
                .key("tray")
                .size(60.0, 24.0)
                .focusable()
                .tooltip("The tray")
                .on_press(|s: &mut App| s.part_open = true);
            if let Some(m) = shown {
                b = b.child(m);
            }
            row().child(b)
        }))
}

fn app() -> Runtime<App> {
    Runtime::new(App::default(), view, (400.0, 480.0), 1.0, false)
}

fn key(rt: &mut Runtime<App>, name: &str) {
    rt.key_down(&KeyEvent::new(name));
}

fn focused(rt: &mut Runtime<App>) -> Option<String> {
    rt.tree();
    rt.focused().map(|k| k.as_str().to_string())
}

fn present(rt: &mut Runtime<App>, key: &str) -> bool {
    find(&rt.tree(), key).is_some()
}

fn open_row(rt: &mut Runtime<App>, i: usize) {
    let r = rt.rect_of(&format!("more-{i}")).unwrap();
    assert!(
        rt.press_at(r.x + 2.0, r.y + 2.0),
        "the button took the press"
    );
}

#[test]
fn a_menu_opened_from_a_row_is_put_by_its_button_and_takes_the_focus_and_the_keys() {
    let mut rt = app();
    open_row(&mut rt, 2);
    assert!(present(&mut rt, "menu-2"));
    let button = rt.rect_of("more-2").unwrap();
    let menu = rt.rect_of("menu-2").unwrap();
    assert!(
        menu.x <= button.x,
        "its button is under it, or it is moved in from the edge"
    );
    assert!(menu.x + menu.w <= 400.0, "in the window");
    assert!(menu.y >= button.y + button.h, "under it");
    assert_eq!(find(&rt.tree(), "menu-2").unwrap()["overlay"], true);
    assert_eq!(
        focused(&mut rt).as_deref(),
        Some("menu-2:0"),
        "the focus is in"
    );

    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu-2:1"));
    key(&mut rt, "ArrowUp");
    key(&mut rt, "Enter");
    assert_eq!(rt.update(|s, _| s.log.clone()), ["rename 2"]);
    assert!(!present(&mut rt, "menu-2"), "closed by the item");
    assert_eq!(
        focused(&mut rt).as_deref(),
        Some("more-2"),
        "the focus is back on the button"
    );
}

#[test]
fn a_menu_from_a_row_is_over_the_rows_below_it_and_is_not_cut_by_the_view() {
    let mut rt = app();
    // The last row in view: the menu is taller than what is left of the view under it.
    open_row(&mut rt, 4);
    let view = rt.rect_of("view").unwrap();
    let menu = rt.rect_of("menu-4").unwrap();
    let button = rt.rect_of("more-4").unwrap();
    assert!(
        menu.y + menu.h > view.y + view.h,
        "it reaches past the bottom of the view that scrolls its row"
    );
    assert!(menu.y >= button.y + button.h, "and is under its button");
    // A press on an item reaches the item, not the row or the list under it.
    let item = rt.rect_of("menu-4:1").unwrap();
    rt.press_at(item.x + 2.0, item.y + 2.0);
    assert!(!present(&mut rt, "menu-4"));
    assert_eq!(rt.update(|s, _| s.dismissed), 1);
}

#[test]
fn a_press_outside_a_menu_from_a_row_closes_it_and_reaches_what_is_under_it() {
    let mut rt = app();
    open_row(&mut rt, 1);
    let below = rt.rect_of("below").unwrap();
    rt.press_at(below.x + 2.0, below.y + 2.0);
    assert!(!present(&mut rt, "menu-1"));
    assert_eq!(
        rt.update(|s, _| s.log.clone()),
        ["below"],
        "the button under took it"
    );
    assert_eq!(rt.update(|s, _| s.open), None);

    open_row(&mut rt, 1);
    key(&mut rt, "Escape");
    assert!(!present(&mut rt, "menu-1"));
    assert_eq!(focused(&mut rt).as_deref(), Some("more-1"));
}

#[test]
fn a_menu_from_a_row_survives_scrolling_and_goes_along_with_its_button() {
    let mut rt = app();
    open_row(&mut rt, 3);
    let before = rt.rect_of("menu-3").unwrap();
    let button = rt.rect_of("more-3").unwrap();
    assert!(rt.scroll_by("view", 0.0, 20.0));
    assert!(present(&mut rt, "menu-3"), "still open");
    let after = rt.rect_of("menu-3").unwrap();
    let moved = rt.rect_of("more-3").unwrap();
    assert_eq!(moved.y, button.y - 20.0, "the button went with the scroll");
    assert_eq!(after.y, before.y - 20.0, "and the menu with the button");
    assert_eq!(after.x, before.x);
    assert_eq!(
        focused(&mut rt).as_deref(),
        Some("menu-3:0"),
        "the focus stayed in"
    );
    assert_eq!(rt.update(|s, _| s.dismissed), 0, "nothing closed it");

    // And it still takes its keys and presses at the new place.
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu-3:1"));
    let item = rt.rect_of("menu-3:0").unwrap();
    rt.press_at(item.x + 2.0, item.y + 2.0);
    assert_eq!(rt.update(|s, _| s.log.clone()), ["rename 3"]);
}

#[test]
fn a_menu_from_a_row_survives_the_rows_being_built_again() {
    let mut rt = app();
    open_row(&mut rt, 2);
    key(&mut rt, "ArrowDown");
    let at = rt.rect_of("menu-2").unwrap();
    for _ in 0..3 {
        rt.update(|s, _| s.again += 1);
        assert!(
            present(&mut rt, "menu-2"),
            "still open after the view ran again"
        );
    }
    assert_eq!(rt.rect_of("menu-2").unwrap(), at, "and where it was");
    assert_eq!(
        focused(&mut rt).as_deref(),
        Some("menu-2:1"),
        "with the focus where it was"
    );
    assert_eq!(rt.update(|s, _| s.dismissed), 0);
    // The row is the same one: closing from the state takes the menu out, and gives the focus back.
    rt.update(|s, _| s.open = None);
    assert!(!present(&mut rt, "menu-2"));
    assert_eq!(focused(&mut rt).as_deref(), Some("more-2"));
}

#[test]
fn a_menu_from_a_row_closes_when_its_row_leaves_the_built_range_and_stays_closed() {
    let mut rt = app();
    open_row(&mut rt, 0);
    assert!(present(&mut rt, "menu-0"));
    // The row is not kept built for the focus that is in its menu.
    assert!(rt.scroll_by("view", 0.0, 2000.0));
    rt.tree();
    assert!(!present(&mut rt, "more-0"), "the row is not built any more");
    assert!(!present(&mut rt, "menu-0"), "and its menu is gone");
    assert_eq!(rt.update(|s, _| s.open), None, "the app was told it closed");
    assert_eq!(rt.update(|s, _| s.dismissed), 1);
    // Back where it was: the row is built again without a menu.
    assert!(rt.scroll_by("view", 0.0, -2000.0));
    rt.advance(0.2);
    assert!(present(&mut rt, "more-0"));
    assert!(!present(&mut rt, "menu-0"));
    assert_eq!(rt.update(|s, _| s.dismissed), 1, "told once");
}

#[test]
fn a_menu_from_a_row_does_not_hold_the_row_built_through_its_focus() {
    let mut rt = app();
    open_row(&mut rt, 1);
    assert!(rt.scroll_by("view", 0.0, 2000.0));
    rt.tree();
    assert!(!present(&mut rt, "more-1"));
    // The runtime still works: a press on a row now there opens its menu.
    let visible: Vec<usize> = (40..60)
        .filter(|i| present(&mut rt, &format!("more-{i}")))
        .collect();
    let i = *visible.first().expect("rows are built where the view is");
    open_row(&mut rt, i);
    assert!(present(&mut rt, &format!("menu-{i}")));
}

#[test]
fn an_overlay_in_a_memo_part_is_in_the_window_above_the_box_that_clips_it() {
    let mut rt = app();
    let (x, y) = {
        let r = rt.rect_of("tray").unwrap();
        (r.x + 2.0, r.y + 2.0)
    };
    assert!(rt.press_at(x, y));
    assert!(present(&mut rt, "tray-menu"));
    let clip = rt.rect_of("box").unwrap();
    let menu = rt.rect_of("tray-menu").unwrap();
    assert!(
        menu.y + menu.h > clip.y + clip.h,
        "the menu is taller than the box that clips what is in it"
    );
    assert_eq!(focused(&mut rt).as_deref(), Some("tray-menu:0"));
    // Its last item is below the box: a press there reaches it, and not "below".
    let last = rt.rect_of("tray-menu:3").unwrap();
    assert!(last.y > clip.y + clip.h);
    rt.press_at(last.x + 2.0, last.y + 2.0);
    assert!(!present(&mut rt, "tray-menu"), "closed by its item");
    assert!(rt.update(|s, _| s.log.is_empty()));
}

#[test]
fn an_overlay_in_a_memo_part_stays_while_the_view_runs_again_and_closes_on_escape() {
    let mut rt = app();
    let r = rt.rect_of("tray").unwrap();
    rt.press_at(r.x + 2.0, r.y + 2.0);
    let at = rt.rect_of("tray-menu").unwrap();
    // The version of the part is the same: it is not built again, and its menu stays.
    for _ in 0..3 {
        rt.update(|s, _| s.again += 1);
    }
    assert!(present(&mut rt, "tray-menu"));
    assert_eq!(rt.rect_of("tray-menu").unwrap(), at);
    assert_eq!(focused(&mut rt).as_deref(), Some("tray-menu:0"));
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&mut rt).as_deref(), Some("tray-menu:1"));
    key(&mut rt, "Escape");
    assert!(!present(&mut rt, "tray-menu"));
    assert_eq!(
        focused(&mut rt).as_deref(),
        Some("tray"),
        "the focus is back"
    );
}

fn hover(rt: &mut Runtime<App>, key: &str) {
    let r = rt.rect_of(key).unwrap();
    rt.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
}

#[test]
fn tooltips_work_on_an_element_in_a_row_and_in_a_memo_part() {
    let mut rt = app();
    hover(&mut rt, "more-1");
    rt.advance(0.3);
    assert!(!present(&mut rt, "weft-tooltip"), "too soon");
    rt.advance(0.3);
    let tree = rt.tree();
    let tip = find(&tree, "weft-tooltip").expect("after the delay");
    assert_eq!(tip["role"], "tooltip");
    let button = rt.rect_of("more-1").unwrap();
    let at = rt.rect_of("weft-tooltip").unwrap();
    assert_eq!(at.y, button.y + button.h + 6.0, "by the button, not on it");

    hover(&mut rt, "tray");
    rt.advance(0.6);
    let tip = rt.rect_of("weft-tooltip").unwrap();
    let tray = rt.rect_of("tray").unwrap();
    assert_eq!(tip.y, tray.y + tray.h + 6.0, "by the button in the part");
}
