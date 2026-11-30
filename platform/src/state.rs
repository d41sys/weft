//! State shared by the windowed and headless runners: the `Ui`, the window's
//! AppKit-side state, and the plumbing that moves events between the `Ui` and the `App`.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use weft_base::{Color, Cursor, Size, ThemeMode};
use weft_ui::{FrameOutput, PlatformRequest, Ui};
use winit::dpi::PhysicalPosition;
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

use crate::gpu::Surf;
use crate::input::cursor_icon;
use crate::mac::{self, Backdrop, TitlebarAction};
use crate::runner::UserEvent;
use crate::{App, Cx, Material, Proxy, Titlebar};

/// A message queue shared with every `Proxy`.
pub type Queue<M> = Arc<Mutex<VecDeque<M>>>;

impl<M: Send + 'static> Proxy<M> {
    pub(crate) fn new(wake: Option<EventLoopProxy<UserEvent>>) -> Proxy<M> {
        Proxy {
            queue: Arc::new(Mutex::new(VecDeque::new())),
            wake,
        }
    }

    /// The oldest queued message, if any.
    pub(crate) fn pop(&self) -> Option<M> {
        self.queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pop_front()
    }
}

/// The window the app runs in, as far as the platform layer is concerned.
pub struct MainWin {
    pub surf: Surf,
    pub adapter: accesskit_winit::Adapter,
    pub backdrop: Backdrop,
    pub material: Option<Material>,
    /// `WindowOptions::transparent`.
    pub base_transparent: bool,
    pub titlebar: Titlebar,
    pub scale_factor: f32,
    /// Whether the IME is currently allowed.
    pub ime: bool,
    pub cursor: Option<Cursor>,
}

impl MainWin {
    pub fn transparent(&self) -> bool {
        self.base_transparent || self.material.is_some()
    }

    /// Re-applies the custom traffic light position (AppKit resets it on resize and fullscreen).
    pub fn place_traffic_lights(&self) {
        if let Titlebar::Transparent {
            traffic_lights: Some(at),
        } = self.titlebar
        {
            mac::place_traffic_lights(&self.surf.window, at);
        }
    }
}

pub struct Core<M: Send + 'static> {
    pub ui: Ui,
    pub proxy: Proxy<M>,
    /// `None` when headless.
    pub win: Option<MainWin>,
    pub zoom: f32,
    pub focused: bool,
    pub theme: ThemeMode,
    /// A frame was asked for (`request_frame`, input that changed something).
    pub want_frame: bool,
    pub close: bool,
    pub toggle_devtools: bool,
}

/// Shows or hides the IME and places its candidate window.
fn set_ime(window: &Window, state: &mut bool, caret: Option<weft_base::Rect>, scale: f32) {
    match caret {
        Some(r) => {
            if !*state {
                window.set_ime_allowed(true);
                *state = true;
            }
            window.set_ime_cursor_area(
                PhysicalPosition::new(f64::from(r.x * scale), f64::from(r.y * scale)),
                winit::dpi::PhysicalSize::new(
                    f64::from((r.w * scale).max(1.0)),
                    f64::from((r.h * scale).max(1.0)),
                ),
            );
        }
        None => {
            if *state {
                window.set_ime_allowed(false);
                *state = false;
            }
        }
    }
}

/// Carries out the window-side requests every `Ui` can make.
pub fn carry_out_requests(
    window: &Window,
    ime: &mut bool,
    scale: f32,
    requests: Vec<PlatformRequest>,
) {
    for request in requests {
        match request {
            PlatformRequest::DragWindow => {
                let _ = window.drag_window();
            }
            PlatformRequest::TitlebarDoubleClick => match mac::titlebar_double_click_action() {
                TitlebarAction::Zoom => window.set_maximized(!window.is_maximized()),
                TitlebarAction::Minimize => window.set_minimized(true),
                TitlebarAction::Nothing => {}
            },
            PlatformRequest::SetClipboard(text) => mac::set_clipboard(&text),
            PlatformRequest::OpenUrl(url) => mac::open_url(&url),
            PlatformRequest::Ime(caret) => set_ime(window, ime, caret, scale),
        }
    }
}

/// Sets the window cursor if it differs from the last one set.
pub fn apply_cursor(window: &Window, last: &mut Option<Cursor>, cursor: Cursor) {
    if *last != Some(cursor) {
        window.set_cursor(cursor_icon(cursor));
        *last = Some(cursor);
    }
}

impl<M: Send + 'static> Core<M> {
    pub fn new(ui: Ui, proxy: Proxy<M>, theme: ThemeMode) -> Core<M> {
        Core {
            ui,
            proxy,
            win: None,
            zoom: 1.0,
            focused: true,
            theme,
            want_frame: true,
            close: false,
            toggle_devtools: false,
        }
    }

    /// Fits the `Ui` viewport to the surface: scale = display scale × zoom.
    pub fn sync_viewport(&mut self) {
        let Some(w) = &self.win else { return };
        let (pw, ph) = w.surf.size();
        let scale = w.scale_factor * self.zoom;
        self.ui
            .set_viewport(Size::new(pw as f32 / scale, ph as f32 / scale), scale);
        self.want_frame = true;
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        let zoom = zoom.clamp(0.5, 3.0);
        if (zoom - self.zoom).abs() < f32::EPSILON {
            return;
        }
        self.zoom = zoom;
        self.sync_viewport();
        if let Some(w) = &mut self.win {
            w.surf.renderer.invalidate();
        }
    }

    pub fn set_material(&mut self, material: Option<Material>) {
        let Some(w) = &mut self.win else { return };
        let was = w.transparent();
        w.material = material;
        let now = w.transparent();
        if was != now {
            w.surf.window.set_transparent(now);
            w.surf.set_translucent(now);
            let clear = match (now, self.theme) {
                (true, _) => Color::TRANSPARENT,
                (false, ThemeMode::Dark) => Color::rgba8(28, 28, 30, 255),
                (false, ThemeMode::Light) => Color::WHITE,
            };
            self.ui.set_clear_color(clear);
        }
        w.backdrop.apply(&w.surf.window, material);
        self.want_frame = true;
    }

    /// Carries out what the `Ui` asked of the window.
    pub fn carry_out(&mut self, requests: Vec<PlatformRequest>) {
        let scale = self.ui.scale();
        if let Some(w) = &mut self.win {
            carry_out_requests(&w.surf.window, &mut w.ime, scale, requests);
        }
    }
}

/// The app and its `Core`.
pub struct Rt<A: App> {
    pub app: A,
    pub core: Core<A::Message>,
}

impl<A: App> Rt<A> {
    pub fn init(&mut self) {
        let Rt { app, core } = self;
        app.init(&mut Cx { core });
    }

    /// Hands pending messages and `Ui` events to the app and carries out the
    /// window requests they led to, until all settle.
    pub fn deliver(&mut self) {
        for _ in 0..32 {
            let mut any = false;
            let Rt { app, core } = self;
            while let Some(message) = core.proxy.pop() {
                app.message(&mut Cx { core }, message);
                any = true;
            }
            for event in core.ui.events() {
                app.event(&mut Cx { core }, event);
                any = true;
            }
            let requests = core.ui.requests();
            if !requests.is_empty() {
                core.carry_out(requests);
            }
            if !any {
                break;
            }
        }
    }

    /// `App::before_frame`, then the `Ui` frame.
    pub fn begin_frame(&mut self, now: Instant) -> FrameOutput {
        let Rt { app, core } = self;
        app.before_frame(&mut Cx { core }, now);
        core.ui.frame(now)
    }
}

impl<A: App> Rt<A> {
    pub fn notify(&mut self, event: crate::WindowEvent) {
        let Rt { app, core } = self;
        app.window_event(&mut Cx { core }, event);
    }

    pub fn close_requested(&mut self) -> bool {
        let Rt { app, core } = self;
        app.close_requested(&mut Cx { core })
    }
}
