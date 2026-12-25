//! The menus the runtime opens by itself on a secondary click, by what is under it: a link, a
//! picture, selected text, and a misspelled word in a text field (the suggestions come first). Each
//! is the app's to replace with `on_context_menu`.

use std::ops::Range;
use std::sync::Arc;

use serde_json::Value;
use weft_core::{
    Color, Cx, El, KeyEvent, Mods, PanelOptions, Picture, Point, RgbaImage, Runtime, Speller, col,
    image, rich, row, span, text, text_area,
};
use weft_gfx::encode_png;

#[derive(Default)]
struct App {
    /// The addresses the paragraph's `on_link` heard.
    followed: Vec<String>,
    heard: Vec<&'static str>,
    notes: String,
}

fn red() -> Vec<u8> {
    encode_png(&RgbaImage {
        width: 4,
        height: 4,
        data: [255u8, 0, 0, 255].repeat(16),
        space: Default::default(),
    })
}

fn view(s: &App, _: &Cx) -> El<App> {
    col()
        .size(500.0, 400.0)
        .fill(Color::WHITE)
        .pad(10.0)
        .gap(14.0)
        .child(
            rich([
                span("docs").link("https://example.org/docs"),
                span(" and more words"),
            ])
            .key("link")
            .on_link(|s: &mut App, _, url| s.followed.push(url.to_string())),
        )
        .child(
            rich([
                span("quiet").link("https://example.org/quiet"),
                span(" with no handler"),
            ])
            .key("quiet"),
        )
        .child(
            row()
                .gap(10.0)
                .child(
                    image::<App>(&Picture::from_bytes(red()))
                        .key("pic")
                        .size(60.0, 40.0),
                )
                .child(
                    image::<App>(&Picture::from_bytes(red()))
                        .key("own-pic")
                        .size(60.0, 40.0)
                        .on_context_menu(|s: &mut App, _| s.heard.push("own-pic")),
                ),
        )
        .child(text("select these words please").key("sel").selectable())
        .child(text("not selected").key("plain").selectable())
        .child(
            col()
                .on_context_menu(|s: &mut App, _| s.heard.push("own-link"))
                .child(
                    rich([span("mine").link("https://example.org/mine")])
                        .key("own-link")
                        .on_link(|s: &mut App, _, url| s.followed.push(url.to_string())),
                ),
        )
        .child(
            text_area("notes")
                .w(300.0)
                .pad(8.0)
                .value(&s.notes)
                .on_change(|s: &mut App, _, v| s.notes = v.to_string()),
        )
}

/// A checker that finds `teh` wrong and has three ideas for it, best first.
struct Teh;

impl Speller for Teh {
    fn check(&self, text: &str, _: &str) -> Vec<Range<usize>> {
        text.match_indices("teh")
            .map(|(i, w)| i..i + w.len())
            .collect()
    }

    fn suggest(&self, word: &str, _: &str) -> Vec<String> {
        if word == "teh" {
            vec!["the".into(), "tech".into(), "ten".into()]
        } else {
            Vec::new()
        }
    }
}

fn rt() -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), view, (500.0, 400.0), 1.0, false);
    rt.use_speller(Arc::new(Teh));
    rt.frame();
    rt
}

/// The names of the items of the open menu with this key, in order.
fn labels(rt: &mut Runtime<App>, menu: &str) -> Vec<String> {
    fn items(n: &Value, out: &mut Vec<String>) {
        if n["role"] == "menuitem" {
            out.push(n["label"].as_str().unwrap_or_default().to_string());
        }
        for c in n["children"].as_array().into_iter().flatten() {
            items(c, out);
        }
    }
    fn find<'a>(n: &'a Value, key: &str) -> Option<&'a Value> {
        if n["key"] == key {
            return Some(n);
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    let tree = rt.tree();
    let m = find(&tree, menu).unwrap_or_else(|| panic!("{menu} is open"));
    let mut all = Vec::new();
    items(m, &mut all);
    all
}

fn click_in(rt: &mut Runtime<App>, key: &str, dx: f32) -> bool {
    let r = rt.rect_of(key).unwrap();
    rt.context_click(r.x + dx, r.y + r.h / 2.0)
}

fn choose(rt: &mut Runtime<App>, item: &str) -> bool {
    let done = rt.press_key(item);
    rt.frame();
    done
}

#[test]
fn a_link_offers_open_link_and_copy_link_and_open_link_does_what_a_press_on_it_does() {
    let mut rt = rt();
    assert!(click_in(&mut rt, "link", 8.0));
    assert!(rt.context_menu_open());
    assert_eq!(
        labels(&mut rt, "weft-context-menu"),
        ["Open Link", "Copy Link"]
    );
    assert!(choose(&mut rt, "weft-context-menu:0"));
    assert_eq!(
        rt.state().followed,
        ["https://example.org/docs"],
        "the paragraph's handler"
    );
    assert!(rt.opened_urls().is_empty(), "the app was left to open it");
    assert!(!rt.context_menu_open(), "the menu closed");
    click_in(&mut rt, "link", 8.0);
    assert!(choose(&mut rt, "weft-context-menu:1"));
    assert_eq!(rt.clipboard().as_deref(), Some("https://example.org/docs"));
}

#[test]
fn a_link_in_a_paragraph_with_no_handler_is_opened_by_the_system() {
    let mut rt = rt();
    assert!(click_in(&mut rt, "quiet", 8.0));
    assert!(choose(&mut rt, "weft-context-menu:0"));
    assert_eq!(rt.opened_urls(), ["https://example.org/quiet"]);
}

#[test]
fn an_item_is_chosen_with_the_pointer_in_each_menu_the_runtime_opens() {
    let mut rt = rt();
    let point_at = |rt: &mut Runtime<App>, item: &str| {
        let r = rt.rect_of(item).unwrap();
        let at = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        rt.pointer_move(at.0, at.1);
        rt.frame();
        at
    };
    assert!(click_in(&mut rt, "quiet", 8.0));
    let (x, y) = point_at(&mut rt, "weft-context-menu:0");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    assert_eq!(rt.opened_urls(), ["https://example.org/quiet"]);

    assert!(click_in(&mut rt, "pic", 10.0));
    point_at(&mut rt, "weft-context-menu:0");
    rt.key_down(&KeyEvent::new("Escape"));

    let at = typo_area(&mut rt);
    assert!(rt.context_click(at.x, at.y));
    let (x, y) = point_at(&mut rt, "weft-field-menu:0");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    assert_eq!(rt.state().notes, "the cat");
}

#[test]
fn a_link_with_no_handler_to_another_program_can_be_copied_and_not_opened() {
    fn page(_: &App, _: &Cx) -> El<App> {
        let link = |key: &str, url: &str| rich([span("words").link(url)]).key(key.to_string());
        col()
            .size(300.0, 200.0)
            .child(link("mail", "mailto:me@example.org"))
            .child(link("program", "vscode://file/x"))
            .child(link("asked", "vscode://file/x").on_link(|_, a, url| a.open_url(url)))
    }
    let mut rt = Runtime::new(App::default(), page, (300.0, 200.0), 1.0, false);
    rt.frame();
    assert!(click_in(&mut rt, "program", 8.0));
    choose(&mut rt, "weft-context-menu:0");
    assert!(rt.opened_urls().is_empty(), "{:?}", rt.opened_urls());
    assert!(choose(&mut rt, "weft-context-menu:1"));
    assert_eq!(rt.clipboard().as_deref(), Some("vscode://file/x"));
    for key in ["mail", "asked"] {
        assert!(click_in(&mut rt, key, 8.0));
        assert!(choose(&mut rt, "weft-context-menu:0"), "{key}");
    }
    assert_eq!(
        rt.opened_urls(),
        ["mailto:me@example.org", "vscode://file/x"]
    );
}

#[test]
fn text_beside_a_link_has_no_menu() {
    let mut rt = rt();
    let r = rt.rect_of("link").unwrap();
    assert!(!rt.context_click(r.x + r.w - 20.0, r.y + r.h / 2.0));
    assert!(!rt.context_menu_open());
}

#[test]
fn a_picture_offers_copy_image_and_save_image() {
    let mut rt = rt();
    assert!(click_in(&mut rt, "pic", 10.0));
    assert_eq!(
        labels(&mut rt, "weft-context-menu"),
        ["Copy Image", "Save Image\u{2026}"]
    );
    assert!(choose(&mut rt, "weft-context-menu:0"));
    let copied = rt
        .clipboard_item()
        .image
        .expect("the picture is on the clipboard");
    assert!(copied.data.starts_with(b"\x89PNG"));
    // Save asks the system for a place and writes the picture there.
    click_in(&mut rt, "pic", 10.0);
    assert!(choose(&mut rt, "weft-context-menu:1"));
    let asked = rt.pending_panels().to_vec();
    assert_eq!(asked.len(), 1);
    let PanelOptions::Save(options) = &asked[0].options else {
        panic!("a save panel: {:?}", asked[0]);
    };
    assert_eq!(options.name.as_deref(), Some("picture.png"));
    let dir = std::env::temp_dir().join(format!("weft-save-image-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let to = dir.join("saved.png");
    assert!(rt.answer_panel(vec![to.clone()]));
    let written = std::fs::read(&to).expect("the picture was written");
    assert_eq!(written, copied.data, "the same bytes as Copy Image gave");
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        rt.state().followed.is_empty(),
        "the app heard nothing of it"
    );
}

#[test]
fn cancelling_the_save_panel_writes_nothing() {
    let mut rt = rt();
    click_in(&mut rt, "pic", 10.0);
    choose(&mut rt, "weft-context-menu:1");
    assert!(rt.answer_panel(Vec::new()));
    assert!(rt.pending_panels().is_empty());
}

fn select_word(rt: &mut Runtime<App>, key: &str, dx: f32) {
    let r = rt.rect_of(key).unwrap();
    rt.press_at_with(r.x + dx, r.y + r.h / 2.0, 2, Mods::default());
}

#[test]
fn selected_text_offers_copy_look_up_and_share_and_only_on_the_selection() {
    let mut rt = rt();
    select_word(&mut rt, "sel", 6.0);
    assert_eq!(rt.selected_text().as_deref(), Some("select"));
    assert!(click_in(&mut rt, "sel", 6.0));
    // Copy, a line, then what the system can do with words.
    assert_eq!(
        labels(&mut rt, "weft-context-menu"),
        ["Copy", "Look Up \u{201c}select\u{201d}", "Share\u{2026}"]
    );
    assert!(choose(&mut rt, "weft-context-menu:0"));
    assert_eq!(rt.clipboard().as_deref(), Some("select"));
    click_in(&mut rt, "sel", 6.0);
    assert!(choose(&mut rt, "weft-context-menu:2"));
    assert_eq!(rt.looked_up(), ["select"]);
    click_in(&mut rt, "sel", 6.0);
    assert!(choose(&mut rt, "weft-context-menu:3"));
    assert_eq!(rt.shared_texts(), ["select"]);
    // The same place on text that is not selected, or past the selection: no menu.
    assert!(!click_in(&mut rt, "plain", 6.0));
    let r = rt.rect_of("sel").unwrap();
    assert!(
        !rt.context_click(r.x + r.w - 6.0, r.y + r.h / 2.0),
        "past the selected word"
    );
}

#[test]
fn a_long_selection_is_quoted_short_in_look_up_but_looked_up_whole() {
    let mut rt = rt();
    let r = rt.rect_of("sel").unwrap();
    rt.pointer_down(r.x + 1.0, r.y + r.h / 2.0);
    rt.pointer_move(r.x + r.w - 2.0, r.y + r.h / 2.0);
    rt.pointer_up(r.x + r.w - 2.0, r.y + r.h / 2.0);
    let all = rt.selected_text().expect("a selection");
    assert!(all.chars().count() > 24, "{all}");
    assert!(rt.context_click(r.x + 20.0, r.y + r.h / 2.0));
    let look = labels(&mut rt, "weft-context-menu")[1].clone();
    assert!(look.contains('\u{2026}'), "cut short: {look}");
    assert!(!look.contains(&all), "{look}");
    assert!(choose(&mut rt, "weft-context-menu:2"));
    assert_eq!(rt.looked_up(), [all.as_str()]);
}

#[test]
fn what_the_app_gives_a_menu_of_its_own_to_is_not_opened_over() {
    let mut rt = rt();
    assert!(click_in(&mut rt, "own-pic", 10.0));
    assert!(!rt.context_menu_open(), "the picture's handler took it");
    assert!(click_in(&mut rt, "own-link", 4.0));
    assert!(
        !rt.context_menu_open(),
        "so did the element around the link"
    );
    assert_eq!(rt.state().heard, ["own-pic", "own-link"]);
}

#[test]
fn the_menu_key_on_a_focused_link_opens_its_menu() {
    fn page(_: &App, _: &Cx) -> El<App> {
        col().size(300.0, 100.0).child(
            rich([span("docs").link("https://example.org/docs")])
                .key("link")
                .on_link(|s: &mut App, _, u| s.followed.push(u.to_string())),
        )
    }
    let mut rt = Runtime::new(App::default(), page, (300.0, 100.0), 1.0, false);
    rt.frame();
    // Tab reaches the link itself.
    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focused().is_some(), "the link has the focus");
    rt.key_down(&KeyEvent::new("ContextMenu"));
    rt.frame();
    assert!(rt.context_menu_open());
    assert_eq!(
        labels(&mut rt, "weft-context-menu"),
        ["Open Link", "Copy Link"]
    );
}

// ---- Spelling suggestions in a field's menu ----

/// Types a typo and a right word into the area, lets the checker see them, and gives the point
/// on the typo.
fn typo_area(rt: &mut Runtime<App>) -> Point {
    assert!(rt.focus("notes"));
    rt.type_text("teh cat");
    let mut left = 1.0;
    while left > 0.0 {
        rt.advance(1.0 / 30.0);
        left -= 1.0 / 30.0;
    }
    rt.frame();
    rt.focus("plain");
    let r = rt.rect_of("notes").unwrap();
    Point::new(r.x + 14.0, r.y + 14.0)
}

#[test]
fn the_menu_of_a_misspelled_word_has_the_suggestions_first_in_the_checkers_order() {
    let mut rt = rt();
    let at = typo_area(&mut rt);
    assert!(rt.context_click(at.x, at.y));
    assert_eq!(
        labels(&mut rt, "weft-field-menu"),
        ["the", "tech", "ten", "Cut", "Copy", "Paste", "Select All"]
    );
}

#[test]
fn choosing_a_suggestion_puts_it_in_the_place_of_the_word_as_one_change() {
    let mut rt = rt();
    let at = typo_area(&mut rt);
    rt.context_click(at.x, at.y);
    assert!(choose(&mut rt, "weft-field-menu:1"));
    assert_eq!(rt.state().notes, "tech cat");
    assert!(!rt.field_menu_open());
    assert_eq!(
        rt.focused().map(|k| k.as_str().to_string()).as_deref(),
        Some("notes")
    );
}

#[test]
fn a_word_that_is_right_has_no_suggestions_and_a_word_with_none_says_so() {
    let mut rt = rt();
    let at = typo_area(&mut rt);
    // On "cat": not misspelled, the usual menu.
    let r = rt.rect_of("notes").unwrap();
    assert!(rt.context_click(r.x + 50.0, at.y));
    assert_eq!(
        labels(&mut rt, "weft-field-menu"),
        ["Cut", "Copy", "Paste", "Select All"]
    );
    // A checker that has nothing to say about a word it finds wrong.
    struct Mute;
    impl Speller for Mute {
        fn check(&self, text: &str, _: &str) -> Vec<Range<usize>> {
            std::iter::once(0..text.len().min(3)).collect()
        }
        fn suggest(&self, _: &str, _: &str) -> Vec<String> {
            Vec::new()
        }
    }
    let mut rt = Runtime::new(App::default(), view, (500.0, 400.0), 1.0, false);
    rt.use_speller(Arc::new(Mute));
    rt.frame();
    let at = typo_area(&mut rt);
    rt.context_click(at.x, at.y);
    assert_eq!(
        labels(&mut rt, "weft-field-menu")[..2],
        ["No Guesses Found", "Cut"]
    );
    assert!(
        !choose(&mut rt, "weft-field-menu:0"),
        "the line says it and does nothing"
    );
}

#[test]
fn a_field_with_no_speller_has_the_usual_menu() {
    let mut rt = Runtime::new(App::default(), view, (500.0, 400.0), 1.0, false);
    rt.frame();
    assert!(rt.focus("notes"));
    rt.type_text("teh cat");
    let r = rt.rect_of("notes").unwrap();
    assert!(rt.context_click(r.x + 14.0, r.y + 14.0));
    assert_eq!(
        labels(&mut rt, "weft-field-menu"),
        ["Cut", "Copy", "Paste", "Select All"]
    );
}
