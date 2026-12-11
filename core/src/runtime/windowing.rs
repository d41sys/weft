//! Other windows, and the keys that work in any program: what a `Runtime` does to open, close and
//! name the windows it owns, and to register a system-wide chord.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use weft_gfx::RgbaImage;

use weft_platform::{HotKey, HotKeyEvent, KeyEvent, WindowId};

use super::{Runtime, RuntimeCore};
use crate::act::Act;
use crate::shortcuts::Chord;
use crate::window::{Opening, Window};

/// A hot key a runtime has registered: for `unregister_hotkey`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotKeyId(u32);

/// What a registered chord does when pressed or let go: tell the runtime, from any thread.
type Press = Arc<dyn Fn(HotKeyEvent) + Send + Sync>;

/// The chords a runtime has registered, with what each calls.
#[derive(Default)]
pub(crate) struct HotKeys {
    next: u32,
    held: Vec<(HotKeyId, HotKey, Press)>,
}

impl RuntimeCore {
    /// Shows `path` as this window's represented file and marks unsaved changes in its title
    /// bar. macOS draws the file proxy and edited dot; other systems keep this metadata for a
    /// window opened later but do not expose an equivalent title bar control.
    pub fn set_represented_file(&mut self, path: Option<PathBuf>, edited: bool) {
        self.app.options.represented_file = path.clone();
        self.app.options.edited = edited;
        if let Some(host) = &self.children.host {
            host.set_represented_file(self.window_id, path, edited);
        }
    }

    /// Names this window: the words in its title bar and in the system's window list (the
    /// page's title on the web). `Act::set_title` does this from a handler. The title is kept,
    /// so `title` reads it back, also in a runtime with no host.
    pub fn set_title(&mut self, title: String) {
        if let Some(host) = &self.children.host {
            host.set_title(self.window_id, title.clone());
        }
        self.app.title = Some(title);
    }

    /// The title the app last gave this window (`set_title`), or `None` when it has given none
    /// since the window opened with the title of its `Window`.
    pub fn title(&self) -> Option<&str> {
        self.app.title.as_deref()
    }

    /// Changes the running application's icon from RGBA pixels. The image is also used for
    /// windows where the system shows a separate window icon.
    pub fn set_app_icon(&mut self, icon: Option<RgbaImage>) {
        self.app.options.app_icon = icon.clone();
        if let Some(host) = &self.children.host {
            host.set_app_icon(icon);
        }
    }

    /// Opens `window` on the event loop: the same as `Act::open_window`, for a place that has the
    /// runtime (`setup` of `run_with`, a test).
    pub fn open_window<T: 'static>(&mut self, window: &Window<T>) {
        let fonts = self.fonts();
        self.children.open(window.opening(), fonts);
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
        let fonts = self.fonts();
        self.children.open(opening, fonts);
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
    pub(crate) fn register_hotkey_raw(
        &mut self,
        chord: &str,
        press: Press,
    ) -> Result<HotKeyId, String> {
        let chord = Chord::parse(chord)?;
        let event: KeyEvent = chord.to_event();
        let call = Arc::clone(&press);
        let key = weft_platform::register_hotkey_events(&event, move |e| call(e))?;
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
        self.hotkey_event(id, HotKeyEvent::Pressed)
    }

    /// `press_hotkey` for the key coming up again.
    pub fn release_hotkey(&mut self, id: HotKeyId) -> bool {
        self.hotkey_event(id, HotKeyEvent::Released)
    }

    fn hotkey_event(&mut self, id: HotKeyId, event: HotKeyEvent) -> bool {
        match self.hotkeys.held.iter().find(|(held, ..)| *held == id) {
            Some((.., press)) => {
                press(event);
                true
            }
            None => false,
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
        self.register_hotkey_events(chord, move |s, a, event| {
            if event == HotKeyEvent::Pressed {
                on_press(s, a);
            }
        })
    }

    /// `register_hotkey` for a handler that is told what happened to the chord: `Pressed` when
    /// it went down and `Released` when its key came up, which is what a push-to-talk key does
    /// (record while it is held). Both come through the loop, in the order they happened. Only
    /// macOS has system-wide hot keys; elsewhere this is an `Err` that says so.
    pub fn register_hotkey_events(
        &mut self,
        chord: &str,
        on_event: impl Fn(&mut S, &mut Act, HotKeyEvent) + Send + Sync + 'static,
    ) -> Result<HotKeyId, String> {
        let proxy = self.proxy();
        let on_event = Arc::new(on_event);
        let press: Press = Arc::new(move |event| {
            let on_event = Arc::clone(&on_event);
            proxy.send(move |s: &mut S, a: &mut Act| on_event(s, a, event));
        });
        self.core.register_hotkey_raw(chord, press)
    }
}
