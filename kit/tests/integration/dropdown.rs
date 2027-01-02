//! Dropdown: a trigger that opens a menu or a panel under it, and closes it again.

use crate::common;

use common::{focused, has, key, node, rect};
use weft::{Builtin, Cross, Cx, El, Runtime, Side, col, text};
use weft_kit::{Dropdown, DropdownModel, MenuOption};

#[derive(Default)]
struct Ui {
    menu: DropdownModel,
    panel: DropdownModel,
    picked: Vec<&'static str>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .size(600.0, 400.0)
        .pad(16.0)
        .gap(16.0)
        .child(
            Dropdown::new("sort", "Sort")
                .items(vec![
                    MenuOption::new("Newest").on_press(|s: &mut Ui, _| s.picked.push("new")),
                    MenuOption::new("Oldest").on_press(|s: &mut Ui, _| s.picked.push("old")),
                ])
                .bind(&s.menu, |s: &mut Ui| &mut s.menu)
                .build(cx),
        )
        .child(
            Dropdown::custom("me", "Account", text("Ada Lovelace").pad(4.0))
                .panel(text("Signed in").key("signed"))
                .bind(&s.panel, |s: &mut Ui| &mut s.panel)
                .build(cx),
        )
        .child(
            Dropdown::icon("more", "More", Builtin::DotsVertical)
                .items(vec![MenuOption::new("Rename")])
                .disabled(true)
                .open(true)
                .build(cx),
        )
}

fn press<S: 'static>(rt: &mut Runtime<S>, k: &str) {
    let r = rect(rt, k);
    rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.advance(1.0);
}

#[test]
fn a_menu_opens_on_the_trigger_and_an_item_runs_then_closes_it() {
    let mut rt = Runtime::new(Ui::default(), view, (600.0, 400.0), 1.0, false);
    rt.advance(1.0);
    assert!(has(&node(&mut rt, "sort"), "collapsed"));
    assert!(rt.rect_of("sort:menu").is_none());

    press(&mut rt, "sort");
    assert!(rt.state().menu.is_open());
    assert!(has(&node(&mut rt, "sort"), "expanded"));
    assert_eq!(node(&mut rt, "sort:menu")["role"], "menu");

    press(&mut rt, "sort:menu:1");
    assert_eq!(rt.state().picked, vec!["old"]);
    assert!(!rt.state().menu.is_open());
}

#[test]
fn escape_closes_the_menu_and_gives_the_focus_back_to_the_trigger() {
    let mut rt = Runtime::new(Ui::default(), view, (600.0, 400.0), 1.0, false);
    rt.advance(1.0);
    rt.focus("sort");
    key(&mut rt, "Enter");
    rt.advance(1.0);
    assert!(rt.state().menu.is_open());
    key(&mut rt, "Escape");
    rt.advance(1.0);
    assert!(!rt.state().menu.is_open());
    assert_eq!(focused(&rt), "sort");
}

#[test]
fn a_custom_trigger_is_a_button_that_opens_a_panel_below_it() {
    let mut rt = Runtime::new(Ui::default(), view, (600.0, 400.0), 1.0, false);
    rt.advance(1.0);
    let me = node(&mut rt, "me");
    assert_eq!(me["role"], "button");
    assert_eq!(me["name"], "Account");

    rt.focus("me");
    key(&mut rt, "Enter");
    rt.advance(1.0);
    assert!(rt.state().panel.is_open());
    let trigger = rect(&mut rt, "me");
    let panel = rect(&mut rt, "me:panel");
    assert!(panel.y >= trigger.y + trigger.h, "the panel opens below");
    assert!(rt.rect_of("signed").is_some());

    key(&mut rt, "Escape");
    rt.advance(1.0);
    assert!(!rt.state().panel.is_open());
}

#[test]
fn a_disabled_dropdown_shows_no_panel_even_when_told_open() {
    let mut rt = Runtime::new(Ui::default(), view, (600.0, 400.0), 1.0, false);
    rt.advance(1.0);
    assert!(rt.rect_of("more:menu").is_none());
    assert!(has(&node(&mut rt, "more"), "collapsed"));
}

/// A menu that opens over its trigger grows from its foot, where the trigger is.
#[test]
fn a_menu_grows_from_the_side_its_trigger_is_on() {
    fn above(s: &Ui, cx: &Cx) -> El<Ui> {
        col().size(600.0, 400.0).pad_xy(250.0, 300.0).child(
            Dropdown::new("sort", "Sort")
                .items(vec![MenuOption::new("Newest"), MenuOption::new("Oldest")])
                .placement(Side::Top, Cross::End)
                .bind(&s.menu, |s: &mut Ui| &mut s.menu)
                .build(cx),
        )
    }
    let mut rt = Runtime::new(Ui::default(), above, (600.0, 400.0), 1.0, false);
    rt.frame();
    rt.update(|s, _| s.menu.open());
    rt.frame();
    let small = rect(&mut rt, "sort:menu");
    rt.advance(1.0);
    let whole = rect(&mut rt, "sort:menu");
    assert!(small.h < whole.h, "it grows: {small:?} to {whole:?}");
    let foot = (whole.bottom() - small.bottom()).abs();
    let head = (whole.y - small.y).abs();
    assert!(foot < 0.1 && head > 0.5, "{small:?} to {whole:?}");
}

/// One that has no room below its trigger opens above it, and grows from there.
#[test]
fn a_menu_that_turns_over_grows_from_its_foot() {
    fn low(s: &Ui, cx: &Cx) -> El<Ui> {
        col().size(600.0, 400.0).pad_xy(250.0, 350.0).child(
            Dropdown::new("sort", "Sort")
                .items(vec![MenuOption::new("Newest"), MenuOption::new("Oldest")])
                .bind(&s.menu, |s: &mut Ui| &mut s.menu)
                .build(cx),
        )
    }
    let mut rt = Runtime::new(Ui::default(), low, (600.0, 400.0), 1.0, false);
    rt.frame();
    rt.update(|s, _| s.menu.open());
    rt.frame();
    let small = rect(&mut rt, "sort:menu");
    rt.advance(1.0);
    let whole = rect(&mut rt, "sort:menu");
    assert!(whole.bottom() < rect(&mut rt, "sort").y, "{whole:?}");
    let foot = (whole.bottom() - small.bottom()).abs();
    let head = (whole.y - small.y).abs();
    assert!(foot < 0.1 && head > 0.5, "{small:?} to {whole:?}");
}
