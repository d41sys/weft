//! An item of the menu bar, or its chord, goes to the window that has the keys, and to the
//! first window when that one has nothing for it. The host's routing (`route_menu`) is run on
//! the real runtimes of two windows.

use std::cell::RefCell;
use std::rc::Rc;

use weft_core::{
    Command, Cx, El, KeyEvent, Menu, MenuBar, Runtime, Shortcuts, Standard, Strings, Window,
    WindowId, col, text,
};
use weft_platform::{Found, MenuTarget, Scene, SharedScene, route_menu};

#[derive(Default)]
struct Main {
    log: Vec<&'static str>,
}

#[derive(Default)]
struct Panel {
    log: Vec<&'static str>,
}

fn main_view(_: &Main, _: &Cx) -> El<Main> {
    col().child(text("main"))
}

fn panel_view(_: &Panel, _: &Cx) -> El<Panel> {
    col().child(text("panel"))
}

fn bar(_: &Main) -> MenuBar<Main> {
    MenuBar::new("Notes")
        .menu(Menu::app("Notes", []))
        .menu(Menu::file(
            &Strings::new(),
            [
                Command::new("New").shortcut("new").into(),
                Command::new("Find").shortcut("find").into(),
                Command::new("Archive")
                    .action(|s: &mut Main, _| s.log.push("archive"))
                    .into(),
                Command::new("Close Panel").shortcut("close-panel").into(),
            ],
        ))
        .menu(Menu::edit(&Strings::new()))
}

struct Windows {
    main: Rc<RefCell<Runtime<Main>>>,
    panel: Rc<RefCell<Runtime<Panel>>>,
}

impl Windows {
    fn new() -> Windows {
        let mut main = Runtime::new(Main::default(), main_view, (300.0, 200.0), 1.0, false);
        main.set_shortcuts(
            Shortcuts::new()
                .bind("mod+n", "new", |s: &mut Main, _| s.log.push("main new"))
                .bind("mod+f", "find", |s: &mut Main, _| s.log.push("main find"))
                .bind("mod+shift+w", "close-panel", |s: &mut Main, _| {
                    s.log.push("main close-panel")
                }),
        );
        main.set_menu_bar(bar);
        // The panel has its own meaning for New and for the chord of Close Panel, and none for
        // Find.
        let mut panel = Runtime::new(Panel::default(), panel_view, (200.0, 100.0), 1.0, false);
        panel.set_shortcuts(
            Shortcuts::new()
                .bind("mod+n", "create", |s: &mut Panel, _| {
                    s.log.push("panel new")
                })
                .bind("mod+shift+w", "dismiss", |s: &mut Panel, a| {
                    s.log.push("panel dismiss");
                    a.close();
                }),
        );
        Windows {
            main: Rc::new(RefCell::new(main)),
            panel: Rc::new(RefCell::new(panel)),
        }
    }

    fn main_scene(&self) -> SharedScene {
        self.main.clone()
    }

    fn panel_scene(&self) -> SharedScene {
        self.panel.clone()
    }

    /// The number and chord of the item at `path` of the bar, as the host has them.
    fn item(&self, path: &[&str]) -> (u32, Option<KeyEvent>) {
        let mut main = self.main.borrow_mut();
        match main.menu_bar().expect("a bar").find(path) {
            Some(Found::Item(i)) => (i.id, i.key.clone()),
            other => panic!("no item at {path:?}: {other:?}"),
        }
    }

    fn choose(&self, key: Option<&SharedScene>, path: &[&str]) -> MenuTarget {
        let (id, chord) = self.item(path);
        route_menu(key, &self.main_scene(), id, chord.as_ref())
    }

    fn logs(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        (
            self.main.borrow().state().log.clone(),
            self.panel.borrow().state().log.clone(),
        )
    }
}

#[test]
fn an_item_goes_to_the_window_that_has_the_keys_when_it_has_a_shortcut_for_the_chord() {
    let w = Windows::new();
    let panel = w.panel_scene();
    assert_eq!(
        w.choose(Some(&panel), &["File", "New"]),
        MenuTarget::KeyWindow
    );
    // The panel's own state changed, and the first window's did not.
    assert_eq!(w.logs(), (vec![], vec!["panel new"]));
    // The chord is what is looked up in the window with the keys, whatever the first window
    // calls the action.
    assert_eq!(
        w.choose(Some(&panel), &["File", "Close Panel"]),
        MenuTarget::KeyWindow
    );
    assert_eq!(w.logs(), (vec![], vec!["panel new", "panel dismiss"]));
}

#[test]
fn an_item_the_key_window_has_nothing_for_goes_to_the_first_window() {
    let w = Windows::new();
    let panel = w.panel_scene();
    // The panel binds no ⌘F; the first window's Find runs.
    assert_eq!(w.choose(Some(&panel), &["File", "Find"]), MenuTarget::Main);
    assert_eq!(w.logs(), (vec!["main find"], vec![]));
    // An item with an action of its own and no chord has nothing to offer the panel.
    assert_eq!(
        w.choose(Some(&panel), &["File", "Archive"]),
        MenuTarget::Main
    );
    assert_eq!(w.logs(), (vec!["main find", "archive"], vec![]));
}

#[test]
fn with_no_key_window_or_the_first_window_having_the_keys_the_item_runs_in_the_first_window() {
    let w = Windows::new();
    assert_eq!(w.choose(None, &["File", "New"]), MenuTarget::Main);
    assert_eq!(w.logs(), (vec!["main new"], vec![]));
    // The first window has the keys: it is not asked twice, and the panel is not asked at all.
    let main = w.main_scene();
    assert_eq!(w.choose(Some(&main), &["File", "New"]), MenuTarget::Main);
    assert_eq!(w.logs(), (vec!["main new", "main new"], vec![]));
}

#[test]
fn the_chord_of_the_item_is_the_one_the_menu_shows() {
    let w = Windows::new();
    let (_, chord) = w.item(&["File", "New"]);
    assert_eq!(chord, Some(KeyEvent::new("n").cmd()));
    let (_, none) = w.item(&["File", "Archive"]);
    assert_eq!(none, None);
    // The scene answers for a chord by the chord, whichever name its table gives the action.
    assert!(Scene::shortcut_chosen(
        &mut *w.panel.borrow_mut(),
        &KeyEvent::new("n").cmd()
    ));
    assert!(!Scene::shortcut_chosen(
        &mut *w.panel.borrow_mut(),
        &KeyEvent::new("f").cmd()
    ));
    assert_eq!(w.logs(), (vec![], vec!["panel new"]));
}

#[test]
fn a_key_window_that_is_busy_is_passed_over() {
    let w = Windows::new();
    let panel = w.panel_scene();
    let held = w.panel.borrow_mut();
    assert_eq!(w.choose(Some(&panel), &["File", "New"]), MenuTarget::Main);
    drop(held);
    assert_eq!(w.logs(), (vec!["main new"], vec![]));
}

#[test]
fn a_window_made_with_window_new_answers_as_the_key_window_does() {
    // The real `Window` type: its runtime is the scene the host would offer the chord to.
    let window = Window::new("Panel", (200.0, 100.0), Panel::default(), panel_view);
    window.runtime().set_shortcuts(
        Shortcuts::new().bind("mod+n", "create", |s: &mut Panel, _| {
            s.log.push("window new")
        }),
    );
    assert_ne!(window.id(), WindowId::MAIN);
    assert!(Scene::shortcut_chosen(
        &mut *window.runtime(),
        &KeyEvent::new("n").cmd()
    ));
    assert_eq!(window.runtime().state().log, ["window new"]);
    // The standard items are the system's and have no number to route.
    let w = Windows::new();
    let mut main = w.main.borrow_mut();
    assert_eq!(
        main.menu_bar().unwrap().find(&["Edit", "Copy"]),
        Some(Found::Standard(Standard::Copy))
    );
}

#[test]
fn a_fresh_secondary_window_routes_menu_chords_to_el_shortcuts_before_first_layout() {
    let w = Windows::new();
    let scoped_panel = Rc::new(RefCell::new(Runtime::new(
        Panel::default(),
        |_: &Panel, _: &Cx| {
            col()
                .shortcuts(
                    Shortcuts::new().bind("mod+f", "panel-find", |s: &mut Panel, _| {
                        s.log.push("panel scoped find")
                    }),
                )
                .child(text("scoped panel"))
        },
        (200.0, 100.0),
        1.0,
        false,
    )));
    let scene: SharedScene = scoped_panel.clone();
    assert_eq!(
        w.choose(Some(&scene), &["File", "Find"]),
        MenuTarget::KeyWindow
    );
    assert!(w.logs().0.is_empty());
    assert_eq!(scoped_panel.borrow().state().log, ["panel scoped find"]);
}

#[test]
fn in_the_main_window_a_menu_chord_runs_its_el_shortcut_before_the_window_table() {
    let mut main = Runtime::new(
        Main::default(),
        |_: &Main, _: &Cx| {
            col()
                .shortcuts(
                    Shortcuts::new().bind("mod+f", "scoped-find", |s: &mut Main, _| {
                        s.log.push("scoped find")
                    }),
                )
                .child(text("main"))
        },
        (300.0, 200.0),
        1.0,
        false,
    );
    main.set_shortcuts(
        Shortcuts::new()
            .bind("mod+n", "new", |s: &mut Main, _| s.log.push("main new"))
            .bind("mod+f", "find", |s: &mut Main, _| s.log.push("main find")),
    );
    main.set_menu_bar(bar);
    let main = Rc::new(RefCell::new(main));
    let scene: SharedScene = main.clone();
    let choose = |path: &[&str]| {
        let (id, chord) = match main.borrow_mut().menu_bar().expect("a bar").find(path) {
            Some(Found::Item(i)) => (i.id, i.key.clone()),
            other => panic!("no item at {path:?}: {other:?}"),
        };
        route_menu(Some(&scene), &scene, id, chord.as_ref())
    };
    assert_eq!(choose(&["File", "Find"]), MenuTarget::Main);
    // A chord no scoped table binds still runs the item's own action.
    assert_eq!(choose(&["File", "New"]), MenuTarget::Main);
    assert_eq!(main.borrow().state().log, ["scoped find", "main new"]);
}
