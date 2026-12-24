//! Tokens and literal values read from a theme file while the app runs: applied to the theme and
//! to what the view tunes, without a rebuild; a file with an error leaves what was; a saved file
//! is taken at the next frame (in a debug build).

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use weft_core::{Color, Cx, El, Runtime, SystemSettings, Theme, col, el, text};

struct Ui;

/// Reads a tuned number and a tuned colour, and the accent.
fn tuned(_: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .gap(cx.tune("gap", 4.0))
        .child(
            el().key("card")
                .size(cx.tune("card.w", 50.0), 20.0)
                .fill(cx.tune_color("card.fill", Color::WHITE)),
        )
        .child(text("hello").key("t").color(cx.theme().colors.accent))
}

/// Reads nothing the file can change but the theme.
fn plain(_: &Ui, cx: &Cx) -> El<Ui> {
    col().child(text("hello").key("t").color(cx.theme().colors.text_body))
}

fn runtime(view: fn(&Ui, &Cx) -> El<Ui>) -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui, view, (300.0, 200.0), 1.0, false);
    rt.frame();
    rt
}

fn width_of_card(rt: &mut Runtime<Ui>) -> f32 {
    rt.rect_of("card").expect("the card").w
}

#[test]
fn a_file_sets_tokens_and_the_values_the_view_tunes() {
    let mut rt = runtime(tuned);
    assert_eq!(width_of_card(&mut rt), 50.0);
    rt.set_theme_source(
        "colors.accent = #7c3aed\nspacing.s3 = 14\n[tune]\ncard.w = 90\ncard.fill = #ff0000\n",
    )
    .unwrap();
    rt.frame();
    assert_eq!(rt.theme().colors.accent, Color::rgba8(124, 58, 237, 255));
    assert_eq!(rt.theme().spacing.s3, 14.0);
    assert_eq!(width_of_card(&mut rt), 90.0);
    let fills: Vec<Color> = rt
        .frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            weft_gfx::Cmd::Rect {
                paint: weft_gfx::Paint::Solid(c),
                ..
            } => Some(*c),
            _ => None,
        })
        .collect();
    assert!(fills.contains(&Color::rgba8(255, 0, 0, 255)), "{fills:?}");
    // A later file replaces what the earlier one said, and what it leaves out goes back.
    rt.set_theme_source("[tune]\ncard.w = 70\n").unwrap();
    rt.frame();
    assert_eq!(width_of_card(&mut rt), 70.0);
    assert_eq!(rt.theme().colors.accent, Theme::light().colors.accent);
    assert_eq!(rt.theme().spacing.s3, 12.0);
}

#[test]
fn only_a_view_that_read_a_tuned_value_runs_again_for_one() {
    let mut tuned_rt = runtime(tuned);
    let mut plain_rt = runtime(plain);
    let (a, b) = (tuned_rt.stats().views_run, plain_rt.stats().views_run);
    tuned_rt.set_theme_source("[tune]\ncard.w = 90\n").unwrap();
    plain_rt.set_theme_source("[tune]\ncard.w = 90\n").unwrap();
    tuned_rt.frame();
    plain_rt.frame();
    assert_eq!(tuned_rt.stats().views_run, a + 1);
    assert_eq!(
        plain_rt.stats().views_run,
        b,
        "it asked for nothing in the file"
    );
    // The same file again changes nothing.
    tuned_rt.set_theme_source("[tune]\ncard.w = 90\n").unwrap();
    tuned_rt.frame();
    assert_eq!(tuned_rt.stats().views_run, a + 1);
    // Tokens re-run every view, as any change of the theme does.
    plain_rt
        .set_theme_source("colors.text_body = #123456\n")
        .unwrap();
    plain_rt.frame();
    assert_eq!(plain_rt.stats().views_run, b + 1);
}

#[test]
fn a_file_with_an_error_changes_nothing_and_says_which_line() {
    let mut rt = runtime(tuned);
    rt.set_theme_source("spacing.s3 = 14\n[tune]\ncard.w = 90\n")
        .unwrap();
    rt.frame();
    let err = rt
        .set_theme_source("spacing.s3 = 30\n\ncolors.page = purple-ish\n")
        .unwrap_err();
    assert_eq!(err.line, 3);
    assert!(err.to_string().starts_with("line 3: "), "{err}");
    assert_eq!(rt.theme_file_error(), Some(&err));
    rt.frame();
    assert_eq!(rt.theme().spacing.s3, 14.0, "the file before it stays");
    assert_eq!(width_of_card(&mut rt), 90.0);
    // The next good file clears the error.
    rt.set_theme_source("spacing.s3 = 15\n").unwrap();
    assert_eq!(rt.theme_file_error(), None);
    assert_eq!(rt.theme().spacing.s3, 15.0);
}

#[test]
fn the_file_wins_over_the_system_accent_and_the_scheme_picks_its_sections() {
    let mut rt = runtime(plain);
    rt.set_system(SystemSettings {
        accent: Some([200, 40, 120]),
        ..Default::default()
    });
    assert_eq!(rt.theme().colors.accent, Color::rgba8(200, 40, 120, 255));
    rt.set_theme_source("[dark]\ncolors.accent = #00ff00\n[light]\ncolors.page = #ffffff\n")
        .unwrap();
    assert_eq!(
        rt.theme().colors.accent,
        Color::rgba8(200, 40, 120, 255),
        "the dark section is not for a light theme"
    );
    assert_eq!(rt.theme().colors.page, Color::rgba8(255, 255, 255, 255));
    rt.set_dark(true);
    assert_eq!(rt.theme().colors.accent, Color::rgba8(0, 255, 0, 255));
    assert_eq!(rt.theme().colors.page, Theme::dark().colors.page);
}

#[test]
fn the_persons_text_size_applies_to_the_sizes_the_file_sets() {
    let mut rt = runtime(plain);
    rt.set_theme_source("text.md.size = 20\ntext.md.line = 30\n")
        .unwrap();
    assert_eq!(rt.theme().text.md.size, 20.0);
    rt.set_system(SystemSettings {
        text_scale: 1.5,
        ..Default::default()
    });
    assert_eq!(rt.theme().text.md.size, 30.0);
    assert_eq!(rt.theme().text.md.line, 45.0);
}

#[test]
fn clearing_the_file_puts_the_theme_back() {
    let mut rt = runtime(tuned);
    rt.set_theme_source("colors.accent = #7c3aed\n[tune]\ncard.w = 90\n")
        .unwrap();
    rt.frame();
    rt.clear_theme_file();
    rt.frame();
    assert_eq!(*rt.theme(), Theme::light());
    assert_eq!(width_of_card(&mut rt), 50.0);
}

// ---- A file that is watched ----

struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "weft-live-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Frames until `done`, for at most five seconds.
fn until(rt: &mut Runtime<Ui>, done: impl Fn(&mut Runtime<Ui>) -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(40));
        // What a window does: a frame when something asks for one.
        if rt.is_dirty() {
            rt.frame();
        }
        if done(rt) {
            return true;
        }
    }
    false
}

#[test]
fn a_saved_file_is_on_the_screen_at_the_next_frame_in_a_debug_build_and_never_in_a_release_one() {
    let dir = Dir::new();
    let file = dir.0.join("look.theme");
    std::fs::write(&file, "[tune]\ncard.w = 60\n").unwrap();
    let mut rt = runtime(tuned);
    rt.watch_theme_file(&file).unwrap();
    rt.frame();
    assert_eq!(width_of_card(&mut rt), 60.0, "read when the watch begins");

    // The length differs, so the change is seen whatever the clock of the file system is.
    std::fs::write(&file, "# wider\n[tune]\ncard.w = 120\n").unwrap();
    if weft_base::dev::ENABLED {
        assert!(
            until(&mut rt, |rt| width_of_card(rt) == 120.0),
            "the saved file was not taken"
        );

        // A file saved with a mistake is not applied, and the one that mends it is.
        std::fs::write(&file, "[tune]\ncard.w = wide\n").unwrap();
        assert!(until(&mut rt, |rt| rt.theme_file_error().is_some()));
        assert_eq!(width_of_card(&mut rt), 120.0);
        std::fs::write(&file, "[tune]\ncard.w = 80\n# mended\n").unwrap();
        assert!(until(&mut rt, |rt| width_of_card(rt) == 80.0));
        assert_eq!(rt.theme_file_error(), None);

        // Not watched any more.
        rt.clear_theme_file();
        std::fs::write(&file, "[tune]\ncard.w = 33\n# again, and longer\n").unwrap();
        std::thread::sleep(Duration::from_millis(600));
        rt.frame();
        assert_eq!(width_of_card(&mut rt), 50.0);
    } else {
        std::thread::sleep(Duration::from_millis(600));
        rt.frame();
        assert_eq!(
            width_of_card(&mut rt),
            60.0,
            "a release build reads the file once"
        );
    }
}

#[test]
fn a_file_with_an_error_at_the_start_is_watched_and_the_one_that_mends_it_is_taken() {
    if !weft_base::dev::ENABLED {
        return;
    }
    let dir = Dir::new();
    let file = dir.0.join("look.theme");
    std::fs::write(&file, "colours = broken\n").unwrap();
    let mut rt = runtime(tuned);
    let err = rt.watch_theme_file(&file).unwrap_err();
    assert_eq!(err.line, 1);
    assert_eq!(width_of_card(&mut rt), 50.0);
    std::fs::write(&file, "[tune]\ncard.w = 75\n").unwrap();
    assert!(until(&mut rt, |rt| width_of_card(rt) == 75.0));
    // A file that is not there is an error, and does not stop the watch either.
    let mut rt = runtime(tuned);
    let missing = dir.0.join("later.theme");
    assert!(
        rt.watch_theme_file(&missing)
            .unwrap_err()
            .message
            .contains("cannot read")
    );
    std::fs::write(&missing, "[tune]\ncard.w = 66\n").unwrap();
    assert!(until(&mut rt, |rt| width_of_card(rt) == 66.0));
}

#[test]
fn load_theme_file_records_io_size_type_and_utf8_errors_with_cannot_read_prefix() {
    let dir = Dir::new();
    let mut rt = runtime(tuned);
    rt.set_theme_source("[tune]\ncard.w = 77\n").unwrap();
    rt.frame();
    assert_eq!(width_of_card(&mut rt), 77.0);

    // Missing file records file_error with "cannot read" prefix.
    let missing = dir.0.join("missing.theme");
    let err = rt.load_theme_file(&missing).unwrap_err();
    assert_eq!(err.line, 0);
    assert!(err.message.starts_with("cannot read "), "{err}");
    assert_eq!(rt.theme_file_error(), Some(&err));
    assert_eq!(width_of_card(&mut rt), 77.0);

    // Directory is rejected as not a regular file.
    let err = rt.load_theme_file(&dir.0).unwrap_err();
    assert!(err.message.starts_with("cannot read "), "{err}");
    assert_eq!(rt.theme_file_error(), Some(&err));

    // Oversized file (> 1 MiB) is rejected and recorded.
    let big = dir.0.join("big.theme");
    std::fs::write(&big, vec![b'#'; 1024 * 1024 + 1]).unwrap();
    let err = rt.load_theme_file(&big).unwrap_err();
    assert!(err.message.starts_with("cannot read "), "{err}");
    assert_eq!(rt.theme_file_error(), Some(&err));
    assert_eq!(width_of_card(&mut rt), 77.0);

    // Non-UTF-8 file is rejected and recorded.
    let bad_utf8 = dir.0.join("bad.theme");
    std::fs::write(&bad_utf8, [0xff_u8, 0xfe, 0xfd]).unwrap();
    let err = rt.load_theme_file(&bad_utf8).unwrap_err();
    assert!(err.message.starts_with("cannot read "), "{err}");
    assert_eq!(rt.theme_file_error(), Some(&err));
    assert_eq!(width_of_card(&mut rt), 77.0);
}
