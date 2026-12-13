//! Integration tests for headless replay harness upgrades: `--at` / `--strip` CLI args,
//! filmstrip composition bounds, `strip` script command, `script::run_with` custom commands,
//! and opt-in `WEFT_A11Y_WARN` / `WEFT_PERF_WARN` diagnostics.

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::Command;

use weft_core::script::strip::{
    MAX_STRIP_COLS, MAX_STRIP_FRAMES, MAX_STRIP_PIXELS, StripSpec, compose_strip,
};
use weft_core::script::{self, CustomCommands, Options};
use weft_core::{Args, Cx, El, Runtime, col, el, text, text_field};
use weft_gfx::{OutputSpace, RgbaImage};

fn parse(args: &[&str]) -> Result<Args, String> {
    Args::parse(args.iter().map(|s| (*s).to_string()))
}

fn solid(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
    RgbaImage {
        width,
        height,
        data: rgba.repeat((width as usize) * (height as usize)),
        space: OutputSpace::Srgb,
    }
}

#[test]
fn args_parse_at_and_strip_flags_and_reject_invalid_values() {
    let a = parse(&[
        "--at", "0.5", "--strip", "out.png", "--frames", "6", "--every", "0.25", "--cols", "3",
    ])
    .unwrap();
    assert_eq!(a.at, Some(0.5));
    assert_eq!(a.strip, Some(PathBuf::from("out.png")));
    assert_eq!(a.frames, Some(6));
    assert_eq!(a.every, Some(0.25));
    assert_eq!(a.cols, Some(3));
    assert!(a.headless(), "--strip implies headless mode");

    // Plain --strip alone is headless with defaults applied in launch_with.
    let minimal = parse(&["--strip", "strip.png"]).unwrap();
    assert!(minimal.headless());
    assert_eq!(minimal.frames, None);
    assert_eq!(minimal.every, None);
    assert_eq!(minimal.cols, None);

    // --at at boundaries is accepted.
    assert_eq!(parse(&["--at", "0", "--tree"]).unwrap().at, Some(0.0));
    assert_eq!(parse(&["--at", "3600", "--tree"]).unwrap().at, Some(3600.0));

    // --frames, --every, and --cols without --strip are rejected.
    assert!(parse(&["--frames", "4"]).is_err());
    assert!(parse(&["--every", "0.1"]).is_err());
    assert!(parse(&["--cols", "2"]).is_err());

    // Invalid ranges / NaN / infinity / missing values are rejected.
    for bad in [
        vec!["--at"],
        vec!["--at", "-0.1"],
        vec!["--at", "3600.1"],
        vec!["--at", "NaN"],
        vec!["--at", "inf"],
        vec!["--strip"],
        vec!["--strip", "a.png", "--frames"],
        vec!["--strip", "a.png", "--frames", "0"],
        vec!["--strip", "a.png", "--frames", "65"],
        vec!["--strip", "a.png", "--every"],
        vec!["--strip", "a.png", "--every", "0.0005"],
        vec!["--strip", "a.png", "--every", "60.1"],
        vec!["--strip", "a.png", "--every", "NaN"],
        vec!["--strip", "a.png", "--cols"],
        vec!["--strip", "a.png", "--cols", "0"],
        vec!["--strip", "a.png", "--cols", "17"],
    ] {
        assert!(parse(&bad).is_err(), "expected `{bad:?}` to fail");
    }
}

#[test]
fn compose_strip_handles_grid_dimensions_and_non_uniform_frames() {
    // 3 frames in 2 columns -> 2x2 grid with bottom-right cell transparent.
    let f0 = solid(2, 2, [255, 0, 0, 255]);
    let f1 = solid(3, 1, [0, 255, 0, 255]);
    let f2 = solid(1, 3, [0, 0, 255, 255]);
    let grid = compose_strip(&[f0, f1, f2], 2).unwrap();
    // Cell size is max(w)=3, max(h)=3; 2 cols x 2 rows -> 6x6.
    assert_eq!((grid.width, grid.height), (6, 6));
    let px = |x: u32, y: u32| -> [u8; 4] {
        let i = ((y * grid.width + x) * 4) as usize;
        [
            grid.data[i],
            grid.data[i + 1],
            grid.data[i + 2],
            grid.data[i + 3],
        ]
    };
    // Frame 0 occupies (0..2, 0..2), padded to (3, 3) with transparency.
    assert_eq!(px(0, 0), [255, 0, 0, 255]);
    assert_eq!(px(1, 1), [255, 0, 0, 255]);
    assert_eq!(px(2, 0), [0, 0, 0, 0]);
    assert_eq!(px(0, 2), [0, 0, 0, 0]);
    // Frame 1 occupies (3..6, 0..1).
    assert_eq!(px(3, 0), [0, 255, 0, 255]);
    assert_eq!(px(5, 0), [0, 255, 0, 255]);
    assert_eq!(px(3, 1), [0, 0, 0, 0]);
    // Frame 2 occupies (0..1, 3..6).
    assert_eq!(px(0, 3), [0, 0, 255, 255]);
    assert_eq!(px(0, 5), [0, 0, 255, 255]);
    assert_eq!(px(1, 3), [0, 0, 0, 0]);
    // Empty 4th cell (3..6, 3..6) is transparent.
    assert_eq!(px(3, 3), [0, 0, 0, 0]);
    assert_eq!(px(5, 5), [0, 0, 0, 0]);

    // Clamps columns to frames.len(): 2 frames with cols=4 -> 2x1, not 4x1.
    let two = compose_strip(
        &[solid(4, 3, [1, 2, 3, 255]), solid(4, 3, [4, 5, 6, 255])],
        4,
    )
    .unwrap();
    assert_eq!((two.width, two.height), (8, 3));

    // Preserves OutputSpace.
    let mut p3 = solid(2, 2, [9, 9, 9, 255]);
    p3.space = OutputSpace::DisplayP3;
    let out = compose_strip(&[p3], 1).unwrap();
    assert_eq!(out.space, OutputSpace::DisplayP3);
}

#[test]
fn compose_strip_rejects_overflow_and_malformed_inputs() {
    assert!(compose_strip(&[], 1).is_err());
    assert!(compose_strip(&[solid(2, 2, [0, 0, 0, 255])], 0).is_err());
    assert!(compose_strip(&[solid(2, 2, [0, 0, 0, 255])], MAX_STRIP_COLS + 1).is_err());

    let too_many: Vec<RgbaImage> = (0..=MAX_STRIP_FRAMES)
        .map(|_| solid(1, 1, [0, 0, 0, 255]))
        .collect();
    assert!(compose_strip(&too_many, 4).is_err());

    // Zero-dimension frame rejected.
    assert!(
        compose_strip(
            &[RgbaImage {
                width: 0,
                height: 2,
                data: Vec::new(),
                space: OutputSpace::Srgb,
            }],
            1
        )
        .is_err()
    );

    // Truncated buffer rejected without panicking.
    assert!(
        compose_strip(
            &[RgbaImage {
                width: 4,
                height: 4,
                data: vec![0; 8],
                space: OutputSpace::Srgb,
            }],
            1
        )
        .is_err()
    );

    // Pixel budget overflow: 2x2 grid of 4001x4001 = 64_032_004 > MAX_STRIP_PIXELS (64_000_000).
    // Note: construct 1 frame with width=4001, height=1 and 1 frame with width=1, height=4001
    // plus 2 tiny 1x1 frames -> total input memory is only ~32 KB, while composed grid
    // (8002 x 8002 = 64_032_004 px) exceeds MAX_STRIP_PIXELS and is rejected BEFORE allocation!
    let wide = solid(4001, 1, [1, 1, 1, 255]);
    let tall = solid(1, 4001, [2, 2, 2, 255]);
    let dot = solid(1, 1, [3, 3, 3, 255]);
    let err = compose_strip(&[wide, tall, dot.clone(), dot], 2).unwrap_err();
    assert!(
        err.contains(&MAX_STRIP_PIXELS.to_string()),
        "expected pixel budget error mentioning {MAX_STRIP_PIXELS}, got: {err}"
    );
}

#[derive(Default)]
struct Counter {
    ticks: u32,
    label: String,
}

fn counter_view(s: &Counter, cx: &Cx) -> El<Counter> {
    let phase = cx.phase(0.1);
    col()
        .key("root")
        .size(160.0, 90.0)
        .pad(8.0)
        .child(text(format!("{}|{}|{}", s.ticks, s.label, phase)).key("status"))
}

#[test]
fn script_strip_command_handles_pictures_off_and_on_and_rejects_bad_syntax() {
    // Options remains Clone + Debug.
    fn assert_options_traits<T: Clone + std::fmt::Debug>() {}
    assert_options_traits::<Options>();

    let mut rt = Runtime::new(Counter::default(), counter_view, (160.0, 90.0), 1.0, false);
    let out_skipped =
        std::env::temp_dir().join(format!("weft-strip-skipped-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&out_skipped);

    let mut opts = Options::new("strip-off.weft", std::env::temp_dir());
    opts.pictures = false;
    let script_off = format!(
        "strip {} 4 100 2\nexpect status text contains |3\n",
        out_skipped.display()
    );
    let report = script::run(&mut rt, &script_off, &opts).unwrap();
    assert_eq!(report.commands, 2);
    assert_eq!(report.pictures_skipped, 1);
    assert!(
        !out_skipped.exists(),
        "pictures=false must not write output PNG"
    );

    // Invalid strip commands fail at parse time.
    for bad in [
        "strip out.png 0 100 2",
        "strip out.png 65 100 2",
        "strip out.png 4 0 2",
        "strip out.png 4 100 0",
        "strip out.png 4 100 17",
        "strip out.png 4 100",
        "strip out.png 4 100 2 extra",
    ] {
        assert!(
            script::run(&mut rt, bad, &opts).is_err(),
            "expected `{bad}` to fail parsing"
        );
    }

    // With GPU enabled, verify strip writes a valid PNG of expected dimensions.
    if weft_base::dev::var_os("WEFT_NO_GPU").is_none() {
        let mut rt_gpu = Runtime::new(Counter::default(), counter_view, (160.0, 90.0), 1.0, false);
        if rt_gpu.snapshot().is_ok() {
            let out_png =
                std::env::temp_dir().join(format!("weft-strip-gpu-{}.png", std::process::id()));
            let _ = std::fs::remove_file(&out_png);
            let opts_gpu = Options::new("strip-on.weft", std::env::temp_dir());
            let src = format!("strip {} 4 100 2\n", out_png.display());
            let rep = script::run(&mut rt_gpu, &src, &opts_gpu).unwrap();
            assert_eq!(rep.commands, 1);
            assert_eq!(rep.pictures_skipped, 0);
            let bytes = std::fs::read(&out_png).unwrap();
            assert!(bytes.starts_with(b"\x89PNG"));
            let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
            let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
            // 160x90 at scale 1.0, 4 frames in 2 columns -> 320x180.
            assert_eq!((w, h), (320, 180));
            let _ = std::fs::remove_file(&out_png);
        }
    }
}

#[test]
fn script_run_with_supports_custom_commands_and_rejects_typos_at_parse_time() {
    let mut rt = Runtime::new(Counter::default(), counter_view, (160.0, 90.0), 1.0, false);
    let mut opts = Options::new("custom.weft", std::env::temp_dir());
    opts.pictures = false;

    let mut custom = CustomCommands::new();
    custom
        .register("bump", |rt: &mut Runtime<Counter>, args: &[&str]| {
            let by: u32 = args
                .first()
                .ok_or_else(|| "`bump` needs a number".to_string())?
                .parse()
                .map_err(|_| "not a number".to_string())?;
            rt.update(|s, _| s.ticks += by);
            Ok(())
        })
        .register("tag", |rt: &mut Runtime<Counter>, args: &[&str]| {
            rt.update(|s, _| s.label = args.join(" "));
            Ok(())
        });

    assert_eq!(custom.len(), 2);
    assert!(!custom.is_empty());
    assert!(custom.contains("bump"));
    assert!(!custom.contains("unknown"));

    let src = "\
bump 5
tag \"hello world\" ok
expect status text = \"5|hello world ok|0\"
";
    let report = script::run_with(&mut rt, src, &opts, &mut custom).unwrap();
    assert_eq!(report.commands, 3);
    assert_eq!(rt.state().ticks, 5);
    assert_eq!(rt.state().label, "hello world ok");

    // A typo on line 2 MUST fail at parse time before line 1 runs!
    let bad_src = "\
bump 10
not-a-real-verb 1 2
";
    let err = script::run_with(&mut rt, bad_src, &opts, &mut custom).unwrap_err();
    assert_eq!(err.line, 2);
    assert!(err.message.contains("not-a-real-verb"));
    assert_eq!(
        rt.state().ticks,
        5,
        "parse-time error must prevent line 1 from running"
    );

    // A runtime error from a custom command reports the exact line number.
    let runtime_err = script::run_with(&mut rt, "bump nope\n", &opts, &mut custom).unwrap_err();
    assert_eq!(runtime_err.line, 1);
    assert_eq!(runtime_err.message, "not a number");
}

#[derive(Default)]
struct DiagState {
    unnamed: String,
    named: String,
}

fn diag_view(s: &DiagState, _: &Cx) -> El<DiagState> {
    col()
        .size(320.0, 200.0)
        .child(text_field(&s.unnamed).key("unnamed-field"))
        .child(text_field(&s.named).key("named-field").label("Search"))
        .child(
            col()
                .key("collapsed-scroll")
                .w(200.0)
                .h(0.0)
                .scroll_y()
                .child(el().size(200.0, 400.0)),
        )
}

/// Helper test invoked as a subprocess by `opt_in_diagnostics_are_gated_and_deduplicated` so
/// environment variables are tested cleanly without in-process `unsafe` mutation.
#[test]
#[ignore]
fn diag_child_emits_deduped_warnings() {
    let mut rt = Runtime::new(DiagState::default(), diag_view, (320.0, 200.0), 1.0, false);
    rt.set_a11y_active(true);
    for _ in 0..5 {
        let _ = rt.a11y_tree_update();
        rt.advance(0.016);
        rt.frame();
    }
}

#[test]
fn opt_in_diagnostics_are_gated_and_deduplicated() {
    let exe = std::env::current_exe().expect("current test binary");

    // 1. Default OFF: no warnings emitted on stderr.
    let off = Command::new(&exe)
        .args([
            "--exact",
            "diag_child_emits_deduped_warnings",
            "--ignored",
            "--nocapture",
        ])
        .env_remove("WEFT_A11Y_WARN")
        .env_remove("WEFT_PERF_WARN")
        .output()
        .expect("spawn child test");
    assert!(off.status.success(), "child test failed: {off:?}");
    let off_err = String::from_utf8_lossy(&off.stderr);
    assert!(
        !off_err.contains("weft[a11y]:") && !off_err.contains("weft[perf]:"),
        "expected silent stderr when opt-in vars are unset, got:\n{off_err}"
    );

    // 2. Opt-in ON: deduplicated to once per key in debug/dev-env builds, silent in release.
    let on = Command::new(&exe)
        .args([
            "--exact",
            "diag_child_emits_deduped_warnings",
            "--ignored",
            "--nocapture",
        ])
        .env("WEFT_A11Y_WARN", "1")
        .env("WEFT_PERF_WARN", "1")
        .output()
        .expect("spawn child test");
    assert!(on.status.success(), "child test failed: {on:?}");
    let on_err = String::from_utf8_lossy(&on.stderr);

    if weft_base::dev::ENABLED {
        assert_eq!(
            on_err
                .matches("weft[a11y]: focusable text input `unnamed-field`")
                .count(),
            1,
            "expected exactly 1 deduplicated a11y warning, got:\n{on_err}"
        );
        assert!(
            !on_err.contains("`named-field`"),
            "named text input must not trigger a11y warning, got:\n{on_err}"
        );
        assert_eq!(
            on_err
                .matches("weft[perf]: scrollable container `collapsed-scroll`")
                .count(),
            1,
            "expected exactly 1 deduplicated perf warning, got:\n{on_err}"
        );
    } else {
        assert!(
            !on_err.contains("weft[a11y]:") && !on_err.contains("weft[perf]:"),
            "release build must ignore dev diagnostic env vars, got:\n{on_err}"
        );
    }
}

#[test]
fn strip_spec_default_is_valid() {
    let spec = StripSpec::default();
    assert!(spec.validate().is_ok());
    assert_eq!(spec.frames, 4);
    assert_eq!(spec.cols, 4);
}
