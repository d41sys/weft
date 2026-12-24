//! ThemeSwitcher, StylePanel and StyleOverlay: what they change in the window's theme.

use crate::common;

use common::{has, key, node};
use weft::{Cx, El, Runtime, Scheme, SchemeChoice, Theme, col};
use weft_kit::{
    AccentColor, BorderStyle, LoopRate, NeutralColor, Scaling, SolidStyle, StyleOverlay,
    StylePanel, StyleSettings, ThemeSwitcher, Transitions,
};

#[derive(Default)]
struct Ui {
    style: StyleSettings,
    overlay: bool,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let panel = || {
        StylePanel::new("style", "Style", &s.style, |s: &mut Ui| &mut s.style)
            .loop_labels("Loops", ["60 fps", "Match display"])
    };
    let mut root = col().size(800.0, 1400.0).pad(16.0).gap(16.0).child(
        ThemeSwitcher::new(
            "switch",
            "Appearance",
            ["Light", "Dark", "System"],
            s.style.scheme,
        )
        .on_change(|s: &mut Ui, _, choice| s.style.scheme = choice)
        .build(cx),
    );
    if s.overlay {
        let [dim, sheet] = StyleOverlay::new("overlay", "Customize", panel())
            .close_label("Close")
            .on_dismiss(|s: &mut Ui, _| s.overlay = false)
            .build(cx);
        root = root.child(dim).child(sheet);
    } else {
        root = root.child(panel().build(cx));
    }
    root
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::default(), view, (800.0, 1400.0), 1.0, false);
    rt.set_dark(false);
    rt.advance(0.0);
    rt
}

fn press(rt: &mut Runtime<Ui>, key: &str) {
    assert!(rt.press_key(key), "nothing to press at {key}");
    rt.advance(0.0);
}

#[test]
fn the_switcher_sets_the_scheme_and_says_which_is_taken() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "switch")["role"], "radio-group");
    assert_eq!(node(&mut rt, "switch:1")["name"], "Dark");
    press(&mut rt, "switch:1");
    assert_eq!(rt.state().style.scheme, SchemeChoice::Dark);
    assert_eq!(rt.theme().scheme, Scheme::Dark);
    assert!(has(&node(&mut rt, "switch:1"), "checked"));
    press(&mut rt, "switch:0");
    assert_eq!(rt.theme().scheme, Scheme::Light);
    press(&mut rt, "switch:2");
    assert_eq!(rt.state().style.scheme, SchemeChoice::System);
    assert_eq!(rt.theme().scheme, Scheme::Light, "the system is light");
}

#[test]
fn the_panel_changes_the_theme_of_both_schemes() {
    let mut rt = runtime();
    press(&mut rt, "style:accent:Violet");
    assert_eq!(rt.state().style.accent, AccentColor::Violet);
    let violet = |scheme| AccentColor::Violet.color(scheme).unwrap();
    assert_eq!(rt.theme().colors.accent, violet(Scheme::Light));
    // The dark theme was given too: the scheme changes and the accent follows.
    press(&mut rt, "switch:1");
    assert_eq!(rt.theme().colors.accent, violet(Scheme::Dark));

    press(&mut rt, "style:radius:0");
    assert_eq!(rt.theme().radii.medium, 4.0, "sharp corners");

    let base = Theme::for_scheme(Scheme::Dark);
    press(&mut rt, "style:scaling:4");
    assert_eq!(rt.state().style.scaling, Scaling::S110);
    assert!((rt.theme().text.md.size - base.text.md.size * 1.1).abs() < 0.01);
    assert!((rt.theme().spacing.s4 - base.spacing.s4 * 1.1).abs() < 0.01);

    press(&mut rt, "style:transitions:3");
    assert_eq!(rt.theme().motion.fast, 0.0);
    assert_eq!(rt.theme().motion.spring_gentle.stiffness, 0.0);

    press(&mut rt, "style:solid:1");
    assert_eq!(rt.theme().colors.accent, rt.theme().colors.text_strong);

    press(&mut rt, "style:border:2");
    assert_eq!(rt.state().style.border, BorderStyle::Strong);
    assert_eq!(rt.theme().colors.line, base.colors.line_strong);
}

#[test]
fn settings_apply_each_setting_and_leave_the_scheme() {
    let base = Theme::for_scheme(Scheme::Light);
    assert_eq!(StyleSettings::default().apply(base.clone()), base.clone());
    let slate = StyleSettings {
        neutral: NeutralColor::Slate,
        ..StyleSettings::default()
    }
    .apply(base.clone());
    assert_ne!(slate.colors.page, base.colors.page);
    assert_eq!(slate.colors.accent, base.colors.accent);
    let micro = StyleSettings {
        transitions: Transitions::Micro,
        solid: SolidStyle::Color,
        ..StyleSettings::default()
    }
    .apply(base.clone());
    assert_eq!(micro.motion.fast, base.motion.fast, "small motions stay");
    assert_eq!(micro.motion.normal, 0.0, "large motions go");
    let (light, dark) = StyleSettings::default().themes();
    assert_eq!((light.scheme, dark.scheme), (Scheme::Light, Scheme::Dark));
}

#[test]
fn the_overlay_holds_the_panel_in_a_sheet_that_escape_closes() {
    let mut rt = runtime();
    rt.update(|s, _| s.overlay = true);
    rt.advance(1.0);
    assert_eq!(node(&mut rt, "overlay")["role"], "dialog");
    assert!(rt.rect_of("style:accent").is_some());
    press(&mut rt, "style:accent:Green");
    assert_eq!(
        rt.theme().colors.accent,
        AccentColor::Green.color(Scheme::Light).unwrap()
    );
    rt.update(|_, a| a.focus("style:accent:Green"));
    rt.advance(0.0);
    key(&mut rt, "Escape");
    rt.advance(1.0);
    assert!(!rt.state().overlay);
}

#[test]
fn the_loops_follow_the_display_when_asked_and_leave_the_rest_of_the_pacing() {
    let mut rt = runtime();
    let own = weft::Pacing {
        max_fps: Some(90),
        ..Default::default()
    };
    rt.set_pacing(own);
    assert_eq!(rt.pacing().unsteered_fps, Some(60), "saving at first");
    press(&mut rt, "style:loops:1");
    assert_eq!(rt.state().style.loops, LoopRate::Display);
    assert_eq!(
        rt.pacing(),
        weft::Pacing {
            unsteered_fps: None,
            ..own
        }
    );
    press(&mut rt, "style:loops:0");
    assert_eq!(rt.pacing(), own);

    // Settings an app kept are given back to the window with the themes.
    let kept = StyleSettings {
        loops: LoopRate::Display,
        ..Default::default()
    };
    rt.update(|_, a| kept.install(a));
    assert_eq!(rt.pacing().unsteered_fps, None);
}
