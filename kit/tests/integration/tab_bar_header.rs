//! TabBar and HeaderMenu: navigation that changes with the width of the window.

use crate::common;

use common::{has, key, node, rect};
use weft::{Builtin, Cx, El, Runtime, col, row, text};
use weft_kit::{HeaderMenu, HeaderMenuModel, NavGroup, NavItem, TabBadge, TabBar, TabBarItem};

#[derive(Default)]
struct Ui {
    path: String,
    more: bool,
    header: HeaderMenuModel,
}

fn bar(s: &Ui, cx: &Cx) -> El<Ui> {
    col().size(cx.size().0, cx.size().1).child(
        TabBar::new("tabs", "Product")
            .item(TabBarItem::new("/", "Home", Builtin::Home))
            .item(
                TabBarItem::new("/inbox", "Inbox", Builtin::Bell)
                    .badge(TabBadge::Count(12), "Inbox, 12 unread"),
            )
            .selected(s.path.clone())
            .on_navigate(|s: &mut Ui, _, href| s.path = href.to_string())
            .more(
                "More",
                s.more,
                |s: &mut Ui, open| s.more = open,
                [text("Settings").key("more-settings")],
            )
            .build(cx),
    )
}

fn press<S: 'static>(rt: &mut Runtime<S>, k: &str) {
    let r = rect(rt, k);
    rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.advance(1.0);
}

#[test]
fn the_tab_bar_navigates_counts_and_opens_more_in_a_sheet() {
    let mut rt = Runtime::new(Ui::default(), bar, (390.0, 700.0), 1.0, false);
    rt.update(|s, _| s.path = "/".into());
    rt.advance(1.0);
    assert_eq!(node(&mut rt, "tabs")["role"], "navigation");
    assert!(has(&node(&mut rt, "tabs:0"), "current"));
    assert_eq!(node(&mut rt, "tabs:1")["name"], "Inbox, 12 unread");

    press(&mut rt, "tabs:1");
    assert_eq!(rt.state().path, "/inbox");
    assert!(has(&node(&mut rt, "tabs:1"), "current"));

    press(&mut rt, "tabs:more");
    assert!(rt.state().more);
    assert!(rt.rect_of("more-settings").is_some());
    key(&mut rt, "Escape");
    rt.advance(1.0);
    assert!(!rt.state().more);
}

#[test]
fn the_tab_bar_hides_on_a_wide_window() {
    let mut rt = Runtime::new(Ui::default(), bar, (1200.0, 700.0), 1.0, false);
    rt.advance(1.0);
    assert!(rt.rect_of("tabs:0").is_none());
}

fn header(s: &Ui, cx: &Cx) -> El<Ui> {
    col().size(cx.size().0, cx.size().1).child(
        row().key("header").w_full().h(56.0).child(
            HeaderMenu::new("menu", "Main", "header")
                .item(NavItem::new("/pricing", "Pricing"))
                .group(
                    NavGroup::new("product", "Product")
                        .item(NavItem::new("/product/a", "Agents"))
                        .item(NavItem::new("/product/b", "Builds")),
                )
                .path(s.path.clone())
                .bind(&s.header, |s: &mut Ui| &mut s.header)
                .on_navigate(|s: &mut Ui, _, href| s.path = href.to_string())
                .build(cx),
        ),
    )
}

#[test]
fn a_wide_header_has_inline_links_and_dropdown_groups() {
    let mut rt = Runtime::new(Ui::default(), header, (1280.0, 700.0), 1.0, false);
    rt.advance(1.0);
    assert!(rt.rect_of("menu:toggle").is_none());
    assert_eq!(node(&mut rt, "menu:/pricing")["role"], "link");

    press(&mut rt, "menu:group:product");
    assert_eq!(rt.state().header.open_group(), Some("product"));
    press(&mut rt, "menu:group:product:menu:1");
    assert_eq!(rt.state().path, "/product/b");
    assert_eq!(
        rt.state().header.open_group(),
        None,
        "following a link closes the menu"
    );
}

#[test]
fn a_narrow_header_opens_a_panel_under_the_header_that_a_link_closes() {
    let mut rt = Runtime::new(Ui::default(), header, (390.0, 700.0), 1.0, false);
    rt.advance(1.0);
    assert!(rt.rect_of("menu:/pricing").is_none());
    assert!(has(&node(&mut rt, "menu:toggle"), "collapsed"));

    press(&mut rt, "menu:toggle");
    assert!(rt.state().header.panel_open());
    let head = rect(&mut rt, "header");
    let panel = rect(&mut rt, "menu:panel");
    assert!(
        panel.y >= head.y + head.h - 0.5,
        "the panel opens under the header"
    );
    assert!(
        (panel.w - head.w).abs() < 1.0,
        "as wide as the header: {panel:?} {head:?}"
    );

    press(&mut rt, "menu:nav:/product/a");
    assert_eq!(rt.state().path, "/product/a");
    assert!(!rt.state().header.panel_open());
}
