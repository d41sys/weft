//! System APIs and `unsafe` code stay in the two host crates (`weft-platform` and `weft-text`).
//! Every non-host crate is portable, `#![forbid(unsafe_code)]` Rust.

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
        "base", "anim", "edit", "gfx", "md", "kit", "core", "catalog", "gallery", "weft", "cli",
    ] {
        let mut files = Vec::new();
        sources(&root.join(krate).join("src"), &mut files);
        for file in files {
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
fn core_manifest_has_no_system_objc_dependencies() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(
        !manifest.contains("objc2"),
        "core/Cargo.toml must not depend directly on objc2 crates"
    );
}

#[test]
fn all_non_host_crates_forbid_unsafe_code() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for krate in [
        "base", "anim", "edit", "md", "kit", "core", "gfx", "catalog", "weft", "cli",
    ] {
        let lib = root.join(krate).join("src/lib.rs");
        let text = std::fs::read_to_string(&lib).unwrap();
        assert!(
            text.contains("#![forbid(unsafe_code)]"),
            "{} must declare #![forbid(unsafe_code)]",
            lib.display()
        );
    }
}
