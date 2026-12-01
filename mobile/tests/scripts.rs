//! The script of the app runs to its end against the built program, and so do its snapshots (the
//! pictures and trees in `tests/snapshots`): `WEFT_UPDATE_SNAPSHOTS=1 cargo test -p weft-mobile`
//! writes them again, and `WEFT_NO_GPU=1` skips the pictures.

use std::process::Command;

#[test]
fn the_tour_runs_to_its_end() {
    let out = Command::new(env!("CARGO_BIN_EXE_weft-mobile"))
        .args(["--script", "scripts/tour.weft"])
        .output()
        .expect("the app starts");
    assert!(
        out.status.success(),
        "tour.weft failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
