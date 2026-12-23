//! A part of the view with a theme of its own (`Cx::themed`): what the view makes in it, the rows
//! a list makes later, the overlays, and what the runtime draws itself are all of that theme.

use std::rc::Rc;

use weft_core::{
    Color, Cx, Density, El, Runtime, Scheme, SystemSettings, Theme, col, el, list, overlay, row,
    text,
};
use weft_gfx::{Cmd, Paint};

#[derive(Default)]
struct App {
    /// The part is dark, in a light window.
    dark: bool,
    open: bool,
    rows: usize,
    count: u32,
}

fn runtime(state: App, view: fn(&App, &Cx) -> El<App>) -> Runtime<App> {
    let mut rt = Runtime::new(state, view, (400.0, 300.0), 1.0, false);
    rt.frame();
    rt.finish_rows();
    rt
}

/// How many boxes of the frame are filled with `color`.
fn filled(rt: &mut Runtime<App>, color: Color) -> usize {
    rt.frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Rect { paint: Paint::Solid(p), .. } if *p == color))
        .count()
}

/// The colours the frame's words are drawn in.
fn inks(rt: &mut Runtime<App>) -> Vec<Color> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Text { colors, .. } => colors.first().copied(),
            _ => None,
        })
        .collect()
}

fn part(app: &App, cx: &Cx) -> El<App> {
    let theme = Rc::new(cx.theme_for(Scheme::from_dark(app.dark)));
    let (rows, open) = (app.rows, app.open);
    col()
        .size(400.0, 300.0)
        .child(el().size(10.0, 10.0).fill(cx.theme().colors.raised))
        .child(cx.themed(&theme, |cx| {
            let part = col()
                .key("part")
                .w(200.0)
                .fill(cx.theme().colors.page)
                .child(text("words").key("words").selectable())
                .child(
                    el().key("tip")
                        .size(20.0, 20.0)
                        .tooltip("what it is")
                        .focusable(),
                )
                .child(
                    list(
                        "rows",
                        rows,
                        |i| format!("r{i}"),
                        |_: &App, cx: &Cx, _| el().h(20.0).fill(cx.theme().colors.accent),
                    )
                    .h(100.0),
                );
            if open {
                part.child(overlay().key("over").child(text("over")))
            } else {
                part
            }
        }))
}

#[test]
fn what_is_made_and_drawn_in_a_part_has_its_theme() {
    let mut rt = runtime(
        App {
            dark: true,
            open: true,
            rows: 3,
            ..App::default()
        },
        part,
    );
    let (light, dark) = (Theme::light(), Theme::dark());
    assert_ne!(light.colors.page, dark.colors.page);
    assert_eq!(filled(&mut rt, dark.colors.page), 1);
    assert_eq!(filled(&mut rt, light.colors.raised), 1, "outside of it");
    // The rows of a list are built by the runtime, after the view.
    assert_eq!(filled(&mut rt, dark.colors.accent), 3);
    // Words with no colour of their own are the ink of the part, in the overlay too.
    let inks_dark = inks(&mut rt);
    assert_eq!(inks_dark.len(), 2);
    rt.update(|s, _| s.dark = false);
    rt.finish_rows();
    let inks_light = inks(&mut rt);
    for (d, l) in inks_dark.iter().zip(&inks_light) {
        assert!(d.r > 0.8 && l.r < 0.2, "{d:?} on dark, {l:?} on light");
    }
    assert_eq!(filled(&mut rt, light.colors.accent), 3);
}

#[test]
fn what_the_runtime_draws_in_a_part_has_its_theme() {
    let state = App {
        dark: true,
        ..App::default()
    };
    let mut rt = runtime(state, part);
    let dark = Theme::dark();
    let tip = rt.rect_of("tip").expect("it is there").center();
    rt.pointer_move(tip.x, tip.y);
    rt.advance(2.0);
    assert!(rt.tooltip_shown());
    assert_eq!(filled(&mut rt, dark.colors.text_strong), 1, "the tooltip");
    rt.pointer_move(399.0, 299.0);
    assert!(rt.select_all_content());
    assert_eq!(filled(&mut rt, dark.colors.selection), 1, "the selection");
}

#[test]
fn a_question_asked_in_a_part_is_asked_of_the_window() {
    fn view(app: &App, cx: &Cx) -> El<App> {
        let dense = Rc::new(cx.theme().clone().with_density(Density::Compact));
        let part = cx.themed(&dense, |cx| {
            let on = cx.is_focused("one");
            row()
                .child(el().key("one").size(20.0, 20.0).focusable())
                .child(text(if on { "in" } else { "out" }).key("says"))
                .child(text(format!("{}", app.count)))
        });
        col().child(part).child(text(if cx.is_focused("one") {
            "window in"
        } else {
            "window out"
        }))
    }
    let mut rt = runtime(App::default(), view);
    let says = |rt: &mut Runtime<App>| rt.tree().to_string().contains("\"in\"");
    assert!(!says(&mut rt));
    rt.focus("one");
    rt.frame();
    assert!(says(&mut rt), "the view ran again for what the part asked");
}

#[test]
fn the_theme_of_the_other_scheme_has_the_persons_settings_in_it() {
    fn view(_: &App, cx: &Cx) -> El<App> {
        let other = cx.theme_for(Scheme::Dark);
        row().child(el().size(other.text.md.size, 10.0).key("sized"))
    }
    let mut rt = runtime(App::default(), view);
    let before = rt.rect_of("sized").expect("it is there").w;
    rt.set_system(SystemSettings {
        text_scale: 1.5,
        ..SystemSettings::default()
    });
    let after = rt.rect_of("sized").expect("it is there").w;
    assert!((after - before * 1.5).abs() < 0.6, "{before} to {after}");
}
