//! Every script of the gallery runs to its end against the built gallery, and so do its
//! snapshots: the pictures and trees in `tests/snapshots` are what the pages look like, in light
//! and in dark.
//!
//! The scripts are found, not listed: every `scripts/*.weft` runs. A directory of pages owns the scripts named after it,
//! `scripts/<dir>-<topic>.weft`, so adding one touches no other file. A script that fails says
//! which line of which script and why; all of them run before the test fails.
//!
//! `WEFT_UPDATE_SNAPSHOTS=1 cargo test -p weft-gallery --test scripts` writes the goldens again, and
//! `WEFT_NO_GPU=1` skips the pictures (the trees are still compared).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// The scripts of `scripts/`, by name.
fn scripts() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir("scripts")
        .expect("the scripts folder")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "weft"))
        .collect();
    found.sort();
    found
}

/// Runs `script` the way a person would, with the goldens next to it: what went wrong, if
/// anything did.
fn run(script: &PathBuf) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_weft-gallery"))
        .arg("--script")
        .arg(script)
        .output()
        .expect("the gallery starts");
    (!out.status.success()).then(|| {
        format!(
            "{} failed:\n{}",
            script.display(),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

#[test]
fn every_script_runs_to_its_end() {
    let queue = Mutex::new(scripts());
    assert!(
        !queue.lock().expect("the queue").is_empty(),
        "the gallery has scripts"
    );
    let failures = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let Some(script) = queue.lock().expect("the queue").pop() else {
                        break;
                    };
                    if let Some(failure) = run(&script) {
                        failures.lock().expect("the failures").push(failure);
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().expect("the failures");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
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
