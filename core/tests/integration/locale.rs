//! The languages a window is in: the catalog it says its words from, and how it writes numbers,
//! dates and lists, follow the languages the system prefers, and the app's choice over them.

use weft_core::locale::Catalogs;
use weft_core::{Cx, Date, El, Formats, ListKind, Runtime, Strings, col, text};

struct App {
    files: f64,
}

fn view(app: &App, cx: &Cx) -> El<App> {
    col()
        .child(text(cx.text("greeting")).key("greeting"))
        .child(text(cx.text("only.english")).key("only"))
        .child(text(cx.plural("files", app.files, &[])).key("files"))
        .child(text(cx.number(1234.5, 1)).key("number"))
        .child(text(cx.percent(0.256, 0)).key("percent"))
        .child(text(cx.date_long(Date::new(2026, 3, 9))).key("date"))
        .child(text(cx.list(&["a", "b", "c"], ListKind::And)).key("list"))
        .child(text(cx.language()).key("language"))
}

fn catalogs() -> Catalogs {
    Catalogs::parse(
        &[
            (
                "en",
                r#"{"greeting": "Hello", "only.english": "Only in English",
                    "files": {"one": "{count} file", "other": "{count} files"}}"#,
            ),
            (
                "vi",
                r#"{"greeting": "Xin chào", "files": {"other": "{count} tệp"}}"#,
            ),
            (
                "ar",
                r#"{"greeting": "مرحبا",
                    "files": {"zero": "لا ملفات", "one": "ملف", "two": "ملفان",
                              "few": "{count} ملفات", "many": "{count} ملفًا", "other": "{count} ملف"}}"#,
            ),
        ],
        "en",
    )
    .unwrap()
}

fn rt() -> Runtime<App> {
    let mut rt = Runtime::new(App { files: 3.0 }, view, (400.0, 300.0), 1.0, false);
    rt.set_catalogs(catalogs());
    rt.frame();
    rt
}

fn say(rt: &mut Runtime<App>, key: &str) -> String {
    fn find(n: &serde_json::Value, key: &str) -> Option<String> {
        if n["key"] == key {
            return n["text"].as_str().map(str::to_string);
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    find(&rt.tree(), key).unwrap_or_else(|| panic!("no {key}"))
}

fn tags(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_window_that_was_told_no_language_says_the_first_languages_words_and_writes_plain_digits() {
    let mut rt = rt();
    assert_eq!(say(&mut rt, "greeting"), "Hello");
    assert_eq!(say(&mut rt, "files"), "3 files");
    assert_eq!(say(&mut rt, "number"), "1234.5");
    assert_eq!(say(&mut rt, "date"), "2026-03-09");
    assert_eq!(say(&mut rt, "list"), "a, b, and c");
    assert_eq!(say(&mut rt, "language"), "en");
}

#[test]
fn the_system_languages_pick_the_catalog_and_the_way_numbers_are_written() {
    let mut rt = rt();
    rt.set_system_locales(tags(&["vi-VN", "en"]));
    assert_eq!(say(&mut rt, "greeting"), "Xin chào");
    assert_eq!(say(&mut rt, "files"), "3 tệp");
    assert_eq!(say(&mut rt, "number"), "1.234,5");
    assert_eq!(say(&mut rt, "percent"), "26%");
    assert_eq!(say(&mut rt, "date"), "9 tháng 3, 2026");
    assert_eq!(say(&mut rt, "list"), "a, b và c");
    assert_eq!(say(&mut rt, "language"), "vi");
    // A key the language lacks is the first language's.
    assert_eq!(say(&mut rt, "only"), "Only in English");
}

#[test]
fn a_change_of_the_system_languages_runs_the_view_again() {
    let mut rt = rt();
    rt.set_system_locales(tags(&["ar-EG"]));
    assert_eq!(say(&mut rt, "greeting"), "مرحبا");
    // Arabic has a form for each count, and writes its digits and separators.
    assert_eq!(say(&mut rt, "files"), "٣ ملفات");
    assert_eq!(say(&mut rt, "number"), "١٬٢٣٤٫٥");
    rt.update(|s, _| s.files = 2.0);
    assert_eq!(say(&mut rt, "files"), "ملفان");
    rt.update(|s, _| s.files = 11.0);
    assert_eq!(say(&mut rt, "files"), "١١ ملفًا");
    rt.set_system_locales(tags(&["en-GB"]));
    assert_eq!(say(&mut rt, "greeting"), "Hello");
    assert_eq!(say(&mut rt, "date"), "9 March 2026");
    assert_eq!(say(&mut rt, "list"), "a, b and c");
    rt.set_system_locales(Vec::new());
    assert_eq!(say(&mut rt, "date"), "2026-03-09");
}

#[test]
fn a_language_the_app_has_no_catalog_for_still_sets_how_numbers_are_written() {
    let mut rt = rt();
    rt.set_system_locales(tags(&["de-DE", "en"]));
    assert_eq!(say(&mut rt, "greeting"), "Hello");
    assert_eq!(say(&mut rt, "number"), "1.234,5");
    assert_eq!(say(&mut rt, "date"), "9. März 2026");
}

#[test]
fn the_apps_choice_is_over_the_systems_until_it_is_taken_back() {
    let mut rt = rt();
    rt.set_system_locales(tags(&["vi"]));
    rt.set_locale_override(Some(tags(&["ar"])));
    assert_eq!(say(&mut rt, "greeting"), "مرحبا");
    // The system changing under the choice changes nothing.
    rt.set_system_locales(tags(&["en"]));
    assert_eq!(say(&mut rt, "greeting"), "مرحبا");
    assert_eq!(rt.locales(), ["ar"]);
    rt.set_locale_override(None);
    assert_eq!(say(&mut rt, "greeting"), "Hello");
    assert_eq!(rt.locales(), ["en"]);
}

#[test]
fn words_and_formats_the_app_set_by_hand_are_not_taken_over_by_a_change_of_language() {
    let mut rt = rt();
    rt.set_strings(
        Strings::new()
            .with("greeting", "Mine")
            .with("only.english", "x"),
    );
    rt.set_formats(Formats::new().with_number(|v, _| format!("<{v}>")));
    rt.set_system_locales(tags(&["vi"]));
    assert_eq!(say(&mut rt, "greeting"), "Mine");
    assert_eq!(say(&mut rt, "number"), "<1234.5>");
    // Catalogs given again are the app's wish for them.
    rt.set_catalogs(catalogs());
    assert_eq!(say(&mut rt, "greeting"), "Xin chào");
    assert_eq!(say(&mut rt, "number"), "<1234.5>");
}

#[test]
fn the_language_of_the_scene_is_set_by_the_host_through_the_scene_trait() {
    use weft_platform::Scene;
    let mut rt = rt();
    Scene::set_locales(&mut rt, &tags(&["vi-VN"]));
    assert_eq!(say(&mut rt, "greeting"), "Xin chào");
}
