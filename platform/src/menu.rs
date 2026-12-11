//! Native menus: the menu bar of the application and the menu of an item in the system's status
//! bar.
//!
//! A scene describes a menu as a value (`MenuBar`, `Menu`, `Entry`, `Item`) and the host puts it
//! in the system's menu bar; when the description changes the host puts the new one in. An item
//! the app made (`Item`) carries a number the scene gave it; choosing it tells the scene that
//! number (`Scene::menu_chosen`). The items the system has a meaning for (`Standard`: Hide, Quit,
//! Copy, Minimise, ...) are named and the system does them: the ones that edit text (`Undo`,
//! `Redo`, `Cut`, `Copy`, `Paste`, `Select All`) go to the window that has the keys and, from its
//! view, to the scene as `Scene::edit`, and the system asks the scene whether each is possible
//! (`Scene::can_edit`) to enable or disable the item.
//!
//! A key chord is shown by the menu and handled by it: the key never reaches the window when the
//! chord is an item's. (Off macOS the host does the handling; the menu only shows the chord.) Only a chord with Command is given to the menu, because a chord with no
//! Command would be taken from the text the person is typing.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use weft_catalog::{Catalog, ENGINE_ENGLISH, Message as CatalogMessage};

use crate::scene::{EditCommand, KeyEvent};

/// English defaults for toolkit menu strings, parsed once from [`weft_catalog::ENGINE_ENGLISH`].
static ENGLISH: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    Catalog::parse("en", ENGINE_ENGLISH)
        .expect("the toolkit's catalog is JSON that `weft-catalog` tests")
        .messages
        .into_iter()
        .filter_map(|(k, m)| match m {
            CatalogMessage::Text(t) => Some((k, t)),
            CatalogMessage::Forms(_) => None,
        })
        .collect()
});

fn english(key: &'static str) -> &'static str {
    ENGLISH.get(key).map_or(key, String::as_str)
}

/// An item the system knows what to do with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Standard {
    /// Opens the standard About panel for the application.
    About,
    /// The system's Services submenu: what other programs offer to do with the selection.
    Services,
    /// Hides the application.
    Hide,
    /// Hides all other applications.
    HideOthers,
    /// Shows all hidden applications.
    ShowAll,
    /// Quits the application.
    Quit,
    /// Undoes the last edit.
    Undo,
    /// Redoes the last undone edit.
    Redo,
    /// Cuts the current selection to the clipboard.
    Cut,
    /// Copies the current selection to the clipboard.
    Copy,
    /// Pastes from the clipboard.
    Paste,
    /// Selects all content in the active control.
    SelectAll,
    /// Toggles full-screen mode on the active window.
    EnterFullScreen,
    /// Minimizes the active window.
    Minimise,
    /// Zooms or maximizes the active window.
    Zoom,
    /// Closes the active window.
    CloseWindow,
    /// Brings all windows of the application to the front.
    BringAllToFront,
}

impl Standard {
    /// Every standard menu item, in canonical order.
    pub const ALL: [Standard; 17] = [
        Standard::About,
        Standard::Services,
        Standard::Hide,
        Standard::HideOthers,
        Standard::ShowAll,
        Standard::Quit,
        Standard::Undo,
        Standard::Redo,
        Standard::Cut,
        Standard::Copy,
        Standard::Paste,
        Standard::SelectAll,
        Standard::EnterFullScreen,
        Standard::Minimise,
        Standard::Zoom,
        Standard::CloseWindow,
        Standard::BringAllToFront,
    ];

    /// The catalog key for the item's title in [`weft_catalog::ENGINE_ENGLISH`].
    pub fn catalog_key(self) -> &'static str {
        match self {
            Standard::About => "menu.about",
            Standard::Services => "menu.services",
            Standard::Hide => "menu.hide",
            Standard::HideOthers => "menu.hide_others",
            Standard::ShowAll => "menu.show_all",
            Standard::Quit => "menu.quit",
            Standard::Undo => "edit.undo",
            Standard::Redo => "edit.redo",
            Standard::Cut => "edit.cut",
            Standard::Copy => "edit.copy",
            Standard::Paste => "edit.paste",
            Standard::SelectAll => "edit.select_all",
            Standard::EnterFullScreen => "menu.enter_full_screen",
            Standard::Minimise => "menu.minimise",
            Standard::Zoom => "menu.zoom",
            Standard::CloseWindow => "menu.close_window",
            Standard::BringAllToFront => "menu.bring_all_to_front",
        }
    }

    /// What the item says in English (from [`weft_catalog::ENGINE_ENGLISH`]); `app` is the name of
    /// the application.
    pub fn title(self, app: &str) -> String {
        self.title_with(app, |_| None)
    }

    /// What the item says using `lookup` to resolve [`Self::catalog_key`]; keys where `lookup`
    /// returns `None` fall back to English, and `{app}` is replaced by `app`.
    pub fn title_with<'a>(
        self,
        app: &str,
        lookup: impl FnOnce(&'static str) -> Option<&'a str>,
    ) -> String {
        let key = self.catalog_key();
        let template = lookup(key).unwrap_or_else(|| english(key));
        if template.contains("{app}") {
            template.replace("{app}", app)
        } else {
            template.to_string()
        }
    }

    /// The chord the system gives the item.
    pub fn key(self) -> Option<KeyEvent> {
        let cmd = |k: &str| Some(KeyEvent::new(k).cmd());
        match self {
            Standard::Hide => cmd("h"),
            Standard::HideOthers => Some(KeyEvent::new("h").cmd().alt()),
            Standard::Quit => cmd("q"),
            Standard::Undo => cmd("z"),
            Standard::Redo => Some(KeyEvent::new("z").cmd().shift()),
            Standard::Cut => cmd("x"),
            Standard::Copy => cmd("c"),
            Standard::Paste => cmd("v"),
            Standard::SelectAll => cmd("a"),
            Standard::EnterFullScreen => Some(KeyEvent::new("f").cmd().ctrl()),
            Standard::Minimise => cmd("m"),
            Standard::CloseWindow => cmd("w"),
            Standard::About
            | Standard::Services
            | Standard::ShowAll
            | Standard::Zoom
            | Standard::BringAllToFront => None,
        }
    }

    /// The edit the item is, for the ones that edit text.
    pub fn edit(self) -> Option<EditCommand> {
        match self {
            Standard::Undo => Some(EditCommand::Undo),
            Standard::Redo => Some(EditCommand::Redo),
            Standard::Cut => Some(EditCommand::Cut),
            Standard::Copy => Some(EditCommand::Copy),
            Standard::Paste => Some(EditCommand::Paste),
            Standard::SelectAll => Some(EditCommand::SelectAll),
            _ => None,
        }
    }

    /// The name of the action the system sends for the item, as the system names it. `None` for
    /// an item that opens a menu and sends nothing (`Services`).
    pub fn selector(self) -> Option<&'static str> {
        Some(match self {
            Standard::Services => return None,
            Standard::About => "orderFrontStandardAboutPanel:",
            Standard::Hide => "hide:",
            Standard::HideOthers => "hideOtherApplications:",
            Standard::ShowAll => "unhideAllApplications:",
            Standard::Quit => "terminate:",
            Standard::Undo => "undo:",
            Standard::Redo => "redo:",
            Standard::Cut => "cut:",
            Standard::Copy => "copy:",
            Standard::Paste => "paste:",
            Standard::SelectAll => "selectAll:",
            Standard::EnterFullScreen => "toggleFullScreen:",
            Standard::Minimise => "performMiniaturize:",
            Standard::Zoom => "performZoom:",
            Standard::CloseWindow => "performClose:",
            Standard::BringAllToFront => "arrangeInFront:",
        })
    }
}

/// An item of an app: `id` is what the scene is told when it is chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Scene-defined identifier reported to `Scene::menu_chosen`.
    pub id: u32,
    /// Label displayed for the menu item.
    pub title: String,
    /// The chord shown and handled by the menu; see the module's note on Command.
    pub key: Option<KeyEvent>,
    /// Whether the item can be chosen.
    pub enabled: bool,
    /// Whether the item displays a checkmark.
    pub checked: bool,
}

/// One entry inside a [`Menu`].
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// An application-defined menu item.
    Item(Item),
    /// A system-defined standard menu item.
    Standard(Standard),
    /// A horizontal divider between menu entries.
    Separator,
    /// A nested submenu.
    Submenu(Menu),
    /// Where the system lists the application's windows, which it keeps up to date (macOS; the
    /// menu that has this is the Window menu). Elsewhere it is nothing.
    Windows,
}

/// Localized title templates for [`Standard`] menu items.
///
/// Templates use `{app}` where the application's name goes (`About`, `Hide`, `Quit`). Any item
/// absent from the table falls back to English from [`weft_catalog::ENGINE_ENGLISH`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StandardTitles(BTreeMap<Standard, String>);

impl StandardTitles {
    /// Builds a table by looking up each [`Standard::catalog_key`]; keys where `lookup` returns
    /// `None` fall back to English.
    pub fn from_lookup<'a>(lookup: impl Fn(&'static str) -> Option<&'a str>) -> Self {
        let mut map = BTreeMap::new();
        for item in Standard::ALL {
            if let Some(template) = lookup(item.catalog_key()) {
                map.insert(item, template.to_string());
            }
        }
        Self(map)
    }

    /// Sets the title template for `item`.
    pub fn with(mut self, item: Standard, template: impl Into<String>) -> Self {
        self.0.insert(item, template.into());
        self
    }

    /// Resolves the localized title for `item` with `{app}` replaced by `app`, falling back to
    /// English when `item` is not in the table.
    pub fn title(&self, item: Standard, app: &str) -> String {
        item.title_with(app, |_| self.0.get(&item).map(String::as_str))
    }

    /// Whether no localized templates are stored.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A titled menu containing ordered entries.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Menu {
    /// Title shown for the menu or submenu.
    pub title: String,
    /// Entries contained in the menu.
    pub entries: Vec<Entry>,
    /// Localized title templates for [`Standard`] items in this menu; absent items fall back to
    /// English.
    pub standard_titles: StandardTitles,
}

/// The menu bar: its menus from left to right after the application's own, which is first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuBar {
    /// The name of the application, in the titles of its standard items.
    pub app: String,
    /// Top-level menus in left-to-right order.
    pub menus: Vec<Menu>,
    /// Localized title templates for [`Standard`] items across the bar; absent items fall back to
    /// English.
    pub standard_titles: StandardTitles,
}

impl Menu {
    /// Whether the menu has no entry.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Resolves the displayed title for a [`Standard`] item in this menu.
    pub fn title_of(&self, item: Standard, app: &str) -> String {
        self.standard_titles.title(item, app)
    }

    /// The item with the titles in `path` (a submenu's title for each step but the last), when it
    /// is there. A standard item is found by its title, `app` filled in.
    pub fn find(&self, app: &str, path: &[&str]) -> Option<Found<'_>> {
        self.find_with(app, &self.standard_titles, path)
    }

    /// Like [`Self::find`], resolving standard item titles through `titles`.
    pub fn find_with(
        &self,
        app: &str,
        titles: &StandardTitles,
        path: &[&str],
    ) -> Option<Found<'_>> {
        let (first, rest) = path.split_first()?;
        for entry in &self.entries {
            match entry {
                Entry::Item(i) if rest.is_empty() && i.title == *first => {
                    return Some(Found::Item(i));
                }
                Entry::Standard(s) if rest.is_empty() && titles.title(*s, app) == *first => {
                    return Some(Found::Standard(*s));
                }
                Entry::Submenu(m) if !rest.is_empty() && m.title == *first => {
                    let sub_titles = if m.standard_titles.is_empty() {
                        titles
                    } else {
                        &m.standard_titles
                    };
                    return m.find_with(app, sub_titles, rest);
                }
                _ => {}
            }
        }
        None
    }
}

impl MenuBar {
    /// Resolves the displayed title for a [`Standard`] item in this menu bar.
    pub fn title_of(&self, item: Standard) -> String {
        self.standard_titles.title(item, &self.app)
    }

    /// The chord the item numbered `id` shows, in this bar or any menu inside it.
    pub fn chord_of(&self, id: u32) -> Option<&KeyEvent> {
        fn walk(menu: &Menu, id: u32) -> Option<&KeyEvent> {
            menu.entries.iter().find_map(|entry| match entry {
                Entry::Item(item) if item.id == id => item.key.as_ref(),
                Entry::Submenu(sub) => walk(sub, id),
                _ => None,
            })
        }
        self.menus.iter().find_map(|menu| walk(menu, id))
    }

    /// The item at `path`, the title of a menu first.
    pub fn find(&self, path: &[&str]) -> Option<Found<'_>> {
        let (first, rest) = path.split_first()?;
        let menu = self.menus.iter().find(|m| m.title == *first)?;
        let titles = if menu.standard_titles.is_empty() {
            &self.standard_titles
        } else {
            &menu.standard_titles
        };
        menu.find_with(&self.app, titles, rest)
    }
}

/// What `find` found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Found<'a> {
    /// Matched an application-defined [`Item`].
    Item(&'a Item),
    /// Matched a [`Standard`] menu item.
    Standard(Standard),
}

/// The item the system shows for the application in the status bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tray {
    /// Whether the item is in the status bar at all.
    pub visible: bool,
    /// Text shown in the status bar, with or after the icon.
    pub title: Option<String>,
    /// A PNG, drawn as a template image (the system colours it for the menu bar), 18 pt high.
    pub icon: Option<Vec<u8>>,
    /// Hover tooltip text for the status bar item.
    pub tooltip: Option<String>,
    /// What a press opens: its entries only (the title is not shown).
    pub menu: Menu,
}

// ---- Key equivalents ----

/// The bits of the modifier mask a menu item takes.
#[cfg(any(target_os = "macos", test))]
pub(crate) const MASK_SHIFT: usize = 1 << 17;
#[cfg(any(target_os = "macos", test))]
pub(crate) const MASK_CONTROL: usize = 1 << 18;
#[cfg(any(target_os = "macos", test))]
pub(crate) const MASK_OPTION: usize = 1 << 19;
#[cfg(any(target_os = "macos", test))]
pub(crate) const MASK_COMMAND: usize = 1 << 20;

/// The key equivalent a menu item has for `chord`: the character the system names the key by
/// and the modifier mask. `None` when the menu is not to have the chord: it has no Command.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn key_equivalent(chord: &KeyEvent) -> Option<(String, usize)> {
    if !chord.mods.cmd {
        return None;
    }
    // The private-use characters the system names the function keys by.
    let function = |n: u32| char::from_u32(0xF700 + n).map(String::from);
    let key = match chord.key.as_str() {
        "Enter" => "\r".to_string(),
        "Escape" => "\u{1b}".to_string(),
        "Tab" => "\t".to_string(),
        "Space" => " ".to_string(),
        "Backspace" => "\u{7f}".to_string(),
        "Delete" => function(0x28)?,
        "ArrowUp" => function(0)?,
        "ArrowDown" => function(1)?,
        "ArrowLeft" => function(2)?,
        "ArrowRight" => function(3)?,
        "Home" => function(0x29)?,
        "End" => function(0x2B)?,
        "PageUp" => function(0x2C)?,
        "PageDown" => function(0x2D)?,
        k => {
            if let Some(n) = k
                .strip_prefix('F')
                .and_then(|n| n.parse::<u32>().ok())
                .filter(|n| (1..=12).contains(n))
            {
                function(3 + n)?
            } else if k.chars().count() == 1 {
                k.to_lowercase()
            } else {
                return None;
            }
        }
    };
    let mut mask = MASK_COMMAND;
    if chord.mods.shift {
        mask |= MASK_SHIFT;
    }
    if chord.mods.ctrl {
        mask |= MASK_CONTROL;
    }
    if chord.mods.alt {
        mask |= MASK_OPTION;
    }
    Some((key, mask))
}

// ---- The system's menu ----

/// Tells the host which item was chosen. Set once by the host; the system calls it on the main
/// thread, between the events of the loop.
pub(crate) type Chosen = std::sync::Arc<dyn Fn(u32) + Send + Sync>;

/// Sets what is told which item was chosen, whether of the menu bar or of a status item.
pub(crate) fn on_chosen(chosen: Chosen) {
    imp::on_chosen(chosen);
}

thread_local! {
    /// The chord each item of the installed menu bar shows, by the item's number.
    static CHORDS: std::cell::RefCell<std::collections::HashMap<u32, KeyEvent>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The chords the items of `bar` show, by their numbers: the items that have none are not in it.
pub(crate) fn chords_of(bar: &MenuBar) -> std::collections::HashMap<u32, KeyEvent> {
    fn walk(menu: &Menu, out: &mut std::collections::HashMap<u32, KeyEvent>) {
        for entry in &menu.entries {
            match entry {
                Entry::Item(Item {
                    id, key: Some(key), ..
                }) => {
                    out.insert(*id, key.clone());
                }
                Entry::Submenu(sub) => walk(sub, out),
                _ => {}
            }
        }
    }
    let mut out = std::collections::HashMap::new();
    for menu in &bar.menus {
        walk(menu, &mut out);
    }
    out
}

/// The chord the item of the installed menu bar with this number shows. `None` for an item with
/// none, and for one that is not in the bar (an item of the status item's menu, say).
pub(crate) fn chord_of(id: u32) -> Option<KeyEvent> {
    CHORDS.with(|c| c.borrow().get(&id).cloned())
}

/// Puts `bar` in the system's menu bar in the place of what was there.
pub(crate) fn install(bar: &MenuBar) {
    CHORDS.with(|c| *c.borrow_mut() = chords_of(bar));
    #[cfg(not(target_os = "macos"))]
    ACCELERATORS.with(|t| *t.borrow_mut() = accelerators_of(bar));
    imp::install(bar);
}

#[cfg(target_os = "macos")]
pub(crate) use imp::menu_for;

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};

    use objc2::ClassType;
    use objc2::declare::ClassBuilder;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject, Sel};
    use objc2::{msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSControlStateValueOn, NSEventModifierFlags, NSMenu, NSMenuItem,
    };
    use objc2_foundation::{MainThreadMarker, NSString};

    use super::{
        Chosen, Entry, Item, Menu, MenuBar, Standard, StandardTitles, english, key_equivalent,
    };

    /// What the system calls when an item of the app is chosen.
    static CHOSEN: Mutex<Option<Chosen>> = Mutex::new(None);

    thread_local! {
        /// Whether each item of the app is enabled, by its number: what the system asks before it
        /// shows an item or takes its chord.
        static ENABLED: RefCell<HashMap<u32, bool>> = RefCell::new(HashMap::new());
        static TARGET: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    }

    static CLASS: LazyLock<&'static AnyClass> = LazyLock::new(|| {
        let mut b = ClassBuilder::new(c"WeftMenuTarget", NSObject::class())
            .expect("the menu target class is made once");
        // SAFETY: the functions have the arguments and results their selectors have.
        unsafe {
            b.add_method(
                sel!(weftItemChosen:),
                item_chosen as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject),
            );
            b.add_method(
                sel!(validateMenuItem:),
                validate as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool,
            );
        }
        b.register()
    });

    /// The one object that is the target of every item of the app.
    pub(crate) fn target() -> Retained<AnyObject> {
        TARGET.with(|t| {
            t.borrow_mut()
                .get_or_insert_with(|| {
                    // SAFETY: a plain `new` of the class made above.
                    unsafe { msg_send![*CLASS, new] }
                })
                .clone()
        })
    }

    extern "C" fn item_chosen(_: *mut AnyObject, _: Sel, sender: *mut AnyObject) {
        if sender.is_null() {
            return;
        }
        // SAFETY: `sender` is non-null and the system passes the item that was chosen.
        let tag: isize = unsafe { msg_send![&*sender, tag] };
        let chosen = CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let (Some(chosen), Ok(id)) = (chosen, u32::try_from(tag)) {
            chosen(id);
        }
    }

    extern "C" fn validate(_: *mut AnyObject, _: Sel, item: *mut AnyObject) -> Bool {
        if item.is_null() {
            return Bool::NO;
        }
        // SAFETY: `item` is non-null and the system passes the item to validate.
        let tag: isize = unsafe { msg_send![&*item, tag] };
        let on = u32::try_from(tag)
            .ok()
            .and_then(|id| ENABLED.with(|e| e.borrow().get(&id).copied()))
            .unwrap_or(true);
        Bool::new(on)
    }

    fn string_item(
        mtm: MainThreadMarker,
        title: &str,
        action: Option<Sel>,
        key: Option<(String, usize)>,
    ) -> Retained<NSMenuItem> {
        let (chars, mask) = key.unzip();
        // SAFETY: a new item with a title, an action and a key equivalent.
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                mtm.alloc(),
                &NSString::from_str(title),
                action,
                &NSString::from_str(chars.as_deref().unwrap_or("")),
            )
        };
        if let Some(mask) = mask {
            item.setKeyEquivalentModifierMask(NSEventModifierFlags::from_bits_retain(mask));
        }
        item
    }

    fn app_item(mtm: MainThreadMarker, item: &Item) -> Retained<NSMenuItem> {
        let key = item.key.as_ref().and_then(key_equivalent);
        let made = string_item(mtm, &item.title, Some(sel!(weftItemChosen:)), key);
        // SAFETY: the target outlives the item: it is kept for the life of the thread.
        unsafe {
            made.setTarget(Some(&target()));
            made.setTag(item.id as isize);
        }
        if item.checked {
            made.setState(NSControlStateValueOn);
        }
        ENABLED.with(|e| e.borrow_mut().insert(item.id, item.enabled));
        made
    }

    /// The Services item: its submenu is empty, and is the menu the system fills with what
    /// other programs offer for the selection.
    fn services_item(
        mtm: MainThreadMarker,
        app: &str,
        titles: &StandardTitles,
    ) -> Retained<NSMenuItem> {
        let title = titles.title(Standard::Services, app);
        let item = string_item(mtm, &title, None, None);
        let sub = NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str(&title));
        item.setSubmenu(Some(&sub));
        NSApplication::sharedApplication(mtm).setServicesMenu(Some(&sub));
        item
    }

    fn fill(
        mtm: MainThreadMarker,
        menu: &NSMenu,
        app: &str,
        titles: &StandardTitles,
        entries: &[Entry],
    ) {
        for entry in entries {
            let made = match entry {
                Entry::Item(item) => app_item(mtm, item),
                Entry::Standard(Standard::Services) => services_item(mtm, app, titles),
                Entry::Standard(s) => string_item(
                    mtm,
                    &titles.title(*s, app),
                    s.selector()
                        .and_then(|n| std::ffi::CString::new(n).ok())
                        .map(|c| Sel::register(&c)),
                    s.key().as_ref().and_then(key_equivalent),
                ),
                Entry::Separator => NSMenuItem::separatorItem(mtm),
                // The system adds the list of windows to the menu that is the windows menu.
                Entry::Windows => continue,
                Entry::Submenu(sub) => {
                    let item = string_item(mtm, &sub.title, None, None);
                    item.setSubmenu(Some(&menu_for(mtm, app, titles, sub)));
                    item
                }
            };
            menu.addItem(&made);
        }
    }

    /// The system's menu for `menu`.
    pub(crate) fn menu_for(
        mtm: MainThreadMarker,
        app: &str,
        titles: &StandardTitles,
        menu: &Menu,
    ) -> Retained<NSMenu> {
        let active = if menu.standard_titles.is_empty() {
            titles
        } else {
            &menu.standard_titles
        };
        let made = NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str(&menu.title));
        fill(mtm, &made, app, active, &menu.entries);
        made
    }

    pub(super) fn on_chosen(chosen: Chosen) {
        *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(chosen);
    }

    pub(super) fn install(bar: &MenuBar) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(mtm);
        let root = NSMenu::new(mtm);
        let mut windows = None;
        for menu in &bar.menus {
            let item = string_item(mtm, &menu.title, None, None);
            let sub = menu_for(mtm, &bar.app, &bar.standard_titles, menu);
            item.setSubmenu(Some(&sub));
            root.addItem(&item);
            if menu.entries.contains(&Entry::Windows) || menu.title == english("menu.window") {
                windows = Some(sub);
            }
        }
        app.setMainMenu(Some(&root));
        app.setWindowsMenu(windows.as_deref());
    }

    #[cfg(test)]
    mod mac_tests {
        use super::*;

        #[test]
        fn objc_callbacks_ignore_null_sender_and_item() {
            item_chosen(
                std::ptr::null_mut(),
                sel!(weftItemChosen:),
                std::ptr::null_mut(),
            );
            assert_eq!(
                validate(
                    std::ptr::null_mut(),
                    sel!(validateMenuItem:),
                    std::ptr::null_mut(),
                ),
                Bool::NO
            );
        }
    }
}

#[cfg(target_os = "windows")]
use crate::desktop::win_menu as imp;

/// The system has no menu bar a program fills, or this program does not: the chords of the
/// items are all there is of them.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    use super::{Chosen, MenuBar};

    pub(super) fn on_chosen(_: Chosen) {}

    pub(super) fn install(_: &MenuBar) {}
}

/// Gives `window` the menu bar, on the systems whose menu bar is a part of the window.
pub(crate) fn attach(window: &winit::window::Window) {
    #[cfg(target_os = "windows")]
    imp::attach(window);
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

/// Takes the menu bar from `window`, which is closing.
pub(crate) fn detach(window: &winit::window::Window) {
    #[cfg(target_os = "windows")]
    imp::detach(window);
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

// ---- Shortcuts the host handles ----
//
// Off macOS the menu does not take the chords of its items (a Windows menu would need the
// accelerator tables of a message loop the window library owns), so the host matches the key
// presses itself. The items the system has a meaning for are the host's too: it answers them
// with numbers of its own, above the ones a scene makes.

/// The number of the first standard item; the others follow in the order of [`Standard::ALL`].
#[cfg(any(not(target_os = "macos"), test))]
const STANDARD_BASE: u32 = 0xFFFF_FF00;

/// The number the host gives a standard item.
#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn standard_id(item: Standard) -> u32 {
    let at = Standard::ALL.iter().position(|s| *s == item).unwrap_or(0);
    STANDARD_BASE + at as u32
}

/// The standard item a number from `standard_id` stands for.
#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn standard_of(id: u32) -> Option<Standard> {
    let at = id.checked_sub(STANDARD_BASE)?;
    Standard::ALL.get(at as usize).copied()
}

/// Whether the host does the standard item: the ones about the application as macOS keeps it
/// (Hide, Services, the whole-application About) mean nothing elsewhere.
#[cfg(target_os = "windows")]
pub(crate) fn host_does(item: Standard) -> bool {
    !matches!(
        item,
        Standard::About
            | Standard::Services
            | Standard::Hide
            | Standard::HideOthers
            | Standard::ShowAll
            | Standard::BringAllToFront
    )
}

/// The chord as a person reads it on a menu: `Ctrl+Shift+K`.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn chord_text(chord: &KeyEvent) -> String {
    let mut out = String::new();
    if chord.mods.cmd || chord.mods.ctrl {
        out.push_str("Ctrl+");
    }
    if chord.mods.alt {
        out.push_str("Alt+");
    }
    if chord.mods.shift {
        out.push_str("Shift+");
    }
    if chord.key.chars().count() == 1 {
        out.push_str(&chord.key.to_uppercase());
    } else {
        out.push_str(&chord.key);
    }
    out
}

/// What a menu shows for an item: its title and, after a tab (a menu of Windows sets what
/// follows the tab at the right), its chord.
#[cfg(target_os = "windows")]
pub(crate) fn label(title: &str, chord: Option<&KeyEvent>) -> String {
    let title = title.replace('&', "&&");
    match chord {
        Some(c) => format!("{title}\t{}", chord_text(c)),
        None => title,
    }
}

#[cfg(not(target_os = "macos"))]
thread_local! {
    /// The chords the host answers, with the number of the item each is for.
    static ACCELERATORS: std::cell::RefCell<Vec<(KeyEvent, u32)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The chords of `bar` the host answers: those of its items and of the standard items the host
/// does with a chord of their own (Quit, Close Window). Only a chord with the shortcut key is
/// taken, so that none is taken from the text the person types.
#[cfg(any(not(target_os = "macos"), test))]
fn accelerators_of(bar: &MenuBar) -> Vec<(KeyEvent, u32)> {
    fn walk(menu: &Menu, out: &mut Vec<(KeyEvent, u32)>) {
        for entry in &menu.entries {
            match entry {
                Entry::Item(Item {
                    id,
                    key: Some(key),
                    enabled: true,
                    ..
                }) if key.mods.cmd => out.push((key.clone(), *id)),
                Entry::Standard(s @ (Standard::Quit | Standard::CloseWindow)) => {
                    if let Some(key) = s.key() {
                        out.push((key, standard_id(*s)));
                    }
                }
                Entry::Submenu(sub) => walk(sub, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for menu in &bar.menus {
        walk(menu, &mut out);
    }
    out
}

/// The number of the item of the installed menu bar that `key` is the chord of, if any.
#[cfg(not(target_os = "macos"))]
pub(crate) fn accelerator(key: &KeyEvent) -> Option<u32> {
    let same = |a: &KeyEvent| a.mods == key.mods && a.key.eq_ignore_ascii_case(&key.key);
    ACCELERATORS.with(|t| t.borrow().iter().find(|(k, _)| same(k)).map(|(_, id)| *id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u32, title: &str) -> Entry {
        Entry::Item(Item {
            id,
            title: title.into(),
            key: None,
            enabled: true,
            checked: false,
        })
    }

    #[test]
    fn standard_items_have_their_titles_chords_and_actions() {
        assert_eq!(Standard::Quit.title("Chat"), "Quit Chat");
        assert_eq!(Standard::Hide.title("Chat"), "Hide Chat");
        assert_eq!(Standard::Quit.key(), Some(KeyEvent::new("q").cmd()));
        assert_eq!(
            Standard::HideOthers.key(),
            Some(KeyEvent::new("h").cmd().alt())
        );
        assert_eq!(Standard::Redo.key(), Some(KeyEvent::new("z").cmd().shift()));
        assert_eq!(Standard::About.key(), None);
        assert_eq!(Standard::Quit.selector(), Some("terminate:"));
        assert_eq!(Standard::CloseWindow.selector(), Some("performClose:"));
        // Services opens the system's menu of services and sends no action.
        assert_eq!(Standard::Services.title("Chat"), "Services");
        assert_eq!(Standard::Services.selector(), None);
        assert_eq!(Standard::Services.key(), None);
        assert_eq!(Standard::Services.edit(), None);
        assert_eq!(Standard::Copy.edit(), Some(EditCommand::Copy));
        assert_eq!(Standard::Quit.edit(), None);
        // Every standard item that edits is a cut, copy, paste, undo, redo or select all.
        for s in [
            Standard::Undo,
            Standard::Redo,
            Standard::Cut,
            Standard::Copy,
            Standard::Paste,
            Standard::SelectAll,
        ] {
            assert!(s.edit().is_some() && s.key().is_some());
        }
    }

    #[test]
    fn a_chord_becomes_a_key_equivalent_only_with_command() {
        assert_eq!(
            key_equivalent(&KeyEvent::new("k").cmd()),
            Some(("k".into(), MASK_COMMAND))
        );
        // A capital is the lower case letter with Shift in the mask.
        assert_eq!(
            key_equivalent(&KeyEvent::new("K").cmd().shift()),
            Some(("k".into(), MASK_COMMAND | MASK_SHIFT))
        );
        assert_eq!(
            key_equivalent(&KeyEvent::new(",").cmd()),
            Some((",".into(), MASK_COMMAND))
        );
        assert_eq!(
            key_equivalent(&KeyEvent::new("h").cmd().alt()),
            Some(("h".into(), MASK_COMMAND | MASK_OPTION))
        );
        assert_eq!(
            key_equivalent(&KeyEvent::new("f").cmd().ctrl()),
            Some(("f".into(), MASK_COMMAND | MASK_CONTROL))
        );
        assert_eq!(
            key_equivalent(&KeyEvent::new("Enter").cmd()),
            Some(("\r".into(), MASK_COMMAND))
        );
        assert_eq!(
            key_equivalent(&KeyEvent::new("ArrowLeft").cmd()),
            Some(("\u{f702}".into(), MASK_COMMAND))
        );
        assert_eq!(
            key_equivalent(&KeyEvent::new("F1").cmd()),
            Some(("\u{f704}".into(), MASK_COMMAND))
        );
        assert_eq!(
            key_equivalent(&KeyEvent::new("F12").cmd()),
            Some(("\u{f70f}".into(), MASK_COMMAND))
        );
        // Without Command the chord would take the keys of a text field.
        assert_eq!(key_equivalent(&KeyEvent::new("k")), None);
        assert_eq!(key_equivalent(&KeyEvent::new("k").ctrl()), None);
        assert_eq!(key_equivalent(&KeyEvent::new("Enter")), None);
        assert_eq!(key_equivalent(&KeyEvent::new("Nonsense").cmd()), None);
    }

    #[test]
    fn the_chords_of_the_bar_are_found_by_the_numbers_of_its_items() {
        let with = |id, key: Option<KeyEvent>| {
            Entry::Item(Item {
                id,
                title: format!("item {id}"),
                key,
                enabled: true,
                checked: false,
            })
        };
        let bar = MenuBar {
            app: "Chat".into(),
            menus: vec![
                Menu {
                    title: "File".into(),
                    entries: vec![
                        with(0, Some(KeyEvent::new("n").cmd())),
                        with(1, None),
                        Entry::Submenu(Menu {
                            title: "Open Recent".into(),
                            entries: vec![with(2, Some(KeyEvent::new("o").cmd().shift()))],
                            ..Menu::default()
                        }),
                        Entry::Standard(Standard::Quit),
                    ],
                    ..Menu::default()
                },
                Menu {
                    title: "View".into(),
                    entries: vec![with(5, Some(KeyEvent::new("g").cmd()))],
                    ..Menu::default()
                },
            ],
            ..MenuBar::default()
        };
        let chords = chords_of(&bar);
        assert_eq!(chords.len(), 3);
        assert_eq!(chords[&0], KeyEvent::new("n").cmd());
        assert_eq!(chords[&2], KeyEvent::new("o").cmd().shift());
        assert_eq!(chords[&5], KeyEvent::new("g").cmd());
        assert!(!chords.contains_key(&1), "no chord");
        // What is installed is what is asked for, and a new bar replaces it.
        install(&bar);
        assert_eq!(chord_of(2), Some(KeyEvent::new("o").cmd().shift()));
        assert_eq!(chord_of(1), None);
        assert_eq!(chord_of(99), None);
        install(&MenuBar::default());
        assert_eq!(chord_of(2), None);
    }

    #[test]
    fn items_are_found_by_the_titles_on_the_way_to_them() {
        let bar = MenuBar {
            app: "Chat".into(),
            menus: vec![
                Menu {
                    title: "Chat".into(),
                    entries: vec![Entry::Standard(Standard::Quit)],
                    ..Menu::default()
                },
                Menu {
                    title: "File".into(),
                    entries: vec![
                        item(1, "New"),
                        Entry::Separator,
                        Entry::Submenu(Menu {
                            title: "Open Recent".into(),
                            entries: vec![item(2, "notes.md")],
                            ..Menu::default()
                        }),
                    ],
                    ..Menu::default()
                },
            ],
            ..MenuBar::default()
        };
        assert!(matches!(
            bar.find(&["File", "New"]),
            Some(Found::Item(Item { id: 1, .. }))
        ));
        assert!(matches!(
            bar.find(&["File", "Open Recent", "notes.md"]),
            Some(Found::Item(Item { id: 2, .. }))
        ));
        assert_eq!(
            bar.find(&["Chat", "Quit Chat"]),
            Some(Found::Standard(Standard::Quit))
        );
        assert_eq!(bar.find(&["File", "Nothing"]), None);
        assert_eq!(bar.find(&["File", "Open Recent"]), None);
        assert_eq!(bar.find(&["File"]), None);
        assert_eq!(bar.find(&[]), None);
    }

    #[test]
    fn standard_items_resolve_from_catalog_and_fall_back_to_english() {
        let expected = [
            (Standard::About, "About Chat"),
            (Standard::Services, "Services"),
            (Standard::Hide, "Hide Chat"),
            (Standard::HideOthers, "Hide Others"),
            (Standard::ShowAll, "Show All"),
            (Standard::Quit, "Quit Chat"),
            (Standard::Undo, "Undo"),
            (Standard::Redo, "Redo"),
            (Standard::Cut, "Cut"),
            (Standard::Copy, "Copy"),
            (Standard::Paste, "Paste"),
            (Standard::SelectAll, "Select All"),
            (Standard::EnterFullScreen, "Enter Full Screen"),
            (Standard::Minimise, "Minimise"),
            (Standard::Zoom, "Zoom"),
            (Standard::CloseWindow, "Close Window"),
            (Standard::BringAllToFront, "Bring All to Front"),
        ];
        assert_eq!(expected.len(), Standard::ALL.len());
        for (item, english_title) in expected {
            assert_eq!(item.title("Chat"), english_title);
        }

        let de = Catalog::parse(
            "de",
            r#"{
                "menu.about": "Über {app}",
                "menu.quit": "{app} beenden",
                "edit.copy": "Kopieren"
            }"#,
        )
        .unwrap();
        let lookup = |k: &'static str| match de.messages.get(k) {
            Some(CatalogMessage::Text(t)) => Some(t.as_str()),
            _ => None,
        };
        assert_eq!(Standard::About.title_with("Chat", lookup), "Über Chat");
        assert_eq!(Standard::Quit.title_with("Chat", lookup), "Chat beenden");
        assert_eq!(Standard::Copy.title_with("Chat", lookup), "Kopieren");
        // Keys absent from the catalog fall back cleanly to English.
        assert_eq!(Standard::Hide.title_with("Chat", lookup), "Hide Chat");
        assert_eq!(Standard::Paste.title_with("Chat", lookup), "Paste");
        assert_eq!(
            Standard::CloseWindow.title_with("Chat", lookup),
            "Close Window"
        );

        let titles = StandardTitles::from_lookup(lookup);
        let bar = MenuBar {
            app: "Chat".into(),
            menus: vec![
                Menu {
                    title: "Chat".into(),
                    entries: vec![
                        Entry::Standard(Standard::About),
                        Entry::Standard(Standard::Hide),
                        Entry::Standard(Standard::Quit),
                    ],
                    ..Menu::default()
                },
                Menu {
                    title: "Bearbeiten".into(),
                    entries: vec![
                        Entry::Standard(Standard::Copy),
                        Entry::Standard(Standard::Paste),
                    ],
                    ..Menu::default()
                },
            ],
            standard_titles: titles,
        };
        assert_eq!(bar.title_of(Standard::About), "Über Chat");
        assert_eq!(bar.title_of(Standard::Quit), "Chat beenden");
        assert_eq!(bar.title_of(Standard::Copy), "Kopieren");
        assert_eq!(bar.title_of(Standard::Paste), "Paste");
        assert_eq!(
            bar.find(&["Chat", "Über Chat"]),
            Some(Found::Standard(Standard::About))
        );
        assert_eq!(
            bar.find(&["Chat", "Chat beenden"]),
            Some(Found::Standard(Standard::Quit))
        );
        assert_eq!(
            bar.find(&["Bearbeiten", "Kopieren"]),
            Some(Found::Standard(Standard::Copy))
        );
        // Untranslated English title is no longer matched once overridden.
        assert_eq!(bar.find(&["Chat", "Quit Chat"]), None);
        // Un-overridden items still match their English fallback.
        assert_eq!(
            bar.find(&["Chat", "Hide Chat"]),
            Some(Found::Standard(Standard::Hide))
        );
        assert_eq!(
            bar.find(&["Bearbeiten", "Paste"]),
            Some(Found::Standard(Standard::Paste))
        );
    }

    mod host_shortcuts {
        use super::*;

        fn bar() -> MenuBar {
            MenuBar {
                app: "Chat".into(),
                menus: vec![Menu {
                    title: "File".into(),
                    entries: vec![
                        Entry::Item(Item {
                            id: 7,
                            title: "New".into(),
                            key: Some(KeyEvent::new("n").cmd()),
                            enabled: true,
                            checked: false,
                        }),
                        Entry::Item(Item {
                            id: 9,
                            title: "Disabled".into(),
                            key: Some(KeyEvent::new("d").cmd()),
                            enabled: false,
                            checked: false,
                        }),
                        // No shortcut key: this chord would be taken from the text.
                        Entry::Item(Item {
                            id: 8,
                            title: "Bare".into(),
                            key: Some(KeyEvent::new("b").alt()),
                            enabled: true,
                            checked: false,
                        }),
                        Entry::Submenu(Menu {
                            title: "More".into(),
                            entries: vec![
                                Entry::Item(Item {
                                    id: 10,
                                    title: "Sub Enabled".into(),
                                    key: Some(KeyEvent::new("e").cmd()),
                                    enabled: true,
                                    checked: false,
                                }),
                                Entry::Item(Item {
                                    id: 11,
                                    title: "Sub Disabled".into(),
                                    key: Some(KeyEvent::new("f").cmd()),
                                    enabled: false,
                                    checked: false,
                                }),
                            ],
                            ..Menu::default()
                        }),
                        Entry::Standard(Standard::Quit),
                        Entry::Standard(Standard::Copy),
                    ],
                    ..Menu::default()
                }],
                ..MenuBar::default()
            }
        }

        #[test]
        fn chords_are_matched_by_key_and_modifiers() {
            let table = accelerators_of(&bar());
            let find = |k: &KeyEvent| {
                let same = |a: &KeyEvent| a.mods == k.mods && a.key.eq_ignore_ascii_case(&k.key);
                table.iter().find(|(c, _)| same(c)).map(|(_, id)| *id)
            };
            assert_eq!(find(&KeyEvent::new("n").cmd()), Some(7));
            assert_eq!(find(&KeyEvent::new("d").cmd()), None);
            assert_eq!(find(&KeyEvent::new("e").cmd()), Some(10));
            assert_eq!(find(&KeyEvent::new("f").cmd()), None);
            // Shift held makes the key a capital: still the chord, but another one with Shift.
            assert_eq!(find(&KeyEvent::new("N").cmd()), Some(7));
            assert_eq!(find(&KeyEvent::new("N").cmd().shift()), None);
            assert_eq!(find(&KeyEvent::new("b").alt()), None);
            assert_eq!(
                find(&KeyEvent::new("q").cmd()).and_then(standard_of),
                Some(Standard::Quit)
            );
            // The edits are the field's: its own handling of Ctrl+C must not run twice.
            assert_eq!(find(&KeyEvent::new("c").cmd()), None);
        }

        #[test]
        fn standard_numbers_stay_clear_of_a_scenes() {
            for s in Standard::ALL {
                assert_eq!(standard_of(standard_id(s)), Some(s));
            }
            assert_eq!(standard_of(7), None);
            assert_eq!(standard_of(u32::MAX), None);
        }

        #[test]
        fn a_chord_reads_as_on_a_menu() {
            assert_eq!(
                chord_text(&KeyEvent::new("k").cmd().shift()),
                "Ctrl+Shift+K"
            );
            assert_eq!(chord_text(&KeyEvent::new("F5").alt()), "Alt+F5");
        }
    }
}
