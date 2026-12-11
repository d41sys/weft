//! Every script of the gallery runs to its end against the built gallery, and so do its
//! snapshots: the pictures and trees in `tests/snapshots` are what the pages look like.
//!
//! A script is a way to use a page, so one that fails says which line of which script and
//! why. `WEFT_UPDATE_SNAPSHOTS=1 cargo test -p weft-gallery` writes the goldens again, and
//! `WEFT_NO_GPU=1` skips the pictures (the trees are still compared).

use std::path::Path;
use std::process::Command;

/// Runs `scripts/<name>.weft` the way a person would, with the goldens next to it.
fn run(name: &str) {
    let script = format!("scripts/{name}.weft");
    let out = Command::new(env!("CARGO_BIN_EXE_weft-gallery"))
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
    layout,
    text,
    surfaces,
    buttons,
    motion,
    scrolling,
    long_list,
    tokens,
    sidebar,
    icons,
    rich,
    markdown,
    markdown_tail,
    streaming,
    selection,
    fields,
    spelling,
    overlays,
    files,
    shortcuts,
    system,
    menus,
    a11y,
    media,
    rtl,
    settings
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

#[test]
fn a_picture_of_the_first_page_in_each_appearance() {
    if std::env::var_os("WEFT_NO_GPU").is_some() {
        return;
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    for (name, extra) in [("light", None), ("dark", Some("--dark"))] {
        let file = dir.join(format!("gallery-{name}.png"));
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_weft-gallery"));
        cmd.args(["--snap", &file.display().to_string(), "--size", "1100x760"]);
        cmd.args(extra);
        let out = cmd.output().expect("the gallery starts");
        assert!(
            out.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let bytes = std::fs::read(&file).expect("the picture is written");
        assert_eq!(&bytes[1..4], b"PNG", "{name} is a PNG");
    }
}
