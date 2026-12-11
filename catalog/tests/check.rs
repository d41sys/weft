//! The check a build runs on a folder of catalogs and the source that says their keys: what it
//! lets through and what it stops, with the file and the key.

use std::path::{Path, PathBuf};

use weft_catalog::{Check, Kind, Plural};

/// A folder of files for one test, empty at the start.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("catalog-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    for (path, text) in files {
        let at = dir.join(path);
        std::fs::create_dir_all(at.parent().expect("a parent")).expect("a folder");
        std::fs::write(at, text).expect("a file");
    }
    dir
}

fn check(dir: &Path) -> Check {
    Check::new(dir.join("locales"))
        .source(dir.join("src"))
        .without_engine_words()
}

fn kinds(c: &Check) -> Vec<(String, Option<String>, Kind)> {
    match c.run() {
        Ok(_) => Vec::new(),
        Err(r) => r
            .problems
            .into_iter()
            .map(|p| {
                let file = p.file.rsplit('/').next().unwrap_or("").to_string();
                (file, p.key, p.kind)
            })
            .collect(),
    }
}

const SRC: &str = r#"
fn view(cx: &Cx) {
    cx.text("greeting");
    cx.plural("files", 2.0, &[]);
}
"#;

#[test]
fn matching_catalogs_and_source_pass_and_are_given_back() {
    let dir = project(
        "ok",
        &[
            ("src/main.rs", SRC),
            (
                "locales/en.json",
                r#"{"greeting": "Hello, {name}", "files": {"one": "{count} file", "other": "{count} files"}}"#,
            ),
            (
                "locales/vi.json",
                r#"{"greeting": "Xin chào, {name}", "files": {"other": "{count} tệp"}}"#,
            ),
        ],
    );
    let checked = check(&dir).run().expect("nothing is wrong");
    let languages: Vec<&str> = checked
        .catalogs
        .iter()
        .map(|c| c.language.as_str())
        .collect();
    assert_eq!(languages, ["en", "vi"]);
}

#[test]
fn a_key_a_language_lacks_or_has_too_many_of_is_named_in_its_file() {
    let dir = project(
        "keys",
        &[
            ("src/main.rs", SRC),
            (
                "locales/en.json",
                r#"{"greeting": "Hi", "files": {"one": "a", "other": "b"}}"#,
            ),
            (
                "locales/fr.json",
                r#"{"greeting": "Salut", "extra": "x", "files": {"one": "a", "many": "m", "other": "b"}}"#,
            ),
        ],
    );
    let got = kinds(&check(&dir));
    assert!(got.contains(&("fr.json".into(), Some("extra".into()), Kind::ExtraKey)));
    assert!(!got.iter().any(|g| g.2 == Kind::MissingKey), "{got:?}");
    let dir = project(
        "keys2",
        &[
            ("src/main.rs", SRC),
            (
                "locales/en.json",
                r#"{"greeting": "Hi", "files": {"one": "a", "other": "b"}}"#,
            ),
            ("locales/fr.json", r#"{"greeting": "Salut"}"#),
        ],
    );
    assert_eq!(
        kinds(&check(&dir)),
        [("fr.json".into(), Some("files".into()), Kind::MissingKey)]
    );
}

#[test]
fn a_key_nothing_says_and_a_key_the_source_says_that_is_not_defined_are_found() {
    let dir = project(
        "source",
        &[
            (
                "src/main.rs",
                "fn v(cx: &Cx) {\n    cx.text(\"greeting\");\n    cx.text(\"farewell\");\n}\n",
            ),
            (
                "src/more/deep.rs",
                "// cx.text(\"in.a.comment\")\nfn w() { let _k = \"also.not.said\"; }\n",
            ),
            (
                "locales/en.json",
                r#"{"greeting": "Hi", "old.thing": "x", "day.1": "Mon"}"#,
            ),
        ],
    );
    let c = check(&dir);
    let got = kinds(&c);
    assert!(
        got.contains(&("en.json".into(), Some("old.thing".into()), Kind::UnusedKey)),
        "{got:?}"
    );
    let undefined = got
        .iter()
        .find(|g| g.1.as_deref() == Some("farewell"))
        .expect("the key the source says is found");
    let Kind::UndefinedKey { file, line } = &undefined.2 else {
        panic!("{undefined:?}")
    };
    assert!(file.ends_with("src/main.rs") && *line == 3, "{file}:{line}");
    // A key that is a literal in the source, not given to a call, still counts as said; one in a
    // comment is not a key the source says.
    assert!(!got.iter().any(|g| g.1.as_deref() == Some("in.a.comment")));
    // A prefix is kept for keys made up when they are said.
    let got = kinds(&c.clone().keep("day.").keep("old."));
    assert!(!got.iter().any(|g| g.2 == Kind::UnusedKey), "{got:?}");
}

#[test]
fn the_names_in_braces_must_be_the_same_in_every_language() {
    let dir = project(
        "names",
        &[
            (
                "src/main.rs",
                "fn v(cx: &Cx) { cx.format(\"hi\", &[]); cx.plural(\"n\", 1.0, &[]); }",
            ),
            (
                "locales/en.json",
                r#"{"hi": "{a} and {b}", "n": {"one": "{count} item", "other": "{count} items"}}"#,
            ),
            (
                "locales/de.json",
                r#"{"hi": "{a} und {c}", "n": {"one": "ein Ding", "other": "{count} Dinge"}}"#,
            ),
            (
                "locales/fr.json",
                r#"{"hi": "{a} et {b}", "n": {"one": "{many}", "other": "{count} choses"}}"#,
            ),
        ],
    );
    let got = kinds(&check(&dir));
    assert!(
        got.contains(&(
            "de.json".into(),
            Some("hi".into()),
            Kind::Placeholders {
                expected: vec!["a".into(), "b".into()],
                found: vec!["a".into(), "c".into()]
            }
        )),
        "{got:?}"
    );
    // The count may be left out of the form for one; a name that is not in English may not.
    assert!(
        !got.iter()
            .any(|g| g.0 == "de.json" && g.1.as_deref() == Some("n"))
    );
    assert!(
        got.iter().any(|g| g.0 == "fr.json"
            && g.1.as_deref() == Some("n")
            && matches!(g.2, Kind::Placeholders { .. })),
        "{got:?}"
    );
}

#[test]
fn a_language_needs_a_text_for_every_form_its_counts_take() {
    let dir = project(
        "forms",
        &[
            (
                "src/main.rs",
                "fn v(cx: &Cx) { cx.plural(\"n\", 1.0, &[]); }",
            ),
            (
                "locales/en.json",
                r#"{"n": {"one": "{count} file", "other": "{count} files"}}"#,
            ),
            (
                "locales/ru.json",
                r#"{"n": {"one": "{count} файл", "other": "{count} файла"}}"#,
            ),
            ("locales/vi.json", r#"{"n": "{count} tệp"}"#),
        ],
    );
    let got = kinds(&check(&dir));
    assert!(got.contains(&(
        "ru.json".into(),
        Some("n".into()),
        Kind::MissingForm(Plural::Few)
    )));
    assert!(got.contains(&(
        "ru.json".into(),
        Some("n".into()),
        Kind::MissingForm(Plural::Many)
    )));
    assert!(got.contains(&(
        "vi.json".into(),
        Some("n".into()),
        Kind::Shape {
            expected_forms: true
        }
    )));
}

#[test]
fn a_brace_that_is_not_a_name_and_a_file_that_is_not_json_are_found() {
    let dir = project(
        "braces",
        &[
            ("src/main.rs", "fn v(cx: &Cx) { cx.text(\"a\"); }"),
            ("locales/en.json", r#"{"a": "one {"}"#),
            ("locales/fr.json", "{not json"),
        ],
    );
    let got = kinds(&check(&dir));
    assert!(
        got.iter()
            .any(|g| g.0 == "en.json" && matches!(g.2, Kind::BadBraces(_))),
        "{got:?}"
    );
    assert!(
        got.iter()
            .any(|g| g.0 == "fr.json" && matches!(g.2, Kind::Invalid(_))),
        "{got:?}"
    );
}

#[test]
fn the_words_of_the_toolkit_are_asked_of_every_language_but_the_first_may_say_them_itself() {
    let dir = project(
        "engine",
        &[
            ("src/main.rs", "fn v(cx: &Cx) { cx.text(\"a\"); }"),
            ("locales/en.json", r#"{"a": "A", "edit.copy": "Copy it"}"#),
            ("locales/fr.json", r#"{"a": "A"}"#),
        ],
    );
    let c = Check::new(dir.join("locales")).source(dir.join("src"));
    let got = kinds(&c);
    // English says one of them itself, so French has to say that one; and the rest.
    assert!(got.contains(&("fr.json".into(), Some("edit.copy".into()), Kind::MissingKey)));
    assert!(got.contains(&(
        "fr.json".into(),
        Some("edit.paste".into()),
        Kind::MissingKey
    )));
    assert!(
        !got.iter().any(|g| g.0 == "en.json"),
        "the first language's own are not unused: {got:?}"
    );
}

#[test]
fn no_file_for_the_first_language_is_one_problem() {
    let dir = project("nobase", &[("locales/fr.json", "{}"), ("src/main.rs", "")]);
    let got = kinds(&check(&dir));
    assert!(matches!(got[0].2, Kind::NoBase(_)), "{got:?}");
    let ok = Check::new(dir.join("locales"))
        .base_language("fr")
        .without_engine_words();
    assert!(ok.run().is_ok());
}

#[test]
fn a_report_has_a_line_for_each_problem_with_the_file_and_the_key() {
    let dir = project(
        "report",
        &[
            ("src/main.rs", "fn v(cx: &Cx) { cx.text(\"a\"); }"),
            ("locales/en.json", r#"{"a": "A"}"#),
            ("locales/fr.json", r#"{}"#),
        ],
    );
    let report = check(&dir).run().unwrap_err().to_string();
    assert!(report.contains("fr.json: \"a\": is missing"), "{report}");
}

#[test]
fn base_overrides_of_engine_keys_are_validated_against_engine_schema() {
    let mut fr_map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(weft_catalog::ENGINE_ENGLISH).expect("engine english is a map");
    fr_map.insert("a".into(), serde_json::Value::String("A".into()));
    fr_map.insert(
        "menu.look_up".into(),
        serde_json::Value::String("Rechercher « {text} »".into()),
    );
    fr_map.insert(
        "edit.copy".into(),
        serde_json::Value::String("Copier".into()),
    );
    let fr_json = serde_json::to_string(&fr_map).expect("serialize fr");

    let dir = project(
        "engine-override",
        &[
            ("src/main.rs", "fn v(cx: &Cx) { cx.text(\"a\"); }"),
            (
                "locales/en.json",
                r#"{
                    "a": "A",
                    "menu.look_up": "Look Up {wrong}",
                    "edit.copy": {"other": "Copy"}
                }"#,
            ),
            ("locales/fr.json", &fr_json),
        ],
    );

    let got = kinds(&Check::new(dir.join("locales")).source(dir.join("src")));
    assert_eq!(
        got,
        vec![
            (
                "en.json".into(),
                Some("edit.copy".into()),
                Kind::Shape {
                    expected_forms: false
                }
            ),
            (
                "en.json".into(),
                Some("menu.look_up".into()),
                Kind::Placeholders {
                    expected: vec!["text".into()],
                    found: vec!["wrong".into()],
                }
            ),
        ],
        "broken engine overrides must be reported on en.json and valid fr.json must pass: {got:?}"
    );

    // Same validation holds even when `without_engine_words()` is enabled.
    let dir_no_engine = project(
        "engine-override-no-engine",
        &[
            ("src/main.rs", "fn v(cx: &Cx) { cx.text(\"a\"); }"),
            (
                "locales/en.json",
                r#"{
                    "a": "A",
                    "menu.look_up": "Look Up {wrong}",
                    "edit.copy": {"one": "Copy", "other": "Copies"}
                }"#,
            ),
            (
                "locales/fr.json",
                r#"{
                    "a": "A",
                    "menu.look_up": "Rechercher {text}",
                    "edit.copy": "Copier"
                }"#,
            ),
        ],
    );
    let got_no_engine = kinds(&check(&dir_no_engine));
    assert_eq!(got_no_engine, got);
}

#[test]
fn base_bad_braces_does_not_suppress_missing_plural_forms_in_other_languages() {
    let dir = project(
        "bad-braces-forms",
        &[
            (
                "src/main.rs",
                "fn v(cx: &Cx) { cx.plural(\"n\", 1.0, &[]); }",
            ),
            (
                "locales/en.json",
                r#"{"n": {"one": "{count", "other": "{count} files"}}"#,
            ),
            (
                "locales/ru.json",
                r#"{"n": {"one": "{count} файл", "other": "{count} файла"}}"#,
            ),
        ],
    );
    let got = kinds(&check(&dir));
    assert!(
        got.iter().any(|g| g.0 == "en.json"
            && g.1.as_deref() == Some("n")
            && matches!(g.2, Kind::BadBraces(_))),
        "{got:?}"
    );
    assert!(
        got.contains(&(
            "ru.json".into(),
            Some("n".into()),
            Kind::MissingForm(Plural::Few)
        )),
        "{got:?}"
    );
    assert!(
        got.contains(&(
            "ru.json".into(),
            Some("n".into()),
            Kind::MissingForm(Plural::Many)
        )),
        "{got:?}"
    );
    assert!(
        !got.iter()
            .any(|g| g.0 == "ru.json" && matches!(g.2, Kind::Placeholders { .. })),
        "{got:?}"
    );
}

#[test]
fn corrupt_base_catalog_reports_invalid_without_no_base() {
    let dir = project(
        "corrupt-base",
        &[
            ("src/main.rs", "fn v(cx: &Cx) { cx.text(\"a\"); }"),
            ("locales/en.json", "{not json"),
            ("locales/fr.json", "{}"),
        ],
    );
    let got = kinds(&check(&dir));
    assert!(
        got.iter()
            .any(|g| g.0 == "en.json" && g.1.is_none() && matches!(g.2, Kind::Invalid(_))),
        "{got:?}"
    );
    assert!(
        !got.iter().any(|g| matches!(g.2, Kind::NoBase(_))),
        "corrupt en.json must not emit contradictory NoBase: {got:?}"
    );
}

#[cfg(unix)]
#[test]
fn cyclic_symlink_in_source_tree_terminates_cleanly() {
    let dir = project(
        "symlink-loop",
        &[
            ("src/main.rs", "fn v(cx: &Cx) { cx.text(\"greeting\"); }"),
            ("locales/en.json", r#"{"greeting": "Hello"}"#),
        ],
    );
    std::os::unix::fs::symlink("..", dir.join("src/loop")).expect("create cyclic dir symlink");
    std::os::unix::fs::symlink("..", dir.join("src/loop.rs")).expect("create cyclic .rs symlink");

    let checked = check(&dir)
        .run()
        .expect("check should ignore cyclic symlinks and succeed");
    assert_eq!(checked.catalogs.len(), 1);
}
