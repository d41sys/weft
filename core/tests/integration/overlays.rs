//! Overlays, the menu and the select, tooltips, dropped files, file panels, links and shortcuts,
//! through the runtime as a person reaches them.

use std::path::PathBuf;

use serde_json::Value;
use weft_core::{
    Cx, DropPhase, El, KeyEvent, MenuItem, OpenOptions, PanelKind, PanelOptions, Role, Runtime,
    SaveOptions, SelectOption, Shortcuts, Strings, col, el, menu, overlay, row, select,
};

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

fn texts(node: &Value, out: &mut Vec<String>) {
    if let Some(t) = node["text"].as_str() {
        out.push(t.to_string());
    }
    for c in node["children"].as_array().into_iter().flatten() {
        texts(c, out);
    }
}

#[derive(Default)]
struct App {
    pop: bool,
    menu: bool,
    sel_open: bool,
    choice: Option<usize>,
    y: f32,
    x: f32,
    log: Vec<String>,
}

fn view(s: &App, cx: &Cx) -> El<App> {
    let mut trigger = el()
        .key("trigger")
        .size(80.0, 24.0)
        .focusable()
        .on_press(|s: &mut App| s.pop = true);
    if s.pop {
        trigger = trigger.child(
            overlay()
                .key("pop")
                .role(Role::Dialog)
                .anchor("trigger")
                .on_dismiss(|s: &mut App| s.pop = false)
                .size(120.0, 60.0)
                .gap(4.0)
                .child(el().key("inner1").size(100.0, 20.0).focusable())
                .child(el().key("inner2").size(100.0, 20.0).focusable()),
        );
    }
    let mut menu_btn = el()
        .key("menu-btn")
        .size(80.0, 24.0)
        .focusable()
        .on_press(|s: &mut App| s.menu = true);
    if s.menu {
        let item = |name: &'static str| {
            MenuItem::new(name).on_press(move |s: &mut App| s.log.push(name.to_string()))
        };
        menu_btn = menu_btn.child(menu(
            cx,
            "menu",
            "menu-btn",
            vec![
                item("New"),
                item("Open").disabled(true),
                item("Save").shortcut(cx, "save"),
                MenuItem::separator(),
                item("Quit"),
            ],
            |s: &mut App| s.menu = false,
        ));
    }
    col()
        .key("root")
        .pad(10.0)
        .gap(8.0)
        .child(el().h(s.y).min_h(s.y))
        .child(
            row()
                .gap(60.0)
                .child(el().w(s.x).min_w(s.x).h(1.0))
                .child(trigger)
                .child(
                    el().key("far")
                        .size(40.0, 24.0)
                        .focusable()
                        .on_press(|s: &mut App| s.log.push("far".into())),
                ),
        )
        .child(
            el().key("under")
                .size(80.0, 24.0)
                .focusable()
                .on_press(|s: &mut App| s.log.push("under".into())),
        )
        .child(menu_btn)
        .child(
            select(
                cx,
                "sel",
                "Pick one",
                ["Apple", "Banana", "Cherry"],
                weft_core::SelectState::new(s.choice, s.sel_open),
                |s: &mut App, open| s.sel_open = open,
                |s: &mut App, i| s.choice = Some(i),
            )
            .w(220.0),
        )
        .child(
            el().key("tipped")
                .size(80.0, 24.0)
                .tooltip("Saves the file"),
        )
}

fn app() -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), view, (400.0, 300.0), 1.0, false);
    rt.set_shortcuts(Shortcuts::new().bind("mod+s", "save", |s: &mut App, _| {
        s.log.push("shortcut save".into())
    }));
    rt
}

fn key(rt: &mut Runtime<App>, name: &str) {
    rt.key_down(&KeyEvent::new(name));
}

fn focused(rt: &mut Runtime<App>) -> Option<String> {
    // What the view and the layout have made of the last input first.
    rt.tree();
    rt.focused().map(|k| k.as_str().to_string())
}

fn present(rt: &mut Runtime<App>, key: &str) -> bool {
    find(&rt.tree(), key).is_some()
}

#[test]
fn an_overlay_goes_under_its_anchor_and_flips_over_it_when_there_is_no_room() {
    let mut rt = app();
    rt.update(|s, _| {
        s.y = 10.0;
        s.pop = true;
    });
    let anchor = rt.rect_of("trigger").unwrap();
    let pop = rt.rect_of("pop").unwrap();
    assert_eq!((pop.x, pop.y), (anchor.x, anchor.y + anchor.h + 4.0));
    assert_eq!((pop.w, pop.h), (120.0, 60.0));
    assert_eq!(find(&rt.tree(), "pop").unwrap()["side"], "bottom");
    assert_eq!(find(&rt.tree(), "pop").unwrap()["role"], "dialog");

    // Near the bottom of the window it goes over the anchor instead.
    rt.update(|s, _| s.y = 200.0);
    let anchor = rt.rect_of("trigger").unwrap();
    let pop = rt.rect_of("pop").unwrap();
    assert_eq!(pop.y, anchor.y - 4.0 - 60.0);
    assert_eq!(find(&rt.tree(), "pop").unwrap()["side"], "top");
}

#[test]
fn an_overlay_is_kept_inside_the_window() {
    let mut rt = app();
    rt.update(|s, _| {
        s.x = 210.0;
        s.pop = true;
    });
    let anchor = rt.rect_of("trigger").unwrap();
    assert!(
        anchor.x + 120.0 > 400.0 - 8.0,
        "the anchor is near the edge"
    );
    let pop = rt.rect_of("pop").unwrap();
    assert_eq!(pop.x, 400.0 - 8.0 - 120.0);
}

#[test]
fn an_overlay_is_above_the_rest_and_is_found_first_by_the_pointer() {
    let mut rt = app();
    rt.update(|s, _| s.pop = true);
    // The overlay covers the button under the trigger: a press there reaches the overlay.
    let under = rt.rect_of("under").unwrap();
    let pop = rt.rect_of("pop").unwrap();
    assert!(
        pop.y < under.y + under.h && pop.y + pop.h > under.y,
        "they overlap"
    );
    let inner = rt.rect_of("inner1").unwrap();
    rt.press_at(inner.x + 2.0, inner.y + 2.0);
    assert_eq!(focused(&mut rt).as_deref(), Some("inner1"));
    assert!(rt.update(|s, _| s.log.clone()).is_empty());
}

#[test]
fn a_press_outside_closes_the_overlay_and_goes_no_further() {
    let mut rt = app();
    rt.update(|s, _| s.pop = true);
    // Where nothing of the overlay is, and a button is.
    let far = rt.rect_of("far").unwrap();
    rt.press_at(far.x + 2.0, far.y + 2.0);
    assert!(!present(&mut rt, "pop"), "closed");
    assert!(
        rt.update(|s, _| s.log.is_empty()),
        "the button under the press did not take it"
    );
    rt.press_at(far.x + 2.0, far.y + 2.0);
    assert_eq!(
        rt.update(|s, _| s.log.clone()),
        ["far"],
        "with it closed the button takes it"
    );
    rt.update(|s, _| s.log.clear());
    // A press inside does not close it.
    rt.update(|s, _| s.pop = true);
    let inner = rt.rect_of("inner2").unwrap();
    rt.press_at(inner.x + 2.0, inner.y + 2.0);
    assert!(present(&mut rt, "pop"));
}

#[test]
fn escape_closes_the_overlay_and_the_focus_goes_back() {
    let mut rt = app();
    rt.focus("trigger");
    key(&mut rt, "Enter");
    assert!(present(&mut rt, "pop"), "Enter pressed the trigger");
    assert_eq!(
        focused(&mut rt).as_deref(),
        Some("inner1"),
        "the focus moved in"
    );
    key(&mut rt, "Escape");
    assert!(!present(&mut rt, "pop"));
    assert_eq!(focused(&mut rt).as_deref(), Some("trigger"), "and back out");
}

#[test]
fn the_focus_stays_in_the_overlay_while_it_is_open() {
    let mut rt = app();
    rt.focus("trigger");
    key(&mut rt, "Enter");
    for _ in 0..5 {
        key(&mut rt, "Tab");
        let at = focused(&mut rt).unwrap();
        assert!(at == "inner1" || at == "inner2", "Tab went to {at}");
    }
    rt.update(|s, _| s.pop = false);
    assert_eq!(focused(&mut rt).as_deref(), Some("trigger"));
}

#[test]
fn the_pointer_does_not_reach_what_is_under_an_open_overlay() {
    let mut rt = app();
    rt.update(|s, _| s.pop = true);
    let btn = rt.rect_of("far").unwrap();
    let pop = rt.rect_of("pop").unwrap();
    assert!(btn.x > pop.x + pop.w, "the button is clear of the overlay");
    rt.pointer_move(btn.x + 2.0, btn.y + 2.0);
    assert_ne!(find(&rt.tree(), "far").unwrap()["hovered"], true);
    rt.update(|s, _| s.pop = false);
    rt.pointer_move(btn.x + 3.0, btn.y + 3.0);
    assert_eq!(
        find(&rt.tree(), "far").unwrap()["hovered"],
        true,
        "with it closed it is"
    );
}

#[test]
fn a_menu_is_moved_through_with_the_arrows_home_end_and_letters() {
    let mut rt = app();
    rt.focus("menu-btn");
    key(&mut rt, "Enter");
    assert_eq!(find(&rt.tree(), "menu").unwrap()["role"], "menu");
    assert_eq!(find(&rt.tree(), "menu:0").unwrap()["role"], "menuitem");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu:0"));
    // The disabled item is passed over.
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu:2"));
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu:4"));
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu:0"), "it goes round");
    key(&mut rt, "ArrowUp");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu:4"));
    key(&mut rt, "Home");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu:0"));
    key(&mut rt, "End");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu:4"));
    // Typing finds an item by its first letters.
    key(&mut rt, "s");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu:2"));
    rt.advance(1.5);
    key(&mut rt, "n");
    assert_eq!(
        focused(&mut rt).as_deref(),
        Some("menu:0"),
        "after a pause the word starts again"
    );
}

#[test]
fn typing_letters_in_a_row_make_a_word_and_a_pause_ends_it() {
    let mut rt = app();
    rt.focus("menu-btn");
    key(&mut rt, "Enter");
    key(&mut rt, "q");
    assert_eq!(focused(&mut rt).as_deref(), Some("menu:4"));
    key(&mut rt, "n");
    // "qn" is no item's start: the focus stays.
    assert_eq!(focused(&mut rt).as_deref(), Some("menu:4"));
    rt.advance(1.5);
    key(&mut rt, "n");
    assert_eq!(
        focused(&mut rt).as_deref(),
        Some("menu:0"),
        "a second later it is a new word"
    );
}

#[test]
fn enter_presses_the_item_closes_the_menu_and_gives_the_focus_back() {
    let mut rt = app();
    rt.focus("menu-btn");
    key(&mut rt, "Enter");
    key(&mut rt, "End");
    key(&mut rt, "Enter");
    assert_eq!(rt.update(|s, _| s.log.clone()), ["Quit"]);
    assert!(!present(&mut rt, "menu"));
    assert_eq!(focused(&mut rt).as_deref(), Some("menu-btn"));
}

#[test]
fn a_menu_item_shows_the_chord_of_its_shortcut_in_the_right_column() {
    let mut rt = app();
    rt.update(|s, _| s.menu = true);
    let tree = rt.tree();
    let mut said = Vec::new();
    texts(find(&tree, "menu:2").unwrap(), &mut said);
    assert_eq!(said, ["Save", "⌘S"]);
    let mut plain = Vec::new();
    texts(find(&tree, "menu:0").unwrap(), &mut plain);
    assert_eq!(plain, ["New"]);
    // The chord is at the right edge of the item.
    let item = rt.rect_of("menu:2").unwrap();
    let menu = rt.rect_of("menu").unwrap();
    assert!(menu.x + menu.w >= item.x + item.w);
}

#[test]
fn a_shortcut_runs_its_action_when_no_element_took_the_key() {
    let mut rt = app();
    let mut ev = KeyEvent::new("s");
    ev.mods.cmd = true;
    assert!(rt.key_down(&ev));
    assert_eq!(rt.update(|s, _| s.log.clone()), ["shortcut save"]);
    // Without the modifier it is a plain letter.
    key(&mut rt, "s");
    assert_eq!(rt.update(|s, _| s.log.len()), 1);
}

#[test]
fn a_select_opens_chooses_and_closes() {
    let mut rt = app();
    assert_eq!(find(&rt.tree(), "sel").unwrap()["role"], "combobox");
    rt.focus("sel");
    key(&mut rt, "ArrowDown");
    assert!(rt.update(|s, _| s.sel_open));
    assert_eq!(find(&rt.tree(), "sel:list").unwrap()["role"], "listbox");
    let (button, list) = (rt.rect_of("sel").unwrap(), rt.rect_of("sel:list").unwrap());
    assert_eq!(
        (list.x, list.w),
        (button.x, button.w),
        "as wide as its button"
    );
    assert_eq!(focused(&mut rt).as_deref(), Some("sel:list:0"));
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&mut rt).as_deref(), Some("sel:list:2"));
    key(&mut rt, "b");
    assert_eq!(focused(&mut rt).as_deref(), Some("sel:list:1"));
    key(&mut rt, "Enter");
    assert_eq!(rt.update(|s, _| s.choice), Some(1));
    assert!(!present(&mut rt, "sel:list"));
    assert_eq!(focused(&mut rt).as_deref(), Some("sel"));
    assert_eq!(find(&rt.tree(), "sel").unwrap()["label"], "Banana");
    // Opened again, it starts on the chosen option; Escape closes it and keeps the choice.
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&mut rt).as_deref(), Some("sel:list:1"));
    key(&mut rt, "Escape");
    assert!(!rt.update(|s, _| s.sel_open));
    assert_eq!(rt.update(|s, _| s.choice), Some(1));
}

fn centre(rt: &mut Runtime<App>, key: &str) -> (f32, f32) {
    let r = rt.rect_of(key).unwrap();
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

#[test]
fn a_tooltip_shows_after_the_delay_and_not_before() {
    let mut rt = app();
    let (x, y) = centre(&mut rt, "tipped");
    rt.pointer_move(x, y);
    rt.advance(0.3);
    assert!(!present(&mut rt, "weft-tooltip"), "too soon");
    rt.advance(0.3);
    let tree = rt.tree();
    let tip = find(&tree, "weft-tooltip").expect("after the delay");
    assert_eq!(tip["role"], "tooltip");
    let mut said = Vec::new();
    texts(tip, &mut said);
    assert_eq!(said, ["Saves the file"]);
    // It is by the element, not on it.
    let tipped = rt.rect_of("tipped").unwrap();
    let at = rt.rect_of("weft-tooltip").unwrap();
    assert_eq!(at.y, tipped.y + tipped.h + 6.0);
    // The pointer going away ends it.
    rt.pointer_move(390.0, 290.0);
    rt.advance(1.0);
    assert!(!present(&mut rt, "weft-tooltip"));
}

#[test]
fn a_tooltip_waits_as_long_under_reduced_motion_and_only_loses_its_fade() {
    let delay = weft_core::Theme::light().motion.tooltip_delay;
    for reduced in [false, true] {
        let mut rt = Runtime::new(App::default(), view, (400.0, 300.0), 1.0, false);
        rt.set_reduced_motion(reduced);
        let (x, y) = centre(&mut rt, "tipped");
        rt.pointer_move(x, y);
        rt.advance(delay - 0.1);
        assert!(
            !present(&mut rt, "weft-tooltip"),
            "reduced {reduced}: too soon"
        );
        rt.advance(0.2);
        assert!(present(&mut rt, "weft-tooltip"), "reduced {reduced}: shown");
        rt.pointer_move(390.0, 290.0);
        let left = find(&rt.tree(), "weft-tooltip").map(|t| t["leaving"] == true);
        // With motion it fades out and is still there, leaving; without, it is gone at once.
        assert_eq!(
            left,
            if reduced { None } else { Some(true) },
            "reduced {reduced}"
        );
    }
}

#[test]
fn a_press_or_a_key_hides_a_tooltip_until_the_pointer_comes_back() {
    let mut rt = app();
    let (x, y) = centre(&mut rt, "tipped");
    rt.pointer_move(x, y);
    rt.advance(0.6);
    assert!(present(&mut rt, "weft-tooltip"));
    key(&mut rt, "a");
    rt.advance(1.0);
    assert!(!present(&mut rt, "weft-tooltip"), "a key hid it");
    rt.advance(2.0);
    assert!(!present(&mut rt, "weft-tooltip"), "and it stays hidden");
    rt.pointer_move(390.0, 290.0);
    rt.pointer_move(x, y);
    rt.advance(0.6);
    assert!(
        present(&mut rt, "weft-tooltip"),
        "back on it, it waits again"
    );
}

#[derive(Default)]
struct Files {
    log: Vec<String>,
    picked: Vec<(String, PanelKind, Vec<PathBuf>)>,
}

fn files_view(_: &Files, _: &Cx) -> El<Files> {
    col()
        .pad(10.0)
        .gap(8.0)
        .child(
            col()
                .key("zone")
                .size(200.0, 80.0)
                .on_drop(|s: &mut Files, ev| {
                    let names: Vec<_> = ev
                        .paths
                        .iter()
                        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                        .collect();
                    s.log.push(format!("{:?} {}", ev.phase, names.join(",")));
                })
                .child(el().key("inside").size(50.0, 20.0)),
        )
        .child(el().key("open").size(60.0, 20.0).on_press_with(|_, a| {
            a.open_panel("avatar", OpenOptions::new().extensions(["png"]));
        }))
        .child(el().key("save").size(60.0, 20.0).on_press_with(|_, a| {
            a.save_panel("export", SaveOptions::new().name("notes.txt"));
        }))
        .child(el().key("link").size(60.0, 20.0).on_press_with(|_, a| {
            a.open_url("https://example.com/docs");
            a.open_url("file:///etc/passwd");
            a.open_url("not a link");
        }))
}

fn files() -> Runtime<Files> {
    let mut rt = Runtime::new(Files::default(), files_view, (300.0, 300.0), 1.0, false);
    rt.on_file_choice(|s: &mut Files, _, c| {
        s.picked.push((c.tag.clone(), c.kind, c.paths.clone()));
    });
    rt
}

#[test]
fn files_dragged_over_an_element_enter_and_leave_and_a_drop_is_told_where_it_fell() {
    let mut rt = files();
    let a = PathBuf::from("/tmp/a.png");
    let b = PathBuf::from("/tmp/b.png");
    let zone = rt.rect_of("zone").unwrap();
    let (x, y) = (zone.x + 5.0, zone.y + 5.0);

    rt.drop_over(&[a.clone(), b.clone()], x, y);
    assert_eq!(find(&rt.tree(), "zone").unwrap()["drop_over"], true);
    // Moving inside tells nothing more.
    rt.drop_over(&[a.clone(), b.clone()], x + 2.0, y);
    assert_eq!(rt.update(|s, _| s.log.clone()), ["Enter a.png,b.png"]);
    // Going off it, and the drag ending.
    rt.drop_over(&[a.clone(), b.clone()], 290.0, 290.0);
    assert_eq!(find(&rt.tree(), "zone").unwrap()["drop_over"], Value::Null);
    rt.drop_over(std::slice::from_ref(&a), x, y);
    rt.drop_leave();
    assert_eq!(
        rt.update(|s, _| s.log.split_off(0)),
        [
            "Enter a.png,b.png",
            "Leave a.png,b.png",
            "Enter a.png",
            "Leave a.png"
        ]
    );

    // A drop on an element inside the zone is the zone's: it is the deepest with a handler.
    let inside = rt.rect_of("inside").unwrap();
    assert!(rt.drop_files(vec![b.clone()], inside.x + 3.0, inside.y + 3.0));
    assert_eq!(
        rt.update(|s, _| s.log.split_off(0)),
        ["Enter b.png", "Drop b.png", "Leave b.png"]
    );
    // Where nothing listens it is not taken.
    assert!(!rt.drop_files(vec![b], 290.0, 290.0));
    assert!(rt.update(|s, _| s.log.is_empty()));
    assert_eq!(DropPhase::Drop, DropPhase::Drop);
}

#[test]
fn a_file_panel_is_answered_later_with_what_was_chosen_or_that_it_was_cancelled() {
    let mut rt = files();
    assert!(rt.pending_panels().is_empty());
    rt.press_key("open");
    rt.press_key("save");
    let asked = rt.pending_panels().to_vec();
    assert_eq!(asked.len(), 2);
    assert_eq!(
        (asked[0].tag.as_str(), asked[0].options.kind()),
        ("avatar", PanelKind::Open)
    );
    assert_eq!(
        (asked[1].tag.as_str(), asked[1].options.kind()),
        ("export", PanelKind::Save)
    );
    assert!(
        rt.update(|s, _| s.picked.is_empty()),
        "nothing waits for the person"
    );

    assert!(rt.answer_panel(vec!["/tmp/me.png".into()]));
    assert!(rt.answer_panel(Vec::new()));
    assert!(!rt.answer_panel(Vec::new()), "none waits now");
    let picked = rt.update(|s, _| std::mem::take(&mut s.picked));
    assert_eq!(
        picked,
        [
            (
                "avatar".to_string(),
                PanelKind::Open,
                vec![PathBuf::from("/tmp/me.png")]
            ),
            ("export".to_string(), PanelKind::Save, Vec::new()),
        ]
    );
}

#[test]
fn a_file_panel_names_its_filter_in_the_words_of_the_table() {
    let filter_names = |rt: &Runtime<Files>| -> Vec<Option<String>> {
        rt.pending_panels()
            .iter()
            .map(|p| match &p.options {
                PanelOptions::Open(o) => o.filter_name.clone(),
                PanelOptions::Save(o) => o.filter_name.clone(),
            })
            .collect()
    };
    let mut rt = files();
    rt.press_key("open");
    assert_eq!(filter_names(&rt), [Some("Files".to_string())]);

    let mut rt = files();
    rt.set_strings(
        Strings::new()
            .with_language("vi")
            .with(weft_core::strings::key::FILES_FILTER, "Tệp"),
    );
    rt.press_key("open");
    rt.press_key("save");
    // A name the app gives is kept over the table's.
    rt.update(|_, a| {
        a.save_panel(
            "pictures",
            SaveOptions::new().extensions(["png"]).filter_name("Ảnh"),
        )
    });
    assert_eq!(
        filter_names(&rt),
        [
            Some("Tệp".to_string()),
            Some("Tệp".to_string()),
            Some("Ảnh".to_string())
        ]
    );
}

#[test]
fn a_link_is_opened_in_the_default_handler_but_a_file_or_a_bare_address_is_not() {
    let mut rt = files();
    rt.press_key("link");
    assert_eq!(rt.opened_urls(), ["https://example.com/docs"]);
}

#[test]
fn the_tools_are_told_menus_items_options_tooltips_and_the_combo_box() {
    let mut rt = app();
    rt.update(|s, _| {
        s.menu = true;
    });
    rt.set_a11y_active(true);
    let tree = rt.a11y_json().expect("a tool is attached");
    assert_eq!(find(&tree, "menu").unwrap()["role"], "menu");
    assert_eq!(find(&tree, "menu:0").unwrap()["role"], "menu-item");
    assert_eq!(find(&tree, "sel").unwrap()["role"], "combo-box");
    rt.update(|s, _| {
        s.menu = false;
        s.sel_open = true;
    });
    let tree = rt.a11y_json().unwrap();
    assert_eq!(find(&tree, "sel:list").unwrap()["role"], "list-box");
    assert_eq!(
        find(&tree, "sel:list:0").unwrap()["role"],
        "list-box-option"
    );
    let (x, y) = centre(&mut rt, "tipped");
    rt.press_at(1.0, 1.0);
    rt.pointer_move(x, y);
    rt.advance(0.6);
    let tree = rt.a11y_json().unwrap();
    assert_eq!(find(&tree, "weft-tooltip").unwrap()["role"], "tooltip");
}

fn scrolled_view(_: &(), _: &Cx) -> El<()> {
    col().pad(10.0).child(
        col()
            .key("scroller")
            .h(120.0)
            .scroll_y()
            .child(el().h(60.0))
            .child(
                el().key("anchor")
                    .size(60.0, 20.0)
                    .child(overlay().key("tip").anchor("anchor").size(50.0, 20.0)),
            )
            .child(el().h(400.0)),
    )
}

#[test]
fn an_overlay_follows_its_anchor_when_the_view_it_is_in_scrolls() {
    let mut rt = Runtime::new((), scrolled_view, (300.0, 300.0), 1.0, false);
    let before = rt.rect_of("tip").unwrap();
    let anchor = rt.rect_of("anchor").unwrap();
    assert_eq!(before.y, anchor.y + anchor.h + 4.0);
    rt.scroll_by("scroller", 0.0, 30.0);
    let after = rt.rect_of("tip").unwrap();
    assert_eq!(after.y, before.y - 30.0, "it moved with the anchor");
    assert_eq!(after.y, rt.rect_of("anchor").unwrap().y + 20.0 + 4.0);
}

#[test]
fn an_overlay_with_no_focusable_child_clears_background_focus_and_restores_it_on_close() {
    #[derive(Default)]
    struct State {
        open: bool,
        bg_presses: u32,
    }
    fn modal_view(s: &State, _: &Cx) -> El<State> {
        let mut root = col().size(300.0, 200.0).child(
            el().key("bg")
                .size(80.0, 24.0)
                .focusable()
                .on_press(|s: &mut State| s.bg_presses += 1),
        );
        if s.open {
            root = root.child(
                overlay()
                    .key("empty-modal")
                    .role(Role::Dialog)
                    .size(160.0, 80.0)
                    .on_dismiss(|s: &mut State| s.open = false)
                    .child(el().key("body").size(120.0, 40.0)),
            );
        }
        root
    }
    let mut rt = Runtime::new(State::default(), modal_view, (300.0, 200.0), 1.0, false);
    rt.focus("bg");
    assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("bg"));

    rt.update(|s, _| s.open = true);
    rt.tree();
    assert_eq!(
        rt.focused(),
        None,
        "opening a modal with no focusable child must clear background focus"
    );
    rt.key_down(&KeyEvent::new("Enter"));
    assert_eq!(
        rt.state().bg_presses,
        0,
        "Enter must not activate the background button behind the modal"
    );

    rt.key_down(&KeyEvent::new("Escape"));
    rt.tree();
    assert!(!rt.state().open);
    assert_eq!(
        rt.focused().as_ref().map(|k| k.as_str()),
        Some("bg"),
        "closing the modal restores focus to the previous element"
    );
}

#[test]
fn invalid_anchor_rects_and_overlay_bounds_fall_back_to_finite_non_negative_layout() {
    use weft_core::{Placement, Rect};

    fn bounds_view(_: &(), _: &Cx) -> El<()> {
        col()
            .size(400.0, 300.0)
            .child(
                overlay()
                    .key("nan-anchor")
                    .anchor_rect(Rect::new(f32::NAN, f32::INFINITY, -10.0, f32::NAN))
                    .size(100.0, 60.0),
            )
            .child(
                overlay()
                    .key("neg-bounds")
                    .anchor_rect(Rect::new(20.0, 20.0, -50.0, -10.0))
                    .match_anchor_width()
                    .placement(Placement::default().margin(-30.0).gap(f32::NAN))
                    .max_w(-10.0)
                    .max_h(-5.0)
                    .size(100.0, 60.0),
            )
            .child(
                overlay()
                    .key("nonfinite-bounds")
                    .anchor_rect(Rect::new(20.0, 20.0, 80.0, 24.0))
                    .placement(
                        Placement::default()
                            .margin(f32::INFINITY)
                            .gap(f32::INFINITY),
                    )
                    .max_w(f32::NEG_INFINITY)
                    .max_h(f32::NAN)
                    .size(100.0, 60.0),
            )
    }
    let mut rt = Runtime::new((), bounds_view, (400.0, 300.0), 1.0, false);
    for key in ["nan-anchor", "neg-bounds", "nonfinite-bounds"] {
        let r = rt.rect_of(key).unwrap_or_else(|| panic!("{key} placed"));
        assert!(
            r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite(),
            "{key}: non-finite rect {r:?}"
        );
        assert!(r.w >= 0.0 && r.h >= 0.0, "{key}: negative size {r:?}");
    }
    assert_eq!(
        rt.rect_of("nan-anchor").unwrap(),
        Rect::new(150.0, 120.0, 100.0, 60.0),
        "non-finite Anchor::Rect falls back to centered placement"
    );
    let neg = rt.rect_of("neg-bounds").unwrap();
    assert_eq!((neg.w, neg.h), (0.0, 0.0));
}

#[test]
fn anchored_overlay_does_not_shift_when_pressed_scale_trigger_settles_and_item_is_hovered() {
    use weft_core::{Placement, Side, motion::Motion};
    #[derive(Default)]
    struct DropState {
        open: bool,
        hovered: bool,
    }
    fn view(s: &DropState, _cx: &Cx) -> El<DropState> {
        let mut root = col().pad(40.0).child(
            el().key("trig")
                .size(160.0, 36.0)
                .pressed_scale(0.95)
                .animate(Motion::ease(0.12))
                .on_press(|s: &mut DropState| s.open = true),
        );
        if s.open {
            root = root.child(
                overlay()
                    .key("menu")
                    .anchor("trig")
                    .placement(Placement::default().side(Side::Bottom).gap(4.0))
                    .match_anchor_width()
                    .child(
                        el().key("item")
                            .h(32.0)
                            .w_full()
                            .on_hover(|s: &mut DropState, over| s.hovered = over),
                    ),
            );
        }
        root
    }
    let mut rt = Runtime::new(DropState::default(), view, (400.0, 300.0), 1.0, false);
    rt.frame();
    let trig = rt.rect_of("trig").unwrap();
    // Hold the button down so its pressed_scale animates to 0.95, then release to open the menu.
    rt.pointer_move(trig.x + 20.0, trig.y + 18.0);
    rt.pointer_down(trig.x + 20.0, trig.y + 18.0);
    rt.advance(0.15);
    rt.pointer_up(trig.x + 20.0, trig.y + 18.0);
    rt.frame();
    let on_open = rt.rect_of("menu").expect("menu opened");
    assert_eq!(on_open.x, trig.x, "aligned to resting trigger left");
    assert_eq!(on_open.w, trig.w, "matches resting trigger full width");

    // Let the trigger spring back to 1.0, then hover the menu item (triggers view rebuild).
    rt.advance(0.2);
    rt.pointer_move(on_open.x + 20.0, on_open.y + 16.0);
    rt.frame();
    let after_hover = rt.rect_of("menu").expect("menu still open");
    assert_eq!(
        on_open, after_hover,
        "menu must not jump or resize after trigger settles and item is hovered"
    );
}

#[test]
fn a_dialog_a_menu_item_opens_gives_the_focus_back_to_the_menus_button() {
    #[derive(Default)]
    struct S {
        menu: bool,
        dialog: bool,
    }
    fn view(s: &S, cx: &Cx) -> El<S> {
        let mut button = el()
            .key("button")
            .size(80.0, 24.0)
            .focusable()
            .on_press(|s: &mut S| s.menu = true);
        if s.menu {
            button = button.child(menu(
                cx,
                "menu",
                "button",
                vec![MenuItem::new("Rename").on_press(|s: &mut S| s.dialog = true)],
                |s: &mut S| s.menu = false,
            ));
        }
        if s.dialog {
            button = button.child(
                overlay()
                    .key("dialog")
                    .on_dismiss(|s: &mut S| s.dialog = false)
                    .size(100.0, 60.0)
                    .child(el().key("name").size(40.0, 20.0).focusable()),
            );
        }
        col().child(button)
    }
    let mut rt = Runtime::new(S::default(), view, (400.0, 300.0), 1.0, false);
    let at = |rt: &mut Runtime<S>| {
        rt.tree();
        rt.focused().map(|k| k.as_str().to_string())
    };
    rt.focus("button");
    rt.key_down(&KeyEvent::new("Enter"));
    assert_eq!(at(&mut rt).as_deref(), Some("menu:0"));
    rt.key_down(&KeyEvent::new("Enter"));
    assert_eq!(at(&mut rt).as_deref(), Some("name"));
    rt.key_down(&KeyEvent::new("Escape"));
    assert!(!rt.state().menu && !rt.state().dialog);
    assert_eq!(at(&mut rt).as_deref(), Some("button"));
}

#[test]
fn the_wheel_over_an_open_overlay_does_not_scroll_the_page_under_it() {
    fn view(open: &bool, _: &Cx) -> El<bool> {
        let page = col()
            .key("page")
            .size(300.0, 200.0)
            .scroll_y()
            .child(el().key("tall").size(100.0, 2000.0));
        let over = || overlay().key("over").size(100.0, 60.0);
        page.children(open.then(over))
    }
    let mut rt = Runtime::new(true, view, (300.0, 200.0), 1.0, false);
    let over = rt.rect_of("over").unwrap();
    assert!(!rt.wheel(over.x + 50.0, over.y + 30.0, 0.0, -40.0));
    assert!(!rt.wheel(5.0, 5.0, 0.0, -40.0), "beside it");
    assert_eq!(rt.scroll_offset("page").unwrap().1, 0.0);
    rt.update(|open, _| *open = false);
    assert!(rt.wheel(150.0, 100.0, 0.0, -40.0));
    rt.advance(1.0);
    assert!(rt.scroll_offset("page").unwrap().1 > 0.0);
}

#[test]
fn a_window_whose_root_is_an_overlay_scrolls_under_the_wheel() {
    fn view(_: &(), _: &Cx) -> El<()> {
        overlay()
            .key("page")
            .size(300.0, 200.0)
            .scroll_y()
            .child(el().key("tall").size(100.0, 2000.0))
    }
    let mut rt = Runtime::new((), view, (300.0, 200.0), 1.0, false);
    rt.frame();
    assert!(rt.wheel(50.0, 50.0, 0.0, -40.0));
    rt.advance(1.0);
    assert!(rt.scroll_offset("page").unwrap().1 > 0.0);
}

#[test]
fn a_select_of_options_with_ids_opens_on_the_chosen_one() {
    fn view(open: &bool, cx: &Cx) -> El<bool> {
        let option = |name: &str| SelectOption::new(name).id(name.to_lowercase());
        col().child(select(
            cx,
            "sel",
            "Pick one",
            ["Apple", "Banana", "Cherry"].map(option),
            weft_core::SelectState::new(Some(2), *open),
            |open: &mut bool, to| *open = to,
            |_: &mut bool, _| {},
        ))
    }
    let mut rt = Runtime::new(false, view, (400.0, 300.0), 1.0, false);
    rt.focus("sel");
    rt.key_down(&KeyEvent::new("ArrowDown"));
    rt.tree();
    assert_eq!(
        rt.focused().map(|k| k.as_str().to_string()).as_deref(),
        Some("sel:list:cherry")
    );
}

#[test]
fn a_press_in_an_overlay_keeps_the_quiet_one_it_was_written_in() {
    #[derive(Default)]
    struct S {
        closed: bool,
        picked: bool,
    }
    fn view(s: &S, _: &Cx) -> El<S> {
        let list = overlay()
            .key("list")
            .no_focus()
            .anchor("field")
            .size(60.0, 30.0)
            .on_press(|s: &mut S| s.picked = true);
        let card = overlay()
            .key("card")
            .no_focus()
            .anchor("trigger")
            .size(100.0, 60.0)
            .on_dismiss(|s: &mut S| s.closed = true)
            .child(el().key("field").size(60.0, 20.0).child(list));
        let card = (!s.closed).then_some(card);
        let trigger = el().key("trigger").size(80.0, 24.0).children(card);
        col()
            .child(trigger)
            .child(el().h(150.0))
            .child(el().key("far").size(80.0, 24.0))
    }
    let mut rt = Runtime::new(S::default(), view, (400.0, 300.0), 1.0, false);
    let mut press = |key: &str| {
        let r = rt.rect_of(key).unwrap();
        let (x, y) = (r.x + r.w / 2.0, r.bottom() - 3.0);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        (rt.state().picked, rt.state().closed)
    };
    assert_eq!(press("list"), (true, false), "the card is still there");
    assert_eq!(press("far"), (true, true), "a press beside both closes it");
}
