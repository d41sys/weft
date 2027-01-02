//! What a runtime is to the application around its window: the native menu bar and status item,
//! how long the application runs, the options of its window, the badge on its Dock icon, and
//! asking it to quit.
//!
//! The first window's runtime speaks for the application: the host asks it for the menu bar and
//! the status item after every turn of its loop, tells it which item was chosen, and keeps it
//! alive, with its state, while its window is closed and the application runs on
//! (`set_keep_running`). Without a host (a test, a script) nothing is shown, and what was asked
//! of the application is kept to be read (`take_app_requests`), the menus are looked at and
//! chosen from with `menu_bar`, `press_menu` and `press_tray_item`.

use std::collections::VecDeque;

use weft_platform::{self as pf, Standard, WindowInfo, WindowOptions};

use super::{Runtime, RuntimeCore};
use crate::act::Act;
use crate::el::{AnyState, Handler, downcast_mut, downcast_ref};
use crate::menubar::{self, Actions, Menu, MenuBar, Tray};
use crate::shortcuts::RawShortcuts;
use crate::strings::Strings;

/// What a handler asked of the application as a whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppRequest {
    /// `Act::quit`.
    Quit,
    /// `Act::show_main_window`.
    ShowMain,
    /// `Act::bring_window_forward`.
    BringForward(weft_platform::WindowId),
    /// `Act::set_badge` (`None` takes it off).
    Badge(Option<String>),
}

/// How many menus of each kind that are no longer shown keep what their items do.
const MENUS_KEPT: usize = 64;

/// The items of a menu as it was made.
#[derive(Default)]
struct Made {
    /// The number of the first; the others follow it.
    first: u32,
    /// The titles on the way through the menu, each with how deep it is: while they are the same,
    /// so are the numbers of the items.
    titles: Vec<(u8, String)>,
    actions: Actions,
    /// The chords the items of the menu bar show, by their numbers.
    chords: Vec<(u32, pf::KeyEvent)>,
}

impl Made {
    fn action(&self, id: u32) -> Option<Option<Handler>> {
        let at = id.checked_sub(self.first)?;
        self.actions.get(at as usize).cloned()
    }
}

/// Goes through the items and the menus of `menu`.
fn walk(menu: &mut pf::Menu, depth: u8, each: &mut impl FnMut(u8, &str, Option<&mut pf::Item>)) {
    for entry in &mut menu.entries {
        match entry {
            pf::Entry::Item(item) => {
                let title = item.title.clone();
                each(depth, &title, Some(item));
            }
            pf::Entry::Submenu(sub) => {
                each(depth, &sub.title, None);
                walk(sub, depth.saturating_add(1), each);
            }
            _ => {}
        }
    }
}

type BarBuilder =
    Box<dyn Fn(&AnyState, Option<&RawShortcuts>, &Strings, &mut Actions) -> pf::MenuBar>;
type TrayBuilder =
    Box<dyn Fn(&AnyState, Option<&RawShortcuts>, &Strings, &mut Actions) -> pf::Tray>;
type DockBuilder =
    Box<dyn Fn(&AnyState, Option<&RawShortcuts>, &Strings, &mut Actions) -> pf::Menu>;

pub(crate) struct App {
    bar: Option<BarBuilder>,
    tray: Option<TrayBuilder>,
    dock: Option<DockBuilder>,
    /// The state changed since the menus were made from it.
    pub stale: bool,
    /// What choosing each item does: of the bar, the status item and the Dock, as last made, and
    /// of the ones before. A menu that is open stays as it was when it opened.
    made: [Made; 3],
    before: [VecDeque<Made>; 3],
    /// The number the next item gets.
    next_item: u32,
    /// The menus as last made, and what the host has not taken yet.
    bar_model: Option<pf::MenuBar>,
    tray_model: Option<pf::Tray>,
    dock_model: Option<pf::Menu>,
    bar_new: bool,
    tray_new: bool,
    dock_new: bool,
    pub options: WindowOptions,
    pub keep_running: bool,
    /// The window's title as the app last set it (`Act::set_title`), if it has.
    pub title: Option<String>,
    pub focus_lost: Option<Handler>,
    /// What was asked of the application, in a runtime with no host to do it.
    pub asked: Vec<AppRequest>,
}

impl Default for App {
    fn default() -> App {
        App {
            bar: None,
            tray: None,
            dock: None,
            stale: true,
            made: Default::default(),
            before: Default::default(),
            next_item: 0,
            bar_model: None,
            tray_model: None,
            dock_model: None,
            bar_new: false,
            tray_new: false,
            dock_new: false,
            options: WindowOptions::default(),
            keep_running: false,
            title: None,
            focus_lost: None,
            asked: Vec::new(),
        }
    }
}

impl App {
    /// Numbers the items of `menus`, the menu bar, the status item or the Dock's menu (`which`),
    /// as those made before when they are the same ones, and else with numbers no item had.
    fn number(&mut self, which: usize, menus: &mut [pf::Menu], actions: Actions) {
        let mut titles = Vec::new();
        for menu in &mut *menus {
            titles.push((0, menu.title.clone()));
            walk(menu, 1, &mut |depth, title, _| {
                titles.push((depth, title.to_string()))
            });
        }
        let last = &mut self.made[which];
        if titles != last.titles || actions.len() != last.actions.len() {
            let made = Made {
                first: self.next_item,
                titles,
                ..Made::default()
            };
            self.next_item = self.next_item.wrapping_add(actions.len() as u32);
            let before = &mut self.before[which];
            before.push_front(std::mem::replace(last, made));
            before.truncate(MENUS_KEPT);
        }
        last.actions = actions;
        last.chords.clear();
        let (first, chords) = (last.first, &mut last.chords);
        for menu in menus {
            walk(menu, 1, &mut |_, _, item| {
                let Some(item) = item else { return };
                item.id = item.id.wrapping_add(first);
                if which == 0
                    && let Some(key) = &item.key
                {
                    chords.push((item.id, key.clone()));
                }
            });
        }
    }

    /// The menu the item numbered `id` is in, or was in when it was opened.
    fn made_with(&self, id: u32) -> Option<(&Made, Option<Handler>)> {
        let all = self.made.iter().chain(self.before.iter().flatten());
        all.into_iter().find_map(|m| Some((m, m.action(id)?)))
    }
}

impl<S: 'static> Runtime<S> {
    /// Gives the application a menu bar, made from the state by `bar` after every change of it.
    /// Only the runtime of the first window is asked for it.
    pub fn set_menu_bar(&mut self, bar: fn(&S) -> MenuBar<S>) {
        self.core.app.bar = Some(Box::new(move |s, sc, strings, actions| {
            menubar::lower_bar(bar(downcast_ref::<S>(s)), sc, strings, actions)
        }));
        self.core.app.stale = true;
    }

    /// Gives the application an item in the system's status bar, made from the state by `tray`
    /// after every change of it (`Tray::hidden` for none). Only the runtime of the first window is
    /// asked for it.
    pub fn set_tray(&mut self, tray: fn(&S) -> Tray<S>) {
        self.core.app.tray = Some(Box::new(move |s, sc, strings, actions| {
            menubar::lower_tray(tray(downcast_ref::<S>(s)), sc, strings, actions)
        }));
        self.core.app.stale = true;
    }

    /// Gives the application's Dock icon a menu, made from the state by `dock` after every change
    /// of it: its entries are above the ones the system adds (the windows, Quit). Only the runtime
    /// of the first window is asked for it. macOS has such a menu; the desktop actions of other
    /// desktops are not set by it.
    pub fn set_dock_menu(&mut self, dock: fn(&S) -> Menu<S>) {
        self.core.app.dock = Some(Box::new(move |s, sc, strings, actions| {
            menubar::lower_dock(dock(downcast_ref::<S>(s)), sc, strings, actions)
        }));
        self.core.app.stale = true;
    }

    /// What runs when this window loses the keys (the person went to another window or program),
    /// with the state and an `Act`: a panel closes itself with `Act::close`.
    pub fn on_focus_lost(&mut self, handler: impl Fn(&mut S, &mut Act) + 'static) {
        self.core.app.focus_lost = Some(std::rc::Rc::new(move |s, a| {
            handler(downcast_mut::<S>(s), a)
        }));
    }
}

impl RuntimeCore {
    /// Makes the menus again if the state changed since they were made, and keeps for the host
    /// the ones that differ from what it has.
    fn refresh_app(&mut self) {
        if !self.app.stale {
            return;
        }
        self.app.stale = false;
        let (state, shortcuts, strings) = (&*self.state, self.shortcuts.as_ref(), &self.strings);
        let mut made: [Actions; 3] = Default::default();
        let [of_bar, of_tray, of_dock] = &mut made;
        let app = &self.app;
        let mut bar = app
            .bar
            .as_ref()
            .map(|f| f(state, shortcuts, strings, of_bar));
        let mut tray = app
            .tray
            .as_ref()
            .map(|f| f(state, shortcuts, strings, of_tray));
        let mut dock = app
            .dock
            .as_ref()
            .map(|f| f(state, shortcuts, strings, of_dock));
        let [of_bar, of_tray, of_dock] = made;
        let menus = bar.as_mut().map_or(&mut [][..], |b| &mut b.menus[..]);
        self.app.number(0, menus, of_bar);
        let menus = tray.as_mut().map(|t| &mut t.menu);
        self.app
            .number(1, menus.map_or(&mut [], std::slice::from_mut), of_tray);
        let menus = dock.as_mut();
        self.app
            .number(2, menus.map_or(&mut [], std::slice::from_mut), of_dock);
        if dock != self.app.dock_model {
            self.app.dock_new = dock.is_some();
            self.app.dock_model = dock;
        }
        if bar != self.app.bar_model {
            self.app.bar_new = bar.is_some();
            self.app.bar_model = bar;
        }
        if tray != self.app.tray_model {
            self.app.tray_new = tray.is_some();
            self.app.tray_model = tray;
        }
    }

    /// The menu bar the view of the state gives now; `None` when there is none.
    pub fn menu_bar(&mut self) -> Option<&pf::MenuBar> {
        self.refresh_app();
        self.app.bar_model.as_ref()
    }

    /// The status item the state gives now; `None` when there is none.
    pub fn tray(&mut self) -> Option<&pf::Tray> {
        self.refresh_app();
        self.app.tray_model.as_ref()
    }

    /// The menu bar, when it is not what the host was given last.
    pub(crate) fn take_menu_bar(&mut self) -> Option<pf::MenuBar> {
        self.refresh_app();
        if std::mem::take(&mut self.app.bar_new) {
            self.app.bar_model.clone()
        } else {
            None
        }
    }

    /// The status item, when it is not what the host was given last.
    pub(crate) fn take_tray(&mut self) -> Option<pf::Tray> {
        self.refresh_app();
        if std::mem::take(&mut self.app.tray_new) {
            self.app.tray_model.clone()
        } else {
            None
        }
    }

    /// The Dock icon's menu the state gives now; `None` when there is none.
    pub fn dock_menu(&mut self) -> Option<&pf::Menu> {
        self.refresh_app();
        self.app.dock_model.as_ref()
    }

    /// Chooses the item at `path` of the Dock icon's menu (the titles of its menus, if any, then
    /// of the item).
    pub fn press_dock_item(&mut self, path: &[&str]) -> bool {
        self.refresh_app();
        let app = self
            .app
            .bar_model
            .as_ref()
            .map_or_else(String::new, |b| b.app.clone());
        let found = self
            .app
            .dock_model
            .as_ref()
            .and_then(|m| m.find(&app, path));
        self.press_found(found.map(owned))
    }

    /// The Dock menu, when it is not what the host was given last.
    pub(crate) fn take_dock_menu(&mut self) -> Option<pf::Menu> {
        self.refresh_app();
        if std::mem::take(&mut self.app.dock_new) {
            self.app.dock_model.clone()
        } else {
            None
        }
    }

    /// An item the app made was chosen: runs what it stands for, as a handler runs. An item that
    /// shows a chord stands for that chord, so an `El::shortcuts` table from the focus outward
    /// that binds it answers first, as the key press would.
    pub(crate) fn menu_chosen(&mut self, id: u32) {
        self.refresh_app();
        let Some((made, action)) = self.app.made_with(id) else {
            return;
        };
        let chord = made.chords.iter().find(|(of, _)| *of == id);
        let chord = chord.map(|(_, chord)| chord.clone());
        if let Some(chord) = chord {
            self.ensure_layout();
            let focus = self.focus.and_then(|id| self.index_of(id));
            if let Some(action) = self.scoped_shortcut_action(focus, &chord) {
                self.act(|s, a| action(s, a));
                self.settle_focus();
                return;
            }
        }
        if let Some(action) = action {
            self.act(|s, a| action(s, a));
        }
    }

    /// An item of the app's menu bar that shows `chord` was chosen while this window, which is
    /// not the first, has the keys: runs this window's own shortcut for the chord, as a key press
    /// in it would. `false` when it has none, and nothing ran.
    pub(crate) fn shortcut_chosen(&mut self, chord: &weft_platform::KeyEvent) -> bool {
        self.ensure_layout();
        let focus = self.focus.and_then(|id| self.index_of(id));
        let Some(action) = self.shortcut_action(focus, chord) else {
            return false;
        };
        self.act(|s, a| action(s, a));
        self.settle_focus();
        true
    }

    /// Whether the item at `path` (the title of the menu, of any menu inside it, then of the item)
    /// can be chosen now. False when there is no such item.
    pub fn menu_item_enabled(&mut self, path: &[&str]) -> bool {
        self.refresh_app();
        let found = self.app.bar_model.as_ref().and_then(|b| b.find(path));
        self.found_enabled(found.map(owned))
    }

    /// Whether the item at `path` has a check mark. False when there is no such item.
    pub fn menu_item_checked(&mut self, path: &[&str]) -> bool {
        self.refresh_app();
        matches!(
            self.app.bar_model.as_ref().and_then(|b| b.find(path)),
            Some(pf::Found::Item(item)) if item.checked
        )
    }

    /// The chord the item at `path` shows, as a menu does (`⌘N`).
    pub fn menu_item_chord(&mut self, path: &[&str]) -> Option<String> {
        self.refresh_app();
        let key = match self.app.bar_model.as_ref()?.find(path)? {
            pf::Found::Item(item) => item.key.clone()?,
            pf::Found::Standard(s) => s.key()?,
        };
        Some(crate::shortcuts::Chord::of(&key).to_string())
    }

    fn found_enabled(&mut self, found: Option<Owned>) -> bool {
        match found {
            Some(Owned::Item { enabled, .. }) => enabled,
            Some(Owned::Standard(s)) => match s.edit() {
                Some(command) => self.can_edit(command),
                None => true,
            },
            None => false,
        }
    }

    /// Chooses the item at `path` of the menu bar, as the person does: an item of the app runs its
    /// action, an edit goes to the field that has the focus, Quit and Close Window are asked of
    /// the application and the window. False when there is no such item, it is disabled or the
    /// system alone can do it (Hide, Minimise, ...).
    pub fn press_menu(&mut self, path: &[&str]) -> bool {
        self.refresh_app();
        let found = self.app.bar_model.as_ref().and_then(|b| b.find(path));
        self.press_found(found.map(owned))
    }

    /// Chooses the item at `path` of the status item's menu (the titles of its menus, if any, then
    /// of the item).
    pub fn press_tray_item(&mut self, path: &[&str]) -> bool {
        self.refresh_app();
        let app = self
            .app
            .bar_model
            .as_ref()
            .map_or_else(String::new, |b| b.app.clone());
        let found = self
            .app
            .tray_model
            .as_ref()
            .filter(|t| t.visible)
            .and_then(|t| t.menu.find(&app, path));
        self.press_found(found.map(owned))
    }

    fn press_found(&mut self, found: Option<Owned>) -> bool {
        match found {
            Some(Owned::Item { id, enabled }) => {
                if enabled {
                    self.menu_chosen(id);
                }
                enabled
            }
            Some(Owned::Standard(s)) => match s {
                Standard::Quit => {
                    self.ask_app(AppRequest::Quit);
                    true
                }
                Standard::CloseWindow => {
                    self.close_by_person();
                    true
                }
                other => match other.edit() {
                    Some(command) => self.can_edit(command) && self.edit(command),
                    None => false,
                },
            },
            None => false,
        }
    }

    /// Asks the application to do something: the host does it, or, with none, it is kept.
    pub(crate) fn ask_app(&mut self, request: AppRequest) {
        let Some(host) = &self.children.host else {
            // With no host nobody else asks `on_quit`.
            if request == AppRequest::Quit && !self.request_quit(weft_platform::QuitReason::User) {
                return;
            }
            self.app.asked.push(request);
            return;
        };
        match request {
            AppRequest::Quit => host.quit(),
            AppRequest::ShowMain => host.show_main(),
            AppRequest::BringForward(id) => host.bring_forward(id),
            AppRequest::Badge(label) => host.set_badge(label),
        }
    }

    /// What was asked of the application so far and not taken (`take_app_requests`), oldest
    /// first.
    pub fn app_requests(&self) -> &[AppRequest] {
        &self.app.asked
    }

    /// What was asked of the application (`Act::quit`, `Act::set_badge`, `Act::show_main_window`, `Act::bring_window_forward`)
    /// by a runtime with no host to do it, oldest first.
    pub fn take_app_requests(&mut self) -> Vec<AppRequest> {
        std::mem::take(&mut self.app.asked)
    }

    /// How the window looks and appears when it opens: its level, frame, whether it activates the
    /// application, and where it is put. Set before the window is opened.
    pub fn set_window_options(&mut self, options: WindowOptions) {
        self.app.options = options;
    }

    /// Returns the configured window creation options.
    pub fn window_options(&self) -> &WindowOptions {
        &self.app.options
    }

    /// Whether the application runs on when its first window is closed, until it is asked to
    /// quit. The first window's runtime says; the window comes back when the system asks the
    /// application to reopen (a click on the Dock icon) or `Act::show_main_window` is run.
    pub fn set_keep_running(&mut self, keep: bool) {
        self.app.keep_running = keep;
    }

    /// Returns whether the application stays running after its first window closes.
    pub fn keeps_running(&self) -> bool {
        self.app.keep_running
    }

    /// The window gained or lost the keys (`WindowInfo::focused`). Losing them ends a drag that
    /// selects text, which stays selected, and runs the handler of `on_focus_lost`.
    pub fn window_focus(&mut self, focused: bool) {
        self.set_window_info(WindowInfo {
            focused,
            ..self.window_info().clone()
        });
        if !focused {
            self.end_select_drag();
            if let Some(handler) = self.app.focus_lost.clone() {
                self.act(|s, a| handler(s, a));
            }
        }
    }
}

/// What `find` found, with nothing borrowed from the menus.
enum Owned {
    Item { id: u32, enabled: bool },
    Standard(Standard),
}

fn owned(found: pf::Found<'_>) -> Owned {
    match found {
        pf::Found::Item(item) => Owned::Item {
            id: item.id,
            enabled: item.enabled,
        },
        pf::Found::Standard(s) => Owned::Standard(s),
    }
}
