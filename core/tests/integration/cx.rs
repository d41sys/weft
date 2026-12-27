//! What a view sees of the window: the theme that follows the appearance, the size, the scale
//! and reduced motion, and when it is run again because of them.

use serde_json::Value;
use weft_core::{Color, ColorExt, Cx, El, Runtime, Scheme, Theme, col, text};

/// The text of the first text element: what the view said it saw.
fn said(rt: &mut Runtime<()>) -> String {
    fn first(v: &Value) -> Option<String> {
        if let Some(t) = v["text"].as_str() {
            return Some(t.to_string());
        }
        v["children"].as_array()?.iter().find_map(first)
    }
    first(&rt.tree()).expect("the view has a text")
}

fn scheme_view(_: &(), cx: &Cx) -> El<()> {
    let t = cx.theme();
    col()
        .fill(t.colors.page)
        .child(text(format!("{:?} {}", cx.scheme(), cx.is_dark())).color(t.colors.text_strong))
}

fn size_view(_: &(), cx: &Cx) -> El<()> {
    let (w, h) = cx.size();
    col().child(text(format!("{w}x{h}")))
}

fn scale_view(_: &(), cx: &Cx) -> El<()> {
    col().child(text(format!("scale {}", cx.scale())))
}

fn motion_view(_: &(), cx: &Cx) -> El<()> {
    col().child(text(format!("reduced {}", cx.reduced_motion())))
}

fn runtime(view: fn(&(), &Cx) -> El<()>) -> Runtime<()> {
    Runtime::new((), view, (300.0, 200.0), 1.0, false)
}

#[test]
fn the_view_sees_the_scheme_and_runs_again_when_it_changes() {
    let mut rt = runtime(scheme_view);
    assert_eq!(said(&mut rt), "Light false");
    let before = rt.stats().views_run;

    rt.set_dark(true);
    assert_eq!(said(&mut rt), "Dark true");
    assert_eq!(rt.stats().views_run, before + 1);
    assert_eq!(rt.theme(), &Theme::dark());

    rt.set_dark(true);
    said(&mut rt);
    assert_eq!(
        rt.stats().views_run,
        before + 1,
        "the same scheme is no change"
    );

    rt.set_dark(false);
    assert_eq!(said(&mut rt), "Light false");
    assert_eq!(rt.scheme(), Scheme::Light);
}

#[test]
fn a_scheme_change_is_drawn_with_the_new_tokens() {
    let mut rt = runtime(scheme_view);
    let fill = |rt: &mut Runtime<()>| format!("{:?}", rt.frame());
    let light = fill(&mut rt);
    rt.set_dark(true);
    let dark = fill(&mut rt);
    assert_ne!(light, dark);
    assert!(dark.contains(&format!("{:?}", Theme::dark().colors.page)));
}

#[test]
fn a_theme_of_its_own_reaches_the_view_until_the_appearance_changes() {
    let mut rt = runtime(scheme_view);
    let teal = Color::hex(0x0E9AA7);
    rt.set_theme(Theme::light().with_accent(teal));
    said(&mut rt);
    assert_eq!(rt.theme().colors.accent, teal);
    let runs = rt.stats().views_run;

    rt.set_theme(Theme::light().with_accent(teal));
    said(&mut rt);
    assert_eq!(rt.stats().views_run, runs, "the same theme is no change");

    rt.set_theme(Theme::dark());
    assert_eq!(said(&mut rt), "Dark true");
    assert!(rt.dark());

    rt.set_dark(false);
    assert_eq!(rt.theme(), &Theme::light());
}

#[test]
fn a_view_that_reads_the_size_runs_again_on_a_resize_and_one_that_does_not_does_not() {
    let mut rt = runtime(size_view);
    assert_eq!(said(&mut rt), "300x200");
    rt.resize((120.0, 90.0), 1.0);
    assert_eq!(said(&mut rt), "120x90");

    let mut rt = runtime(scheme_view);
    said(&mut rt);
    let runs = rt.stats().views_run;
    rt.resize((120.0, 90.0), 2.0);
    said(&mut rt);
    assert_eq!(rt.stats().views_run, runs);
}

#[test]
fn the_scale_and_reduced_motion_reach_the_view_when_it_asks_for_them() {
    let mut rt = runtime(scale_view);
    assert_eq!(said(&mut rt), "scale 1");
    rt.resize((300.0, 200.0), 2.0);
    assert_eq!(said(&mut rt), "scale 2");
    let runs = rt.stats().views_run;
    rt.resize((100.0, 100.0), 2.0);
    said(&mut rt);
    assert_eq!(
        rt.stats().views_run,
        runs,
        "the size is not what this view reads"
    );

    let mut rt = runtime(motion_view);
    assert_eq!(said(&mut rt), "reduced false");
    rt.set_reduced_motion(true);
    assert_eq!(said(&mut rt), "reduced true");
}

#[test]
fn a_cx_can_be_made_without_a_runtime() {
    let t = Theme::dark();
    let cx = Cx::new(&t, (10.0, 20.0), 2.0, true);
    assert!(cx.is_dark());
    assert_eq!(
        (cx.size(), cx.scale(), cx.reduced_motion()),
        ((10.0, 20.0), 2.0, true)
    );
    assert_eq!(cx.theme(), &t);
}
