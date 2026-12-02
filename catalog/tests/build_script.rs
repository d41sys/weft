//! The check as an app's `build.rs` runs it: a catalog that does not match stops the build with
//! the file and the key, and one that does is built in.

use std::path::{Path, PathBuf};
use std::process::Command;

fn write(root: &Path, path: &str, text: &str) {
    let at = root.join(path);
    std::fs::create_dir_all(at.parent().expect("a parent")).expect("a folder");
    std::fs::write(at, text).expect("a file");
}

fn build(root: &Path) -> std::process::Output {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["build", "--offline", "--quiet"])
        .current_dir(root)
        // One target folder for the test, so the build of the check is made once.
        .env(
            "CARGO_TARGET_DIR",
            Path::new(env!("CARGO_TARGET_TMPDIR")).join("catalog-app-target"),
        )
        .output()
        .expect("cargo starts")
}

fn app() -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("catalog-app");
    let _ = std::fs::remove_dir_all(&root);
    write(
        &root,
        "Cargo.toml",
        &format!(
            "[package]\nname = \"catalog-app\"\nversion = \"0.1.0\"\nedition = \"2024\"\nbuild = \"build.rs\"\n\n\
             [workspace]\n\n[build-dependencies]\nweft-catalog = {{ path = {:?} }}\n",
            env!("CARGO_MANIFEST_DIR")
        ),
    );
    write(
        &root,
        "build.rs",
        "fn main() { weft_catalog::build::check_with(\"locales\", &[\"src\"], |c| c.without_engine_words()); }\n",
    );
    write(
        &root,
        "src/main.rs",
        "struct Cx;\nimpl Cx { fn text(&self, _: &str) {} }\n\
         include!(concat!(env!(\"OUT_DIR\"), \"/weft_catalogs.rs\"));\n\
         fn main() { Cx.text(\"greeting\"); println!(\"{}\", CATALOGS.len()); }\n",
    );
    write(&root, "locales/en.json", r#"{"greeting": "Hello, {name}"}"#);
    root
}

#[test]
fn a_catalog_that_does_not_match_stops_the_build_and_one_that_does_is_built_in() {
    let root = app();
    write(
        &root,
        "locales/fr.json",
        r#"{"greeting": "Bonjour, {nom}"}"#,
    );
    let out = build(&root);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{err}");
    assert!(
        err.contains(
            "locales/fr.json: \"greeting\": has the names {nom} where the first language has {name}"
        ),
        "{err}"
    );

    write(
        &root,
        "locales/fr.json",
        r#"{"greeting": "Bonjour, {name}"}"#,
    );
    let out = build(&root);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(
        Path::new(env!("CARGO_TARGET_TMPDIR")).join("catalog-app-target/debug/catalog-app"),
    )
    .output()
    .expect("the app runs");
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "2");

    // A key the source never says is an error too.
    write(
        &root,
        "locales/en.json",
        r#"{"greeting": "Hello, {name}", "old": "x"}"#,
    );
    write(
        &root,
        "locales/fr.json",
        r#"{"greeting": "Bonjour, {name}", "old": "y"}"#,
    );
    let out = build(&root);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(
        err.contains("locales/en.json: \"old\": is never said by the source"),
        "{err}"
    );
}
