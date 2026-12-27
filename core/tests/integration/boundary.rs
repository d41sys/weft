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

const NON_HOST_CRATES: &[&str] = &[
    "base",
    "anim",
    "edit",
    "gfx",
    "md",
    "kit",
    "core",
    "catalog",
    "gallery",
    "weft",
    "cli",
    "examples/hello",
    "mobile",
];

#[test]
fn no_crate_but_the_platform_and_the_text_engine_names_a_system_api() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let banned = [
        "objc2",
        "core_foundation",
        "core_text",
        "target_os",
        "windows_sys",
        "web_sys",
        "js_sys",
        "wasm_bindgen",
        "zbus",
        "jni",
        "ndk_context",
    ];
    let mut found = Vec::new();
    for krate in NON_HOST_CRATES {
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
fn non_host_manifests_have_no_system_host_dependencies() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let banned = [
        "objc2",
        "windows-sys",
        "web-sys",
        "js-sys",
        "wasm-bindgen",
        "jni",
        "ndk-context",
        "zbus",
    ];
    let mut found = Vec::new();
    for krate in NON_HOST_CRATES {
        let path = root.join(krate).join("Cargo.toml");
        let manifest = std::fs::read_to_string(&path).unwrap();
        for dep in banned {
            if manifest.contains(dep) {
                found.push(format!("{} depends on `{dep}`", path.display()));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn all_non_host_crates_forbid_unsafe_code() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // `mobile/src/lib.rs` expands `#[unsafe(no_mangle)]` via `weft_platform::mobile_main!`.
    let roots = [
        "base/src/lib.rs",
        "anim/src/lib.rs",
        "edit/src/lib.rs",
        "md/src/lib.rs",
        "kit/src/lib.rs",
        "core/src/lib.rs",
        "gfx/src/lib.rs",
        "catalog/src/lib.rs",
        "weft/src/lib.rs",
        "cli/src/lib.rs",
        "cli/src/main.rs",
        "gallery/src/main.rs",
        "examples/hello/src/main.rs",
    ];
    for rel in roots {
        let path = root.join(rel);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("#![forbid(unsafe_code)]"),
            "{} must declare #![forbid(unsafe_code)]",
            path.display()
        );
    }
}
