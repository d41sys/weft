//! What the system says the person wants, mapped to the tokens a view reads: the accent colour,
//! larger text, more contrast, and less transparency, and that a view runs again only for
//! what it read.

use weft_core::{Color, ColorExt, Cx, El, Runtime, SystemSettings, Theme, col, el, text};
use weft_gfx::{Cmd, Paint};

struct Ui;

fn view(_: &Ui, cx: &Cx) -> El<Ui> {
    // A frosted box with a fill you can see through, and some text.
    col()
        .child(
            col()
                .key("glass")
                .size(100.0, 60.0)
                .fill(cx.theme().colors.raised.with_alpha(0.5))
                .backdrop_blur(12.0)
                .child(text("glass")),
        )
        .child(
            el().key("plain")
                .size(10.0, 10.0)
                .fill(Color::rgba8(1, 2, 3, 64)),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui, view, (300.0, 200.0), 1.0, false);
    rt.frame();
    rt
}

fn settings() -> SystemSettings {
    SystemSettings::default()
}

#[test]
fn without_a_setting_the_theme_is_the_apps_untouched() {
    let mut rt = runtime();
    let before = rt.theme().clone();
    rt.set_system(settings());
    assert_eq!(*rt.theme(), before);
    assert_eq!(before, Theme::light());
}

#[test]
fn the_system_accent_is_the_accent_until_the_app_sets_its_own_colours() {
    let mut rt = runtime();
    rt.set_system(SystemSettings {
        accent: Some([200, 40, 120]),
        ..settings()
    });
    assert_eq!(rt.theme().colors.accent, Color::rgba8(200, 40, 120, 255));
    // The text on it follows, as `with_accent` does it.
    assert_eq!(
        rt.theme().colors.on_accent,
        Theme::light()
            .with_accent(Color::rgba8(200, 40, 120, 255))
            .colors
            .on_accent
    );
    // The scheme changing keeps it.
    rt.set_dark(true);
    assert_eq!(rt.theme().colors.accent, Color::rgba8(200, 40, 120, 255));
    assert!(rt.theme().scheme.is_dark());
    // Back to no accent: the default of the scheme again.
    rt.set_system(settings());
    assert_eq!(*rt.theme(), Theme::dark());
    // The app's own theme holds.
    let own = Theme::light().with_accent(Color::rgba8(0, 0, 255, 255));
    rt.set_theme(own);
    rt.set_system(SystemSettings {
        accent: Some([200, 40, 120]),
        ..settings()
    });
    assert_eq!(rt.theme().colors.accent, Color::rgba8(0, 0, 255, 255));
}

#[test]
fn larger_text_scales_the_text_sizes_and_nothing_else() {
    let mut rt = runtime();
    let base = Theme::light();
    rt.set_system(SystemSettings {
        text_scale: 1.5,
        ..settings()
    });
    let t = rt.theme();
    assert_eq!(t.text.md.size, base.text.md.size * 1.5);
    assert_eq!(t.text.md.line, base.text.md.line * 1.5);
    assert_eq!(t.prose.h1.size, base.prose.h1.size * 1.5);
    assert_eq!(t.text.tooltip, base.text.tooltip * 1.5);
    assert_eq!(t.spacing, base.spacing);
    assert_eq!(t.radii, base.radii);
}

#[test]
fn more_contrast_raises_text_and_lines_to_a_floor_in_both_schemes() {
    for dark in [false, true] {
        let base = Theme::for_scheme(weft_core::Scheme::from_dark(dark));
        let surfaces = [
            base.colors.page,
            base.colors.raised,
            base.colors.sunken,
            base.colors.overlay,
        ];
        let worst = |c: Color| {
            surfaces
                .iter()
                .map(|s| c.with_alpha(1.0).contrast(*s))
                .fold(f32::INFINITY, f32::min)
        };
        assert!(
            worst(base.colors.text_faint) < 7.0,
            "the default faint text is below the floor, or the test shows nothing"
        );
        let mut rt = Runtime::new(Ui, view, (300.0, 200.0), 1.0, dark);
        rt.set_system(SystemSettings {
            more_contrast: true,
            ..settings()
        });
        let c = &rt.theme().colors;
        for t in [c.text_strong, c.text_body, c.text_muted, c.text_faint] {
            assert!(worst(t) >= 6.99, "dark={dark}: text {t:?} has {}", worst(t));
        }
        for l in [c.line, c.line_strong] {
            assert!(worst(l) >= 4.49, "dark={dark}: line {l:?} has {}", worst(l));
            assert!(l.a >= 0.9);
        }
        // Colours already above the floor are not moved.
        assert!(worst(base.colors.text_strong) < 7.0 || c.text_strong == base.colors.text_strong);
    }
}

fn blur_layers(rt: &mut Runtime<Ui>) -> usize {
    rt.frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, Cmd::PushLayer(l) if !l.backdrop.is_empty()))
        .count()
}

fn fill_alpha(rt: &mut Runtime<Ui>, is: impl Fn(Color) -> bool) -> Option<f32> {
    rt.frame().cmds.iter().find_map(|c| match c {
        Cmd::Rect {
            paint: Paint::Solid(color),
            ..
        } if is(*color) => Some(color.a),
        _ => None,
    })
}

#[test]
fn less_transparency_turns_the_blur_into_an_opaque_fill_and_leaves_other_fills_alone() {
    let mut rt = runtime();
    assert_eq!(blur_layers(&mut rt), 1);
    let glass = |c: Color| (c.a - 0.5).abs() < 0.01;
    assert!(
        fill_alpha(&mut rt, glass).is_some(),
        "the glass is see-through"
    );
    rt.set_system(SystemSettings {
        reduce_transparency: true,
        ..settings()
    });
    assert_eq!(blur_layers(&mut rt), 0, "no blur of what is behind");
    assert!(
        fill_alpha(&mut rt, glass).is_none(),
        "the see-through fill is gone"
    );
    // The box is the colour of its fill laid on the page, all of it opaque.
    let page = Theme::light().colors.page;
    let raised = Theme::light().colors.raised;
    let want = page.lerp(raised.with_alpha(1.0), 0.5);
    let found = rt.frame().cmds.iter().any(|c| {
        matches!(c, Cmd::Rect {
        paint: Paint::Solid(color), ..
    } if color.a == 1.0 && (color.r - want.r).abs() < 0.005 && (color.g - want.g).abs() < 0.005)
    });
    assert!(found, "an opaque {want:?} is drawn");
    // A fill that is not behind a blur is as the app drew it.
    assert!(fill_alpha(&mut rt, |c| (c.a - 64.0 / 255.0).abs() < 0.01).is_some());
    // And back.
    rt.set_system(settings());
    assert_eq!(blur_layers(&mut rt), 1);
}

struct Reads {
    runs: u32,
}

fn reading(s: &Reads, cx: &Cx) -> El<Reads> {
    let _ = s;
    if cx.reduce_transparency() {
        col().child(text("opaque"))
    } else {
        col().child(text("glass"))
    }
}

fn quiet(_: &Reads, cx: &Cx) -> El<Reads> {
    let _ = cx.size();
    col().child(text("quiet"))
}

#[test]
fn a_view_runs_again_for_a_setting_it_read_and_not_for_one_it_did_not() {
    let mut rt = Runtime::new(Reads { runs: 0 }, reading, (100.0, 100.0), 1.0, false);
    rt.frame();
    let runs = rt.stats().views_run;
    rt.set_system(SystemSettings {
        wide_color: true,
        ..settings()
    });
    rt.frame();
    assert_eq!(
        rt.stats().views_run,
        runs + 1,
        "it read the settings (transparency)"
    );
    let _ = rt.state().runs;
    let mut rt = Runtime::new(Reads { runs: 0 }, quiet, (100.0, 100.0), 1.0, false);
    rt.frame();
    let runs = rt.stats().views_run;
    rt.set_system(SystemSettings {
        wide_color: true,
        reduce_transparency: true,
        ..settings()
    });
    rt.frame();
    assert_eq!(rt.stats().views_run, runs, "it read none of them");
}

#[test]
fn the_double_click_time_is_the_apps_else_the_systems_else_half_a_second() {
    let mut rt = runtime();
    assert_eq!(rt.double_click_interval(), 0.5);
    rt.set_system(SystemSettings {
        double_click_seconds: Some(0.9),
        ..settings()
    });
    assert_eq!(rt.double_click_interval(), 0.9);
    rt.set_double_click_interval(Some(0.2));
    assert_eq!(rt.double_click_interval(), 0.2);
    rt.set_double_click_interval(None);
    assert_eq!(rt.double_click_interval(), 0.9);
}

#[test]
fn what_the_system_reports_out_of_range_is_held() {
    let mut rt = runtime();
    rt.set_system(SystemSettings {
        text_scale: 40.0,
        ..settings()
    });
    assert_eq!(rt.system().text_scale, 3.0);
}
