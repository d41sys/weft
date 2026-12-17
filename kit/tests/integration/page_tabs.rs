//! PageTabs: link tabs selected at once on a press, busy until the route reaches the page.

use crate::common;

use common::{has, node, rect};
use weft::{Cx, El, Runtime, col};
use weft_kit::{PageTab, PageTabs, PageTabsLook, PageTabsModel};

struct Ui {
    route: String,
    asked: Vec<String>,
    tabs: PageTabsModel,
    look: PageTabsLook,
}

fn ui(look: PageTabsLook) -> Ui {
    Ui {
        route: "/p/contracts".into(),
        asked: Vec::new(),
        tabs: PageTabsModel::new(),
        look,
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().size(600.0, 200.0).pad(16.0).child(
        PageTabs::new("views", "Project views")
            .tabs(vec![
                PageTab::new("/p/contracts", "Contracts"),
                PageTab::new("/p/payments", "Payments").badge(3),
                PageTab::new("/p/files", "Files").disabled(true),
            ])
            .value(s.route.clone())
            .look(s.look)
            .bind(&s.tabs, |s: &mut Ui| &mut s.tabs)
            .on_select(|s: &mut Ui, _, href| s.asked.push(href.to_string()))
            .build(cx),
    )
}

fn press<S: 'static>(rt: &mut Runtime<S>, k: &str) {
    let r = rect(rt, k);
    rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.advance(1.0);
}

fn check(look: PageTabsLook) {
    let mut rt = Runtime::new(ui(look), view, (600.0, 200.0), 1.0, false);
    rt.advance(1.0);
    let row = node(&mut rt, "views");
    assert_eq!(row["role"], "navigation");
    assert!(!has(&row, "busy"));
    let first = node(&mut rt, "views:0");
    assert_eq!(first["role"], "link");
    assert!(has(&first, "current"));

    press(&mut rt, "views:1");
    assert_eq!(rt.state().asked, vec!["/p/payments"]);
    assert_eq!(rt.state().tabs.pending(), Some("/p/payments"));
    assert!(
        has(&node(&mut rt, "views"), "busy"),
        "busy until the route moves"
    );
    assert!(
        has(&node(&mut rt, "views:0"), "current"),
        "the page showing is still current"
    );

    rt.update(|s, _| s.route = "/p/payments".into());
    rt.advance(1.0);
    assert!(!has(&node(&mut rt, "views"), "busy"));
    assert!(has(&node(&mut rt, "views:1"), "current"));

    press(&mut rt, "views:2");
    assert_eq!(rt.state().asked.len(), 1, "a disabled tab takes no press");
}

#[test]
fn a_pressed_tab_holds_until_the_route_reaches_it_as_tabs() {
    check(PageTabsLook::Tabs);
}

#[test]
fn a_pressed_tab_holds_until_the_route_reaches_it_as_segments() {
    check(PageTabsLook::Segmented);
}

#[test]
fn settle_gives_the_selection_back_to_the_route() {
    let mut rt = Runtime::new(ui(PageTabsLook::Tabs), view, (600.0, 200.0), 1.0, false);
    rt.advance(1.0);
    press(&mut rt, "views:1");
    rt.update(|s, _| s.tabs.settle());
    rt.advance(1.0);
    assert!(!has(&node(&mut rt, "views"), "busy"));
    assert!(has(&node(&mut rt, "views:0"), "current"));
}
