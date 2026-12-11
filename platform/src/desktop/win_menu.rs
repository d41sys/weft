//! The menu bar of a window of Windows (`muda`): a description of it (`MenuBar`) is built into
//! the system's menu and put in every window that is not borderless.

use std::cell::RefCell;
use std::sync::Arc;

use muda::{CheckMenuItem, Menu as Bar, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::menu::{self, Chosen, Entry, Menu, MenuBar, StandardTitles};

struct State {
    /// The menu in the windows now.
    bar: Option<Bar>,
    /// The windows it is in.
    windows: Vec<isize>,
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State { bar: None, windows: Vec::new() }) };
}

/// Tells `chosen` the number of every item chosen, of the menu bar or of a menu of another kind
/// this process makes.
pub(crate) fn on_chosen(chosen: Chosen) {
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if let Ok(id) = event.id().as_ref().parse::<u32>() {
            chosen(id);
        }
    })));
}

fn fill(into: &Submenu, menu: &Menu, app: &str, titles: &StandardTitles) -> muda::Result<()> {
    let active = if menu.standard_titles.is_empty() {
        titles
    } else {
        &menu.standard_titles
    };
    for entry in &menu.entries {
        match entry {
            Entry::Item(item) => {
                let label = menu::label(&item.title, item.key.as_ref());
                if item.checked {
                    into.append(&CheckMenuItem::with_id(
                        item.id,
                        label,
                        item.enabled,
                        true,
                        None,
                    ))?;
                } else {
                    into.append(&MenuItem::with_id(item.id, label, item.enabled, None))?;
                }
            }
            Entry::Standard(s) if menu::host_does(*s) => {
                let label = menu::label(&active.title(*s, app), s.key().as_ref());
                into.append(&MenuItem::with_id(menu::standard_id(*s), label, true, None))?;
            }
            Entry::Standard(_) => {}
            Entry::Windows => {}
            Entry::Separator => into.append(&PredefinedMenuItem::separator())?,
            Entry::Submenu(sub) => {
                let child = Submenu::new(sub.title.replace('&', "&&"), true);
                fill(&child, sub, app, active)?;
                into.append(&child)?;
            }
        }
    }
    Ok(())
}

fn build(bar: &MenuBar) -> muda::Result<Bar> {
    let out = Bar::new();
    for menu in &bar.menus {
        let top = Submenu::new(menu.title.replace('&', "&&"), true);
        fill(&top, menu, &bar.app, &bar.standard_titles)?;
        out.append(&top)?;
    }
    Ok(out)
}

fn hwnd(window: &Window) -> Option<isize> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// Puts `bar` in the windows in the place of the menu they have.
pub(crate) fn install(bar: &MenuBar) {
    let new = match build(bar) {
        Ok(new) => new,
        Err(e) => {
            eprintln!("weft: cannot make the menu bar: {e}");
            return;
        }
    };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        for &h in &s.windows {
            // SAFETY: `h` is the handle of a window that is open: `detach` removes it when the
            // window closes.
            unsafe {
                if let Some(old) = &s.bar {
                    drop(old.remove_for_hwnd(h));
                }
                drop(new.init_for_hwnd(h));
            }
        }
        s.bar = Some(new);
    });
}

/// Puts the menu bar in `window`, which is not shown yet.
pub(crate) fn attach(window: &Window) {
    let Some(h) = hwnd(window) else {
        return;
    };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(bar) = &s.bar {
            // SAFETY: `h` is the handle of the window that is being opened.
            if unsafe { bar.init_for_hwnd(h) }.is_err() {
                return;
            }
        }
        s.windows.push(h);
    });
}

/// Takes the menu bar from `window`, which is closing.
pub(crate) fn detach(window: &Window) {
    let Some(h) = hwnd(window) else {
        return;
    };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(at) = s.windows.iter().position(|w| *w == h) {
            s.windows.remove(at);
            if let Some(bar) = &s.bar {
                // SAFETY: the window is still there while it closes.
                drop(unsafe { bar.remove_for_hwnd(h) });
            }
        }
    });
}
