//! NavIcon, Arrow and ScrollToTop: the small parts of a page's navigation.

use crate::common;

use common::{has, node, rect};
use weft::{Cx, El, Runtime, col, el, text};
use weft_kit::{Arrow, NavIcon, ScrollToTop};

#[derive(Default)]
struct Ui {
    menu: bool,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .size(300.0, 200.0)
        .pad(16.0)
        .gap(8.0)
        .child(
            NavIcon::new("burger", "Menu")
                .active(s.menu)
                .on_press(|s: &mut Ui, open| s.menu = open)
                .build(cx),
        )
        .child(Arrow::new().scale(1.5).build(cx).key("arrow"))
}

#[test]
fn the_nav_icon_says_whether_its_menu_is_open_and_toggles_it() {
    let mut rt = Runtime::new(Ui::default(), view, (300.0, 200.0), 1.0, false);
    rt.advance(1.0);
    let b = node(&mut rt, "burger");
    assert_eq!(b["role"], "button");
    assert_eq!(b["name"], "Menu");
    assert!(has(&b, "collapsed"));
    for open in [true, false] {
        let r = rect(&mut rt, "burger");
        rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
        rt.advance(1.0);
        assert_eq!(rt.state().menu, open);
        let state = if open { "expanded" } else { "collapsed" };
        assert!(has(&node(&mut rt, "burger"), state));
    }
}

#[test]
fn an_arrow_is_its_scaled_box_and_silent_for_tools() {
    let mut rt = Runtime::new(Ui::default(), view, (300.0, 200.0), 1.0, false);
    rt.advance(1.0);
    let r = rect(&mut rt, "arrow");
    assert_eq!((r.w, r.h), (24.0, 24.0));
    assert!(
        has(&node(&mut rt, "arrow"), "hidden"),
        "tools do not hear the arrow"
    );
}

fn page(_: &(), cx: &Cx) -> El<()> {
    let mut body = col().key("top-of-page").gap(8.0);
    for i in 0..60 {
        body = body.child(text(format!("Line {i}")).h(30.0));
    }
    el().size(300.0, 300.0)
        .child(col().key("page").size(300.0, 300.0).scroll_y().child(body))
        .child(
            ScrollToTop::new("up", "Back to top", "page", "top-of-page")
                .offset(200.0)
                .build(cx)
                .absolute()
                .right(8.0)
                .bottom(8.0),
        )
}

#[test]
fn scroll_to_top_shows_past_the_offset_and_takes_the_page_back_up() {
    let mut rt = Runtime::new((), page, (300.0, 300.0), 1.0, false);
    rt.advance(1.0);
    assert!(rt.rect_of("up").is_none(), "hidden near the top");

    rt.update(|_, a| a.scroll_to_end("page"));
    rt.advance(1.0);
    let up = rect(&mut rt, "up");
    assert_eq!(node(&mut rt, "up")["name"], "Back to top");

    rt.press_at(up.x + up.w / 2.0, up.y + up.h / 2.0);
    rt.advance(2.0);
    assert!(rt.rect_of("up").is_none(), "back at the top, it hides");
}
