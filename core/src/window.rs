//! More than one window: a second `Runtime` with its own state and view, opened from a handler
//! and shown on the event loop of the first.
//!
//! ```no_run
//! use weft_core::{Cx, El, Window, col, text};
//!
//! struct Main;
//! struct Inspector(u32);
//!
//! fn main_view(_: &Main, _: &Cx) -> El<Main> {
//!     col().child(text("open").key("open").on_press_with(|_: &mut Main, a| {
//!         let window = Window::new("Inspector", (320.0, 200.0), Inspector(0), |s, _| {
//!             col().child(text(format!("{}", s.0)))
//!         });
//!         a.open_window(&window);
//!     }))
//! }
//! ```
//!
//! A [`Window`] is made with its state and view and opened with `Act::open_window` (or
//! `Runtime::open_window`). It is closed by the person, by `Act::close_window` from any window's
//! handler, or by `Act::close` from its own. Each window has its own `Runtime`: its own focus,
//! scroll positions and theme. It copies, plays, checks spelling and asks for files through the
//! system when the window that opens it does, except for a speller or a media backend set on
//! [`Window::runtime`] before; links and answers to notifications go to the first window. When
//! a window opened later closes, its videos pause, its sounds stop and its recording ends; opened
//! again, it has its videos paused. The app ends when the last window closes (unless the first
//! window's runtime keeps it running: `Runtime::set_keep_running`). A runtime that has no window of the system (a test, a script)
//! keeps what it opens in memory, so the same code runs headless and `Window::runtime` shows what
//! the window would.
//!
//! A window can be a panel: `level` raises it above the other windows, `borderless` takes its
//! frame away, `non_activating` shows it without bringing the application forward (and
//! `takes_no_keys` without taking the keys from the program in front), `place` puts it on the
//! screen the pointer is on (by its middle, or by any point of it: the top edge a sixth of the way
//! down, say), `on_focus_lost` (or `close_on_focus_loss`) makes it go away when the person goes
//! elsewhere, and `scheme` gives it a colour scheme of its own, which its frame follows.
//! `Act::bring_window_forward` brings an open window in front of other programs' windows, or out
//! of the Dock.
//!
//! ```
//! use weft_core::{Anchor, Cx, El, Window, WindowLevel, WindowPlace, col, text};
//!
//! struct Launcher;
//!
//! fn view(_: &Launcher, _: &Cx) -> El<Launcher> {
//!     col().child(text("Go to…"))
//! }
//!
//! let panel = Window::new("Launcher", (520.0, 64.0), Launcher, view)
//!     .level(WindowLevel::Floating)
//!     .borderless()
//!     .non_activating()
//!     .place(WindowPlace::PointerScreenAnchored { anchor: Anchor::TOP, x: 0.5, y: 1.0 / 6.0 })
//!     .close_on_focus_loss();
//! assert!(panel.runtime().window_options().borderless);
//! ```

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use weft_platform::{SharedScene, WindowId, WindowLevel, WindowPlace, Windows};
use weft_text::FontSystem;

use crate::act::Act;
use crate::cx::Cx;
use crate::el::El;
use crate::runtime::Runtime;
use crate::shell::Material;
use crate::theme::SchemeChoice;

/// The ids windows are given: 0 is the main window.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// A window to open: its title and size, and the `Runtime` that shows it. Made with its state
/// and view; the app keeps it (or not) to read and change that state while it is open.
pub struct Window<T> {
    id: WindowId,
    title: String,
    size: (f32, f32),
    runtime: Rc<RefCell<Runtime<T>>>,
    open: Rc<Cell<bool>>,
}

impl<T: 'static> Window<T> {
    /// A window of logical `size` that will show `view` over `state`. It is not open yet.
    ///
    /// Its font system is initialized lazily and automatically adopts the opening window's
    /// shared [`FontSystem`] when opened via `Act::open_window` or `Runtime::open_window`.
    pub fn new(
        title: impl Into<String>,
        size: (f32, f32),
        state: T,
        view: fn(&T, &Cx) -> El<T>,
    ) -> Window<T> {
        Self::build(
            title,
            size,
            Runtime::new_lazy_fonts(state, view, size, 1.0, false),
        )
    }

    fn build(title: impl Into<String>, size: (f32, f32), mut runtime: Runtime<T>) -> Window<T> {
        let id = WindowId(NEXT.fetch_add(1, Ordering::Relaxed));
        let open = Rc::new(Cell::new(false));
        runtime.set_caret_browsing_key(weft_platform::F7_CARET_BROWSING);
        runtime.set_apple_keys(weft_platform::apple_keys());
        runtime.belong_to(id, Rc::clone(&open));
        Window {
            id,
            title: title.into(),
            size,
            runtime: Rc::new(RefCell::new(runtime)),
            open,
        }
    }

    /// The runtime that shows this window: to set its themes, shortcuts or speller before it is
    /// opened, or to read what it shows. Panics if it is borrowed already.
    pub fn runtime(&self) -> std::cell::RefMut<'_, Runtime<T>> {
        self.runtime.borrow_mut()
    }

    fn options(self, change: impl FnOnce(&mut weft_platform::WindowOptions)) -> Window<T> {
        {
            let mut runtime = self.runtime.borrow_mut();
            let mut options = runtime.window_options().clone();
            change(&mut options);
            runtime.set_window_options(options);
        }
        self
    }

    /// How far above the other windows it floats.
    pub fn level(self, level: WindowLevel) -> Window<T> {
        self.options(|o| o.level = level)
    }

    /// No title bar, buttons or border.
    pub fn borderless(self) -> Window<T> {
        self.options(|o| o.borderless = true)
    }

    /// Showing it, and clicking it, does not make the application the active one: the windows of
    /// the program the person was in stay where they are. It still takes the keys.
    pub fn non_activating(self) -> Window<T> {
        self.options(|o| o.activating = false)
    }

    /// It never takes the keys, and does not activate the application either: a sign over the
    /// program the person goes on typing in. Its buttons still hear the pointer. On macOS; any
    /// other system opens it inactive, and a click may give it the keys.
    pub fn takes_no_keys(self) -> Window<T> {
        self.options(|o| (o.activating, o.takes_keys) = (false, false))
    }

    /// Where it appears when it opens.
    pub fn place(self, place: WindowPlace) -> Window<T> {
        self.options(|o| o.place = place)
    }

    /// Whether the person can resize it (they can by default).
    pub fn resizable(self, resizable: bool) -> Window<T> {
        self.options(|o| o.resizable = resizable)
    }

    /// A material of the system under the whole window (`Material::Sidebar`, `Content`,
    /// `Popover`), which follows whether the window is the active one and gives way to a plain
    /// colour when the person asked for less transparency. What the window's view fills would
    /// cover it, so the root takes no fill of its own.
    pub fn material(self, material: Material) -> Window<T> {
        self.options(|o| *o = std::mem::take(o).material(material))
    }

    /// The content runs under the title bar and the window's buttons float over it:
    /// `Cx::titlebar_inset` says how much room they take, and `El::titlebar` which part moves
    /// the window: a press on the rest is the content's, also in the title bar's height.
    pub fn full_size_content(self) -> Window<T> {
        self.options(|o| *o = std::mem::take(o).full_size_content())
    }

    /// A title bar of the colour of the content, with no title.
    pub fn transparent_title_bar(self) -> Window<T> {
        self.options(|o| *o = std::mem::take(o).transparent_title_bar())
    }

    /// Where the window's three buttons are, as the first one's top left from the window's top
    /// left, in logical px.
    pub fn traffic_lights(self, x: f32, y: f32) -> Window<T> {
        self.options(|o| *o = std::mem::take(o).traffic_lights(x, y))
    }

    /// The window opens in the middle of the main screen.
    pub fn centered(self) -> Window<T> {
        self.options(|o| o.place = WindowPlace::Center)
    }

    /// The least size of the window's content, in logical px.
    pub fn min_size(self, w: f32, h: f32) -> Window<T> {
        self.options(|o| *o = std::mem::take(o).min_size(w, h))
    }

    /// The most size of the window's content, in logical px.
    pub fn max_size(self, w: f32, h: f32) -> Window<T> {
        self.options(|o| *o = std::mem::take(o).max_size(w, h))
    }

    /// The window keeps this shape (width over height) while it is resized.
    pub fn aspect(self, aspect: f32) -> Window<T> {
        self.options(|o| *o = std::mem::take(o).aspect(aspect))
    }

    /// The window's place, on which display, and its size are saved under `name` when it
    /// closes, and it opens there again if that display is still there.
    pub fn remember(self, name: impl Into<String>) -> Window<T> {
        self.options(|o| *o = std::mem::take(o).remember(name))
    }

    /// What decides whether the person may close the window (the close button, Close Window): the
    /// handler returns `true` to let it close and `false` to keep it open.
    pub fn on_close_request(
        self,
        handler: impl Fn(&mut T, &mut Act) -> bool + 'static,
    ) -> Window<T> {
        self.runtime.borrow_mut().on_close_request(handler);
        self
    }

    /// What the back button of a phone does once nothing open (a menu, a dialog) took it: the
    /// handler goes back a screen and returns `true`, or returns `false` to let the app go to
    /// the background.
    pub fn on_back(self, handler: impl Fn(&mut T, &mut Act) -> bool + 'static) -> Window<T> {
        self.runtime.borrow_mut().on_back(handler);
        self
    }

    /// What a mouse's forward button (the side button toward the fingers) does: the handler goes
    /// forward a screen and returns `true`, or returns `false` when there is nowhere to go.
    pub fn on_forward(self, handler: impl Fn(&mut T, &mut Act) -> bool + 'static) -> Window<T> {
        self.runtime.borrow_mut().on_forward(handler);
        self
    }

    /// What runs, with the window's state and an `Act`, when it loses the keys.
    pub fn on_focus_lost(self, handler: impl Fn(&mut T, &mut Act) + 'static) -> Window<T> {
        self.runtime.borrow_mut().on_focus_lost(handler);
        self
    }

    /// The window closes when it loses the keys: the person went to another window or program.
    /// It opens again, with the state it had, when it is next opened.
    pub fn close_on_focus_loss(self) -> Window<T> {
        self.on_focus_lost(|_, a| a.close())
    }

    /// A colour scheme of its own: the window's frame and controls follow it, whatever the
    /// system's appearance is, until it is set to `SchemeChoice::System`.
    pub fn scheme(self, choice: impl Into<SchemeChoice>) -> Window<T> {
        self.runtime.borrow_mut().set_scheme(choice);
        self
    }

    pub(crate) fn opening(&self) -> Opening {
        let scene: SharedScene = self.runtime.clone();
        Opening {
            id: self.id,
            title: self.title.clone(),
            size: self.size,
            scene,
            open: Rc::clone(&self.open),
            join_system: {
                let runtime = Rc::clone(&self.runtime);
                Rc::new(move |app_id| {
                    if let Ok(mut runtime) = runtime.try_borrow_mut() {
                        runtime.join_system(app_id);
                    }
                })
            },
        }
    }
}

impl<T> Window<T> {
    /// The id the window goes by: for `Act::close_window` and `Runtime::windows`.
    pub fn id(&self) -> WindowId {
        self.id
    }

    /// Whether the window is open: from the moment it is opened until it is closed, whoever
    /// closed it.
    pub fn is_open(&self) -> bool {
        self.open.get()
    }
}

/// Puts a window on the system, under the id of the app.
type JoinSystem = Rc<dyn Fn(Option<&str>)>;

/// A window to open, with the type of its state forgotten: what a handler's request holds.
#[derive(Clone)]
pub(crate) struct Opening {
    id: WindowId,
    title: String,
    size: (f32, f32),
    scene: SharedScene,
    open: Rc<Cell<bool>>,
    /// `RuntimeCore::join_system` of its runtime.
    join_system: JoinSystem,
}

impl Opening {
    /// Has the window use the system, as the application `app_id`.
    pub fn join_system(&self, app_id: Option<&str>) {
        (self.join_system)(app_id);
    }

    /// Asks `host` for a window that shows it.
    fn show(&self, host: &Windows) {
        if let Ok(mut scene) = self.scene.try_borrow_mut() {
            scene.attach_windows(host.clone());
        }
        host.open(
            self.id,
            self.title.clone(),
            weft_base::Size::new(self.size.0, self.size.1),
            Rc::clone(&self.scene),
        );
    }
}

impl std::fmt::Debug for Opening {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Opening")
            .field("id", &self.id)
            .field("title", &self.title)
            .finish()
    }
}

impl PartialEq for Opening {
    fn eq(&self, other: &Opening) -> bool {
        self.id == other.id
    }
}

/// The windows a runtime has opened, and the host's way of opening and closing them.
#[derive(Default)]
pub(crate) struct Children {
    /// The system's windows, when the runtime is shown in one.
    pub host: Option<Windows>,
    /// What this runtime has opened and not yet seen closed. A runtime with no host keeps the
    /// scenes here; with one, the host holds them and these are kept to name them.
    pub open: Vec<Opening>,
}

impl Children {
    /// Opens the window, once: asking again for one that is open does nothing.
    pub fn open(&mut self, opening: Opening, fonts: FontSystem) {
        self.forget_closed();
        if opening.open.get() || self.open.iter().any(|o| o.id == opening.id) {
            return;
        }
        opening.open.set(true);
        if let Ok(mut scene) = opening.scene.try_borrow_mut() {
            scene.share_fonts(fonts);
        }
        if let Some(host) = &self.host {
            opening.show(host);
        }
        self.open.push(opening);
    }

    /// The host is there: what was opened before it (in `setup` of `run_with`) is shown.
    pub fn attach(&mut self, host: Windows) {
        self.forget_closed();
        if self.host.is_none() {
            self.open.iter().for_each(|opening| opening.show(&host));
        }
        self.host = Some(host);
    }

    /// Asks the host to close this runtime's own window.
    pub fn close_own(&mut self, id: WindowId) {
        if let Some(host) = &self.host {
            host.close(id);
        }
    }

    /// Closes a window this runtime opened; any other id goes to the host as it is.
    pub fn close(&mut self, id: WindowId) {
        if let Some(at) = self.open.iter().position(|o| o.id == id) {
            let opening = self.open.remove(at);
            opening.open.set(false);
            // A host says so as well, when it has taken the window away.
            if let Ok(mut scene) = opening.scene.try_borrow_mut() {
                scene.closed();
            }
        }
        if let Some(host) = &self.host {
            host.close(id);
        }
    }

    /// The ids of the windows opened and not closed since, oldest first.
    pub fn ids(&mut self) -> Vec<WindowId> {
        self.forget_closed();
        self.open.iter().map(|o| o.id).collect()
    }

    /// Drops what the person closed, which the window's own runtime was told of.
    fn forget_closed(&mut self) {
        self.open.retain(|o| o.open.get());
    }
}
