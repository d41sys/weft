//! Integration tests for `weft-cli` (`new`, `dev`, `snap`, `check`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use weft_cli::{Cmd, check_manifest_hygiene, parse_args, run, scaffold_project};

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

#[test]
fn manifest_hygiene_rejects_toml_patch_bypasses_and_ignores_comments_and_strings() {
    let tmp = temp_dir("hygiene-matrix");

    let forbidden_manifests = [
        "[package]\nname = \"p\"\n\n[patch.crates-io]\nfoo = { path = \"foo\" }\n",
        "[package]\nname = \"p\"\n\n[ patch . crates-io ]\nfoo = { path = \"foo\" }\n",
        "[package]\nname = \"p\"\n\n[patch.'crates-io']\nfoo = { path = \"foo\" }\n",
        "[package]\nname = \"p\"\n\n[patch.\"crates-io\"]\nfoo = { path = \"foo\" }\n",
        "[package]\nname = \"p\"\n\n[patch.\"crates\\u002dio\"]\nfoo = { path = \"foo\" }\n",
        "[package]\nname = \"p\"\n\n[patch.crates-io.serde]\npath = \"../serde\"\n",
        "[package]\nname = \"p\"\n\n[patch.\"https://github.com/rust-lang/crates.io-index\"]\nfoo = { path = \"foo\" }\n",
        "[package]\nname = \"p\"\n\n[patch.'https://github.com/rust-lang/crates.io-index'.serde]\npath = \"../serde\"\n",
        "[package]\nname = \"p\"\n\n[patch.\"sparse+https://index.crates.io/\"]\nfoo = { path = \"foo\" }\n",
        "[package]\nname = \"p\"\n\n[patch]\ncrates-io.foo = { path = \"foo\" }\n",
        "[package]\nname = \"p\"\n\n[patch]\n\"https://github.com/rust-lang/crates.io-index\" = { foo = { path = \"foo\" } }\n",
        "patch.crates-io.foo = { path = \"foo\" }\n\n[package]\nname = \"p\"\n",
        "patch = { crates-io = { foo = { path = \"foo\" } } }\n\n[package]\nname = \"p\"\n",
        "patch = { \"https://github.com/rust-lang/crates.io-index\" = { foo = { path = \"foo\" } } }\n\n[package]\nname = \"p\"\n",
    ];
    for (idx, body) in forbidden_manifests.iter().enumerate() {
        fs::write(tmp.join("Cargo.toml"), body).unwrap();
        assert!(
            check_manifest_hygiene(&tmp).is_err(),
            "expected hygiene error for case {idx}:\n{body}"
        );
    }

    let allowed_manifests = [
        "# [patch.crates-io]\n[package]\nname = \"ok\"\n",
        "[package]\nname = \"ok\" # [patch.crates-io]\n",
        "[package]\nname = \"ok\"\ndescription = \"Never use [patch.crates-io]\"\n",
        "[package]\nname = \"ok\"\ndescription = '[patch.crates-io]'\n",
        "[package]\nname = \"ok\"\ndescription = \"\"\"\n[patch.crates-io]\nfoo = { path = \"foo\" }\n\"\"\"\n",
        "[package]\nname = \"ok\"\ndescription = '''\n[patch.crates-io]\n'''\n",
        "[package]\nname = \"ok\"\n\n[patch.my-private-registry]\nfoo = { path = \"foo\" }\n",
        "[package.metadata.patch.crates-io]\nenabled = false\n",
    ];
    for (idx, body) in allowed_manifests.iter().enumerate() {
        fs::write(tmp.join("Cargo.toml"), body).unwrap();
        assert!(
            check_manifest_hygiene(&tmp).is_ok(),
            "unexpected hygiene error for allowed case {idx}:\n{body}"
        );
    }

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn parse_new_normalizes_trailing_separators_and_rejects_reserved_names() {
    assert_eq!(
        parse_args(["new", "demo/"]),
        Ok(Cmd::New {
            name: "demo".into(),
            dir: None,
            kit: false,
            md: false,
            weft_path: None,
        })
    );
    assert_eq!(
        parse_args(["new", "apps/demo///"]),
        Ok(Cmd::New {
            name: "demo".into(),
            dir: Some(PathBuf::from("apps")),
            kit: false,
            md: false,
            weft_path: None,
        })
    );
    assert_eq!(
        parse_args(["new", "--dir", "apps", "demo/"]),
        Ok(Cmd::New {
            name: "demo".into(),
            dir: Some(PathBuf::from("apps")),
            kit: false,
            md: false,
            weft_path: None,
        })
    );
    assert!(parse_args(["new", "/"]).is_err());

    for bad in [
        "_", "match", "type", "struct", "self", "Self", "super", "crate", "async", "await", "dyn",
        "try", "gen", "con", "CON", "prn", "aux", "nul", "Nul", "com1", "COM9", "lpt1", "Lpt9",
    ] {
        assert!(
            parse_args(["new", bad]).is_err(),
            "expected `{bad}` to be rejected"
        );
    }
    for good in ["my_match", "console", "com10", "match-app", "__private"] {
        assert!(
            parse_args(["new", good]).is_ok(),
            "expected `{good}` to be accepted"
        );
    }
}

#[test]
fn scaffold_escapes_weft_path_as_valid_toml_v1_basic_string() {
    let tmp = temp_dir("toml-escape");
    let tricky_path = PathBuf::from("C:\\weft\"dev\tpath\u{0008}\u{000C}\u{001B}");
    let created = scaffold_project(&tmp, "esc-app", true, false, Some(&tricky_path)).unwrap();
    let manifest = fs::read_to_string(created.join("Cargo.toml")).unwrap();
    assert!(manifest.contains(
        "weft = { path = \"C:\\\\weft\\\"dev\\tpath\\b\\f\\u001B\", features = [\"kit\"] }"
    ));
    assert!(!manifest.contains("\\u{"));
    assert!(check_manifest_hygiene(&created).is_ok());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn a_weft_path_given_from_here_is_found_from_the_new_crate() {
    let tmp = temp_dir("relative-path");
    let new = parse_args([
        "new",
        "app",
        "--dir",
        &tmp.to_string_lossy(),
        "--weft-path",
        "./src",
    ]);
    run(new.unwrap()).unwrap();
    let manifest = fs::read_to_string(tmp.join("app/Cargo.toml")).unwrap();
    let path = manifest.split("path = \"").nth(1).expect("a path");
    let path = path.split('"').next().unwrap().replace("\\\\", "\\");
    assert_eq!(
        PathBuf::from(path),
        std::env::current_dir().unwrap().join("src")
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn a_check_reads_every_member_of_a_workspace() {
    let tmp = temp_dir("members");
    let member = tmp.join("part");
    fs::create_dir_all(tmp.join("src")).unwrap();
    fs::create_dir_all(member.join("src")).unwrap();
    let package = |name: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")
    };
    let workspace = package("whole-app") + "\n[workspace]\nmembers = [\"part\"]\n";
    fs::write(tmp.join("Cargo.toml"), workspace).unwrap();
    fs::write(tmp.join("src/lib.rs"), "//! The whole.\n").unwrap();
    fs::write(member.join("Cargo.toml"), package("its-part")).unwrap();
    let check = |source: &str, fast: bool| {
        fs::write(member.join("src/lib.rs"), source).unwrap();
        run(Cmd::Check {
            root: Some(tmp.clone()),
            fast,
        })
    };
    let fails = "#[test]\nfn fails() {\n    assert_eq!(1, 2);\n}\n";
    assert!(check(fails, true).is_ok());
    assert!(check(fails, false).is_err());
    assert!(check("fn unused() {}\n", true).is_err());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn cli_parsing_rejects_conflicting_flags_swallowed_values_and_bad_sizes() {
    // Mutually exclusive --bin and --example.
    assert!(parse_args(["dev", "--bin", "a", "--example", "b"]).is_err());
    assert!(parse_args(["snap", "out.png", "--bin", "a", "--example", "b"]).is_err());

    // Missing value must not swallow the next flag.
    assert!(parse_args(["dev", "--bin", "--once"]).is_err());
    assert!(parse_args(["dev", "--theme", "--"]).is_err());
    assert!(parse_args(["new", "--dir", "--kit", "demo"]).is_err());
    assert!(parse_args(["snap", "out.png", "--size", "--dark"]).is_err());
    assert!(parse_args(["snap", "out.png", "-p", "--tree"]).is_err());
    assert!(parse_args(["check", "--root", "--fast"]).is_err());

    // Valid & invalid --size WxH formats.
    assert!(parse_args(["snap", "out.png", "--size", "1x1"]).is_ok());
    assert!(parse_args(["snap", "out.png", "--size", "1920x1080"]).is_ok());
    for bad_size in [
        "320",
        "320x",
        "x200",
        "0x200",
        "320x0",
        "320X200",
        "320x200x10",
        "+320x200",
        "abcx200",
        "320.5x200",
        "99999999999999999999x10",
    ] {
        assert!(
            parse_args(["snap", "out.png", "--size", bad_size]).is_err(),
            "expected `--size {bad_size}` to be rejected"
        );
    }
}
