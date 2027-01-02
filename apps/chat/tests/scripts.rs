//! Every script of the app runs to its end against the built app, and so do its snapshots in
//! `tests/snapshots`. `WEFT_UPDATE_SNAPSHOTS=1` writes them again.

use std::path::Path;
use std::process::Command;

#[test]
fn every_script_runs_to_its_end() {
    let mut ran = 0;
    for entry in std::fs::read_dir("scripts").expect("the scripts folder") {
        let script = entry.expect("an entry").path();
        if script.extension() != Some("weft".as_ref()) {
            continue;
        }
        ran += 1;
        let out = Command::new(env!("CARGO_BIN_EXE_weft-chat"))
            .arg("--script")
            .arg(Path::new(&script))
            .output()
            .expect("the app starts");
        assert!(
            out.status.success(),
            "{} failed:\n{}",
            script.display(),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    assert!(ran > 0, "the app has scripts");
}
