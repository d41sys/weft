//! Every script of the kit's gallery runs to its end against the built gallery, and so do its
//! snapshots: the pictures and trees in `tests/snapshots` are what the pages look like, in light
//! and in dark.
//!
//! A script is a way to use a page, so one that fails says which line of which script and why.
//! `WEFT_UPDATE_SNAPSHOTS=1 cargo test -p weft-kit --test scripts` writes the goldens again, and
//! `WEFT_NO_GPU=1` skips the pictures (the trees are still compared).

use std::process::Command;

/// Runs `scripts/<name>.weft` the way a person would, with the goldens next to it.
fn run(name: &str) {
    let script = format!("scripts/{name}.weft");
    let out = Command::new(env!("CARGO_BIN_EXE_kit-gallery"))
        .args(["--script", &script])
        .output()
        .expect("the gallery starts");
    assert!(
        out.status.success(),
        "{script} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

macro_rules! scripts {
    ($($name:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                run(stringify!($name));
            }
        )*

        const TESTED: &[&str] = &[$(stringify!($name)),*];
    };
}

scripts!(
    foundations,
    actions,
    blocks,
    controls,
    inputs,
    display,
    feedback,
    shell,
    studio,
    controls_ext,
    workspace,
    pro,
    patterns,
    systems,
    devtools,
    creative,
    ai_spatial,
    dataviz,
    enterprise,
    app_patterns,
    desktop_pro,
    templates,
    showcase_blocks,
    kinetic,
    shaders,
    tactile,
    agent_studio,
    telemetry_deck,
    tokens_suite,
    ai_ops,
    motion_kit,
    commerce_nav,
    chat,
    media,
    data,
    data_chat,
    studio_media,
    ops_alarms
);

#[test]
fn every_script_in_the_folder_is_run_by_a_test() {
    let mut names: Vec<String> = std::fs::read_dir("scripts")
        .expect("the scripts folder")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "weft"))
        .map(|p| {
            p.file_stem()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    let mut tested: Vec<&str> = TESTED.to_vec();
    tested.sort();
    assert_eq!(names, tested, "add a test for the script (or remove it)");
}
