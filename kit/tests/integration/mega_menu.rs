//! MegaMenu: hover intent opens after a rest and closes after a grace; links and cards report
//! their id and close the menu; ArrowLeft and ArrowRight cross columns.

use crate::common;

use common::{focused, key, rect};
use weft::{Cx, El, Runtime, col};
use weft_kit::{MegaCard, MegaGroup, MegaLink, MegaMenu, MegaMenuModel, MegaSection};

#[derive(Default)]
struct Ui {
    nav: MegaMenuModel,
    chosen: Vec<String>,
    opened: Vec<Option<usize>>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().size(900.0, 700.0).child(
        MegaMenu::new("nav", "Site", &s.nav, |s: &mut Ui| &mut s.nav)
            .section(
                MegaSection::new("Products")
                    .group(
                        MegaGroup::new([MegaLink::new("a", "A"), MegaLink::new("b", "B")])
                            .title("Build"),
                    )
                    .group(MegaGroup::new([MegaLink::new("c", "C")]))
                    .card(MegaCard::new("news", "News").body("What changed")),
            )
            .section(MegaSection::new("Docs").group(MegaGroup::new([MegaLink::new("d", "D")])))
            .on_open(|s: &mut Ui, _, open| s.opened.push(open))
            .on_select(|s: &mut Ui, _, id| s.chosen.push(id))
            .build(cx),
    )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::default(), view, (900.0, 700.0), 1.0, false);
    rt.frame();
    rt
}

fn settle(rt: &mut Runtime<Ui>, seconds: f32) {
    let steps = (seconds / 0.01).ceil() as usize;
    for _ in 0..steps {
        rt.advance(0.01);
        rt.frame();
    }
}

#[test]
fn hover_intent_opens_after_a_rest_and_closes_after_leaving() {
    let mut rt = runtime();
    let trigger = rect(&mut rt, "nav:trigger:0");
    rt.pointer_move(trigger.x + 4.0, trigger.y + 4.0);
    rt.frame();
    assert_eq!(
        rt.state().nav.open(),
        None,
        "a passing pointer opens nothing"
    );
    settle(&mut rt, 0.2);
    assert_eq!(rt.state().nav.open(), Some(0));

    let docs = rect(&mut rt, "nav:trigger:1");
    rt.pointer_move(docs.x + 4.0, docs.y + 4.0);
    rt.frame();
    assert_eq!(
        rt.state().nav.open(),
        Some(1),
        "with one open, another opens at once"
    );

    rt.pointer_move(890.0, 690.0);
    rt.frame();
    settle(&mut rt, 0.1);
    assert_eq!(rt.state().nav.open(), Some(1), "a short exit keeps it open");
    settle(&mut rt, 0.4);
    assert_eq!(rt.state().nav.open(), None);
    assert!(!rt.state().nav.is_pending());
    assert_eq!(rt.timer_delay(), None, "nothing ticks once settled");
    assert_eq!(rt.state().opened, [Some(0), Some(1), None]);
}

#[test]
fn a_link_reports_its_id_and_closes_the_menu() {
    let mut rt = runtime();
    assert!(rt.press_key("nav:trigger:0"));
    rt.frame();
    assert!(rt.press_key("nav:card:news"));
    rt.frame();
    assert_eq!(rt.state().chosen, ["news"]);
    assert_eq!(rt.state().nav.open(), None);
}

#[test]
fn arrows_cross_columns() {
    let mut rt = runtime();
    assert!(rt.press_key("nav:trigger:0"));
    rt.frame();
    assert!(rt.focus("nav:link:b"));
    rt.frame();
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "nav:link:c");
    rt.frame();
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "nav:card:news");
    rt.frame();
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(
        focused(&rt),
        "nav:link:a",
        "it goes round to the first column"
    );
}
