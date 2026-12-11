//! The application's native menus: the menu bar, and the menu of an item in the system's status
//! bar.
//!
//! They are not part of any window's tree. A function from the state gives the bar (and the
//! status item), so what is enabled or checked follows the state as the view does:
//!
//! ```
//! use weft_core::{Command, Menu, MenuBar, Runtime, Shortcuts, Standard, Strings};
//!
//! struct App { grid: bool, documents: u32 }
//!
//! fn bar(s: &App) -> MenuBar<App> {
//!     let strings = Strings::new();
//!     MenuBar::new("Notes")
//!         .menu(Menu::app("Notes", [
//!             Command::new("Settings…").shortcut("settings").into(),
//!         ]))
//!         .menu(Menu::file(&strings, [
//!             Command::new("New Note").shortcut("new").into(),
//!             Command::new("Delete Note")
//!                 .enabled(s.documents > 0)
//!                 .action(|s: &mut App, _| s.documents -= 1)
//!                 .into(),
//!         ]))
//!         .menu(Menu::edit(&strings))
//!         .menu(Menu::view(&strings, [
//!             Command::new("Grid").shortcut("grid").checked(s.grid).into(),
//!         ]))
//!         .menu(Menu::window(&strings, []))
//! }
//!
//! let mut rt = Runtime::new(App { grid: false, documents: 0 }, |_, _| weft_core::col(), (200.0, 100.0), 1.0, false);
//! rt.set_shortcuts(
//!     Shortcuts::new()
//!         .bind("mod+,", "settings", |_: &mut App, _| {})
//!         .bind("mod+n", "new", |s: &mut App, _| s.documents += 1)
//!         .bind("mod+g", "grid", |s: &mut App, _| s.grid = !s.grid),
//! );
//! rt.set_menu_bar(bar);
//! assert!(!rt.menu_item_enabled(&["File", "Delete Note"]));
//! assert!(rt.press_menu(&["File", "New Note"]));
//! assert!(rt.menu_item_enabled(&["File", "Delete Note"]));
//! assert!(rt.press_menu(&["View", "Grid"]));
//! assert!(rt.menu_item_checked(&["View", "Grid"]));
//! ```
//!
//! An item with a `shortcut` shows the chord of that name in the runtime's `Shortcuts` and, unless
//! it has an `action` of its own, runs that shortcut's action: the chord goes to the menu, not to
//! the window (only a chord with Command is given to the menu, since any other would be taken
//! from the text being typed; it still works as a shortcut of the window). The items the system
//! knows (`Standard`) are named, not given actions: Hide and Quit are the system's, and the
//! edits (Undo, Redo, Cut, Copy, Paste, Select All) go to the field that has the focus in the
//! window that has the keys, enabled only when they can be done.

use std::rc::Rc;

use weft_platform as pf;

use crate::act::Act;
use crate::el::Handler;
use crate::strings::{Strings, key};

pub use weft_platform::{EditCommand, Standard};

/// An item the app makes: a title, a state and what choosing it does.
pub struct Command<S> {
    title: String,
    shortcut: Option<String>,
    enabled: bool,
    checked: bool,
    action: Option<Handler>,
    _state: std::marker::PhantomData<fn(&mut S)>,
}

impl<S> Command<S> {
    /// Creates an enabled, unchecked menu command with the given title.
    pub fn new(title: impl Into<String>) -> Command<S> {
        Command {
            title: title.into(),
            shortcut: None,
            enabled: true,
            checked: false,
            action: None,
            _state: std::marker::PhantomData,
        }
    }

    /// Shows the chord the runtime's `Shortcuts` has for `id`, and, without an `action`, runs the
    /// action it has.
    pub fn shortcut(mut self, id: impl Into<String>) -> Command<S> {
        self.shortcut = Some(id.into());
        self
    }

    /// Whether it can be chosen. An item with nothing to run (no `action`, and a shortcut that is
    /// not in the table) is disabled whatever this says.
    pub fn enabled(mut self, on: bool) -> Command<S> {
        self.enabled = on;
        self
    }

    /// Whether it has a check mark.
    pub fn checked(mut self, on: bool) -> Command<S> {
        self.checked = on;
        self
    }
}

impl<S: 'static> Command<S> {
    /// What choosing the item does, with the state and an `Act` as a handler has.
    pub fn action(mut self, action: impl Fn(&mut S, &mut Act) + 'static) -> Command<S> {
        self.action = Some(Rc::new(move |s, a| {
            action(crate::el::downcast_mut::<S>(s), a)
        }));
        self
    }
}

/// One line of a menu.
pub enum MenuEntry<S> {
    /// A custom application command.
    Command(Command<S>),
    /// A standard platform-defined menu item.
    Standard(Standard),
    /// A visual divider between menu items.
    Separator,
    /// A menu inside the menu.
    Menu(Menu<S>),
    /// Where the system lists the application's windows, and keeps the list up to date: the menu
    /// that has it is the Window menu (macOS; elsewhere it is nothing).
    Windows,
}

impl<S> From<Command<S>> for MenuEntry<S> {
    fn from(command: Command<S>) -> MenuEntry<S> {
        MenuEntry::Command(command)
    }
}

impl<S> From<Standard> for MenuEntry<S> {
    fn from(item: Standard) -> MenuEntry<S> {
        MenuEntry::Standard(item)
    }
}

impl<S> From<Menu<S>> for MenuEntry<S> {
    fn from(menu: Menu<S>) -> MenuEntry<S> {
        MenuEntry::Menu(menu)
    }
}

/// A titled menu.
pub struct Menu<S> {
    title: String,
    entries: Vec<MenuEntry<S>>,
}

impl<S> Menu<S> {
    /// Creates an empty menu with the given title.
    pub fn new(title: impl Into<String>) -> Menu<S> {
        Menu {
            title: title.into(),
            entries: Vec::new(),
        }
    }

    /// Appends a menu entry to this menu.
    pub fn entry(mut self, entry: impl Into<MenuEntry<S>>) -> Menu<S> {
        self.entries.push(entry.into());
        self
    }

    /// Appends a custom command to this menu.
    pub fn command(self, command: Command<S>) -> Menu<S> {
        self.entry(command)
    }

    /// Appends a standard system item to this menu.
    pub fn standard(self, item: Standard) -> Menu<S> {
        self.entry(item)
    }

    /// Appends a separator line to this menu.
    pub fn separator(mut self) -> Menu<S> {
        self.entries.push(MenuEntry::Separator);
        self
    }

    /// The list of the application's windows (`MenuEntry::Windows`).
    pub fn windows(mut self) -> Menu<S> {
        self.entries.push(MenuEntry::Windows);
        self
    }

    /// `own`, then a separator when there was any, then `rest`.
    fn with(mut self, own: impl IntoIterator<Item = MenuEntry<S>>, rest: &[Standard]) -> Menu<S> {
        let before = self.entries.len();
        self.entries.extend(own);
        if self.entries.len() > before && !rest.is_empty() {
            self.entries.push(MenuEntry::Separator);
        }
        self.entries
            .extend(rest.iter().map(|s| MenuEntry::Standard(*s)));
        self
    }

    /// The application's menu, first in the bar: About, `own` (Settings, ...), Services, Hide,
    /// Hide Others, Show All and Quit. The system shows its title as the application's name.
    pub fn app(name: impl Into<String>, own: impl IntoIterator<Item = MenuEntry<S>>) -> Menu<S> {
        let mut menu = Menu::new(name).standard(Standard::About).separator();
        let before = menu.entries.len();
        menu.entries.extend(own);
        if menu.entries.len() > before {
            menu.entries.push(MenuEntry::Separator);
        }
        menu.standard(Standard::Services)
            .separator()
            .standard(Standard::Hide)
            .standard(Standard::HideOthers)
            .standard(Standard::ShowAll)
            .separator()
            .standard(Standard::Quit)
    }

    /// File: the app's own items. `strings` gives the title (`strings::key::MENU_FILE`), and
    /// the same goes for the others that follow.
    pub fn file(strings: &Strings, own: impl IntoIterator<Item = MenuEntry<S>>) -> Menu<S> {
        Menu::new(strings.get(key::MENU_FILE)).with(own, &[])
    }

    /// Edit: Undo, Redo, Cut, Copy, Paste and Select All, done by the field that has the focus.
    pub fn edit(strings: &Strings) -> Menu<S> {
        Menu::new(strings.get(key::MENU_EDIT))
            .standard(Standard::Undo)
            .standard(Standard::Redo)
            .separator()
            .standard(Standard::Cut)
            .standard(Standard::Copy)
            .standard(Standard::Paste)
            .standard(Standard::SelectAll)
    }

    /// View: the app's own items, then Enter Full Screen.
    pub fn view(strings: &Strings, own: impl IntoIterator<Item = MenuEntry<S>>) -> Menu<S> {
        Menu::new(strings.get(key::MENU_VIEW)).with(own, &[Standard::EnterFullScreen])
    }

    /// Window: Minimise, Zoom and Close Window, the app's own items, Bring All to Front. The
    /// system adds the list of the application's windows.
    pub fn window(strings: &Strings, own: impl IntoIterator<Item = MenuEntry<S>>) -> Menu<S> {
        let mut menu = Menu::new(strings.get(key::MENU_WINDOW))
            .standard(Standard::Minimise)
            .standard(Standard::Zoom)
            .standard(Standard::CloseWindow)
            .separator();
        menu.entries.extend(own);
        menu.standard(Standard::BringAllToFront)
    }
}

/// The menu bar: the application's menu first, then the others from left to right.
pub struct MenuBar<S> {
    app: String,
    menus: Vec<Menu<S>>,
}

impl<S> MenuBar<S> {
    /// An empty bar for the application called `app`, the name in the titles of its About, Hide
    /// and Quit items.
    pub fn new(app: impl Into<String>) -> MenuBar<S> {
        MenuBar {
            app: app.into(),
            menus: Vec::new(),
        }
    }

    /// Appends a top-level menu to the menu bar.
    pub fn menu(mut self, menu: Menu<S>) -> MenuBar<S> {
        self.menus.push(menu);
        self
    }
}

/// The application's item in the system's status bar: an icon and/or a title, and a menu that
/// opens when it is pressed.
pub struct Tray<S> {
    visible: bool,
    title: Option<String>,
    icon: Option<Vec<u8>>,
    tooltip: Option<String>,
    menu: Menu<S>,
}

impl<S> Tray<S> {
    /// An item with nothing on it yet.
    pub fn new() -> Tray<S> {
        Tray {
            visible: true,
            title: None,
            icon: None,
            tooltip: None,
            menu: Menu::new(""),
        }
    }

    /// No item in the status bar.
    pub fn hidden() -> Tray<S> {
        Tray {
            visible: false,
            ..Tray::new()
        }
    }

    /// Text in the status bar.
    pub fn title(mut self, title: impl Into<String>) -> Tray<S> {
        self.title = Some(title.into());
        self
    }

    /// A PNG, drawn 18 points high in the colour the menu bar has (a template image: only its
    /// shape counts).
    pub fn icon_png(mut self, png: impl Into<Vec<u8>>) -> Tray<S> {
        self.icon = Some(png.into());
        self
    }

    /// Sets the tooltip shown when hovering the tray item.
    pub fn tooltip(mut self, text: impl Into<String>) -> Tray<S> {
        self.tooltip = Some(text.into());
        self
    }

    /// Appends an entry to the tray item's menu.
    pub fn entry(mut self, entry: impl Into<MenuEntry<S>>) -> Tray<S> {
        self.menu.entries.push(entry.into());
        self
    }

    /// Appends a custom command to the tray item's menu.
    pub fn command(self, command: Command<S>) -> Tray<S> {
        self.entry(command)
    }

    /// Appends a standard system item to the tray item's menu.
    pub fn standard(self, item: Standard) -> Tray<S> {
        self.entry(item)
    }

    /// Appends a separator line to the tray item's menu.
    pub fn separator(mut self) -> Tray<S> {
        self.menu.entries.push(MenuEntry::Separator);
        self
    }
}

impl<S> Default for Tray<S> {
    fn default() -> Tray<S> {
        Tray::new()
    }
}

// ---- Lowering to what the host takes ----

/// What choosing the items does, by the number each was given: the same numbers for the bar and the
/// status item, which are made together.
pub(crate) type Actions = Vec<Option<Handler>>;

fn standard_titles(strings: &Strings) -> pf::StandardTitles {
    pf::StandardTitles::from_lookup(|k| Some(strings.get(k)))
}

fn lower_menu<S>(
    menu: Menu<S>,
    shortcuts: Option<&crate::shortcuts::RawShortcuts>,
    standard_titles: pf::StandardTitles,
    actions: &mut Actions,
) -> pf::Menu {
    let entries = menu
        .entries
        .into_iter()
        .map(|entry| match entry {
            MenuEntry::Command(c) => {
                let key = c.shortcut.as_deref().and_then(|id| shortcuts?.chord_of(id));
                let action = c.action.or_else(|| {
                    c.shortcut
                        .as_deref()
                        .and_then(|id| shortcuts?.action_of(id))
                });
                let item = pf::Item {
                    id: actions.len() as u32,
                    title: c.title,
                    key,
                    enabled: c.enabled && action.is_some(),
                    checked: c.checked,
                };
                actions.push(action.filter(|_| c.enabled));
                pf::Entry::Item(item)
            }
            MenuEntry::Standard(s) => pf::Entry::Standard(s),
            MenuEntry::Separator => pf::Entry::Separator,
            MenuEntry::Menu(m) => pf::Entry::Submenu(lower_menu(
                m,
                shortcuts,
                pf::StandardTitles::default(),
                actions,
            )),
            MenuEntry::Windows => pf::Entry::Windows,
        })
        .collect();
    pf::Menu {
        title: menu.title,
        entries,
        standard_titles,
    }
}

pub(crate) fn lower_bar<S>(
    bar: MenuBar<S>,
    shortcuts: Option<&crate::shortcuts::RawShortcuts>,
    strings: &Strings,
    actions: &mut Actions,
) -> pf::MenuBar {
    pf::MenuBar {
        app: bar.app,
        menus: bar
            .menus
            .into_iter()
            .map(|m| lower_menu(m, shortcuts, pf::StandardTitles::default(), actions))
            .collect(),
        standard_titles: standard_titles(strings),
    }
}

pub(crate) fn lower_dock<S>(
    menu: Menu<S>,
    shortcuts: Option<&crate::shortcuts::RawShortcuts>,
    strings: &Strings,
    actions: &mut Actions,
) -> pf::Menu {
    lower_menu(menu, shortcuts, standard_titles(strings), actions)
}

pub(crate) fn lower_tray<S>(
    tray: Tray<S>,
    shortcuts: Option<&crate::shortcuts::RawShortcuts>,
    strings: &Strings,
    actions: &mut Actions,
) -> pf::Tray {
    pf::Tray {
        visible: tray.visible,
        title: tray.title,
        icon: tray.icon,
        tooltip: tray.tooltip,
        menu: lower_menu(tray.menu, shortcuts, standard_titles(strings), actions),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_commands_keep_ids_but_drop_actions_at_every_level() {
        let bar = MenuBar::<()>::new("App").menu(
            Menu::new("File")
                .command(Command::new("Enabled").action(|_, _| {}))
                .command(Command::new("Disabled").enabled(false).action(|_, _| {}))
                .command(
                    Command::new("DisabledChecked")
                        .checked(true)
                        .enabled(false)
                        .action(|_, _| {}),
                )
                .entry(
                    Menu::new("Sub")
                        .command(Command::new("SubDisabled").enabled(false).action(|_, _| {}))
                        .command(Command::new("SubEnabled").action(|_, _| {})),
                ),
        );
        let mut actions = Actions::new();
        let lowered = lower_bar(bar, None, &Strings::new(), &mut actions);
        assert_eq!(actions.len(), 5);
        assert!(actions[0].is_some());
        assert!(actions[1].is_none());
        assert!(actions[2].is_none());
        assert!(actions[3].is_none());
        assert!(actions[4].is_some());

        let entries = &lowered.menus[0].entries;
        let ids: Vec<(u32, bool)> = entries
            .iter()
            .flat_map(|e| match e {
                pf::Entry::Item(i) => vec![(i.id, i.enabled)],
                pf::Entry::Submenu(m) => m
                    .entries
                    .iter()
                    .filter_map(|se| match se {
                        pf::Entry::Item(i) => Some((i.id, i.enabled)),
                        _ => None,
                    })
                    .collect(),
                _ => vec![],
            })
            .collect();
        assert_eq!(
            ids,
            vec![(0, true), (1, false), (2, false), (3, false), (4, true)]
        );
    }
}
