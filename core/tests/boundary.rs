//! macOS code stays in the two crates that talk to the system: `weft-platform` and `weft-text`.
//! Everything else is portable Rust, so a host for another system has nothing to cut out of it.

use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_crate_but_the_platform_and_the_text_engine_names_a_system_api() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let banned = ["objc2", "core_foundation", "core_text", "target_os"];
    let mut found = Vec::new();
    for krate in [
        "base", "anim", "edit", "gfx", "md", "kit", "core", "gallery",
    ] {
        let mut files = Vec::new();
        sources(&root.join(krate).join("src"), &mut files);
        for file in files {
            // The one place `core` reaches the system: decoding HEIC through the platform's
            // decoder. Its body is `cfg(target_os = "macos")`, with a stub that says so
            // elsewhere; `heic_decoding_is_macos_only` below holds it to that.
            if file.ends_with("src/image/heic.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            for word in banned {
                if text.contains(word) {
                    found.push(format!("{} names `{word}`", file.display()));
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn heic_decoding_is_macos_only() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let heic = std::fs::read_to_string(root.join("src/image/heic.rs")).unwrap();
    let (before, from) = heic
        .split_once("#[cfg(target_os = \"macos\")]")
        .expect("a macOS fn");
    assert!(
        !before.contains("objc2"),
        "a system crate is used outside the macOS fn"
    );
    assert!(from.contains("objc2"));
    assert!(
        before.contains("#[cfg(not(target_os = \"macos\"))]"),
        "a stub elsewhere"
    );

    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let (common, macos) = manifest
        .split_once("[target.'cfg(target_os = \"macos\")'.dependencies]")
        .expect("a macOS dependency table");
    assert!(
        !common.contains("objc2"),
        "a system crate in the dependencies of every system"
    );
    assert!(macos.contains("objc2-image-io"));
}
