//! Other windows, and the keys that work in any program: what a `Runtime` does to open, close and
//! name the windows it owns, and to register a system-wide chord.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use weft_platform::{HotKey, KeyEvent, WindowId};

use super::Runtime;
use crate::act::Act;
use crate::shortcuts::Chord;
use crate::window::{Opening, Window};

/// A hot key a runtime has registered: for `unregister_hotkey`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotKeyId(u32);

/// What a registered chord does when pressed: tell the runtime, from any thread.
type Press = Arc<dyn Fn() + Send + Sync>;

/// The chords a runtime has registered, with what each calls.
#[derive(Default)]
pub(crate) struct HotKeys {
    next: u32,
    held: Vec<(HotKeyId, HotKey, Press)>,
}

impl<S: 'static> Runtime<S> {
    /// Opens `window` on the event loop: the same as `Act::open_window`, for a place that has the
    /// runtime (`setup` of `run_with`, a test).
    pub fn open_window<T: 'static>(&mut self, window: &Window<T>) {
        self.children.open(window.opening());
    }

    /// Closes the window with this id, as `Act::close_window` does.
    pub fn close_window(&mut self, id: WindowId) {
        self.children.close(id);
    }

    /// The windows this runtime opened and that are still open, the oldest first.
    pub fn windows(&mut self) -> Vec<WindowId> {
        self.children.ids()
    }

    /// The id of the window this runtime is shown in: `WindowId::MAIN` for the first one.
    pub fn window_id(&self) -> WindowId {
        self.window_id
    }

    /// Makes this runtime the one of a window opened later: its id, and the flag its `Window`
    /// reads to say whether it is open.
    pub(crate) fn belong_to(&mut self, id: WindowId, open: Rc<Cell<bool>>) {
        self.window_id = id;
        self.open = Some(open);
    }

    /// The host's way of opening and closing windows.
    pub(crate) fn set_windows(&mut self, windows: weft_platform::Windows) {
        self.children.host = Some(windows);
    }

    /// The person or the app closed this window: it is not open any more.
    pub(crate) fn was_closed(&mut self) {
        if let Some(open) = &self.open {
            open.set(false);
        }
    }

    /// Opens (`opening`) or closes what a handler asked for.
    pub(crate) fn open_asked(&mut self, opening: Opening) {
        self.children.open(opening);
    }

    /// `Act::close`, `Act::close_window`.
    pub(crate) fn close_asked(&mut self, id: Option<WindowId>) {
        match id {
            Some(id) => self.children.close(id),
            None => {
                self.shell_closed();
                self.was_closed();
                self.children.close_own(self.window_id);
            }
        }
    }
}

impl<S: 'static> Runtime<S> {
    /// Registers `chord` (`cmd+shift+space`, `ctrl+alt+k`: as `Shortcuts::bind` reads them, but
    /// with at least one modifier) as a key that works in every program, not only while a window
    /// of the app has the focus. A press runs `on_press` on the state, in this runtime's loop,
    /// through the same queue a `Proxy` uses. `Err` when the chord is not one that can be
    /// registered or another program or registration holds it. Registered until
    /// `unregister_hotkey` or the runtime is dropped.
    pub fn register_hotkey(
        &mut self,
        chord: &str,
        on_press: impl Fn(&mut S, &mut Act) + Send + Sync + 'static,
    ) -> Result<HotKeyId, String> {
        let chord = Chord::parse(chord)?;
        let proxy = self.proxy();
        let on_press = Arc::new(on_press);
        let press: Press = Arc::new(move || {
            let on_press = Arc::clone(&on_press);
            proxy.send(move |s: &mut S, a: &mut Act| on_press(s, a));
        });
        let event: KeyEvent = chord.to_event();
        let call = Arc::clone(&press);
        let key = weft_platform::register_hotkey(&event, move || call())?;
        let id = HotKeyId(self.hotkeys.next);
        self.hotkeys.next += 1;
        self.hotkeys.held.push((id, key, press));
        Ok(id)
    }

    /// Gives the chord back to the system. `false` when the id is not registered (already
    /// given back).
    pub fn unregister_hotkey(&mut self, id: HotKeyId) -> bool {
        let before = self.hotkeys.held.len();
        self.hotkeys.held.retain(|(held, ..)| *held != id);
        self.hotkeys.held.len() != before
    }

    /// How many hot keys are registered.
    pub fn hotkey_count(&self) -> usize {
        self.hotkeys.held.len()
    }

    /// Does what the system does when the chord of `id` is pressed in any program: hands the
    /// press to the loop. For tests and scripts, which cannot press a key of the system.
    /// `false` when the id is not registered.
    pub fn press_hotkey(&mut self, id: HotKeyId) -> bool {
        match self.hotkeys.held.iter().find(|(held, ..)| *held == id) {
            Some((.., press)) => {
                press();
                true
            }
            None => false,
        }
    }
}
