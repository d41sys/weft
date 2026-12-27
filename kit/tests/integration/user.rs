//! User: an identity row that can load, carry a tag, and open an account menu.

use crate::common;

use common::{has, node, rect};
use weft::{Cx, El, Runtime, col};
use weft_kit::{DropdownModel, MenuOption, Presence, Tone, User};

#[derive(Default)]
struct Ui {
    menu: DropdownModel,
    signed_out: bool,
    loading: bool,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .size(500.0, 400.0)
        .pad(16.0)
        .gap(16.0)
        .child(
            User::new("Ada Lovelace")
                .key("ada")
                .secondary("Analyst")
                .tag("Admin", Tone::Accent)
                .presence(Presence::Away)
                .loading(s.loading)
                .build(cx),
        )
        .child(
            User::new("Grace Hopper")
                .key("me")
                .menu(vec![
                    MenuOption::new("Profile"),
                    MenuOption::new("Sign out").on_press(|s: &mut Ui, _| s.signed_out = true),
                ])
                .bind(&s.menu, |s: &mut Ui| &mut s.menu)
                .build(cx),
        )
}

#[test]
fn the_name_says_the_presence_and_the_tag_and_loading_says_busy() {
    let mut rt = Runtime::new(Ui::default(), view, (500.0, 400.0), 1.0, false);
    rt.advance(1.0);
    let ada = node(&mut rt, "ada");
    assert_eq!(ada["role"], "group");
    assert_eq!(ada["name"], "Ada Lovelace, Away, Admin");
    assert!(!has(&ada, "busy"));

    rt.update(|s, _| s.loading = true);
    rt.advance(1.0);
    assert!(has(&node(&mut rt, "ada"), "busy"));
}

#[test]
fn a_user_with_a_menu_is_a_button_that_opens_it() {
    let mut rt = Runtime::new(Ui::default(), view, (500.0, 400.0), 1.0, false);
    rt.advance(1.0);
    let me = node(&mut rt, "me");
    assert_eq!(me["role"], "button");
    assert!(has(&me, "collapsed"));

    let r = rect(&mut rt, "me");
    rt.press_at(r.x + 20.0, r.y + r.h / 2.0);
    rt.advance(1.0);
    assert!(rt.state().menu.is_open());
    let item = rect(&mut rt, "me:menu:1");
    rt.press_at(item.x + item.w / 2.0, item.y + item.h / 2.0);
    rt.advance(1.0);
    assert!(rt.state().signed_out);
    assert!(!rt.state().menu.is_open());
}
