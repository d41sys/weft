//! The steps of a script for what the system says (accent, contrast, transparency, text size),
//! for a theme file and for a budget; the film of a script; and the flags `--trace`, `--film` and
//! `--theme` of the examples.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;
use weft_core::script::{self, Options};
use weft_core::{Cx, El, Runtime, col, text};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "weft-tools-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("a temp folder");
        TempDir(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pictures() -> bool {
    if std::env::var_os("WEFT_NO_GPU").is_some() {
        eprintln!("SKIPPED picture check: WEFT_NO_GPU is set");
        return false;
    }
    true
}

struct Ui {
    on: bool,
}

/// Says what a view sees of the system.
fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let [r, g, b, _] = cx.accent().to_rgba8();
    col()
        .gap(8.0)
        .child(
            text(format!(
                "accent {r:02x}{g:02x}{b:02x} contrast {} transparency {} scale {}",
                cx.increased_contrast(),
                cx.reduce_transparency(),
                cx.text_scale()
            ))
            .key("seen"),
        )
        .child(
            text(if s.on { "on" } else { "off" })
                .key("switch")
                .on_press(|s: &mut Ui| s.on = !s.on)
                .focusable(),
        )
}

fn runtime() -> Runtime<Ui> {
    Runtime::new(Ui { on: false }, view, (320.0, 160.0), 1.0, false)
}

fn run(rt: &mut Runtime<Ui>, dir: &TempDir, source: &str) -> Result<script::Report, String> {
    let mut o = Options::new("tools.weft", dir.path());
    o.pictures = std::env::var_os("WEFT_NO_GPU").is_none();
    script::run(rt, source, &o).map_err(|e| e.to_string())
}

#[test]
fn the_steps_for_the_system_settings_reach_what_the_view_reads() {
    let dir = TempDir::new();
    let mut rt = runtime();
    run(
        &mut rt,
        &dir,
        "\
expect seen text = \"accent 0a60d0 contrast false transparency false scale 1\"
accent #c82878
expect seen text contains \"accent c82878 contrast false\"
contrast on
expect seen text contains \"contrast true transparency false\"
transparency on
expect seen text contains \"transparency true scale 1\"
text-scale 1.5
expect seen text contains \"scale 1.5\"
accent off
expect seen text contains \"accent 0a60d0 contrast true transparency true scale 1.5\"
contrast off
transparency off
text-scale 1
expect seen text = \"accent 0a60d0 contrast false transparency false scale 1\"
",
    )
    .unwrap();
    assert_eq!(rt.system(), weft_core::SystemSettings::default());
}

#[test]
fn the_steps_change_the_theme_the_way_the_system_does() {
    let dir = TempDir::new();
    let mut rt = runtime();
    let before = rt.theme().text.md.size;
    run(&mut rt, &dir, "text-scale 2\ncontrast on\naccent #00ff00\n").unwrap();
    assert_eq!(rt.theme().text.md.size, before * 2.0);
    assert_eq!(
        rt.theme().colors.accent,
        weft_core::Theme::light()
            .with_accent(weft_core::Color::rgba8(0, 255, 0, 255))
            .more_contrast()
            .colors
            .accent
    );
    assert!(rt.system().more_contrast);
}

#[test]
fn a_mistaken_system_step_is_an_error_with_its_line_and_nothing_ran() {
    let dir = TempDir::new();
    for (source, want) in [
        ("accent blue\n", "1: "),
        ("accent\n", "1: "),
        ("contrast maybe\n", "1: `contrast` wants `on` or `off`"),
        ("transparency\n", "1: "),
        (
            "# fine\ntext-scale 9\n",
            "2: `text-scale` wants a number from 0.5 to 3",
        ),
        ("text-scale big\n", "1: "),
        ("budget 0\n", "1: `budget` wants milliseconds above 0"),
        ("budget soon\n", "1: `budget` wants milliseconds above 0"),
        ("theme-file\n", "1: "),
    ] {
        let mut rt = runtime();
        let err = run(&mut rt, &dir, source).unwrap_err();
        assert!(
            err.starts_with(&format!("tools.weft:{want}")),
            "{source:?}: {err}"
        );
        assert_eq!(rt.system(), weft_core::SystemSettings::default());
    }
}

#[test]
fn a_theme_file_is_applied_by_a_step_and_a_file_with_an_error_fails_its_line() {
    let dir = TempDir::new();
    let good = dir.path().join("good.theme");
    std::fs::write(&good, "colors.accent = #123456\n").unwrap();
    let bad = dir.path().join("bad.theme");
    std::fs::write(&bad, "spacing.s1 = 1\nspacing.s9 = 3\n").unwrap();
    let mut rt = runtime();
    run(
        &mut rt,
        &dir,
        &format!(
            "theme-file {}\nexpect seen text contains \"accent 123456\"\n",
            good.display()
        ),
    )
    .unwrap();
    let err = run(&mut rt, &dir, &format!("theme-file {}\n", bad.display())).unwrap_err();
    assert!(
        err.starts_with("tools.weft:1: line 2: no token `spacing.s9`"),
        "{err}"
    );
    let err = run(&mut rt, &dir, "theme-file /nowhere/at/all.theme\n").unwrap_err();
    assert!(err.contains("cannot read"), "{err}");
}

// ---- The budget ----

#[test]
fn a_frame_over_the_budget_fails_the_step_that_drew_it() {
    let dir = TempDir::new();
    let mut rt = runtime();
    let err = run(
        &mut rt,
        &dir,
        "# a first frame costs more than a millionth of a second\nbudget 0.000001\ntick 16\nexpect seen text contains accent\n",
    )
    .unwrap_err();
    assert!(
        err.starts_with("tools.weft:3: frame ") && err.contains("over the budget of 0.000001 ms"),
        "{err}"
    );
}

#[test]
fn a_budget_that_is_kept_passes_and_one_taken_away_is_not_asked() {
    let dir = TempDir::new();
    let mut rt = runtime();
    run(
        &mut rt,
        &dir,
        "budget 10000\ntick 16\npress switch\nsettle\nexpect switch text = on\n",
    )
    .unwrap();
    // The first frame is drawn before the budget is set, and a budget that was taken away
    // fails nothing.
    let mut rt = runtime();
    run(
        &mut rt,
        &dir,
        "budget 0.000001\nbudget off\ntick 16\npress switch\nsettle\n",
    )
    .unwrap();
    // A frame that has been drawn and is over is found at the step after which it was drawn,
    // not at a later one: the work of a press is in the frame of the `settle` that follows it.
    let mut rt = runtime();
    rt.frame();
    let err = run(
        &mut rt,
        &dir,
        "budget 0.000001\npress switch\nexpect switch text = on\nsettle\nexpect switch text = on\n",
    )
    .unwrap_err();
    assert!(err.starts_with("tools.weft:4: frame "), "{err}");
}

// ---- The film ----

fn film_options(dir: &TempDir, film: &Path) -> Options {
    let mut o = Options::new("film.weft", dir.path());
    o.film = Some(film.to_path_buf());
    o
}

#[test]
fn without_pictures_a_film_is_refused_before_anything_runs() {
    let dir = TempDir::new();
    let mut o = film_options(&dir, &dir.path().join("film"));
    o.pictures = false;
    let mut rt = runtime();
    let err = script::run(&mut rt, "press switch\n", &o).unwrap_err();
    assert!(err.message.contains("a film is made of pictures"), "{err}");
    assert!(!rt.state().on, "no step ran");
}

#[test]
fn a_film_in_a_folder_is_a_picture_for_each_step_named_by_it() {
    if !pictures() {
        return;
    }
    let dir = TempDir::new();
    let film = dir.path().join("film");
    let mut rt = runtime();
    script::run(
        &mut rt,
        "press switch\n# a comment is not a step\nexpect switch text = on\npress switch\n",
        &film_options(&dir, &film),
    )
    .unwrap();
    let mut names: Vec<String> = std::fs::read_dir(&film)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "0001-press-switch.png",
            "0002-expect-switch-text-on.png",
            "0003-press-switch.png"
        ]
    );
    let bytes = |n: &str| std::fs::read(film.join(n)).unwrap();
    assert_eq!(&bytes(&names[0])[1..4], b"PNG");
    assert_eq!(
        bytes(&names[0]),
        bytes(&names[1]),
        "a step that changes nothing shows the same window"
    );
    assert_ne!(
        bytes(&names[0]),
        bytes(&names[2]),
        "the switch is off again"
    );
}

#[test]
fn a_film_in_one_file_is_an_animated_picture_with_a_frame_for_each_step() {
    if !pictures() {
        return;
    }
    let dir = TempDir::new();
    let film = dir.path().join("out").join("film.png");
    let mut rt = runtime();
    // The window grows in the middle of it: the picture keeps the size of its first frame.
    script::run(
        &mut rt,
        "press switch\nsize 200 100\npress switch\nexpect switch text = off\n",
        &film_options(&dir, &film),
    )
    .unwrap();
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&film).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let control = reader
        .info()
        .animation_control
        .expect("an animated picture");
    assert_eq!(control.num_frames, 4);
    let (w, h) = (reader.info().width, reader.info().height);
    assert_eq!((w, h), (320, 160), "the size of the first frame");
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    for n in 0..4 {
        reader
            .next_frame(&mut data)
            .unwrap_or_else(|e| panic!("frame {n}: {e}"));
    }
}

// ---- The flags of the examples ----

fn example(args: &[&str]) -> Output {
    Command::new(env!("CARGO"))
        .args([
            "run",
            "--quiet",
            "--locked",
            "-p",
            "weft-core",
            "--example",
            "hello",
            "--",
        ])
        .args(args)
        .env_remove("WEFT_UPDATE_SNAPSHOTS")
        .output()
        .expect("cargo runs")
}

#[test]
fn trace_writes_the_frames_of_a_script_and_the_memory_after_them() {
    let dir = TempDir::new();
    let out = dir.path().join("frames.json");
    let result = example(&[
        "--trace",
        &out.display().to_string(),
        "--script",
        "scripts/hello.weft",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let doc: Value =
        serde_json::from_slice(&std::fs::read(&out).unwrap()).expect("one JSON document");
    let frames = doc["frames"].as_array().unwrap();
    assert!(
        frames.len() >= 4,
        "a frame for each tick and settle: {}",
        frames.len()
    );
    assert_eq!(doc["frames_total"], frames.len());
    assert_eq!(frames[0]["why"][0], "start");
    assert!(
        frames
            .iter()
            .any(|f| f["why"].as_array().unwrap().contains(&"motion".into()))
    );
    assert!(
        doc["memory"]["text"]["layouts"].as_u64().unwrap() >= 2,
        "{}",
        doc["memory"]
    );
    assert!(doc["memory"]["atlas"].is_null(), "no window drew");
}

#[test]
fn trace_of_a_script_that_fails_is_closed_all_the_same() {
    let dir = TempDir::new();
    let out = dir.path().join("frames.json");
    let script = dir.path().join("wrong.weft");
    std::fs::write(&script, "tick 16\nexpect switch checked = true\n").unwrap();
    let result = example(&[
        "--trace",
        &out.display().to_string(),
        "--script",
        &script.display().to_string(),
    ]);
    assert_eq!(result.status.code(), Some(1));
    let doc: Value =
        serde_json::from_slice(&std::fs::read(&out).unwrap()).expect("closed, so JSON");
    assert_eq!(doc["frames"].as_array().unwrap().len(), 1);
}

#[test]
fn film_makes_a_folder_of_pictures_and_needs_a_script() {
    let dir = TempDir::new();
    let bad = example(&["--film", &dir.path().join("x").display().to_string()]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--film"));
    if !pictures() {
        return;
    }
    let script = dir.path().join("s.weft");
    std::fs::write(&script, "press switch\nsettle\n").unwrap();
    let film = dir.path().join("film");
    let result = example(&[
        "--film",
        &film.display().to_string(),
        "--script",
        &script.display().to_string(),
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(std::fs::read_dir(&film).unwrap().count(), 2);
}

#[test]
fn theme_applies_a_file_and_a_file_with_an_error_stops_a_run_with_no_window() {
    let dir = TempDir::new();
    let script = dir.path().join("s.weft");
    // The card is padded by spacing.s5, 24 by default; its switch is that much from the edge.
    std::fs::write(&script, "expect knob x = 422\n").unwrap();
    let theme = dir.path().join("wide.theme");
    std::fs::write(&theme, "spacing.s5 = 40\n").unwrap();
    let args = |theme: &Path| {
        example(&[
            "--theme",
            &theme.display().to_string(),
            "--script",
            &script.display().to_string(),
        ])
    };
    let ok = args(&theme);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );

    std::fs::write(&theme, "spacing.s5 = forty\n").unwrap();
    let bad = args(&theme);
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("line 1: `forty` is not a number"));
}
