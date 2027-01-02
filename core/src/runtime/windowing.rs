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
        self.open_asked(window.opening());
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

    /// The host's way of opening and closing windows, which it gives when it opens this one. One
    /// closed and opened again by the same handler is told of both by the host as well, and open
    /// is what it then is.
    pub(crate) fn set_windows(&mut self, windows: weft_platform::Windows) {
        if let Some(open) = &self.open {
            open.set(true);
        }
        self.children.attach(windows);
    }

    /// The person or the app closed this window: it is not open any more. Told twice when a
    /// handler closes it: by the handler, and by the host once it is gone. One that was opened
    /// later has nothing left to show that it plays or records, so it stops; the first may be
    /// closed while the application goes on.
    pub(crate) fn was_closed(&mut self) {
        if let Some(open) = &self.open {
            open.set(false);
            self.stop_media();
        }
    }

    /// The host has taken the window away, and will not call it again: what it has to be told,
    /// the recording that just ended, it is told now. A handler that starts the next one on that
    /// starts nothing, as no one would end it.
    pub(crate) fn closed_by_host(&mut self) {
        self.was_closed();
        if self.open.is_some() {
            self.media.gone = true;
            self.deliver_events();
            self.media.gone = false;
        }
    }

    /// Opens (`opening`) or closes what a handler asked for.
    pub(crate) fn open_asked(&mut self, opening: Opening) {
        let fonts = self.fonts();
        if self.shell.system {
            opening.join_system(self.shell.app_id.as_deref());
        }
        self.children.open(opening, fonts);
    }

    /// Goes over to the system, for a window opened by one that is on it, as `run` does for the
    /// first. The links, files and answers to notifications the system hands to the application
    /// stay with the first, and a speller or a media backend that was set is kept.
    pub(crate) fn join_system(&mut self, app_id: Option<&str>) {
        if std::mem::replace(&mut self.shell.joined, true) {
            return;
        }
        self.shell.system = true;
        if self.shell.app_id.is_none() {
            self.shell.app_id = app_id.map(str::to_owned);
        }
        self.use_system_clipboard();
        self.use_system_files();
        if self.fake_media().is_some() {
            self.use_system_media();
        }
        if !self.spell_chosen {
            self.use_system_speller();
        }
        // What it opened before it was opened itself is shown when it is.
        let app_id = self.shell.app_id.clone();
        for waiting in &self.children.open {
            waiting.join_system(app_id.as_deref());
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::Clipboard;
    use crate::spell::WordList;
    use crate::{Cx, El, col};
    use weft_platform::media::{
        AudioPlayer, Backend, MediaError, Permission as MicrophonePermission, Recorder, Source,
        VideoDecoder,
    };

    fn view(_: &(), _: &Cx) -> El<()> {
        col()
    }

    fn opener(system: bool) -> Runtime<()> {
        let mut rt = Runtime::new((), view, (100.0, 100.0), 1.0, false);
        // Not `use_system_shell`, which takes what the system hands to this process.
        rt.core.shell.system = system;
        rt.core.shell.app_id = Some("com.example.test".into());
        rt
    }

    fn on_system(window: &Window<()>) -> (bool, bool, bool, bool, bool) {
        let rt = window.runtime();
        (
            matches!(rt.core.clipboard, Clipboard::System),
            rt.core.system_files,
            rt.core.shell.system,
            rt.fake_media().is_none(),
            rt.core.spell.is_some(),
        )
    }

    #[test]
    fn a_later_window_uses_the_system_when_the_one_that_opens_it_does() {
        let window = Window::new("Second", (100.0, 100.0), (), view);
        opener(true).open_window(&window);
        assert_eq!(on_system(&window), (true, true, true, true, true));
        assert_eq!(
            window.runtime().core.shell.app_id.as_deref(),
            Some("com.example.test")
        );

        let third = Window::new("Third", (100.0, 100.0), (), view);
        window.runtime().open_window(&third);
        assert_eq!(on_system(&third), (true, true, true, true, true));
    }

    #[test]
    fn a_window_opened_by_a_test_stays_in_memory() {
        let window = Window::new("Second", (100.0, 100.0), (), view);
        opener(false).open_window(&window);
        assert_eq!(on_system(&window), (false, false, false, false, false));
    }

    /// A backend of the app's own, told from any other by what it says of the microphone.
    struct Own;

    impl Backend for Own {
        fn open_video(&self, _: &Source) -> Result<Box<dyn VideoDecoder>, MediaError> {
            Err(MediaError::Unsupported)
        }

        fn open_audio(&self, _: &Source) -> Result<Box<dyn AudioPlayer>, MediaError> {
            Err(MediaError::Unsupported)
        }

        fn microphone_permission(&self) -> MicrophonePermission {
            MicrophonePermission::Denied
        }

        fn request_microphone(&self, _: Box<dyn FnOnce(MicrophonePermission) + Send>) {}

        fn start_recording(&self, _: f64) -> Result<Box<dyn Recorder>, MediaError> {
            Err(MediaError::Unsupported)
        }
    }

    #[test]
    fn a_later_window_keeps_the_backend_and_the_speller_the_app_set() {
        let silent = Window::new("Silent", (100.0, 100.0), (), view);
        let window = Window::new("Second", (100.0, 100.0), (), view);
        window.runtime().use_media_backend(Box::new(Own));
        window.runtime().use_speller(Arc::new(WordList::new()));
        silent.runtime().remove_speller();
        let mut main = opener(true);
        main.open_window(&window);
        main.open_window(&silent);
        window.runtime().update(|_, a| a.request_microphone());
        assert_eq!(
            window.runtime().recorder_state().permission,
            MicrophonePermission::Denied
        );
        assert!(matches!(
            window.runtime().core.spell.as_ref().map(|s| &s.run),
            Some(crate::spell::Run::Inline)
        ));
        assert!(silent.runtime().core.spell.is_none());
    }

    #[test]
    fn a_later_window_on_the_system_shell_already_gets_the_rest() {
        let window = Window::new("Second", (100.0, 100.0), (), view);
        window.runtime().core.shell.system = true;
        opener(true).open_window(&window);
        assert_eq!(on_system(&window), (true, true, true, true, true));
    }

    #[test]
    fn a_window_opened_before_the_host_is_there_is_shown_by_it() {
        let window = Window::new("Second", (100.0, 100.0), (), view);
        let closed = Window::new("Closed", (100.0, 100.0), (), view);
        let mut main = opener(false);
        main.open_window(&window);
        main.open_window(&closed);
        main.close_window(closed.id());
        main.core.set_windows(weft_platform::Windows::new());
        assert!(window.runtime().core.children.host.is_some());
        assert!(closed.runtime().core.children.host.is_none());
    }

    #[test]
    fn a_window_that_waits_for_its_opener_joins_the_system_with_it() {
        let window = Window::new("Second", (100.0, 100.0), (), view);
        let inner = Window::new("Third", (100.0, 100.0), (), view);
        window.runtime().open_window(&inner);
        opener(true).open_window(&window);
        assert_eq!(on_system(&inner), (true, true, true, true, true));
    }

    #[test]
    fn a_window_closed_and_opened_by_one_handler_is_open() {
        let window = Window::new("Second", (100.0, 100.0), (), view);
        let mut main = opener(false);
        let host = weft_platform::Windows::new();
        main.core.set_windows(host.clone());
        main.open_window(&window);
        main.close_window(window.id());
        main.open_window(&window);
        // What the host does of the two, one after the other.
        window.runtime().core.closed_by_host();
        window.runtime().core.set_windows(host);
        assert!(window.is_open());
    }
}
