//! More than one window: a second `Runtime` with its own state and view, opened from a handler
//! and shown on the event loop of the first.
//!
//! ```no_run
//! use weft::{Cx, El, Window, col, text};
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
//! scroll positions, theme and clipboard choice. The app ends when the last window closes. A
//! runtime that has no window of the system (a test, a script) keeps what it opens in memory, so
//! the same code runs headless and `Window::runtime` shows what the window would.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use weft_platform::{SharedScene, WindowId, Windows};

use crate::cx::Cx;
use crate::el::El;
use crate::runtime::Runtime;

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
    pub fn new(
        title: impl Into<String>,
        size: (f32, f32),
        state: T,
        view: fn(&T, &Cx) -> El<T>,
    ) -> Window<T> {
        let id = WindowId(NEXT.fetch_add(1, Ordering::Relaxed));
        let open = Rc::new(Cell::new(false));
        let mut runtime = Runtime::new(state, view, size, 1.0, false);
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

    pub(crate) fn opening(&self) -> Opening {
        let scene: SharedScene = self.runtime.clone();
        Opening {
            id: self.id,
            title: self.title.clone(),
            size: self.size,
            scene,
            open: Rc::clone(&self.open),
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

/// A window to open, with the type of its state forgotten: what a handler's request holds.
#[derive(Clone)]
pub(crate) struct Opening {
    id: WindowId,
    title: String,
    size: (f32, f32),
    scene: SharedScene,
    open: Rc<Cell<bool>>,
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
    pub fn open(&mut self, opening: Opening) {
        self.forget_closed();
        if opening.open.get() || self.open.iter().any(|o| o.id == opening.id) {
            return;
        }
        opening.open.set(true);
        if let Some(host) = &self.host {
            opening.scene.borrow_mut().attach_windows(host.clone());
            host.open(
                opening.id,
                opening.title.clone(),
                weft_base::Size::new(opening.size.0, opening.size.1),
                Rc::clone(&opening.scene),
            );
        }
        self.open.push(opening);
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
