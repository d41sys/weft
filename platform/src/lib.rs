//! weft-platform: runs a weft app in a macOS window. winit for the event
//! loop and window, wgpu (Metal) for the surface, AppKit (objc2) for what
//! winit lacks: behind-window blur (`NSVisualEffectView`), titlebar setup,
//! pasteboard, opening URLs. Translates input into `weft_ui::InputEvent`,
//! carries out `PlatformRequest`s (window drag from `app-region: drag`,
//! titlebar double click), hosts the AccessKit adapter, the devtools window
//! (Cmd+Option+I) and the harness (control socket or headless).
//!
//! `run_scene` hosts anything that implements `Scene` (what to draw, how to take pointer and key input)
//! without a `Ui`; `render_image` draws a display list offscreen.
//!
//! Frames are drawn on demand only: after input, app messages, or when the
//! `Ui` reports an animation or timer due.
//!
//! Environment:
//! - `WEFT_CONTROL=<path>`: serve harness commands on a Unix socket at `path`
//!   (one command per line, one JSON reply per line).
//! - `WEFT_HEADLESS=1` with `WEFT_SCRIPT=<file>`: no window; run the script
//!   against an offscreen renderer, print replies, exit 0 (or 1 at the first error).
//! - `WEFT_DEVTOOLS=1`: open the inspector at start.
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this
//! file. The implementation lives in the private modules below.

use std::sync::Arc;
use std::time::Instant;

mod control;
mod gpu;
mod headless;
mod input;
mod mac;
mod runner;
mod scene;
mod state;

pub use scene::{Cursor, KeyEvent, Mods, Scene, render_image, run_scene};
pub use weft_base::{Point, Size, ThemeMode};
pub use weft_ui::{Ui, UiEvent};

/// `NSVisualEffectView` materials for the behind-window blur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    Titlebar,
    Menu,
    Popover,
    Sidebar,
    HeaderView,
    Sheet,
    WindowBackground,
    HudWindow,
    FullScreenUi,
    Tooltip,
    ContentBackground,
    UnderWindowBackground,
    UnderPageBackground,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Titlebar {
    /// The system titlebar.
    Standard,
    /// Content under a transparent titlebar; system traffic lights stay,
    /// optionally moved so their centre row sits at `traffic_lights` (logical px from top-left).
    Transparent { traffic_lights: Option<Point> },
    /// No titlebar and no traffic lights.
    Hidden,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    pub title: String,
    /// Logical size.
    pub size: Size,
    pub min_size: Option<Size>,
    pub resizable: bool,
    /// Transparent window background (needed for `material`).
    pub transparent: bool,
    /// Behind-window blur under the whole content.
    pub material: Option<Material>,
    pub titlebar: Titlebar,
}

impl Default for WindowOptions {
    fn default() -> Self {
        WindowOptions {
            title: "weft".to_string(),
            size: Size::new(1000.0, 700.0),
            min_size: Some(Size::new(400.0, 300.0)),
            resizable: true,
            transparent: false,
            material: None,
            titlebar: Titlebar::Transparent {
                traffic_lights: None,
            },
        }
    }
}

/// Window-level changes an app may care about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowEvent {
    Focused(bool),
    /// The system appearance changed (the `Ui` theme is updated already).
    SystemTheme(ThemeMode),
    /// Logical size.
    Resized(Size),
    ScaleChanged(f32),
}

/// A weft application. All methods run on the main thread.
pub trait App: 'static {
    /// Messages other threads send with `Proxy::send`.
    type Message: Send + 'static;

    /// Build the document and add sheets. The `Ui` already has the window's size.
    fn init(&mut self, cx: &mut Cx<'_, Self::Message>);

    /// One document event (drained from the `Ui` after each input batch).
    fn event(&mut self, cx: &mut Cx<'_, Self::Message>, event: UiEvent);

    /// A message from `Proxy::send`.
    fn message(&mut self, cx: &mut Cx<'_, Self::Message>, message: Self::Message) {
        let _ = (cx, message);
    }

    fn window_event(&mut self, cx: &mut Cx<'_, Self::Message>, event: WindowEvent) {
        let _ = (cx, event);
    }

    /// Right before each frame is styled and painted (update per-frame values here).
    fn before_frame(&mut self, cx: &mut Cx<'_, Self::Message>, now: Instant) {
        let _ = (cx, now);
    }

    /// The close button or Cmd+W. `true` closes the window and ends `run`.
    fn close_requested(&mut self, cx: &mut Cx<'_, Self::Message>) -> bool {
        let _ = cx;
        true
    }
}

/// Sends messages to the app from any thread; wakes the event loop.
pub struct Proxy<M: Send + 'static> {
    pub(crate) queue: state::Queue<M>,
    /// `None` when headless: messages are delivered when the harness pumps.
    pub(crate) wake: Option<winit::event_loop::EventLoopProxy<runner::UserEvent>>,
}

impl<M: Send + 'static> Clone for Proxy<M> {
    fn clone(&self) -> Self {
        Proxy {
            queue: Arc::clone(&self.queue),
            wake: self.wake.clone(),
        }
    }
}

impl<M: Send + 'static> Proxy<M> {
    /// `false` once the event loop has ended.
    pub fn send(&self, message: M) -> bool {
        if let Some(wake) = &self.wake {
            self.queue
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push_back(message);
            wake.send_event(runner::UserEvent::Wake).is_ok()
        } else {
            self.queue
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push_back(message);
            true
        }
    }
}

/// What an app callback can reach.
pub struct Cx<'a, M: Send + 'static> {
    pub(crate) core: &'a mut state::Core<M>,
}

impl<'a, M: Send + 'static> Cx<'a, M> {
    pub fn ui(&mut self) -> &mut Ui {
        &mut self.core.ui
    }
    pub fn proxy(&self) -> Proxy<M> {
        self.core.proxy.clone()
    }
    /// Asks for a frame even if the `Ui` reports nothing changed.
    pub fn request_frame(&mut self) {
        self.core.want_frame = true;
    }
    pub fn set_title(&mut self, title: &str) {
        if let Some(w) = &self.core.win {
            w.surf.window.set_title(title);
        }
    }
    /// Changes or removes the behind-window blur.
    pub fn set_material(&mut self, material: Option<Material>) {
        self.core.set_material(material);
    }
    pub fn minimize(&mut self) {
        if let Some(w) = &self.core.win {
            w.surf.window.set_minimized(true);
        }
    }
    /// Zoom (maximize) or restore.
    pub fn toggle_zoom(&mut self) {
        if let Some(w) = &self.core.win {
            w.surf.window.set_maximized(!w.surf.window.is_maximized());
        }
    }
    /// Closes the window; `run` returns.
    pub fn close(&mut self) {
        self.core.close = true;
    }
    pub fn toggle_devtools(&mut self) {
        self.core.toggle_devtools = true;
    }
    /// Logical size of the window content.
    pub fn window_size(&self) -> Size {
        self.core.ui.viewport()
    }
    pub fn is_focused(&self) -> bool {
        self.core.focused
    }
    pub fn system_theme(&self) -> ThemeMode {
        self.core.theme
    }
    /// Zoom factor on top of the display scale (Cmd+= / Cmd+-); 1.0 = 100 %.
    pub fn set_zoom(&mut self, zoom: f32) {
        self.core.set_zoom(zoom);
    }
}

/// Creates the window and runs until it closes. Honours `WEFT_HEADLESS`.
pub fn run<A: App>(options: WindowOptions, app: A) -> Result<(), String> {
    if std::env::var_os("WEFT_HEADLESS").is_some_and(|v| !v.is_empty() && v != "0") {
        headless::run(options, app)
    } else {
        runner::run(options, app)
    }
}
