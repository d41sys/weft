//! Integration tests for `weft-cli` (`new`, `dev`, `snap`, `check`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use weft_cli::{Cmd, check_manifest_hygiene, parse_args, scaffold_project};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("weft-cli-test-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn parses_all_subcommands_and_flags() {
    assert_eq!(parse_args::<_, &str>([]), Ok(Cmd::Help));
    assert_eq!(parse_args(["--version"]), Ok(Cmd::Version));
    assert_eq!(
        parse_args(["new", "demo", "--kit", "--md"]),
        Ok(Cmd::New {
            name: "demo".into(),
            dir: None,
            kit: true,
            md: true,
            weft_path: None,
        })
    );
    assert_eq!(
        parse_args([
            "dev",
            "--example",
            "hello",
            "--theme",
            "look.theme",
            "--once",
            "--",
            "--dark"
        ]),
        Ok(Cmd::Dev {
            bin: None,
            example: Some("hello".into()),
            manifest_path: None,
            theme: Some(PathBuf::from("look.theme")),
            once: true,
            extra: vec!["--dark".into()],
        })
    );
    assert_eq!(
        parse_args([
            "snap",
            "out.png",
            "-p",
            "weft-hello",
            "--size",
            "320x200",
            "--dark",
            "--tree"
        ]),
        Ok(Cmd::Snap {
            out: PathBuf::from("out.png"),
            bin: None,
            example: None,
            package: Some("weft-hello".into()),
            size: Some("320x200".into()),
            dark: true,
            tree: true,
            release: false,
        })
    );
    assert_eq!(
        parse_args(["check", "--fast"]),
        Ok(Cmd::Check {
            root: None,
            fast: true,
        })
    );
    assert!(parse_args(["new", "1bad"]).is_err());
    assert!(parse_args(["unknown"]).is_err());
}

#[test]
fn new_scaffolds_minimal_project_and_hygiene_check_rejects_patches() {
    let tmp = temp_dir("scaffold");
    let created = scaffold_project(&tmp, "my-app", true, true, None).unwrap();
    let manifest = fs::read_to_string(created.join("Cargo.toml")).unwrap();
    let main_rs = fs::read_to_string(created.join("src/main.rs")).unwrap();
    assert!(manifest.contains("name = \"my-app\""));
    assert!(manifest.contains("features = [\"kit\", \"md\"]"));
    assert!(main_rs.contains("#![forbid(unsafe_code)]"));
    assert!(main_rs.contains("use weft::prelude::*;"));
    assert!(main_rs.lines().count() < 50);
    assert!(check_manifest_hygiene(&created).is_ok());

    fs::write(
        created.join("Cargo.toml"),
        format!("{manifest}\n[patch.crates-io]\nfoo = {{ path = \"foo\" }}\n"),
    )
    .unwrap();
    assert!(check_manifest_hygiene(&created).is_err());
    let _ = fs::remove_dir_all(&tmp);
}
