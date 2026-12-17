//! `focus_scope`: while the focus is in the element, Tab goes round what is in it.

use weft_core::{Cx, El, Key, KeyEvent, Runtime, col, el, overlay, row};

struct Ui {
    trapped: bool,
}

fn button(key: &str) -> El<Ui> {
    el().key(key).size(40.0, 20.0).focusable()
}

fn view(s: &Ui, _: &Cx) -> El<Ui> {
    col()
        .size(300.0, 200.0)
        .child(button("before"))
        .child(
            row()
                .key("scope")
                .focus_scope(s.trapped)
                .child(button("a"))
                .child(button("b")),
        )
        .child(button("after"))
}

fn focused(rt: &Runtime<Ui>) -> String {
    rt.focused()
        .map_or(String::new(), |k: Key| k.as_str().to_string())
}

fn tab(rt: &mut Runtime<Ui>, back: bool) -> String {
    let ev = KeyEvent::new("Tab");
    rt.key_down(&if back { ev.shift() } else { ev });
    rt.frame();
    focused(rt)
}

#[test]
fn tab_goes_round_the_scope_while_the_focus_is_in_it_and_leaves_when_it_ends() {
    let mut rt = Runtime::new(Ui { trapped: true }, view, (300.0, 200.0), 1.0, false);
    rt.frame();
    rt.update(|_, a| a.focus("a"));
    rt.frame();
    assert_eq!(focused(&rt), "a");
    assert_eq!(tab(&mut rt, false), "b");
    assert_eq!(tab(&mut rt, false), "a", "Tab wraps inside the scope");
    assert_eq!(tab(&mut rt, true), "b", "Shift+Tab wraps backwards");

    rt.update(|s, _| s.trapped = false);
    rt.frame();
    assert_eq!(
        tab(&mut rt, false),
        "after",
        "an ended scope lets the focus out"
    );
}

#[test]
fn a_scope_does_not_hold_a_focus_that_is_outside_it() {
    let mut rt = Runtime::new(Ui { trapped: true }, view, (300.0, 200.0), 1.0, false);
    rt.frame();
    rt.update(|_, a| a.focus("before"));
    rt.frame();
    assert_eq!(tab(&mut rt, false), "a");
    assert_eq!(tab(&mut rt, false), "b");
    assert_eq!(tab(&mut rt, false), "a");
}

fn with_overlay(s: &Ui, cx: &Cx) -> El<Ui> {
    view(s, cx).child(
        overlay()
            .key("pop")
            .size(120.0, 60.0)
            .child(button("inner1"))
            .child(button("inner2")),
    )
}

#[test]
fn a_scope_outside_an_open_overlay_does_not_keep_tab_from_it() {
    let mut rt = Runtime::new(
        Ui { trapped: true },
        with_overlay,
        (300.0, 200.0),
        1.0,
        false,
    );
    rt.frame();
    rt.update(|_, a| a.focus("a"));
    rt.frame();
    assert_eq!(focused(&rt), "a");
    assert_eq!(tab(&mut rt, false), "inner1", "Tab goes into the overlay");
    assert_eq!(tab(&mut rt, false), "inner2");
    assert_eq!(tab(&mut rt, false), "inner1", "and stays in it");
}

#[test]
fn set_themes_gives_the_theme_of_each_scheme() {
    use weft_core::{Color, ColorExt, Scheme, SchemeChoice, Theme};
    let mut rt = Runtime::new(Ui { trapped: false }, view, (300.0, 200.0), 1.0, false);
    rt.frame();
    let light = Theme::for_scheme(Scheme::Light).with_accent(Color::hex(0x112233));
    let dark = Theme::for_scheme(Scheme::Dark).with_accent(Color::hex(0x445566));
    rt.update(|_, a| {
        a.set_scheme(SchemeChoice::Light);
        a.set_themes(light.clone(), dark.clone());
    });
    rt.frame();
    assert_eq!(rt.theme().colors.accent, Color::hex(0x112233));
    rt.update(|_, a| a.set_scheme(SchemeChoice::Dark));
    rt.frame();
    assert_eq!(rt.theme().scheme, Scheme::Dark);
    assert_eq!(rt.theme().colors.accent, Color::hex(0x445566));
}
