//! Scripts: driving a runtime from text, failures that name their line, and snapshots.
//!
//! The examples run as processes (`cargo run --example`), so the command line, the exit code
//! and the goldens in `tests/snapshots` are tested the way a person uses them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use weft_core::motion::Motion;
use weft_core::script::{self, Options};
use weft_core::{Align, Color, Cx, El, Justify, KeyEvent, Role, Runtime, col, el, row, text};

struct Scene {
    on: bool,
    /// Only the colour of the switch's track changes with it: the tree stays the same.
    accent: bool,
    /// Seconds the knob takes to slide to its side; 0 for a jump.
    glide: f32,
    keys: Vec<KeyEvent>,
}

fn scene(accent: bool) -> Runtime<Scene> {
    glide_scene(accent, 0.0)
}

fn glide_scene(accent: bool, glide: f32) -> Runtime<Scene> {
    let state = Scene {
        on: false,
        accent,
        glide,
        keys: Vec::new(),
    };
    Runtime::new(state, view, (240.0, 160.0), 1.0, false)
}

fn view(s: &Scene, _: &Cx) -> El<Scene> {
    let track = match (s.on, s.accent) {
        (false, false) => Color::new(0.7, 0.7, 0.72, 1.0),
        (true, false) => Color::new(0.2, 0.75, 0.35, 1.0),
        (false, true) => Color::new(0.9, 0.2, 0.2, 1.0),
        (true, true) => Color::new(0.2, 0.3, 0.9, 1.0),
    };
    el().fill(Color::new(0.95, 0.95, 0.97, 1.0)).center().child(
        col()
            .key("card")
            .focusable()
            .on_key(|s: &mut Scene, ev: &KeyEvent| {
                s.keys.push(ev.clone());
                false
            })
            .w(180.0)
            .pad(12.0)
            .gap(8.0)
            .fill(Color::WHITE)
            .radius(8.0)
            .child(text("Hello").key("title"))
            .child(
                row()
                    .key("switch")
                    .role(Role::Switch)
                    .label(if s.on { "on" } else { "off" })
                    .checked(s.on)
                    .size(50.0, 30.0)
                    .pad(3.0)
                    .radius(15.0)
                    .fill(track)
                    .focusable()
                    .align(Align::Center)
                    .justify(if s.on { Justify::End } else { Justify::Start })
                    .on_press(|s: &mut Scene| s.on = !s.on)
                    .child({
                        let knob = el()
                            .key("knob")
                            .size(24.0, 24.0)
                            .radius(12.0)
                            .fill(Color::WHITE);
                        if s.glide > 0.0 {
                            knob.animate(Motion::ease(s.glide))
                        } else {
                            knob
                        }
                    }),
            ),
    )
}

/// A folder that is gone when the test ends, whether it passes or not.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("weft-script-{}-{n}", std::process::id()));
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

fn options(dir: &TempDir) -> Options {
    let mut o = Options::new("test.weft", dir.path());
    o.pictures = std::env::var_os("WEFT_NO_GPU").is_none();
    o
}

fn pictures() -> bool {
    if std::env::var_os("WEFT_NO_GPU").is_some() {
        eprintln!("SKIPPED picture check: WEFT_NO_GPU is set");
        return false;
    }
    true
}

#[test]
fn a_script_presses_tabs_and_types() {
    let dir = TempDir::new();
    let mut rt = scene(false);
    let source = "\
# The switch by key, then by keyboard.
expect switch checked = false
expect switch label = off
press switch
expect switch checked = true
expect switch label = on

key Tab
expect card focused = true
key Tab
expect switch focused = true
key Space
expect switch checked = false
expect switch focused = true

# Sizes: the switch is 50 by 30 px.
expect switch w = 50
expect switch h > 29
expect switch h < 31
expect-missing dialog
focus card
type hi there
key a cmd shift
tick 100
";
    let report = script::run(&mut rt, source, &options(&dir)).unwrap();
    assert_eq!(report.commands, 20);
    assert!(!rt.state().on);
    // The first Tab found nothing in focus, so no `on_key` saw it.
    let typed: Vec<&str> = rt.state().keys.iter().map(|k| k.key.as_str()).collect();
    assert_eq!(
        typed,
        [
            "Tab", "Space", "h", "i", "Space", "t", "h", "e", "r", "e", "a"
        ]
    );
    let last = rt.state().keys.last().unwrap();
    assert!(last.mods.cmd && last.mods.shift && !last.mods.alt && !last.mods.ctrl);
}

#[test]
fn tick_and_settle_move_the_clock_until_the_motion_ends() {
    let dir = TempDir::new();
    let mut rt = glide_scene(false, 0.2);
    // The knob starts at the switch's left padding and ends 6 px of padding and its own
    // 24 px short of the switch's right edge.
    let start = rt.rect_of("knob").unwrap().x;
    let end = start + 50.0 - 6.0 - 24.0;
    let source = format!(
        "expect knob x = {start}\npress switch\ntick 48\nexpect knob x > {start}\n\
         expect knob x < {end}\nsettle\nexpect knob x = {end}\nsettle\n"
    );
    script::run(&mut rt, &source, &options(&dir)).unwrap();
}

#[test]
fn settle_gives_up_on_motion_that_does_not_end() {
    let dir = TempDir::new();
    let mut rt = glide_scene(false, 60.0);
    let err = script::run(&mut rt, "press switch\n\nsettle\n", &options(&dir)).unwrap_err();
    assert_eq!(err.line, 3);
    assert_eq!(err.message, "still moving after 10 s of simulated time");
}

#[test]
fn the_pointer_commands_reach_the_element_under_them() {
    let dir = TempDir::new();
    let mut rt = scene(false);
    let r = rt.rect_of("switch").unwrap();
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let source = format!(
        "move {x} {y}\nexpect switch hovered = true\nmove 1 1\nexpect switch hovered = false\n\
         down {x} {y}\nup {x} {y}\nexpect switch checked = true\npress-at {x} {y}\n\
         expect switch checked = false\nwheel {x} {y} 0 -30\nsize 300 200\n"
    );
    script::run(&mut rt, &source, &options(&dir)).unwrap();
    assert_eq!(rt.size(), (300.0, 200.0));
}

#[test]
fn a_failing_expectation_stops_at_its_line() {
    let dir = TempDir::new();
    let mut rt = scene(false);
    let source = "\
# comment

press switch
expect switch checked = true

expect switch checked = false
press switch
";
    let err = script::run(&mut rt, source, &options(&dir)).unwrap_err();
    assert_eq!(err.line, 6);
    assert_eq!(err.file, "test.weft");
    assert_eq!(
        err.to_string(),
        "test.weft:6: expected switch.checked = false, but it is true"
    );
    assert!(rt.state().on, "the line after the failure did not run");
}

#[test]
fn expectations_say_what_was_wrong() {
    let dir = TempDir::new();
    let fail = |line: &str| {
        let mut rt = scene(false);
        script::run(&mut rt, line, &options(&dir))
            .unwrap_err()
            .message
    };
    assert_eq!(
        fail("expect title text = Bye"),
        "expected title.text = \"Bye\", but it is \"Hello\""
    );
    assert_eq!(
        fail("expect title text contains Bye"),
        "expected title.text contains \"Bye\", but it is \"Hello\""
    );
    assert_eq!(
        fail("expect switch w > 60"),
        "expected switch.w > 60, but it is 50"
    );
    assert_eq!(
        fail("expect nothing text = x"),
        "no element has the key `nothing`"
    );
    assert_eq!(
        fail("expect-missing title"),
        "`title` is there, and was expected to be missing"
    );
    assert_eq!(fail("press nothing"), "no element has the key `nothing`");
    assert!(fail("press title").contains("cannot be pressed"));
    assert!(fail("focus title").contains("cannot take the focus"));
}

#[test]
fn an_unknown_command_is_an_error_with_its_line_and_nothing_ran() {
    let dir = TempDir::new();
    let mut rt = scene(false);
    let source = "press switch\n\n  # fine\nexpect switch checked = true\nfrobnicate switch\n";
    let err = script::run(&mut rt, source, &options(&dir)).unwrap_err();
    assert_eq!(err.to_string(), "test.weft:5: unknown command `frobnicate`");
    assert!(!rt.state().on, "the script is read whole before it runs");
}

#[test]
fn badly_formed_lines_are_errors_with_their_line() {
    let dir = TempDir::new();
    for (source, line) in [
        ("press\n", 1),
        ("\nmove 1\n", 2),
        ("size 0 10\n", 1),
        ("# x\n# y\nexpect a colour = red\n", 3),
        ("dark maybe\n", 1),
        ("tick soon\n", 1),
        ("snapshot ../escape\n", 1),
    ] {
        let mut rt = scene(false);
        let err = script::run(&mut rt, source, &options(&dir)).unwrap_err();
        assert_eq!(err.line, line, "{source:?}: {err}");
    }
}

#[test]
fn snapshots_are_written_then_compared() {
    if !pictures() {
        return;
    }
    let dir = TempDir::new();
    let mut update = options(&dir);
    update.update = true;
    let source = "press switch\nsnapshot on\n";
    let report = script::run(&mut scene(false), source, &update).unwrap();
    assert_eq!((report.written, report.compared), (1, 0));
    assert!(dir.path().join("on.png").exists() && dir.path().join("on.tree").exists());

    let report = script::run(&mut scene(false), source, &options(&dir)).unwrap();
    assert_eq!((report.written, report.compared), (0, 1));
}

#[test]
fn a_changed_picture_fails_the_comparison() {
    if !pictures() {
        return;
    }
    let dir = TempDir::new();
    let mut update = options(&dir);
    update.update = true;
    let source = "press switch\nsnapshot on\n";
    script::run(&mut scene(false), source, &update).unwrap();

    // The same elements in the same places, the track another colour.
    let mut rt = scene(true);
    let err = script::run(&mut rt, source, &options(&dir)).unwrap_err();
    assert_eq!(err.line, 2);
    let m = &err.message;
    assert!(m.starts_with("snapshot `on`: "), "{m}");
    assert!(m.contains("of the picture's pixels"), "{m}");
    assert!(m.contains("differ by more than 8"), "{m}");
    assert!(m.contains("at most 0.5%"), "{m}");
    assert!(!m.contains("the tree differs"), "the tree is the same: {m}");
    assert!(dir.path().join("on.actual.png").exists());
    assert!(!dir.path().join("on.actual.tree").exists());

    // The same picture again passes and clears what the failure left.
    script::run(&mut scene(false), source, &options(&dir)).unwrap();
    assert!(!dir.path().join("on.actual.png").exists());
}

#[test]
fn a_changed_tree_fails_the_comparison_and_names_where() {
    let dir = TempDir::new();
    let mut update = options(&dir);
    update.update = true;
    script::run(&mut scene(false), "snapshot start\n", &update).unwrap();

    let err = script::run(
        &mut scene(false),
        "press switch\nsnapshot start\n",
        &options(&dir),
    )
    .unwrap_err();
    assert_eq!(err.line, 2);
    assert!(err.message.contains("the tree differs"), "{}", err.message);
    assert!(err.message.contains("/children/"), "{}", err.message);
    assert!(dir.path().join("start.actual.tree").exists());
}

#[test]
fn a_script_goes_on_after_a_snapshot_that_does_not_match_and_tells_of_them_all() {
    let dir = TempDir::new();
    let mut update = options(&dir);
    update.update = true;
    script::run(&mut scene(false), "snapshot start\n", &update).unwrap();

    // The first differs from its golden and the second has none: both are written.
    let source = "press switch\nsnapshot start\nsnapshot new\n";
    let err = script::run(&mut scene(false), source, &options(&dir)).unwrap_err();
    assert_eq!(err.line, 2);
    let m = &err.message;
    assert!(m.contains("the tree differs"), "{m}");
    assert!(m.contains(":3: snapshot `new`: no golden tree"), "{m}");
    assert!(dir.path().join("start.actual.tree").exists());
    assert!(dir.path().join("new.actual.tree").exists());

    // Any other line that fails still ends the script, and what was unlike before is told.
    let source = "press switch\nsnapshot start\npress nowhere\nsnapshot later\n";
    let err = script::run(&mut scene(false), source, &options(&dir)).unwrap_err();
    assert!(err.message.contains("the tree differs"), "{}", err.message);
    assert!(err.message.contains("nowhere"), "{}", err.message);
    assert!(!dir.path().join("later.actual.tree").exists());
}

#[test]
fn a_picture_of_another_size_fails_the_comparison() {
    if !pictures() {
        return;
    }
    let dir = TempDir::new();
    let mut update = options(&dir);
    update.update = true;
    script::run(&mut scene(false), "snapshot a\n", &update).unwrap();
    let err = script::run(
        &mut scene(false),
        "size 250 160\nsnapshot a\n",
        &options(&dir),
    )
    .unwrap_err();
    assert!(
        err.message.contains("the picture is 250x160 px"),
        "{}",
        err.message
    );
}

#[test]
fn a_missing_golden_says_how_to_write_it() {
    let dir = TempDir::new();
    let err = script::run(&mut scene(false), "snapshot nope\n", &options(&dir)).unwrap_err();
    assert_eq!(err.line, 1);
    assert!(
        err.message.contains("WEFT_UPDATE_SNAPSHOTS=1"),
        "{}",
        err.message
    );
}

#[test]
fn without_pictures_snapshots_compare_the_tree_alone() {
    let dir = TempDir::new();
    let mut update = options(&dir);
    update.update = true;
    update.pictures = false;
    let report = script::run(&mut scene(false), "shot x.png\nsnapshot t\n", &update).unwrap();
    assert_eq!((report.written, report.pictures_skipped), (1, 2));
    assert!(dir.path().join("t.tree").exists() && !dir.path().join("t.png").exists());

    let mut compare = options(&dir);
    compare.pictures = false;
    // A picture that would differ is not looked at; the tree still is.
    let report = script::run(&mut scene(true), "snapshot t\n", &compare).unwrap();
    assert_eq!((report.compared, report.pictures_skipped), (1, 1));
    assert!(script::run(&mut scene(false), "press switch\nsnapshot t\n", &compare).is_err());
}

#[test]
fn a_tree_with_fractions_matches_the_golden_it_wrote() {
    fn view(_: &Scene, _: &Cx) -> El<Scene> {
        col().child(el().key("odd").size(425.32, 99.646_55))
    }
    let dir = TempDir::new();
    let state = Scene {
        on: false,
        accent: false,
        glide: 0.0,
        keys: Vec::new(),
    };
    let mut rt = Runtime::new(state, view, (500.0, 300.0), 1.0, false);
    let mut update = options(&dir);
    update.update = true;
    update.pictures = false;
    script::run(&mut rt, "snapshot t\n", &update).unwrap();
    let mut compare = options(&dir);
    compare.pictures = false;
    script::run(&mut rt, "snapshot t\n", &compare).unwrap();
}

fn fractions(view: fn(&Scene, &Cx) -> El<Scene>) -> Runtime<Scene> {
    let state = Scene {
        on: false,
        accent: false,
        glide: 0.0,
        keys: Vec::new(),
    };
    Runtime::new(state, view, (500.0, 300.0), 1.0, false)
}

#[test]
fn a_difference_under_a_hundredth_of_a_pixel_is_not_one() {
    fn a(_: &Scene, _: &Cx) -> El<Scene> {
        col().child(el().key("odd").size(425.321, 99.0))
    }
    fn b(_: &Scene, _: &Cx) -> El<Scene> {
        col().child(el().key("odd").size(425.324, 99.0))
    }
    fn c(_: &Scene, _: &Cx) -> El<Scene> {
        col().child(el().key("odd").size(425.4, 99.0))
    }
    let dir = TempDir::new();
    let mut update = options(&dir);
    update.update = true;
    update.pictures = false;
    script::run(&mut fractions(a), "snapshot t\n", &update).unwrap();
    let mut compare = options(&dir);
    compare.pictures = false;
    script::run(&mut fractions(b), "snapshot t\n", &compare).unwrap();
    let err = script::run(&mut fractions(c), "snapshot t\n", &compare).unwrap_err();
    assert!(
        err.message
            .contains("at /children/0/bounds/w: golden 425.32, now 425.4"),
        "{}",
        err.message
    );
}

#[test]
fn a_golden_tree_is_a_line_per_element() {
    fn nodes(tree: &serde_json::Value) -> usize {
        1 + tree["children"]
            .as_array()
            .map_or(0, |kids| kids.iter().map(nodes).sum())
    }
    let dir = TempDir::new();
    let mut update = options(&dir);
    update.update = true;
    update.pictures = false;
    let mut rt = scene(false);
    script::run(&mut rt, "press switch\nsnapshot t\n", &update).unwrap();
    let text = std::fs::read_to_string(dir.path().join("t.tree")).unwrap();
    assert_eq!(text.lines().count(), nodes(&rt.tree()), "{text}");
    assert!(text.starts_with("generic @0,0,"), "{text}");
    assert!(text.contains("\n  "), "children are indented: {text}");
    assert!(!text.contains("false"), "defaults are left out: {text}");
}

#[test]
fn an_old_json_golden_is_still_compared_and_an_update_replaces_it() {
    let dir = TempDir::new();
    let old = dir.path().join("t.json");
    let mut compare = options(&dir);
    compare.pictures = false;
    // The whole tree as JSON, as the golden used to be written.
    let source = format!("tree {}\n", old.display());
    script::run(&mut scene(false), &source, &compare).unwrap();
    script::run(&mut scene(false), "snapshot t\n", &compare).unwrap();
    let err = script::run(&mut scene(false), "press switch\nsnapshot t\n", &compare).unwrap_err();
    assert!(
        err.message.contains("t.json at /children/"),
        "{}",
        err.message
    );

    let mut update = options(&dir);
    update.update = true;
    update.pictures = false;
    script::run(&mut scene(false), "snapshot t\n", &update).unwrap();
    assert!(dir.path().join("t.tree").exists() && !old.exists());
    script::run(&mut scene(false), "snapshot t\n", &compare).unwrap();
}

#[test]
fn shot_and_tree_write_files() {
    let dir = TempDir::new();
    let png = dir.path().join("out").join("a.png");
    let json = dir.path().join("out").join("a.json");
    let source = format!("shot {}\ntree {}\n", png.display(), json.display());
    script::run(&mut scene(false), &source, &options(&dir)).unwrap();
    let tree: serde_json::Value = serde_json::from_slice(&std::fs::read(&json).unwrap()).unwrap();
    assert_eq!(tree["children"][0]["key"], "card");
    if pictures() {
        let bytes = std::fs::read(&png).unwrap();
        assert_eq!(&bytes[1..4], b"PNG");
    }
}

// ---- The examples as processes ----

fn example(name: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO"))
        .args([
            "run",
            "--quiet",
            "--locked",
            "-p",
            "weft-core",
            "--example",
            name,
            "--",
        ])
        .args(args)
        .env_remove("WEFT_UPDATE_SNAPSHOTS")
        .output()
        .expect("cargo runs")
}

fn passes(name: &str, args: &[&str]) {
    let out = example(name, args);
    assert!(
        out.status.success(),
        "{name} {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn hello_passes_its_scripts_and_matches_its_goldens() {
    passes("hello", &["--script", "scripts/hello.weft"]);
    passes("hello", &["--script", "scripts/hello-dark.weft"]);
}

#[test]
fn tokens_passes_its_script_and_matches_its_goldens() {
    passes("tokens", &["--script", "scripts/tokens.weft"]);
}

#[test]
fn a_failing_script_prints_file_line_and_exits_1() {
    let dir = TempDir::new();
    let file = dir.path().join("wrong.weft");
    std::fs::write(
        &file,
        "# a wrong expectation\nexpect switch checked = false\nexpect switch checked = true\n",
    )
    .unwrap();
    let path = file.display().to_string();
    let out = example("hello", &["--script", &path]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        stderr.trim(),
        format!("{path}:3: expected switch.checked = true, but it is false")
    );
    assert!(out.stdout.is_empty());
}

#[test]
fn an_unknown_command_in_a_script_exits_1_with_its_line() {
    let dir = TempDir::new();
    let file = dir.path().join("typo.weft");
    std::fs::write(&file, "press switch\npress-switch\n").unwrap();
    let path = file.display().to_string();
    let out = example("hello", &["--script", &path]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim(),
        format!("{path}:2: unknown command `press-switch`")
    );
}

#[test]
fn a_changed_example_fails_against_its_golden() {
    if !pictures() {
        return;
    }
    // The light scene against the dark golden: same tree, another picture.
    let dir = TempDir::new();
    let file = dir.path().join("hello-dark.weft");
    std::fs::write(&file, "snapshot hello-dark\n").unwrap();
    let goldens = dir.path().join("goldens");
    std::fs::create_dir_all(&goldens).unwrap();
    for ext in ["png", "tree"] {
        let name = format!("hello-dark.{ext}");
        std::fs::copy(
            Path::new("tests/snapshots").join(&name),
            goldens.join(&name),
        )
        .unwrap();
    }
    let goldens = goldens.display().to_string();
    let path = file.display().to_string();
    let out = example("hello", &["--snapshots", &goldens, "--script", &path]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.starts_with(&format!("{path}:1: snapshot `hello-dark`: ")),
        "{stderr}"
    );
}

/// A window with a button that copies, and a line that says what the view sees of the window.
fn window_scene() -> Runtime<()> {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col()
            .child(text(format!("{:?} reduced={}", cx.scheme(), cx.reduced_motion())).key("seen"))
            .child(
                el().key("copy")
                    .size(40.0, 20.0)
                    .on_press_with(|_, a| a.copy("Hello there")),
            )
    }
    Runtime::new((), view, (200.0, 100.0), 1.0, false)
}

#[test]
fn scheme_reduced_and_the_clipboard_are_in_the_language() {
    let dir = TempDir::new();
    let mut rt = window_scene();
    let source = "\
expect seen text = Light reduced=false
dark on
expect seen text = Dark reduced=false
scheme light
expect seen text = Light reduced=false
dark off
dark on
expect seen text = Light reduced=false
scheme system
expect seen text = Dark reduced=false
scheme dark
dark off
expect seen text = Dark reduced=false
reduced on
expect seen text = Dark reduced=true
reduced off
expect seen text = Dark reduced=false
press copy
expect-clipboard Hello there
expect-clipboard \" Hello there \"
";
    // The last line wants spaces the clipboard does not have, so it is the one that fails.
    let err = script::run(&mut rt, source, &options(&dir)).unwrap_err();
    assert_eq!(err.line, 20);
    assert_eq!(
        err.message,
        "expected the clipboard to hold \" Hello there \", but it holds \"Hello there\""
    );

    let ok = script::run(&mut window_scene(), "expect-clipboard\n", &options(&dir));
    assert_eq!(ok.unwrap_err().message, "`expect-clipboard` needs the text");

    let empty = script::run(&mut window_scene(), "expect-clipboard Hi\n", &options(&dir));
    assert_eq!(
        empty.unwrap_err().message,
        "expected the clipboard to hold \"Hi\", but it is empty"
    );
}

#[test]
fn the_new_commands_check_their_words() {
    let dir = TempDir::new();
    for (line, message) in [
        ("scheme", "`scheme` needs `light`, `dark` or `system`"),
        (
            "scheme sepia",
            "`scheme` wants `light`, `dark` or `system`, got `sepia`",
        ),
        ("scheme dark now", "`scheme` has more than it takes: `now`"),
        ("reduced", "`reduced` needs `on` or `off`"),
        (
            "reduced maybe",
            "`reduced` wants `on` or `off`, got `maybe`",
        ),
    ] {
        let err = script::run(&mut window_scene(), line, &options(&dir)).unwrap_err();
        assert_eq!(err.message, message, "{line}");
    }
}
