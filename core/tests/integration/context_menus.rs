//! The secondary button, the Menu key and Shift+F10: which element hears them, where a menu opens,
//! and the menu a text field shows by itself.

use weft_core::{
    ClipboardItem, Color, ContextEvent, Cx, El, MenuItem, Point, Runtime, col, context_menu, el,
    row, text_field,
};
use weft_platform::{KeyEvent, Scene};

#[derive(Default)]
struct App {
    /// What the handlers heard: the element and the event.
    heard: Vec<(&'static str, ContextEvent)>,
    pressed: Vec<&'static str>,
    /// Where the app's own menu is open.
    menu: Option<Point>,
    picked: Vec<&'static str>,
    name: String,
    frozen: String,
    secret: String,
    custom_field: String,
    /// The app's menu does not let a press outside it through.
    swallow: bool,
}

fn view(s: &App, cx: &Cx) -> El<App> {
    let mut root = col()
        .size(400.0, 300.0)
        .fill(Color::WHITE)
        .pad(10.0)
        .gap(10.0)
        .child(
            row()
                .key("card")
                .size(200.0, 60.0)
                .fill(Color::rgba8(230, 230, 240, 255))
                .focusable()
                .on_press(|s: &mut App| s.pressed.push("card"))
                .on_context_menu(|s: &mut App, ev| {
                    s.heard.push(("card", ev));
                    s.menu = Some(ev.at);
                })
                .child(
                    el().key("inner")
                        .size(40.0, 40.0)
                        .fill(Color::rgba8(200, 0, 0, 255)),
                ),
        )
        .child(
            el().key("plain")
                .size(380.0, 30.0)
                .fill(Color::rgba8(0, 200, 0, 255))
                .on_press(|s: &mut App| s.pressed.push("plain")),
        )
        .child(
            row()
                .key("outer")
                .size(200.0, 40.0)
                .focusable()
                .on_context_menu(|s: &mut App, ev| s.heard.push(("outer", ev)))
                .child(
                    el().key("nested")
                        .size(100.0, 30.0)
                        .on_context_menu(|s: &mut App, ev| s.heard.push(("nested", ev))),
                ),
        )
        .child(
            text_field("name")
                .w(240.0)
                .value(&s.name)
                .on_change(|s: &mut App, _, v| s.name = v.to_string()),
        )
        .child(
            text_field("frozen")
                .w(240.0)
                .read_only(true)
                .value(&s.frozen)
                .on_change(|s: &mut App, _, v| s.frozen = v.to_string()),
        )
        .child(
            text_field("secret")
                .w(240.0)
                .masked(true)
                .value(&s.secret)
                .on_change(|s: &mut App, _, v| s.secret = v.to_string()),
        )
        .child(
            text_field("custom")
                .w(240.0)
                .value(&s.custom_field)
                .on_change(|s: &mut App, _, v| s.custom_field = v.to_string())
                .on_context_menu(|s: &mut App, ev| s.heard.push(("custom", ev))),
        );
    if let Some(at) = s.menu {
        root = root.child(
            context_menu(
                cx,
                "ctx",
                at,
                vec![
                    MenuItem::new("Reply").on_press(|s: &mut App| s.picked.push("reply")),
                    MenuItem::new("Delete").on_press(|s: &mut App| s.picked.push("delete")),
                ],
                |s: &mut App| s.menu = None,
            )
            .press_through(!s.swallow),
        );
    }
    root
}

fn rt() -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), view, (400.0, 300.0), 1.0, false);
    rt.frame();
    rt
}

fn centre(rt: &mut Runtime<App>, key: &str) -> Point {
    rt.frame();
    rt.rect_of(key).expect("the element is there").center()
}

#[test]
fn a_secondary_click_goes_to_the_context_handler_and_does_not_press() {
    let mut rt = rt();
    let at = centre(&mut rt, "inner");
    assert!(rt.context_click(at.x, at.y));
    let s = rt.state();
    // The element under the point has no handler: the one around it hears, with the point.
    assert_eq!(s.heard.len(), 1);
    assert_eq!(s.heard[0].0, "card");
    assert_eq!(s.heard[0].1.at, at);
    assert!(!s.heard[0].1.keyboard);
    assert!(s.pressed.is_empty(), "a secondary click presses nothing");
}

#[test]
fn the_innermost_handler_hears_and_an_element_with_none_around_it_does_not_run() {
    let mut rt = rt();
    let at = centre(&mut rt, "nested");
    rt.context_click(at.x, at.y);
    let names: Vec<_> = rt.state().heard.iter().map(|h| h.0).collect();
    assert_eq!(names, ["nested"], "the outer one does not hear it as well");
    let at = centre(&mut rt, "plain");
    assert!(!rt.context_click(at.x, at.y), "nothing there has a menu");
    assert_eq!(rt.state().heard.len(), 1);
}

#[test]
fn the_secondary_click_focuses_what_it_lands_on() {
    let mut rt = rt();
    let at = centre(&mut rt, "card");
    rt.context_click(at.x, at.y);
    assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("card"));
}

#[test]
fn a_menu_opens_at_the_point_of_the_click() {
    let mut rt = rt();
    let at = Point::new(120.0, 30.0);
    rt.context_click(at.x, at.y);
    let r = rt.rect_of("ctx").expect("the menu is open");
    assert_eq!((r.x, r.y), (at.x, at.y), "its top left corner is the point");
}

#[test]
fn a_menu_near_the_edge_of_the_window_is_kept_inside_it() {
    let mut rt = rt();
    // The card is at the top; the click is by the right edge and the bottom of the card's row.
    rt.context_click(150.0, 60.0);
    rt.update(|s, _| s.menu = Some(Point::new(395.0, 295.0)));
    let r = rt.rect_of("ctx").expect("the menu is open");
    assert!(
        r.right() <= 400.0 && r.bottom() <= 300.0,
        "inside the window: {r:?}"
    );
    assert!(r.x < 395.0 && r.y < 295.0, "moved off the corner: {r:?}");
}

#[test]
fn a_press_outside_the_menu_closes_it_and_a_secondary_click_outside_does_too() {
    let mut rt = rt();
    rt.context_click(120.0, 30.0);
    assert!(rt.rect_of("ctx").is_some());
    rt.frame();
    let bar = rt.rect_of("plain").unwrap();
    // The right end of the bar is clear of the menu.
    let at = Point::new(bar.right() - 5.0, bar.center().y);
    rt.context_click(at.x, at.y);
    assert!(rt.rect_of("ctx").is_none(), "closed by the secondary click");
    assert!(rt.state().heard.len() == 1, "nothing under it hears a menu");
    rt.context_click(120.0, 30.0);
    rt.press_at(at.x, at.y);
    assert!(rt.rect_of("ctx").is_none());
    assert_eq!(
        rt.state().pressed,
        ["plain"],
        "the press that closed it reached the bar under the point"
    );
}

#[test]
fn a_press_outside_a_menu_that_swallows_it_only_closes_it() {
    let mut rt = rt();
    rt.update(|s, _| s.swallow = true);
    rt.context_click(120.0, 30.0);
    rt.frame();
    let bar = rt.rect_of("plain").unwrap();
    rt.press_at(bar.right() - 5.0, bar.center().y);
    assert!(rt.rect_of("ctx").is_none());
    assert!(rt.state().pressed.is_empty(), "it went no further");
}

#[test]
fn a_secondary_click_outside_a_menu_opens_the_menu_of_what_is_under_it() {
    let mut rt = rt();
    rt.context_click(120.0, 30.0);
    rt.frame();
    assert!(rt.rect_of("ctx").is_some());
    let outer = rt.rect_of("outer").unwrap();
    rt.context_click(outer.x + 4.0, outer.y + 4.0);
    assert!(rt.rect_of("ctx").is_none(), "the first menu closed");
    assert_eq!(
        rt.state().heard.last().map(|h| h.0),
        Some("nested"),
        "and the click was heard by the element under it"
    );
}

#[test]
fn choosing_an_item_runs_it_and_closes_the_menu() {
    let mut rt = rt();
    rt.context_click(120.0, 30.0);
    assert!(rt.press_key("ctx:1"));
    assert_eq!(rt.state().picked, ["delete"]);
    assert!(rt.rect_of("ctx").is_none());
}

fn key(rt: &mut Runtime<App>, ev: KeyEvent) -> bool {
    Scene::key_down(rt, &ev);
    true
}

#[test]
fn the_menu_key_asks_the_focused_element_at_its_lower_left_corner() {
    let mut rt = rt();
    assert!(rt.focus("card"));
    key(&mut rt, KeyEvent::new("ContextMenu"));
    let r = rt.rect_of("card").unwrap();
    let (name, ev) = rt.state().heard[0];
    assert_eq!(name, "card");
    assert!(ev.keyboard);
    assert_eq!(ev.at, Point::new(r.x, r.bottom()));
    rt.frame();
    let m = rt.rect_of("ctx").expect("the menu opened there");
    assert_eq!((m.x, m.y), (r.x, r.bottom()));
}

#[test]
fn shift_f10_is_the_menu_key_and_other_f10_keys_are_not() {
    let mut rt = rt();
    assert!(rt.focus("outer"));
    key(&mut rt, KeyEvent::new("F10").shift());
    assert_eq!(rt.state().heard.len(), 1);
    key(&mut rt, KeyEvent::new("F10"));
    key(&mut rt, KeyEvent::new("F10").ctrl());
    key(&mut rt, KeyEvent::new("F10").shift().alt());
    assert_eq!(rt.state().heard.len(), 1);
}

#[test]
fn the_keyboard_asks_the_nearest_handler_around_the_focus() {
    let mut rt = rt();
    assert!(rt.focus("outer"));
    key(&mut rt, KeyEvent::new("ContextMenu"));
    assert_eq!(rt.state().heard[0].0, "outer");
}

/// Presses an item of the menu of a field and lets the frame that does what it chose run.
fn choose(rt: &mut Runtime<App>, item: &str) -> bool {
    let done = rt.press_key(item);
    rt.frame();
    done
}

fn type_into(rt: &mut Runtime<App>, key: &str, words: &str) {
    assert!(rt.focus(key));
    rt.type_text(words);
}

#[test]
fn a_field_opens_a_menu_of_cut_copy_paste_and_select_all() {
    let mut rt = rt();
    type_into(&mut rt, "name", "hello world");
    rt.select_range("name", 0, 5);
    let r = rt.rect_of("name").unwrap();
    // The click is inside the selection: it stays.
    let (x, y) = (r.x + 8.0, r.y + r.h / 2.0);
    assert!(rt.context_click(x, y));
    assert!(rt.field_menu_open());
    let m = rt.rect_of("weft-field-menu").expect("the menu is shown");
    // The menu is taller than the room under the click: it goes above the point.
    assert_eq!(m.x, x);
    assert!(m.y == y || m.bottom() == y, "at the point: {m:?}");
    let tree = rt.tree().to_string();
    for item in ["Cut", "Copy", "Paste", "Select All"] {
        assert!(tree.contains(item), "{item} is in the menu");
    }
    // Copy takes what was selected.
    assert!(choose(&mut rt, "weft-field-menu:1"));
    assert_eq!(rt.clipboard().as_deref(), Some("hello"));
    assert!(!rt.field_menu_open());
    assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("name"));
    assert_eq!(rt.state().name, "hello world");
}

#[test]
fn cut_and_paste_from_the_menu_change_the_text() {
    let mut rt = rt();
    type_into(&mut rt, "name", "hello world");
    rt.select_range("name", 0, 6);
    let r = rt.rect_of("name").unwrap();
    rt.context_click(r.x + 4.0, r.y + r.h / 2.0);
    assert!(choose(&mut rt, "weft-field-menu:0"), "Cut");
    assert_eq!(rt.state().name, "world");
    assert_eq!(rt.clipboard().as_deref(), Some("hello "));
    rt.set_clipboard_item(ClipboardItem::text("big "));
    rt.context_click(r.x + 4.0, r.y + r.h / 2.0);
    assert!(choose(&mut rt, "weft-field-menu:2"), "Paste");
    assert_eq!(rt.state().name, "big world");
}

#[test]
fn select_all_from_the_menu_selects_the_whole_text() {
    let mut rt = rt();
    type_into(&mut rt, "name", "hello world");
    let r = rt.rect_of("name").unwrap();
    rt.context_click(r.x + 4.0, r.y + r.h / 2.0);
    assert!(choose(&mut rt, "weft-field-menu:4"));
    let sel = rt.tree().to_string();
    assert!(sel.contains("\"focused\""), "{sel}");
    rt.type_text("x");
    assert_eq!(rt.state().name, "x", "everything was selected");
}

#[test]
fn a_secondary_click_outside_the_selection_moves_the_caret_there() {
    let mut rt = rt();
    type_into(&mut rt, "name", "hello world");
    rt.select_range("name", 0, 5);
    let r = rt.rect_of("name").unwrap();
    // Far right, past the text: the caret goes to the end and nothing is selected.
    rt.context_click(r.right() - 4.0, r.y + r.h / 2.0);
    assert!(
        !rt.press_key("weft-field-menu:1"),
        "nothing is selected, so Copy is disabled"
    );
}

#[test]
fn items_the_field_cannot_do_are_disabled() {
    let mut rt = rt();
    // Read-only: Copy of a selection works, Cut and Paste do not.
    rt.update(|s, _| s.frozen = "frozen words".into());
    rt.frame();
    rt.focus("frozen");
    rt.select_range("frozen", 0, 6);
    let r = rt.rect_of("frozen").unwrap();
    rt.context_click(r.x + 4.0, r.y + r.h / 2.0);
    assert!(!rt.press_key("weft-field-menu:0"), "Cut is disabled");
    assert!(!rt.press_key("weft-field-menu:2"), "Paste is disabled");
    assert!(choose(&mut rt, "weft-field-menu:1"), "Copy works");
    assert_eq!(rt.clipboard().as_deref(), Some("frozen"));
    // A secret is never copied.
    type_into(&mut rt, "secret", "hunter2");
    rt.select_range("secret", 0, 7);
    let r = rt.rect_of("secret").unwrap();
    rt.context_click(r.x + 4.0, r.y + r.h / 2.0);
    assert!(
        !rt.press_key("weft-field-menu:1"),
        "Copy of a secret is disabled"
    );
    assert!(!rt.press_key("weft-field-menu:0"), "so is Cut");
}

#[test]
fn escape_and_a_press_outside_close_the_menu_of_a_field_without_changing_it() {
    let mut rt = rt();
    type_into(&mut rt, "name", "hello");
    let r = rt.rect_of("name").unwrap();
    rt.context_click(r.x + 4.0, r.y + r.h / 2.0);
    assert!(rt.field_menu_open());
    key(&mut rt, KeyEvent::new("Escape"));
    rt.frame();
    assert!(!rt.field_menu_open());
    assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("name"));
    rt.context_click(r.x + 4.0, r.y + r.h / 2.0);
    // The right end of the bar is clear of the menu.
    let bar = rt.rect_of("plain").unwrap();
    rt.press_at(bar.right() - 5.0, bar.center().y);
    rt.frame();
    assert!(!rt.field_menu_open());
    assert_eq!(
        rt.state().pressed,
        ["plain"],
        "the press that closed it reached the bar under it"
    );
    assert_eq!(rt.state().name, "hello");
}

#[test]
fn the_app_can_replace_the_menu_of_a_field() {
    let mut rt = rt();
    let r = rt.rect_of("custom").unwrap();
    rt.context_click(r.x + 4.0, r.y + r.h / 2.0);
    assert!(!rt.field_menu_open(), "the app's handler took it");
    assert_eq!(rt.state().heard.last().map(|h| h.0), Some("custom"));
}

#[test]
fn the_menu_key_in_a_field_opens_its_menu_at_the_caret() {
    let mut rt = rt();
    type_into(&mut rt, "name", "hello");
    key(&mut rt, KeyEvent::new("F10").shift());
    assert!(rt.field_menu_open());
    let m = rt.rect_of("weft-field-menu").expect("the menu is shown");
    let f = rt.rect_of("name").unwrap();
    assert!(
        m.x > f.x && m.x < f.right(),
        "by the caret, inside the field: {m:?} {f:?}"
    );
    key(&mut rt, KeyEvent::new("Escape"));
    rt.frame();
    assert!(!rt.field_menu_open());
}

#[derive(Default)]
struct RebuildApp {
    a: String,
    b: String,
    show_filler: bool,
    show_b: bool,
    quiet_open: bool,
    drop_b_on_blur: bool,
    drop_filler_on_blur: bool,
    drop_b_on_refocus: bool,
    drop_filler_on_refocus: bool,
    heard_b: usize,
}

fn rebuild_view(s: &RebuildApp, _: &Cx) -> El<RebuildApp> {
    let mut root = col().size(400.0, 300.0).pad(8.0).gap(6.0).child(
        text_field("a")
            .w(200.0)
            .value(&s.a)
            .on_change(|s: &mut RebuildApp, _, v| s.a = v.to_string())
            .on_focus_change_with(|s: &mut RebuildApp, a, on| {
                if !on {
                    if s.drop_b_on_blur {
                        s.show_b = false;
                        s.show_filler = false;
                        a.reset_zoom("missing-pic");
                    } else if s.drop_filler_on_blur {
                        s.show_filler = false;
                        a.reset_zoom("missing-pic");
                    }
                }
            }),
    );
    if s.show_filler {
        for i in 0..8 {
            root = root.child(el().key(format!("pad{i}")).size(100.0, 4.0));
        }
    }
    if s.show_b {
        root = root.child(
            text_field("b")
                .w(200.0)
                .value(&s.b)
                .on_change(|s: &mut RebuildApp, _, v| s.b = v.to_string())
                .on_focus_change_with(|s: &mut RebuildApp, a, on| {
                    if on {
                        if s.drop_b_on_refocus {
                            s.show_b = false;
                            s.show_filler = false;
                            a.reset_zoom("missing-pic");
                        } else if s.drop_filler_on_refocus {
                            s.show_filler = false;
                            a.reset_zoom("missing-pic");
                        }
                    }
                }),
        );
        root = root.child(
            el().key("card_b")
                .size(200.0, 30.0)
                .focusable()
                .on_context_menu(|s: &mut RebuildApp, _| s.heard_b += 1),
        );
    }
    if s.quiet_open {
        root = root.child(
            weft_core::overlay()
                .key("quiet")
                .no_focus()
                .size(40.0, 20.0)
                .on_dismiss_with(|s: &mut RebuildApp, a| {
                    s.quiet_open = false;
                    s.show_filler = false;
                    s.show_b = false;
                    a.reset_zoom("missing-pic");
                }),
        );
    }
    root
}

#[test]
fn context_click_survives_blur_rebuilding_and_removing_target() {
    let mut rt = Runtime::new(
        RebuildApp {
            show_filler: true,
            show_b: true,
            drop_b_on_blur: true,
            ..RebuildApp::default()
        },
        rebuild_view,
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.frame();
    assert!(rt.focus("a"));
    let r = rt.rect_of("b").unwrap();
    assert!(!rt.context_click(r.x + 8.0, r.y + r.h / 2.0));
    assert!(!rt.field_menu_open());
    assert!(!rt.state().show_b);
}

#[test]
fn context_click_re_resolves_target_when_blur_shifts_its_index() {
    let mut rt = Runtime::new(
        RebuildApp {
            show_filler: true,
            show_b: true,
            drop_filler_on_blur: true,
            ..RebuildApp::default()
        },
        rebuild_view,
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.frame();
    assert!(rt.focus("a"));
    let r = rt.rect_of("card_b").unwrap();
    assert!(rt.context_click(r.x + 8.0, r.y + r.h / 2.0));
    assert_eq!(rt.state().heard_b, 1);
}

#[test]
fn context_click_survives_dismiss_quiet_rebuilding_and_removing_target() {
    let mut rt = Runtime::new(
        RebuildApp {
            show_filler: true,
            show_b: true,
            quiet_open: true,
            ..RebuildApp::default()
        },
        rebuild_view,
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.frame();
    let r = rt.rect_of("card_b").unwrap();
    assert!(!rt.context_click(r.x + 8.0, r.y + r.h / 2.0));
    assert!(!rt.state().quiet_open);
    assert!(!rt.state().show_b);
    assert_eq!(rt.state().heard_b, 0);
}

#[test]
fn run_field_edit_survives_set_focus_removing_field() {
    let mut rt = Runtime::new(
        RebuildApp {
            b: "hello".into(),
            show_filler: true,
            show_b: true,
            ..RebuildApp::default()
        },
        rebuild_view,
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.frame();
    let r = rt.rect_of("b").unwrap();
    assert!(rt.context_click(r.x + 8.0, r.y + r.h / 2.0));
    assert!(rt.field_menu_open());
    rt.update(|s, _| s.drop_b_on_refocus = true);
    assert!(rt.press_key("weft-field-menu:4"));
    rt.frame();
    assert!(!rt.state().show_b);
}

#[test]
fn run_field_edit_re_resolves_field_when_set_focus_shifts_its_index() {
    let mut rt = Runtime::new(
        RebuildApp {
            b: "hello".into(),
            show_filler: true,
            show_b: true,
            ..RebuildApp::default()
        },
        rebuild_view,
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.frame();
    let r = rt.rect_of("b").unwrap();
    assert!(rt.context_click(r.x + 8.0, r.y + r.h / 2.0));
    assert!(rt.field_menu_open());
    rt.update(|s, _| s.drop_filler_on_refocus = true);
    assert!(rt.press_key("weft-field-menu:4"));
    rt.frame();
    rt.type_text("z");
    assert_eq!(
        rt.state().b,
        "z",
        "Select All applied to re-indexed field b"
    );
}

#[test]
fn context_menu_items_disable_when_field_or_ancestor_becomes_disabled() {
    #[derive(Default)]
    struct Wrap {
        text: String,
        container_disabled: bool,
    }

    fn wrap_view(s: &Wrap, _: &Cx) -> El<Wrap> {
        col().size(360.0, 240.0).fill(Color::WHITE).pad(12.0).child(
            col().disabled(s.container_disabled).child(
                text_field("nested")
                    .w(240.0)
                    .value(&s.text)
                    .on_change(|s: &mut Wrap, _, v| s.text = v.to_string()),
            ),
        )
    }

    // 1. Field menu rebuilt while an ancestor container is disabled has every edit item disabled.
    let mut rt = Runtime::new(Wrap::default(), wrap_view, (360.0, 240.0), 1.0, false);
    rt.frame();
    assert!(rt.focus("nested"));
    rt.type_text("hello world");
    rt.select_range("nested", 0, 5);
    let r = rt.rect_of("nested").unwrap();
    rt.context_click(r.x + 4.0, r.y + r.h / 2.0);
    assert!(rt.field_menu_open());
    rt.update(|s, _| s.container_disabled = true);
    rt.frame();
    // Rebuild the overlay against the reconciled disabled tree.
    rt.update(|_, _| {});
    rt.frame();
    assert!(rt.field_menu_open());
    assert!(!rt.press_key("weft-field-menu:0"), "Cut is disabled");
    assert!(!rt.press_key("weft-field-menu:1"), "Copy is disabled");
    assert!(!rt.press_key("weft-field-menu:2"), "Paste is disabled");
    assert!(!rt.press_key("weft-field-menu:3"), "Select All is disabled");
    assert_eq!(rt.state().text, "hello world");
    assert!(rt.clipboard().is_none());

    // 2. Even on the very first frame after disabling the ancestor, field_edit refuses to mutate.
    let mut rt = Runtime::new(Wrap::default(), wrap_view, (360.0, 240.0), 1.0, false);
    rt.frame();
    assert!(rt.focus("nested"));
    rt.type_text("hello world");
    rt.select_range("nested", 0, 5);
    let r = rt.rect_of("nested").unwrap();
    rt.context_click(r.x + 4.0, r.y + r.h / 2.0);
    assert!(rt.field_menu_open());
    rt.update(|s, _| s.container_disabled = true);
    rt.frame();
    let _ = rt.press_key("weft-field-menu:0");
    rt.frame();
    assert_eq!(rt.state().text, "hello world");
    assert!(rt.clipboard().is_none());
}

#[test]
fn a_press_survives_what_the_blur_it_brings_asks_of_the_layout() {
    for (gone, filler) in [(true, false), (false, true)] {
        let mut rt = Runtime::new(
            RebuildApp {
                show_filler: true,
                show_b: true,
                drop_b_on_blur: gone,
                drop_filler_on_blur: filler,
                ..RebuildApp::default()
            },
            rebuild_view,
            (400.0, 300.0),
            1.0,
            false,
        );
        rt.frame();
        assert!(rt.focus("a"));
        let r = rt.rect_of("card_b").unwrap();
        rt.pointer_down(r.x + 8.0, r.y + r.h / 2.0);
        rt.pointer_up(r.x + 8.0, r.y + r.h / 2.0);
        rt.frame();
        assert_eq!(rt.state().show_b, !gone);
        let focused = rt.focused().map(|k| k.as_str().to_string());
        assert_eq!(focused.as_deref(), (!gone).then_some("card_b"));
    }
}

#[test]
fn a_key_goes_on_to_the_elements_round_the_one_whose_handler_asked_for_a_layout() {
    #[derive(Default)]
    struct S {
        short: bool,
        heard: u32,
    }
    fn view(s: &S, _: &Cx) -> El<S> {
        let above = if s.short { 0 } else { 20 };
        col()
            .children((0..above).map(|i| el().key(format!("pad{i}")).size(10.0, 2.0)))
            .child(
                col()
                    .key("round")
                    .on_key(|s: &mut S, _| {
                        s.heard += 1;
                        true
                    })
                    .child(el().key("in").size(40.0, 20.0).focusable().on_key_with(
                        |s: &mut S, a, _| {
                            s.short = true;
                            a.reset_zoom("no picture");
                            false
                        },
                    )),
            )
    }
    let mut rt = Runtime::new(S::default(), view, (400.0, 300.0), 1.0, false);
    assert!(rt.focus("in"));
    assert!(rt.key_down(&KeyEvent::new("x")));
    assert_eq!(rt.state().heard, 1);
}

#[test]
fn a_secondary_click_while_composing_puts_the_caret_where_the_text_was_clicked() {
    let mut rt = Runtime::new(App::default(), view, (400.0, 300.0), 1.0, false);
    assert!(rt.focus("name"));
    rt.type_text("abcdef");
    rt.frame();
    let at = rt.ime_rect(4..4).unwrap();
    assert!(rt.ime_marked("xxx", 3..3, Some(1..1)));
    rt.frame();
    assert!(rt.context_click(at.x + 0.25, at.y + at.h / 2.0));
    assert_eq!(rt.ime_marked_range(), None);
    // The menu has the focus: closed, it gives it back to the field with its caret.
    key(&mut rt, KeyEvent::new("Escape"));
    rt.frame();
    assert_eq!(rt.ime_selected_range(), Some(4..4));
}
