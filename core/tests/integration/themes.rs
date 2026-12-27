//! A light and a dark theme of the app's own: every way the scheme changes picks from them
//! instead of going back to the defaults.

use weft_core::{Color, Cx, El, Runtime, Scheme, SchemeChoice, Theme, col, text};
use weft_gfx::{Cmd, Paint};

fn light_page() -> Color {
    Color::rgba8(250, 236, 200, 255)
}
fn dark_page() -> Color {
    Color::rgba8(20, 40, 90, 255)
}

fn mine() -> (Theme, Theme) {
    let mut light = Theme::light();
    light.colors.page = light_page();
    let mut dark = Theme::dark();
    dark.colors.page = dark_page();
    (light, dark)
}

struct App;

fn view(_: &App, cx: &Cx) -> El<App> {
    col().w_full().h_full().fill(cx.theme().colors.page).child(
        text("page")
            .key("label")
            .focusable()
            .on_press_with(|_: &mut App, a| {
                a.set_scheme(Scheme::Dark);
            }),
    )
}

fn runtime() -> Runtime<App> {
    let mut rt = Runtime::new(App, view, (120.0, 80.0), 1.0, false);
    let (light, dark) = mine();
    rt.set_themes(light, dark);
    rt
}

/// The colour the page is drawn with: the first solid box of the list.
fn page(rt: &mut Runtime<App>) -> Color {
    rt.frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Rect {
                paint: Paint::Solid(color),
                ..
            } => Some(*color),
            _ => None,
        })
        .expect("the page is a box")
}

#[test]
fn the_current_scheme_takes_its_theme_at_once() {
    let mut rt = runtime();
    assert_eq!(rt.scheme(), Scheme::Light);
    assert_eq!(page(&mut rt), light_page());

    let mut rt = Runtime::new(App, view, (120.0, 80.0), 1.0, true);
    assert_eq!(page(&mut rt), Theme::dark().colors.page);
    let (light, dark) = mine();
    rt.set_themes(light, dark);
    assert_eq!(
        page(&mut rt),
        dark_page(),
        "the dark scheme has the dark theme"
    );
}

#[test]
fn the_system_appearance_picks_from_them_both_ways() {
    let mut rt = runtime();
    rt.set_dark(true);
    assert_eq!(page(&mut rt), dark_page());
    assert_eq!(rt.theme().scheme, Scheme::Dark);
    rt.set_dark(false);
    assert_eq!(page(&mut rt), light_page());
    rt.set_dark(true);
    assert_eq!(page(&mut rt), dark_page());
}

#[test]
fn the_apps_own_scheme_picks_from_them_and_holds() {
    let mut rt = runtime();
    rt.set_scheme(Scheme::Dark);
    assert_eq!(page(&mut rt), dark_page());
    rt.set_dark(false);
    assert_eq!(
        page(&mut rt),
        dark_page(),
        "the choice holds against the system"
    );
    rt.set_scheme(SchemeChoice::System);
    assert_eq!(page(&mut rt), light_page(), "following the system again");
    rt.set_dark(true);
    assert_eq!(page(&mut rt), dark_page());
    rt.set_scheme(Scheme::Light);
    assert_eq!(page(&mut rt), light_page());
    assert_eq!(rt.scheme_choice(), SchemeChoice::Light);
}

#[test]
fn a_handler_that_chooses_the_scheme_gets_the_apps_theme() {
    let mut rt = runtime();
    assert!(rt.press_key("label"));
    assert_eq!(page(&mut rt), dark_page());
}

#[test]
fn themes_that_name_the_wrong_scheme_are_made_right() {
    let mut rt = Runtime::new(App, view, (120.0, 80.0), 1.0, false);
    let (light, dark) = mine();
    // Given the wrong way round on purpose: each is used for the scheme it is given as.
    rt.set_themes(dark.clone(), light.clone());
    assert_eq!(rt.theme().scheme, Scheme::Light);
    assert_eq!(page(&mut rt), dark_page());
    rt.set_dark(true);
    assert_eq!(rt.theme().scheme, Scheme::Dark);
    assert_eq!(page(&mut rt), light_page());
}

#[test]
fn the_view_runs_again_when_the_theme_changes_and_not_when_the_same_one_is_chosen() {
    let mut rt = runtime();
    rt.frame();
    let runs = rt.stats().views_run;
    rt.set_dark(true);
    rt.frame();
    assert_eq!(rt.stats().views_run, runs + 1);
    let (light, dark) = mine();
    rt.set_themes(light, dark);
    rt.frame();
    assert_eq!(
        rt.stats().views_run,
        runs + 1,
        "the same themes are no change"
    );
}

#[test]
fn the_custom_page_colour_is_what_is_seen_in_a_picture_in_both_schemes() {
    let mut rt = runtime();
    for (dark, want) in [
        (false, light_page()),
        (true, dark_page()),
        (false, light_page()),
    ] {
        rt.set_dark(dark);
        let image = match rt.snapshot() {
            Ok(image) => image,
            Err(e) if std::env::var_os("WEFT_NO_GPU").is_some() => {
                eprintln!("SKIPPED picture check: WEFT_NO_GPU is set ({e})");
                return;
            }
            Err(e) => panic!("no picture: {e}"),
        };
        let at = (70 * image.width as usize + 100) * 4;
        let got = [image.data[at], image.data[at + 1], image.data[at + 2]];
        let wanted = [want.r, want.g, want.b].map(|v| (v * 255.0).round() as i32);
        for (g, w) in got.iter().zip(wanted) {
            assert!(
                (i32::from(*g) - w).abs() <= 2,
                "dark={dark}: {got:?} vs {wanted:?}"
            );
        }
    }
}
