//! Router and Link: links inside the app change the screen and others open in the browser; deep
//! links, the back and forward buttons and Command-[ and Command-] move through the history.

use crate::common;

use common::node;
use weft::{Cx, El, KeyEvent, OpenTarget, Runtime, Shortcuts, col};
use weft_kit::{Link, Route, Router};

#[derive(Clone, Debug, PartialEq)]
enum Screen {
    Home,
    Note(u32),
}

impl Route for Screen {
    fn parse(path: &str) -> Option<Screen> {
        match path {
            "/" => Some(Screen::Home),
            p => Some(Screen::Note(p.strip_prefix("/notes/")?.parse().ok()?)),
        }
    }
    fn format(&self) -> String {
        match self {
            Screen::Home => "/".into(),
            Screen::Note(id) => format!("/notes/{id}"),
        }
    }
}

struct App {
    router: Router<Screen>,
}

fn lens(s: &mut App) -> &mut Router<Screen> {
    &mut s.router
}

fn view(s: &App, cx: &Cx) -> El<App> {
    col()
        .size(400.0, 300.0)
        .child(
            Link::new("note", "Note 7")
                .to(&s.router, "/notes/7", lens)
                .build(cx),
        )
        .child(
            Link::new("site", "Website")
                .to(&s.router, "https://weft.dev", lens)
                .build(cx),
        )
}

fn runtime() -> Runtime<App> {
    let app = App {
        router: Router::new(Screen::Home).scheme("notes"),
    };
    let mut rt = Runtime::new(app, view, (400.0, 300.0), 1.0, false);
    rt.on_open(Router::open_handler(lens));
    rt.on_back(Router::back_handler(lens));
    rt.on_forward(Router::forward_handler(lens));
    rt.set_shortcuts(Router::bind_keys(Shortcuts::new(), lens, "back", "forward"));
    rt.frame();
    rt
}

#[test]
fn a_link_routes_inside_the_app_and_opens_the_rest() {
    let mut rt = runtime();
    assert!(!node(&mut rt, "note")["description"].is_string());
    assert!(node(&mut rt, "site")["description"].is_string());

    assert!(rt.press_key("note"));
    assert_eq!(rt.state().router.current(), &Screen::Note(7));
    assert!(rt.opened_urls().is_empty());

    assert!(rt.press_key("site"));
    assert_eq!(rt.opened_urls(), ["https://weft.dev"]);
    assert_eq!(rt.state().router.current(), &Screen::Note(7));
}

#[test]
fn deep_links_and_back_and_forward_move_through_the_history() {
    let mut rt = runtime();
    rt.open_targets(vec![
        OpenTarget::Url("notes://notes/3".into()),
        OpenTarget::Url("https://elsewhere.example".into()),
    ]);
    rt.frame();
    assert_eq!(rt.state().router.current(), &Screen::Note(3));

    assert!(rt.key_down(&KeyEvent::new("[").cmd()));
    assert_eq!(rt.state().router.current(), &Screen::Home);
    assert!(rt.key_down(&KeyEvent::new("]").cmd()));
    assert_eq!(rt.state().router.current(), &Screen::Note(3));

    assert!(rt.back_pressed());
    assert_eq!(rt.state().router.current(), &Screen::Home);
    // Nothing to go back to: the press is left to the system.
    assert!(!rt.back_pressed());
    assert!(rt.forward_pressed());
    assert_eq!(rt.state().router.current(), &Screen::Note(3));
}
