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

use crate::scene::{EditCommand, KeyEvent};

/// An item the system knows what to do with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    /// What the item says; `app` is the name of the application.
    pub fn title(self, app: &str) -> String {
        match self {
            Standard::About => format!("About {app}"),
            Standard::Services => "Services".into(),
            Standard::Hide => format!("Hide {app}"),
            Standard::HideOthers => "Hide Others".into(),
            Standard::ShowAll => "Show All".into(),
            Standard::Quit => format!("Quit {app}"),
            Standard::Undo => "Undo".into(),
            Standard::Redo => "Redo".into(),
            Standard::Cut => "Cut".into(),
            Standard::Copy => "Copy".into(),
            Standard::Paste => "Paste".into(),
            Standard::SelectAll => "Select All".into(),
            Standard::EnterFullScreen => "Enter Full Screen".into(),
            Standard::Minimise => "Minimise".into(),
            Standard::Zoom => "Zoom".into(),
            Standard::CloseWindow => "Close Window".into(),
            Standard::BringAllToFront => "Bring All to Front".into(),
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

/// A titled menu containing ordered entries.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Menu {
    /// Title shown for the menu or submenu.
    pub title: String,
    /// Entries contained in the menu.
    pub entries: Vec<Entry>,
}

/// The menu bar: its menus from left to right after the application's own, which is first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuBar {
    /// The name of the application, in the titles of its standard items.
    pub app: String,
    /// Top-level menus in left-to-right order.
    pub menus: Vec<Menu>,
}

impl Menu {
    /// Whether the menu has no entry.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The item with the titles in `path` (a submenu's title for each step but the last), when it
    /// is there. A standard item is found by its title, `app` filled in.
    pub fn find(&self, app: &str, path: &[&str]) -> Option<Found<'_>> {
        let (first, rest) = path.split_first()?;
        for entry in &self.entries {
            match entry {
                Entry::Item(i) if rest.is_empty() && i.title == *first => {
                    return Some(Found::Item(i));
                }
                Entry::Standard(s) if rest.is_empty() && s.title(app) == *first => {
                    return Some(Found::Standard(*s));
                }
                Entry::Submenu(m) if !rest.is_empty() && m.title == *first => {
                    return m.find(app, rest);
                }
                _ => {}
            }
        }
        None
    }
}

impl MenuBar {
    /// The item at `path`, the title of a menu first.
    pub fn find(&self, path: &[&str]) -> Option<Found<'_>> {
        let (first, rest) = path.split_first()?;
        self.menus
            .iter()
            .find(|m| m.title == *first)?
            .find(&self.app, rest)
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

    use super::{Chosen, Entry, Item, Menu, MenuBar, Standard, key_equivalent};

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
    fn services_item(mtm: MainThreadMarker, app: &str) -> Retained<NSMenuItem> {
        let item = string_item(mtm, &Standard::Services.title(app), None, None);
        let sub = NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str("Services"));
        item.setSubmenu(Some(&sub));
        NSApplication::sharedApplication(mtm).setServicesMenu(Some(&sub));
        item
    }

    fn fill(mtm: MainThreadMarker, menu: &NSMenu, app: &str, entries: &[Entry]) {
        for entry in entries {
            let made = match entry {
                Entry::Item(item) => app_item(mtm, item),
                Entry::Standard(Standard::Services) => services_item(mtm, app),
                Entry::Standard(s) => string_item(
                    mtm,
                    &s.title(app),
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
                    item.setSubmenu(Some(&menu_for(mtm, app, sub)));
                    item
                }
            };
            menu.addItem(&made);
        }
    }

    /// The system's menu for `menu`.
    pub(crate) fn menu_for(mtm: MainThreadMarker, app: &str, menu: &Menu) -> Retained<NSMenu> {
        let made = NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str(&menu.title));
        fill(mtm, &made, app, &menu.entries);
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
            let sub = menu_for(mtm, &bar.app, menu);
            item.setSubmenu(Some(&sub));
            root.addItem(&item);
            if menu.title == "Window" || menu.entries.contains(&Entry::Windows) {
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

/// The number of the first standard item; the others follow in the order of `STANDARDS`.
#[cfg(any(not(target_os = "macos"), test))]
const STANDARD_BASE: u32 = 0xFFFF_FF00;

#[cfg(any(not(target_os = "macos"), test))]
const STANDARDS: [Standard; 17] = [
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

/// The number the host gives a standard item.
#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn standard_id(item: Standard) -> u32 {
    let at = STANDARDS.iter().position(|s| *s == item).unwrap_or(0);
    STANDARD_BASE + at as u32
}

/// The standard item a number from `standard_id` stands for.
#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn standard_of(id: u32) -> Option<Standard> {
    let at = id.checked_sub(STANDARD_BASE)?;
    STANDARDS.get(at as usize).copied()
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
                        }),
                        Entry::Standard(Standard::Quit),
                    ],
                },
                Menu {
                    title: "View".into(),
                    entries: vec![with(5, Some(KeyEvent::new("g").cmd()))],
                },
            ],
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
                },
                Menu {
                    title: "File".into(),
                    entries: vec![
                        item(1, "New"),
                        Entry::Separator,
                        Entry::Submenu(Menu {
                            title: "Open Recent".into(),
                            entries: vec![item(2, "notes.md")],
                        }),
                    ],
                },
            ],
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
                        }),
                        Entry::Standard(Standard::Quit),
                        Entry::Standard(Standard::Copy),
                    ],
                }],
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
            for s in STANDARDS {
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
