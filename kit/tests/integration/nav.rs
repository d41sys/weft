//! Nav: links lit by the route, groups that open, a press that navigates.

use crate::common;

use common::{has, node, rect};
use weft::{Builtin, Cx, El, Runtime, col};
use weft_kit::{Nav, NavGroup, NavItem, NavModel};

struct Ui {
    path: String,
    groups: NavModel,
    collapsed: bool,
}

fn ui(path: &str) -> Ui {
    Ui {
        path: path.into(),
        groups: NavModel::new(),
        collapsed: false,
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().size(300.0, 600.0).child(
        Nav::new("nav", "Main")
            .path(s.path.clone())
            .collapsed(s.collapsed)
            .item(NavItem::new("/", "Home").icon(Builtin::Home))
            .item(
                NavItem::new("/inbox", "Inbox")
                    .icon(Builtin::Bell)
                    .badge(14),
            )
            .heading("Workspace")
            .group(
                NavGroup::new("settings", "Settings")
                    .icon(Builtin::Settings)
                    .item(NavItem::new("/settings/team", "Team").icon(Builtin::Users))
                    .item(NavItem::new("/settings/billing", "Billing").icon(Builtin::CreditCard)),
            )
            .bind(&s.groups, |s: &mut Ui| &mut s.groups)
            .on_navigate(|s: &mut Ui, _, href| s.path = href.to_string())
            .build(cx),
    )
}

fn press<S: 'static>(rt: &mut Runtime<S>, k: &str) {
    let r = rect(rt, k);
    rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.advance(1.0);
}

#[test]
fn the_link_of_the_route_is_current_and_a_press_navigates() {
    let mut rt = Runtime::new(ui("/inbox/42"), view, (300.0, 600.0), 1.0, false);
    rt.advance(1.0);
    assert_eq!(node(&mut rt, "nav")["role"], "navigation");
    let inbox = node(&mut rt, "nav:/inbox");
    assert_eq!(inbox["role"], "link");
    assert_eq!(inbox["name"], "Inbox, 14", "tools hear the whole count");
    assert!(has(&inbox, "current"), "{inbox}");
    assert!(!has(&node(&mut rt, "nav:/"), "current"));

    press(&mut rt, "nav:/");
    assert_eq!(rt.state().path, "/");
    assert!(has(&node(&mut rt, "nav:/"), "current"));
}

#[test]
fn a_group_opens_with_its_route_inside_and_on_a_press() {
    let mut rt = Runtime::new(ui("/"), view, (300.0, 600.0), 1.0, false);
    rt.advance(1.0);
    assert!(has(&node(&mut rt, "nav:group:settings"), "collapsed"));
    assert!(rt.rect_of("nav:/settings/team").is_none());

    press(&mut rt, "nav:group:settings");
    assert_eq!(rt.state().groups.is_open("settings"), Some(true));
    assert!(rt.rect_of("nav:/settings/team").is_some());

    press(&mut rt, "nav:group:settings");
    assert!(rt.rect_of("nav:/settings/team").is_none());

    rt.update(|s, _| s.path = "/settings/billing".into());
    rt.advance(1.0);
    assert!(has(&node(&mut rt, "nav:group:settings"), "expanded"));
    assert!(has(&node(&mut rt, "nav:/settings/billing"), "current"));
}

#[test]
fn a_collapsed_nav_is_a_rail_of_named_icon_links() {
    let mut rt = Runtime::new(ui("/settings/team"), view, (300.0, 600.0), 1.0, false);
    rt.update(|s, _| s.collapsed = true);
    rt.advance(1.0);
    let team = node(&mut rt, "nav:/settings/team");
    assert_eq!(team["role"], "link");
    assert_eq!(team["name"], "Team");
    assert!(has(&team, "current"));
    let home = rect(&mut rt, "nav:/");
    assert!(home.w <= 48.0, "only the picture shows");
    assert!(rt.rect_of("nav:group:settings").is_none());
}
