//! The application's native menus with no window: what the bar says, what is enabled and checked
//! as the state changes, what choosing an item runs, how the Edit items reach the field that has
//! the focus, what the host is given and when, and the status item.

use weft_core::{
    Act, AppRequest, Color, Command, Cx, EditCommand, El, Lifetime, Menu, MenuBar, Runtime,
    Shortcuts, Standard, Strings, Tray, col, text, text_field,
};
use weft_platform::{Entry, Found, Scene};

#[derive(Default)]
struct App {
    notes: u32,
    grid: bool,
    name: String,
    secret: String,
    frozen: String,
    log: Vec<&'static str>,
}

fn view(s: &App, _: &Cx) -> El<App> {
    col()
        .pad(20.0)
        .gap(12.0)
        .fill(Color::WHITE)
        .child(
            text_field("name")
                .w(240.0)
                .value(&s.name)
                .on_change(|s: &mut App, _, v| s.name = v.to_string()),
        )
        .child(
            text_field("secret")
                .w(240.0)
                .masked(true)
                .value(&s.secret)
                .on_change(|s: &mut App, _, v| s.secret = v.to_string()),
        )
        .child(
            text_field("frozen")
                .w(240.0)
                .read_only(true)
                .value(&s.frozen)
                .on_change(|s: &mut App, _, v| s.frozen = v.to_string()),
        )
        .child(
            col()
                .selectable()
                .child(text("Some words that can be selected").key("words")),
        )
}

fn bar(s: &App) -> MenuBar<App> {
    MenuBar::new("Notes")
        .menu(Menu::app(
            "Notes",
            [Command::new("Settings…").shortcut("settings").into()],
        ))
        .menu(Menu::file(
            &Strings::new(),
            [
                Command::new("New Note").shortcut("new").into(),
                Command::new("Delete Note")
                    .enabled(s.notes > 0)
                    .action(|s: &mut App, _| {
                        s.notes -= 1;
                        s.log.push("delete");
                    })
                    .into(),
                Command::new("Nothing To Run").shortcut("unbound").into(),
            ],
        ))
        .menu(Menu::edit(&Strings::new()))
        .menu(Menu::view(
            &Strings::new(),
            [Command::new("Grid").shortcut("grid").checked(s.grid).into()],
        ))
        .menu(Menu::window(&Strings::new(), []))
}

fn shortcuts() -> Shortcuts<App> {
    Shortcuts::new()
        .bind("mod+,", "settings", |s: &mut App, _| s.log.push("settings"))
        .bind("mod+n", "new", |s: &mut App, _| s.notes += 1)
        .bind("mod+shift+g", "grid", |s: &mut App, _| s.grid = !s.grid)
}

fn runtime() -> Runtime<App> {
    let mut rt = Runtime::new(
        App {
            secret: "hunter2".into(),
            frozen: "cannot change".into(),
            ..App::default()
        },
        view,
        (400.0, 400.0),
        1.0,
        false,
    );
    rt.set_shortcuts(shortcuts());
    rt.set_menu_bar(bar);
    rt
}

// ---- The bar ----

#[test]
fn the_bar_has_the_standard_menus_in_order_with_the_apps_items_among_them() {
    let mut rt = runtime();
    let bar = rt.menu_bar().unwrap().clone();
    assert_eq!(bar.app, "Notes");
    let titles: Vec<&str> = bar.menus.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(titles, ["Notes", "File", "Edit", "View", "Window"]);

    // The app menu: About, Settings, Services, Hide, Hide Others, Show All, Quit.
    for (path, want) in [
        (["Notes", "About Notes"], Standard::About),
        (["Notes", "Services"], Standard::Services),
        (["Notes", "Hide Notes"], Standard::Hide),
        (["Notes", "Hide Others"], Standard::HideOthers),
        (["Notes", "Show All"], Standard::ShowAll),
        (["Notes", "Quit Notes"], Standard::Quit),
        (["Edit", "Undo"], Standard::Undo),
        (["Edit", "Redo"], Standard::Redo),
        (["Edit", "Cut"], Standard::Cut),
        (["Edit", "Copy"], Standard::Copy),
        (["Edit", "Paste"], Standard::Paste),
        (["Edit", "Select All"], Standard::SelectAll),
        (["View", "Enter Full Screen"], Standard::EnterFullScreen),
        (["Window", "Minimise"], Standard::Minimise),
        (["Window", "Zoom"], Standard::Zoom),
        (["Window", "Close Window"], Standard::CloseWindow),
    ] {
        assert_eq!(bar.find(&path), Some(Found::Standard(want)), "{path:?}");
    }
    assert!(matches!(
        bar.find(&["Notes", "Settings…"]),
        Some(Found::Item(_))
    ));
    // The app's own items come before what the system has in the menu, and a separator
    // divides them.
    let app_menu = &bar.menus[0].entries;
    assert!(matches!(app_menu[0], Entry::Standard(Standard::About)));
    assert!(matches!(app_menu[1], Entry::Separator));
    assert!(matches!(&app_menu[2], Entry::Item(i) if i.title == "Settings…"));
    assert!(matches!(app_menu[3], Entry::Separator));
    // The system's Services submenu follows, between separators, before Hide.
    assert!(matches!(app_menu[4], Entry::Standard(Standard::Services)));
    assert!(matches!(app_menu[5], Entry::Separator));
    assert!(matches!(app_menu[6], Entry::Standard(Standard::Hide)));
    assert!(matches!(
        app_menu.last(),
        Some(Entry::Standard(Standard::Quit))
    ));
    assert_eq!(
        app_menu
            .iter()
            .filter(|e| matches!(e, Entry::Standard(Standard::Services)))
            .count(),
        1
    );
}

#[test]
fn the_services_item_is_the_systems_and_has_nothing_of_the_apps_to_run() {
    let mut rt = runtime();
    assert!(rt.menu_item_enabled(&["Notes", "Services"]));
    assert_eq!(rt.menu_item_chord(&["Notes", "Services"]), None);
    // Pressing it from a script does nothing: it only opens the system's list.
    assert!(!rt.press_menu(&["Notes", "Services"]));
    assert!(rt.state().log.is_empty());
    // An app's menu with no items of its own has it too.
    let mut rt = Runtime::new(App::default(), view, (100.0, 100.0), 1.0, false);
    rt.set_menu_bar(|_| MenuBar::new("Notes").menu(Menu::app("Notes", [])));
    assert_eq!(
        rt.menu_bar().unwrap().find(&["Notes", "Services"]),
        Some(Found::Standard(Standard::Services))
    );
}

#[test]
fn the_standard_items_carry_the_systems_chords() {
    let mut rt = runtime();
    let chord = |rt: &mut Runtime<App>, path: &[&str]| rt.menu_item_chord(path);
    assert_eq!(
        chord(&mut rt, &["Notes", "Quit Notes"]).as_deref(),
        Some("⌘Q")
    );
    assert_eq!(
        chord(&mut rt, &["Notes", "Hide Notes"]).as_deref(),
        Some("⌘H")
    );
    assert_eq!(
        chord(&mut rt, &["Notes", "Hide Others"]).as_deref(),
        Some("⌥⌘H")
    );
    assert_eq!(chord(&mut rt, &["Edit", "Undo"]).as_deref(), Some("⌘Z"));
    assert_eq!(chord(&mut rt, &["Edit", "Redo"]).as_deref(), Some("⇧⌘Z"));
    assert_eq!(chord(&mut rt, &["Edit", "Cut"]).as_deref(), Some("⌘X"));
    assert_eq!(chord(&mut rt, &["Edit", "Copy"]).as_deref(), Some("⌘C"));
    assert_eq!(chord(&mut rt, &["Edit", "Paste"]).as_deref(), Some("⌘V"));
    assert_eq!(
        chord(&mut rt, &["Edit", "Select All"]).as_deref(),
        Some("⌘A")
    );
    assert_eq!(
        chord(&mut rt, &["Window", "Close Window"]).as_deref(),
        Some("⌘W")
    );
    assert_eq!(
        chord(&mut rt, &["Window", "Minimise"]).as_deref(),
        Some("⌘M")
    );
    assert_eq!(
        chord(&mut rt, &["View", "Enter Full Screen"]).as_deref(),
        Some("⌃⌘F")
    );
    assert_eq!(chord(&mut rt, &["Notes", "About Notes"]), None);
}

#[test]
fn the_apps_items_show_the_chords_of_their_shortcuts() {
    let mut rt = runtime();
    assert_eq!(
        rt.menu_item_chord(&["Notes", "Settings…"]).as_deref(),
        Some("⌘,")
    );
    assert_eq!(
        rt.menu_item_chord(&["File", "New Note"]).as_deref(),
        Some("⌘N")
    );
    assert_eq!(
        rt.menu_item_chord(&["View", "Grid"]).as_deref(),
        Some("⇧⌘G")
    );
    // An item with no shortcut has no chord; neither has one whose shortcut is not in the table.
    assert_eq!(rt.menu_item_chord(&["File", "Delete Note"]), None);
    assert_eq!(rt.menu_item_chord(&["File", "Nothing To Run"]), None);
}

// ---- State from the view ----

#[test]
fn enabled_and_checked_follow_the_state() {
    let mut rt = runtime();
    assert!(!rt.menu_item_enabled(&["File", "Delete Note"]));
    assert!(rt.menu_item_enabled(&["File", "New Note"]));
    assert!(!rt.menu_item_checked(&["View", "Grid"]));

    assert!(rt.press_menu(&["File", "New Note"]));
    assert_eq!(rt.state().notes, 1);
    assert!(rt.menu_item_enabled(&["File", "Delete Note"]));

    assert!(rt.press_menu(&["View", "Grid"]));
    assert!(rt.state().grid);
    assert!(rt.menu_item_checked(&["View", "Grid"]));
    assert!(rt.press_menu(&["View", "Grid"]));
    assert!(!rt.menu_item_checked(&["View", "Grid"]));

    assert!(rt.press_menu(&["File", "Delete Note"]));
    assert_eq!(rt.state().notes, 0);
    assert!(!rt.menu_item_enabled(&["File", "Delete Note"]));
}

#[test]
fn a_state_changed_from_outside_a_menu_is_seen_too() {
    let mut rt = runtime();
    assert!(!rt.menu_item_enabled(&["File", "Delete Note"]));
    rt.update(|s, _| s.notes = 3);
    assert!(rt.menu_item_enabled(&["File", "Delete Note"]));
}

#[test]
fn a_disabled_or_missing_item_does_nothing() {
    let mut rt = runtime();
    assert!(!rt.press_menu(&["File", "Delete Note"]));
    assert!(rt.state().log.is_empty());
    assert!(!rt.press_menu(&["File", "No Such Item"]));
    assert!(!rt.press_menu(&["No Such Menu", "New Note"]));
    // Nothing to run: the shortcut is not in the table, and the item has no action.
    assert!(!rt.menu_item_enabled(&["File", "Nothing To Run"]));
    assert!(!rt.press_menu(&["File", "Nothing To Run"]));
    // A menu is not an item.
    assert!(!rt.press_menu(&["File"]));
}

#[test]
fn an_item_runs_its_own_action_or_the_one_of_its_shortcut() {
    let mut rt = runtime();
    rt.update(|s, _| s.notes = 1);
    assert!(rt.press_menu(&["File", "Delete Note"]));
    assert_eq!(rt.state().log, ["delete"]);
    assert!(rt.press_menu(&["Notes", "Settings…"]));
    assert_eq!(rt.state().log, ["delete", "settings"]);
    assert!(rt.press_menu(&["File", "New Note"]));
    assert_eq!(rt.state().notes, 1);
}

#[test]
fn an_action_of_its_own_wins_over_the_shortcuts() {
    fn two(_: &App) -> MenuBar<App> {
        MenuBar::new("X").menu(
            Menu::new("M").command(
                Command::new("Both")
                    .shortcut("new")
                    .action(|s: &mut App, _| s.log.push("own")),
            ),
        )
    }
    let mut rt = runtime();
    rt.set_menu_bar(two);
    assert_eq!(rt.menu_item_chord(&["M", "Both"]).as_deref(), Some("⌘N"));
    assert!(rt.press_menu(&["M", "Both"]));
    assert_eq!(rt.state().log, ["own"]);
    assert_eq!(rt.state().notes, 0);
}

#[test]
fn an_action_can_ask_the_window_for_things_like_a_handler() {
    fn asking(_: &App) -> MenuBar<App> {
        MenuBar::new("X").menu(Menu::new("M").command(Command::new("Bye").action(
            |_: &mut App, a: &mut Act| {
                a.set_badge("2");
                a.quit();
            },
        )))
    }
    let mut rt = runtime();
    rt.set_menu_bar(asking);
    assert!(rt.press_menu(&["M", "Bye"]));
    assert_eq!(
        rt.take_app_requests(),
        [AppRequest::Badge(Some("2".into())), AppRequest::Quit]
    );
}

#[test]
fn quit_and_close_are_asked_and_what_only_the_system_does_is_not_done() {
    let mut rt = runtime();
    assert!(rt.press_menu(&["Notes", "Quit Notes"]));
    assert_eq!(rt.take_app_requests(), [AppRequest::Quit]);
    assert!(!rt.press_menu(&["Notes", "Hide Notes"]));
    assert!(!rt.press_menu(&["Window", "Minimise"]));
    assert!(rt.take_app_requests().is_empty());
}

// ---- The Edit items ----

fn focus(rt: &mut Runtime<App>, key: &str) {
    assert!(rt.focus(key), "{key} takes the focus");
}

#[test]
fn the_edit_items_are_disabled_with_nothing_to_edit() {
    let mut rt = runtime();
    for item in ["Undo", "Redo", "Cut", "Copy", "Paste"] {
        assert!(!rt.menu_item_enabled(&["Edit", item]), "{item}");
        assert!(!rt.press_menu(&["Edit", item]), "{item}");
    }
    // Everything can be selected, so Select All is there.
    assert!(rt.menu_item_enabled(&["Edit", "Select All"]));
}

#[test]
fn the_edit_items_go_to_the_field_in_focus() {
    let mut rt = runtime();
    focus(&mut rt, "name");
    rt.type_text("hello world");
    assert_eq!(rt.state().name, "hello world");

    // Select all, cut, paste back, undo, redo: each through the menu.
    assert!(rt.press_menu(&["Edit", "Select All"]));
    assert!(rt.press_menu(&["Edit", "Copy"]));
    assert_eq!(rt.clipboard().as_deref(), Some("hello world"));
    assert!(rt.press_menu(&["Edit", "Cut"]));
    assert_eq!(rt.state().name, "");
    assert_eq!(rt.clipboard().as_deref(), Some("hello world"));
    assert!(rt.press_menu(&["Edit", "Paste"]));
    assert_eq!(rt.state().name, "hello world");
    assert!(rt.press_menu(&["Edit", "Undo"]));
    assert_eq!(rt.state().name, "");
    assert!(rt.menu_item_enabled(&["Edit", "Redo"]));
    assert!(rt.press_menu(&["Edit", "Redo"]));
    assert_eq!(rt.state().name, "hello world");
    assert!(
        !rt.menu_item_enabled(&["Edit", "Redo"]),
        "nothing left to redo"
    );
}

#[test]
fn an_edit_with_no_menu_is_the_same_as_the_key() {
    // The same thing the Edit menu's items do: Cmd+A, Cmd+C, Cmd+X, Cmd+V, Cmd+Z.
    let mut keys = runtime();
    let mut menu = runtime();
    for rt in [&mut keys, &mut menu] {
        focus(rt, "name");
        rt.type_text("one two");
    }
    keys.key_down(&weft_core::KeyEvent::new("a").cmd());
    keys.key_down(&weft_core::KeyEvent::new("x").cmd());
    keys.key_down(&weft_core::KeyEvent::new("v").cmd());
    keys.key_down(&weft_core::KeyEvent::new("v").cmd());
    keys.key_down(&weft_core::KeyEvent::new("z").cmd());
    for item in ["Select All", "Cut", "Paste", "Paste", "Undo"] {
        assert!(menu.press_menu(&["Edit", item]), "{item}");
    }
    assert_eq!(keys.state().name, menu.state().name);
    assert_eq!(menu.state().name, "one two");
}

#[test]
fn what_is_enabled_follows_the_selection_and_the_field() {
    let mut rt = runtime();
    focus(&mut rt, "name");
    // Nothing typed, nothing selected: Paste only.
    assert!(rt.menu_item_enabled(&["Edit", "Paste"]));
    assert!(!rt.menu_item_enabled(&["Edit", "Cut"]));
    assert!(!rt.menu_item_enabled(&["Edit", "Copy"]));
    assert!(!rt.menu_item_enabled(&["Edit", "Undo"]));
    rt.type_text("abc");
    assert!(rt.menu_item_enabled(&["Edit", "Undo"]));
    assert!(!rt.menu_item_enabled(&["Edit", "Cut"]), "no selection yet");
    rt.select_all();
    assert!(rt.menu_item_enabled(&["Edit", "Cut"]));
    assert!(rt.menu_item_enabled(&["Edit", "Copy"]));
}

#[test]
fn a_secret_is_not_copied_or_cut_and_a_read_only_field_is_not_changed() {
    let mut rt = runtime();
    focus(&mut rt, "secret");
    assert!(rt.press_menu(&["Edit", "Select All"]));
    assert!(!rt.menu_item_enabled(&["Edit", "Copy"]));
    assert!(!rt.menu_item_enabled(&["Edit", "Cut"]));
    assert!(!rt.press_menu(&["Edit", "Cut"]));
    assert_eq!(rt.state().secret, "hunter2");
    assert_eq!(rt.clipboard(), None);

    focus(&mut rt, "frozen");
    assert!(rt.press_menu(&["Edit", "Select All"]));
    assert!(
        rt.menu_item_enabled(&["Edit", "Copy"]),
        "a read-only text can be copied"
    );
    assert!(!rt.menu_item_enabled(&["Edit", "Cut"]));
    assert!(!rt.menu_item_enabled(&["Edit", "Paste"]));
    assert!(!rt.menu_item_enabled(&["Edit", "Undo"]));
    assert!(rt.press_menu(&["Edit", "Copy"]));
    assert_eq!(rt.clipboard().as_deref(), Some("cannot change"));
    rt.edit(EditCommand::Paste);
    assert_eq!(rt.state().frozen, "cannot change");
}

#[test]
fn with_no_field_in_focus_copy_and_select_all_work_on_selectable_text() {
    let mut rt = runtime();
    assert!(!rt.menu_item_enabled(&["Edit", "Copy"]));
    assert!(rt.press_menu(&["Edit", "Select All"]));
    assert!(rt.menu_item_enabled(&["Edit", "Copy"]));
    assert!(rt.press_menu(&["Edit", "Copy"]));
    assert!(
        rt.clipboard()
            .unwrap()
            .contains("Some words that can be selected")
    );
}

#[test]
fn an_input_method_that_composes_keeps_the_edits_from_the_menu() {
    let mut rt = runtime();
    focus(&mut rt, "name");
    rt.type_text("ab");
    rt.select_all();
    assert!(rt.can_edit(EditCommand::Cut));
    assert!(rt.ime_preedit("x", None));
    assert!(!rt.can_edit(EditCommand::Cut));
    assert!(!rt.edit(EditCommand::Cut));
    assert!(!rt.can_edit(EditCommand::Paste));
}

#[test]
fn each_window_edits_its_own_field() {
    let mut a = runtime();
    let mut b = runtime();
    focus(&mut a, "name");
    focus(&mut b, "name");
    a.type_text("in a");
    b.type_text("in b");
    assert!(Scene::edit(&mut a, EditCommand::SelectAll));
    assert!(Scene::edit(&mut a, EditCommand::Cut));
    assert_eq!(a.state().name, "");
    assert_eq!(b.state().name, "in b");
}

// ---- What the host is given ----

#[test]
fn the_host_gets_the_bar_once_and_again_only_when_it_changed() {
    let mut rt = runtime();
    let first = Scene::app_menu(&mut rt).expect("the first call gives the whole bar");
    assert_eq!(first.menus.len(), 5);
    assert!(Scene::app_menu(&mut rt).is_none(), "nothing changed");

    // A change of state that changes nothing in the bar is not sent again.
    rt.update(|s, _| s.name = "x".into());
    assert!(Scene::app_menu(&mut rt).is_none());

    rt.update(|s, _| s.notes = 2);
    let next = Scene::app_menu(&mut rt).expect("Delete Note was enabled");
    assert!(matches!(
        next.find(&["File", "Delete Note"]),
        Some(Found::Item(i)) if i.enabled
    ));
    assert!(Scene::app_menu(&mut rt).is_none());
}

#[test]
fn a_runtime_with_no_menu_gives_the_host_nothing() {
    let mut rt = Runtime::new(App::default(), view, (100.0, 100.0), 1.0, false);
    assert!(Scene::app_menu(&mut rt).is_none());
    assert!(Scene::tray(&mut rt).is_none());
    assert!(rt.menu_bar().is_none());
}

#[test]
fn choosing_by_the_number_the_host_was_given_runs_the_item() {
    let mut rt = runtime();
    let bar = Scene::app_menu(&mut rt).unwrap();
    let Some(Found::Item(new)) = bar.find(&["File", "New Note"]) else {
        panic!("an item");
    };
    let Some(Found::Item(delete)) = bar.find(&["File", "Delete Note"]) else {
        panic!("an item");
    };
    assert_ne!(new.id, delete.id);
    Scene::menu_chosen(&mut rt, new.id);
    assert_eq!(rt.state().notes, 1);
    Scene::menu_chosen(&mut rt, new.id);
    assert_eq!(rt.state().notes, 2);
    Scene::menu_chosen(&mut rt, delete.id);
    assert_eq!(rt.state().notes, 1);
    // A number nobody was given does nothing.
    Scene::menu_chosen(&mut rt, 9999);
    assert_eq!(rt.state().notes, 1);
}

#[test]
fn choosing_a_disabled_item_by_id_does_not_run_its_action() {
    fn bar_with_sub(s: &App) -> MenuBar<App> {
        bar(s).menu(
            Menu::new("Tools")
                .command(
                    Command::new("Disabled Shortcut")
                        .shortcut("settings")
                        .enabled(false),
                )
                .entry(
                    Menu::new("Sub").command(
                        Command::new("Disabled Sub")
                            .enabled(s.notes > 0)
                            .checked(true)
                            .action(|s: &mut App, _| s.log.push("sub")),
                    ),
                ),
        )
    }
    let mut rt = runtime();
    rt.set_menu_bar(bar_with_sub);
    rt.set_tray(tray);
    let menu = Scene::app_menu(&mut rt).unwrap();
    let tray_model = Scene::tray(&mut rt).unwrap();

    let Some(Found::Item(new)) = menu.find(&["File", "New Note"]) else {
        panic!("New Note item");
    };
    let Some(Found::Item(delete)) = menu.find(&["File", "Delete Note"]) else {
        panic!("Delete Note item");
    };
    let Some(Found::Item(disabled_sc)) = menu.find(&["Tools", "Disabled Shortcut"]) else {
        panic!("Disabled Shortcut item");
    };
    let Some(Found::Item(disabled_sub)) = menu.find(&["Tools", "Sub", "Disabled Sub"]) else {
        panic!("Disabled Sub item");
    };
    let Some(Found::Item(tray_delete)) = tray_model.menu.find("Notes", &["Delete Note"]) else {
        panic!("tray Delete Note item");
    };

    assert!(!delete.enabled);
    assert!(!disabled_sc.enabled);
    assert!(!disabled_sub.enabled);
    assert!(!tray_delete.enabled);

    // Invoking disabled items directly through `Scene::menu_chosen` must be a no-op (and not
    // underflow `s.notes -= 1`).
    Scene::menu_chosen(&mut rt, delete.id);
    Scene::menu_chosen(&mut rt, disabled_sc.id);
    Scene::menu_chosen(&mut rt, disabled_sub.id);
    Scene::menu_chosen(&mut rt, tray_delete.id);
    assert_eq!(rt.state().notes, 0);
    assert!(rt.state().log.is_empty());

    // Once enabled, the same IDs invoke their actions normally; when disabled again, they stop.
    Scene::menu_chosen(&mut rt, new.id);
    assert_eq!(rt.state().notes, 1);
    Scene::menu_chosen(&mut rt, disabled_sub.id);
    assert_eq!(rt.state().log, ["sub"]);
    Scene::menu_chosen(&mut rt, delete.id);
    assert_eq!(rt.state().notes, 0);
    assert_eq!(rt.state().log, ["sub", "delete"]);
    Scene::menu_chosen(&mut rt, delete.id);
    assert_eq!(rt.state().notes, 0);
    assert_eq!(rt.state().log, ["sub", "delete"]);
}

#[test]
fn a_status_item_that_keeps_changing_leaves_an_open_menu_of_the_bar_working() {
    fn clock(s: &App) -> Tray<App> {
        Tray::new().command(Command::new(format!("{} notes", s.notes)))
    }
    fn bar(s: &App) -> MenuBar<App> {
        MenuBar::new("Notes").menu(
            Menu::new("Do").command(
                Command::new(format!("Log {}", s.log.len()))
                    .action(|s: &mut App, _| s.log.push("logged")),
            ),
        )
    }
    let mut rt = runtime();
    rt.set_tray(clock);
    rt.set_menu_bar(bar);
    let opened = Scene::app_menu(&mut rt).unwrap();
    let Some(Found::Item(item)) = opened.find(&["Do", "Log 0"]) else {
        panic!("no item");
    };
    let id = item.id;
    // The bar changes once, and the status item again and again.
    rt.update(|s, _| s.log.push("x"));
    assert!(Scene::app_menu(&mut rt).is_some());
    for n in 1..=100 {
        rt.update(|s, _| s.notes = n);
        assert!(Scene::tray(&mut rt).is_some());
    }
    Scene::menu_chosen(&mut rt, id);
    assert_eq!(rt.state().log, ["x", "logged"]);
}

#[test]
fn a_line_of_an_open_menu_does_what_it_said_when_the_menu_opened() {
    // A list the newest of is first: one more moves every line down.
    fn recent(s: &App) -> Tray<App> {
        (0..s.notes).rev().fold(Tray::new(), |tray, n| {
            tray.command(
                Command::new(format!("Open {n}")).action(move |s: &mut App, _| {
                    s.log.push(["open 0", "open 1", "open 2"][n as usize])
                }),
            )
        })
    }
    let mut rt = runtime();
    rt.set_tray(recent);
    rt.update(|s, _| s.notes = 2);
    let opened = Scene::tray(&mut rt).unwrap();
    let id = |tray: &weft_platform::Tray, title| match tray.menu.find("Notes", &[title]) {
        Some(Found::Item(i)) => i.id,
        other => panic!("no {title}: {other:?}"),
    };
    let (one, zero) = (id(&opened, "Open 1"), id(&opened, "Open 0"));

    rt.update(|s, _| s.notes = 3);
    let now = Scene::tray(&mut rt).unwrap();
    Scene::menu_chosen(&mut rt, one);
    Scene::menu_chosen(&mut rt, zero);
    Scene::menu_chosen(&mut rt, id(&now, "Open 2"));
    assert_eq!(rt.state().log, ["open 1", "open 0", "open 2"]);

    // The menu bar did not change, and is not given to the system again for the other menu.
    Scene::app_menu(&mut rt);
    rt.update(|s, _| s.notes = 1);
    assert!(Scene::tray(&mut rt).is_some());
    assert!(Scene::app_menu(&mut rt).is_none());
}

#[test]
fn the_edits_reach_the_scene_as_the_view_of_the_window_sends_them() {
    let mut rt = runtime();
    focus(&mut rt, "name");
    assert!(!Scene::can_edit(&mut rt, EditCommand::Cut));
    rt.type_text("abc");
    Scene::edit(&mut rt, EditCommand::SelectAll);
    assert!(Scene::can_edit(&mut rt, EditCommand::Cut));
    assert!(Scene::edit(&mut rt, EditCommand::Cut));
    assert_eq!(rt.state().name, "");
}

// ---- The status item ----

fn tray(s: &App) -> Tray<App> {
    if s.notes > 5 {
        return Tray::hidden();
    }
    Tray::new()
        .title(format!("{} notes", s.notes))
        .tooltip("Notes")
        .icon_png(vec![1, 2, 3])
        .command(Command::new("New Note").shortcut("new"))
        .command(
            Command::new("Delete Note")
                .enabled(s.notes > 0)
                .action(|s: &mut App, _| s.notes -= 1),
        )
        .separator()
        .standard(Standard::Quit)
}

#[test]
fn the_status_item_follows_the_state_and_its_menu_runs_like_the_bar() {
    let mut rt = runtime();
    rt.set_tray(tray);
    let shown = rt.tray().unwrap().clone();
    assert!(shown.visible);
    assert_eq!(shown.title.as_deref(), Some("0 notes"));
    assert_eq!(shown.tooltip.as_deref(), Some("Notes"));
    assert_eq!(shown.icon.as_deref(), Some(&[1u8, 2, 3][..]));

    assert!(!rt.press_tray_item(&["Delete Note"]), "disabled");
    assert!(rt.press_tray_item(&["New Note"]));
    assert!(rt.press_tray_item(&["New Note"]));
    assert_eq!(rt.state().notes, 2);
    assert_eq!(rt.tray().unwrap().title.as_deref(), Some("2 notes"));
    assert!(rt.press_tray_item(&["Delete Note"]));
    assert_eq!(rt.state().notes, 1);
    assert!(rt.press_tray_item(&["Quit Notes"]));
    assert_eq!(rt.take_app_requests(), [AppRequest::Quit]);
    assert!(!rt.press_tray_item(&["No Such Item"]));
}

#[test]
fn the_status_item_and_the_bar_number_their_items_apart() {
    let mut rt = runtime();
    rt.set_tray(tray);
    let bar = Scene::app_menu(&mut rt).unwrap();
    let tray = Scene::tray(&mut rt).unwrap();
    let mut ids = Vec::new();
    for menu in &bar.menus {
        collect(&menu.entries, &mut ids);
    }
    collect(&tray.menu.entries, &mut ids);
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        ids.len(),
        "every item has a number of its own: {ids:?}"
    );

    assert!(Scene::tray(&mut rt).is_none(), "nothing changed");
    rt.update(|s, _| s.notes = 6);
    let hidden = Scene::tray(&mut rt).expect("it went away");
    assert!(!hidden.visible);
    rt.update(|s, _| s.notes = 1);
    assert!(Scene::tray(&mut rt).expect("it came back").visible);
}

fn collect(entries: &[Entry], ids: &mut Vec<u32>) {
    for entry in entries {
        match entry {
            Entry::Item(i) => ids.push(i.id),
            Entry::Submenu(m) => collect(&m.entries, ids),
            _ => {}
        }
    }
}

// ---- The application's lifetime and what it is asked ----

#[test]
fn the_application_runs_with_its_last_window_unless_the_runtime_says_otherwise() {
    let mut rt = runtime();
    assert!(!rt.keeps_running());
    assert_eq!(Scene::lifetime(&rt), Lifetime::QuitWithLastWindow);
    rt.set_keep_running(true);
    assert!(rt.keeps_running());
    assert_eq!(Scene::lifetime(&rt), Lifetime::KeepRunning);
    rt.set_keep_running(false);
    assert_eq!(Scene::lifetime(&rt), Lifetime::QuitWithLastWindow);
}

#[test]
fn a_handler_asks_for_a_window_to_be_brought_forward() {
    let mut rt = runtime();
    let other = weft_core::WindowId(7);
    rt.update(|_, a| {
        a.bring_window_forward(other);
        a.show_main_window();
        a.bring_window_forward(weft_core::WindowId::MAIN);
    });
    assert_eq!(
        rt.take_app_requests(),
        [
            AppRequest::BringForward(other),
            AppRequest::ShowMain,
            AppRequest::BringForward(weft_core::WindowId::MAIN),
        ]
    );
}

#[test]
fn a_handler_asks_for_the_badge_the_main_window_and_to_quit() {
    let mut rt = runtime();
    rt.update(|_, a| {
        a.set_badge("5");
        a.show_main_window();
        a.set_badge("");
        a.quit();
    });
    assert_eq!(
        rt.take_app_requests(),
        [
            AppRequest::Badge(Some("5".into())),
            AppRequest::ShowMain,
            AppRequest::Badge(None),
            AppRequest::Quit,
        ]
    );
    assert!(rt.take_app_requests().is_empty(), "taken once");
}

#[test]
fn standard_menu_items_localize_through_runtime_strings_and_fall_back_to_english() {
    use weft_core::strings::key;

    let mut rt = runtime();
    rt.set_tray(tray);
    rt.set_dock_menu(|_| Menu::new("").standard(Standard::Quit));

    // Drain initial English menus so we also verify set_strings refreshes them.
    let _ = Scene::app_menu(&mut rt);
    let _ = Scene::tray(&mut rt);
    let _ = Scene::dock_menu(&mut rt);

    let de = Strings::new()
        .with_language("de")
        .with(key::MENU_ABOUT, "Über {app}")
        .with(key::MENU_SERVICES, "Dienste")
        .with(key::MENU_HIDE, "{app} ausblenden")
        .with(key::MENU_HIDE_OTHERS, "Andere ausblenden")
        .with(key::MENU_SHOW_ALL, "Alle einblenden")
        .with(key::MENU_QUIT, "{app} beenden")
        .with(key::EDIT_UNDO, "Widerrufen")
        .with(key::EDIT_REDO, "Wiederholen")
        .with(key::EDIT_CUT, "Ausschneiden")
        .with(key::EDIT_COPY, "Kopieren")
        .with(key::EDIT_PASTE, "Einsetzen")
        .with(key::EDIT_SELECT_ALL, "Alles auswählen")
        .with(key::MENU_ENTER_FULL_SCREEN, "Vollbild ein")
        .with(key::MENU_MINIMISE, "Im Dock ablegen")
        .with(key::MENU_ZOOM, "Zoomen")
        .with(key::MENU_CLOSE_WINDOW, "Fenster schließen")
        .with(key::MENU_BRING_ALL_TO_FRONT, "Alle nach vorne bringen");
    rt.set_strings(de);

    // Changing Strings marks app menus stale and delivers updated menus to the host.
    let bar = Scene::app_menu(&mut rt).expect("updated bar after set_strings");
    let tray_model = Scene::tray(&mut rt).expect("updated tray after set_strings");
    let dock_model = Scene::dock_menu(&mut rt).expect("updated dock after set_strings");

    for (item, want) in [
        (Standard::About, "Über Notes"),
        (Standard::Services, "Dienste"),
        (Standard::Hide, "Notes ausblenden"),
        (Standard::HideOthers, "Andere ausblenden"),
        (Standard::ShowAll, "Alle einblenden"),
        (Standard::Quit, "Notes beenden"),
        (Standard::Undo, "Widerrufen"),
        (Standard::Redo, "Wiederholen"),
        (Standard::Cut, "Ausschneiden"),
        (Standard::Copy, "Kopieren"),
        (Standard::Paste, "Einsetzen"),
        (Standard::SelectAll, "Alles auswählen"),
        (Standard::EnterFullScreen, "Vollbild ein"),
        (Standard::Minimise, "Im Dock ablegen"),
        (Standard::Zoom, "Zoomen"),
        (Standard::CloseWindow, "Fenster schließen"),
        (Standard::BringAllToFront, "Alle nach vorne bringen"),
    ] {
        assert_eq!(bar.title_of(item), want, "{item:?}");
    }

    assert_eq!(
        bar.find(&["Notes", "Notes beenden"]),
        Some(Found::Standard(Standard::Quit))
    );
    assert_eq!(bar.find(&["Notes", "Quit Notes"]), None);
    assert_eq!(
        rt.menu_item_chord(&["Edit", "Kopieren"]).as_deref(),
        Some("⌘C")
    );
    assert_eq!(
        tray_model.menu.find("Notes", &["Notes beenden"]),
        Some(Found::Standard(Standard::Quit))
    );
    assert_eq!(
        dock_model.find("Notes", &["Notes beenden"]),
        Some(Found::Standard(Standard::Quit))
    );
    assert!(rt.press_tray_item(&["Notes beenden"]));
    assert_eq!(rt.take_app_requests(), [AppRequest::Quit]);

    // A partial catalog translates overridden items and falls back cleanly to English for the rest.
    rt.set_strings(
        Strings::new()
            .with_language("fr")
            .with(key::MENU_QUIT, "Quitter {app}"),
    );
    let partial_bar = rt.menu_bar().unwrap().clone();
    assert_eq!(partial_bar.title_of(Standard::Quit), "Quitter Notes");
    assert_eq!(partial_bar.title_of(Standard::About), "About Notes");
    assert_eq!(partial_bar.title_of(Standard::Copy), "Copy");
    assert_eq!(partial_bar.title_of(Standard::CloseWindow), "Close Window");
}
