//! The windowed runner: a winit `ApplicationHandler` that owns the main window,
//! the optional devtools window and the harness control socket.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use weft_base::{Color, Cursor, Point, Size, ThemeMode};
use weft_devtools::Devtools;
use weft_gfx::{FrameStats, RgbaImage};
use weft_harness::{Harness, Host};
use weft_ui::{InputEvent, Ui};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent as WinitEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::platform::macos::WindowAttributesExtMacOS;
use winit::window::{Theme, Window, WindowId};

use crate::control::{self, ControlRequest, reply_line};
use crate::gpu::{Gpu, Surf};
use crate::input::Input;
use crate::mac::{self, Backdrop, Pasteboard};
use crate::state::{Core, MainWin, Rt, apply_cursor, carry_out_requests};
use crate::{App, Proxy, Titlebar, WindowEvent, WindowOptions};

/// How often the inspector may refresh while the inspected window draws.
const DEVTOOLS_INTERVAL: Duration = Duration::from_millis(100);

/// What wakes the event loop from other threads.
pub enum UserEvent {
    /// `Proxy::send` queued a message.
    Wake,
    Access(accesskit_winit::Event),
    Control(ControlRequest),
}

impl From<accesskit_winit::Event> for UserEvent {
    fn from(event: accesskit_winit::Event) -> Self {
        UserEvent::Access(event)
    }
}

fn theme_mode(theme: Theme) -> ThemeMode {
    match theme {
        Theme::Light => ThemeMode::Light,
        Theme::Dark => ThemeMode::Dark,
    }
}

fn env_flag(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| !v.is_empty() && v != "0")
}

/// The inspector window with its own `Ui`.
struct DevWin {
    surf: Surf,
    ui: Ui,
    tools: Devtools,
    input: Input,
    ime: bool,
    cursor: Option<Cursor>,
    redraw: bool,
    next_frame: Option<Instant>,
}

struct Runner<A: App> {
    rt: Rt<A>,
    options: WindowOptions,
    wake: EventLoopProxy<UserEvent>,
    gpu: Option<Gpu>,
    main_id: Option<WindowId>,
    input: Input,
    dev: Option<DevWin>,
    harness: Option<Harness>,
    /// When the `Ui` wants its next frame (animation, caret blink, timer).
    next_frame: Option<Instant>,
    render_stats: FrameStats,
    /// The inspector should refresh from the inspected window.
    dev_pending: bool,
    dev_updated: Instant,
    /// The release that ends a pick click is not for the app.
    swallow_up: bool,
    error: Option<String>,
    open_devtools: bool,
}

pub fn run<A: App>(options: WindowOptions, app: A) -> Result<(), String> {
    if objc2_foundation::MainThreadMarker::new().is_none() {
        return Err("weft_platform::run must be called on the main thread".to_string());
    }
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| format!("cannot start the event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let wake = event_loop.create_proxy();

    let control_path = std::env::var_os("WEFT_CONTROL")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    if let Some(path) = &control_path {
        control::serve(path, wake.clone())?;
    }

    let theme = mac::system_theme();
    let mut ui = Ui::new();
    ui.set_clipboard(Box::new(Pasteboard));
    let core = Core::new(ui, Proxy::new(Some(wake.clone())), theme);
    let mut runner = Runner {
        rt: Rt { app, core },
        options,
        wake,
        gpu: None,
        main_id: None,
        input: Input::new(mac::double_click_interval()),
        dev: None,
        harness: Some(Harness::new()),
        next_frame: None,
        render_stats: FrameStats::default(),
        dev_pending: false,
        dev_updated: Instant::now(),
        swallow_up: false,
        error: None,
        open_devtools: env_flag("WEFT_DEVTOOLS"),
    };
    let result = event_loop
        .run_app(&mut runner)
        .map_err(|e| format!("event loop: {e}"));
    if let Some(path) = &control_path {
        let _ = std::fs::remove_file(path);
    }
    result.and(runner.error.take().map_or(Ok(()), Err))
}

impl<A: App> Runner<A> {
    fn create_main(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let o = &self.options;
        let transparent = o.transparent || o.material.is_some();
        let mut attrs = Window::default_attributes()
            .with_title(o.title.clone())
            .with_inner_size(LogicalSize::new(f64::from(o.size.w), f64::from(o.size.h)))
            .with_resizable(o.resizable)
            .with_transparent(transparent)
            .with_visible(false);
        if let Some(min) = o.min_size {
            attrs = attrs.with_min_inner_size(LogicalSize::new(f64::from(min.w), f64::from(min.h)));
        }
        attrs = match o.titlebar {
            Titlebar::Standard => attrs,
            Titlebar::Transparent { .. } => attrs
                .with_titlebar_transparent(true)
                .with_title_hidden(true)
                .with_fullsize_content_view(true),
            Titlebar::Hidden => attrs
                .with_titlebar_transparent(true)
                .with_title_hidden(true)
                .with_fullsize_content_view(true)
                .with_titlebar_buttons_hidden(true),
        };
        let window = Arc::new(
            el.create_window(attrs)
                .map_err(|e| format!("cannot create the window: {e}"))?,
        );
        let (gpu, surface) = Gpu::with_window(&window)?;
        let surf = Surf::new(&gpu, window.clone(), surface, transparent)?;
        // The adapter must exist before the window is first shown.
        let adapter =
            accesskit_winit::Adapter::with_event_loop_proxy(el, &window, self.wake.clone());
        let mut backdrop = Backdrop::default();
        if let Some(material) = o.material {
            backdrop.apply(&window, Some(material));
        }
        let scale_factor = window.scale_factor() as f32;
        let theme = window.theme().map_or_else(mac::system_theme, theme_mode);
        let win = MainWin {
            surf,
            adapter,
            backdrop,
            material: o.material,
            base_transparent: o.transparent,
            titlebar: o.titlebar,
            scale_factor,
            ime: false,
            cursor: None,
        };
        self.main_id = Some(window.id());
        self.gpu = Some(gpu);

        let core = &mut self.rt.core;
        core.theme = theme;
        core.win = Some(win);
        core.ui.set_theme(theme);
        core.ui.set_reduce_motion(mac::reduce_motion());
        if transparent {
            core.ui.set_clear_color(Color::TRANSPARENT);
        }
        core.sync_viewport();
        self.rt.init();
        self.rt.deliver();

        window.set_visible(true);
        if let Some(w) = &self.rt.core.win {
            w.place_traffic_lights();
        }
        window.request_redraw();
        self.rt.core.toggle_devtools |= self.open_devtools;
        Ok(())
    }

    /// Reconfigures the surface and the `Ui` viewport for a new physical size.
    fn resize_main(&mut self, width: u32, height: u32) {
        let Some(w) = &mut self.rt.core.win else {
            return;
        };
        if !w.surf.resize(width, height) {
            return;
        }
        w.place_traffic_lights();
        self.rt.core.sync_viewport();
        let size = self.rt.core.ui.viewport();
        self.rt.notify(WindowEvent::Resized(size));
    }

    /// One frame of the main window: app hook, style/layout/paint, draw, present, accessibility.
    fn redraw_main(&mut self) {
        self.rt.deliver();
        let out = self.rt.begin_frame(Instant::now());
        self.rt.core.want_frame = false;
        self.next_frame = out.next_frame;
        let Core { ui, win, .. } = &mut self.rt.core;
        let Some(w) = win else { return };
        apply_cursor(&w.surf.window, &mut w.cursor, out.cursor);
        let drawn = w.surf.draw(ui.fonts(), &out.list);
        if let Some(update) = out.a11y {
            w.adapter.update_if_active(|| update);
        }
        if let Some(stats) = drawn {
            self.render_stats = stats;
            if stats.damage.is_some() {
                self.dev_pending = true;
            }
        }
        self.rt.deliver();
    }

    // ---- devtools ----

    fn toggle_dev(&mut self, el: &ActiveEventLoop) {
        if self.dev.is_some() {
            self.close_dev();
        } else if let Err(e) = self.open_dev(el) {
            eprintln!("weft: devtools: {e}");
        }
    }

    fn open_dev(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let gpu = self.gpu.as_ref().ok_or("no GPU device yet")?;
        let attrs = Window::default_attributes()
            .with_title("weft devtools")
            .with_inner_size(LogicalSize::new(1100.0, 720.0));
        let window = Arc::new(
            el.create_window(attrs)
                .map_err(|e| format!("cannot create the window: {e}"))?,
        );
        let surface = gpu.surface_for(&window)?;
        let surf = Surf::new(gpu, window.clone(), surface, false)?;
        let scale = window.scale_factor() as f32;
        let (pw, ph) = surf.size();
        let mut ui = Ui::new();
        ui.set_viewport(Size::new(pw as f32 / scale, ph as f32 / scale), scale);
        ui.set_theme(window.theme().map_or(self.rt.core.theme, theme_mode));
        ui.set_clipboard(Box::new(Pasteboard));
        ui.set_reduce_motion(mac::reduce_motion());
        let tools = Devtools::new(&mut ui);
        self.dev = Some(DevWin {
            surf,
            ui,
            tools,
            input: Input::new(mac::double_click_interval()),
            ime: false,
            cursor: None,
            redraw: true,
            next_frame: None,
        });
        self.dev_pending = true;
        self.update_dev(Instant::now());
        Ok(())
    }

    fn close_dev(&mut self) {
        if self.dev.take().is_some() {
            self.rt.core.ui.set_highlight(None);
            self.rt.core.want_frame = true;
            self.swallow_up = false;
        }
    }

    /// Refreshes the inspector from the inspected `Ui`.
    fn update_dev(&mut self, now: Instant) {
        let Some(dev) = &mut self.dev else { return };
        let events = dev.ui.events();
        dev.tools.update(
            &mut dev.ui,
            &events,
            &mut self.rt.core.ui,
            &self.render_stats,
        );
        dev.redraw = true;
        dev.surf.window.request_redraw();
        self.dev_pending = false;
        self.dev_updated = now;
    }

    fn redraw_dev(&mut self) {
        let Some(dev) = &mut self.dev else { return };
        let out = dev.ui.frame(Instant::now());
        dev.redraw = false;
        dev.next_frame = out.next_frame;
        apply_cursor(&dev.surf.window, &mut dev.cursor, out.cursor);
        dev.surf.draw(dev.ui.fonts(), &out.list);
    }

    /// Sends pick-mode pointer events in the main window to the inspector. True when consumed.
    fn pick_intercept(&mut self, event: &WinitEvent) -> bool {
        if let WinitEvent::MouseInput {
            state: ElementState::Released,
            button: MouseButton::Left,
            ..
        } = event
            && self.swallow_up
        {
            self.swallow_up = false;
            return true;
        }
        let Some(dev) = &mut self.dev else {
            return false;
        };
        if !dev.tools.picking() {
            return false;
        }
        let scale = self.rt.core.ui.scale();
        let (commit, pos) = match event {
            WinitEvent::CursorMoved { position, .. } => (
                false,
                Point::new(position.x as f32 / scale, position.y as f32 / scale),
            ),
            WinitEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => (true, self.input.pos),
            _ => return false,
        };
        self.input.pos = pos;
        let node = self.rt.core.ui.hit_test(pos);
        dev.tools
            .pick(&mut dev.ui, &mut self.rt.core.ui, node, commit);
        if commit {
            self.swallow_up = true;
        }
        dev.redraw = true;
        dev.surf.window.request_redraw();
        if let Some(w) = &self.rt.core.win {
            w.surf.window.request_redraw();
        }
        true
    }

    // ---- events ----

    /// Cmd shortcuts the platform owns. True when consumed.
    fn shortcut(&mut self, code: KeyCode) -> bool {
        let mods = self.input.mods;
        if !mods.meta || mods.ctrl {
            return false;
        }
        match code {
            KeyCode::KeyI if mods.alt => self.rt.core.toggle_devtools = true,
            KeyCode::KeyW if !mods.alt => {
                if self.rt.close_requested() {
                    self.rt.core.close = true;
                }
            }
            KeyCode::KeyM if !mods.alt => {
                if let Some(w) = &self.rt.core.win {
                    w.surf.window.set_minimized(true);
                }
            }
            KeyCode::Equal | KeyCode::NumpadAdd if !mods.alt => {
                let zoom = self.rt.core.zoom * 1.1;
                self.rt
                    .core
                    .set_zoom(if (zoom - 1.0).abs() < 0.05 { 1.0 } else { zoom });
            }
            KeyCode::Minus | KeyCode::NumpadSubtract if !mods.alt => {
                let zoom = self.rt.core.zoom / 1.1;
                self.rt
                    .core
                    .set_zoom(if (zoom - 1.0).abs() < 0.05 { 1.0 } else { zoom });
            }
            KeyCode::Digit0 | KeyCode::Numpad0 if !mods.alt => self.rt.core.set_zoom(1.0),
            _ => return false,
        }
        true
    }

    fn main_event(&mut self, event: WinitEvent) {
        let now = Instant::now();
        if let Some(w) = &mut self.rt.core.win {
            w.adapter.process_event(&w.surf.window, &event);
        }
        match &event {
            WinitEvent::CloseRequested => {
                if self.rt.close_requested() {
                    self.rt.core.close = true;
                }
                return;
            }
            WinitEvent::Resized(size) => {
                self.resize_main(size.width, size.height);
                self.redraw_main();
                return;
            }
            WinitEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(w) = &mut self.rt.core.win {
                    w.scale_factor = *scale_factor as f32;
                }
                self.rt.core.sync_viewport();
                if let Some(w) = &mut self.rt.core.win {
                    w.surf.renderer.invalidate();
                    w.place_traffic_lights();
                }
                self.rt
                    .notify(WindowEvent::ScaleChanged(*scale_factor as f32));
                return;
            }
            WinitEvent::ThemeChanged(theme) => {
                let mode = theme_mode(*theme);
                self.rt.core.theme = mode;
                self.rt.core.ui.set_theme(mode);
                if let Some(w) = &mut self.rt.core.win {
                    w.surf.renderer.invalidate();
                }
                self.rt.core.want_frame = true;
                self.rt.notify(WindowEvent::SystemTheme(mode));
                self.rt.deliver();
                return;
            }
            WinitEvent::Focused(on) => {
                self.rt.core.focused = *on;
                if *on {
                    self.rt.core.ui.set_reduce_motion(mac::reduce_motion());
                }
                if let Some(w) = &self.rt.core.win {
                    w.place_traffic_lights();
                }
                self.rt.core.want_frame |=
                    self.rt.core.ui.handle(InputEvent::WindowFocus(*on), now);
                self.rt.notify(WindowEvent::Focused(*on));
                self.rt.deliver();
                return;
            }
            WinitEvent::RedrawRequested => {
                self.redraw_main();
                return;
            }
            WinitEvent::Occluded(false) => {
                self.rt.core.want_frame = true;
                return;
            }
            WinitEvent::KeyboardInput { event: key, .. }
                if key.state == ElementState::Pressed && !key.repeat =>
            {
                if let PhysicalKey::Code(code) = key.physical_key
                    && self.shortcut(code)
                {
                    return;
                }
            }
            _ => {}
        }
        if self.pick_intercept(&event) {
            return;
        }
        let scale = self.rt.core.ui.scale();
        if let Some(input) = self.input.translate(&event, scale, now) {
            let need = self.rt.core.ui.handle(input, now);
            self.rt.core.want_frame |= need;
        }
        self.rt.deliver();
    }

    fn dev_event(&mut self, event: WinitEvent) {
        let now = Instant::now();
        let Some(dev) = &mut self.dev else { return };
        match &event {
            WinitEvent::CloseRequested => {
                self.close_dev();
                return;
            }
            WinitEvent::Resized(size) => {
                if dev.surf.resize(size.width, size.height) {
                    let scale = dev.ui.scale();
                    dev.ui.set_viewport(
                        Size::new(size.width as f32 / scale, size.height as f32 / scale),
                        scale,
                    );
                    dev.redraw = true;
                }
                self.redraw_dev();
                return;
            }
            WinitEvent::ScaleFactorChanged { scale_factor, .. } => {
                let scale = *scale_factor as f32;
                let (pw, ph) = dev.surf.size();
                dev.ui
                    .set_viewport(Size::new(pw as f32 / scale, ph as f32 / scale), scale);
                dev.surf.renderer.invalidate();
                dev.redraw = true;
                return;
            }
            WinitEvent::ThemeChanged(theme) => {
                dev.ui.set_theme(theme_mode(*theme));
                dev.surf.renderer.invalidate();
                dev.redraw = true;
                return;
            }
            WinitEvent::RedrawRequested => {
                self.redraw_dev();
                return;
            }
            WinitEvent::Occluded(false) => {
                dev.redraw = true;
                return;
            }
            WinitEvent::KeyboardInput { event: key, .. }
                if key.state == ElementState::Pressed && !key.repeat =>
            {
                let mods = dev.input.mods;
                if mods.meta
                    && !mods.ctrl
                    && let PhysicalKey::Code(code) = key.physical_key
                    && (code == KeyCode::KeyW || (code == KeyCode::KeyI && mods.alt))
                {
                    self.close_dev();
                    return;
                }
            }
            _ => {}
        }
        let scale = dev.ui.scale();
        let Some(input) = dev.input.translate(&event, scale, now) else {
            return;
        };
        let need = dev.ui.handle(input, now);
        let reqs = dev.ui.requests();
        if !reqs.is_empty() {
            carry_out_requests(&dev.surf.window, &mut dev.ime, scale, reqs);
        }
        let events = dev.ui.events();
        if events.is_empty() {
            if need {
                dev.redraw = true;
            }
        } else {
            dev.tools.update(
                &mut dev.ui,
                &events,
                &mut self.rt.core.ui,
                &self.render_stats,
            );
            dev.redraw = true;
            self.dev_updated = now;
            self.dev_pending = false;
            // The inspector may have highlighted something in the app window.
            if let Some(w) = &self.rt.core.win {
                w.surf.window.request_redraw();
            }
        }
    }

    /// What follows every callback: devtools toggle, close.
    fn after_callback(&mut self, el: &ActiveEventLoop) {
        if std::mem::take(&mut self.rt.core.toggle_devtools) {
            self.toggle_dev(el);
        }
        if self.rt.core.close {
            el.exit();
        }
    }

    fn control(&mut self, el: &ActiveEventLoop, request: ControlRequest) {
        let mut harness = self.harness.take().unwrap_or_default();
        let result = harness.run(&mut LiveHost { r: self, el }, &request.line);
        self.harness = Some(harness);
        let _ = request.reply.send(reply_line(result));
    }
}

impl<A: App> ApplicationHandler<UserEvent> for Runner<A> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.main_id.is_some() {
            return;
        }
        if let Err(e) = self.create_main(el) {
            self.error = Some(e);
            el.exit();
            return;
        }
        self.after_callback(el);
    }

    fn user_event(&mut self, el: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Wake => self.rt.deliver(),
            UserEvent::Access(event) => match event.window_event {
                accesskit_winit::WindowEvent::InitialTreeRequested => {
                    let Core { ui, win, .. } = &mut self.rt.core;
                    if let Some(w) = win {
                        w.adapter.update_if_active(|| ui.a11y_tree());
                    }
                }
                accesskit_winit::WindowEvent::ActionRequested(request) => {
                    self.rt.core.ui.a11y_action(request);
                    self.rt.core.want_frame = true;
                    self.rt.deliver();
                }
                accesskit_winit::WindowEvent::AccessibilityDeactivated => {}
            },
            UserEvent::Control(request) => self.control(el, request),
        }
        self.after_callback(el);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WinitEvent) {
        if self.main_id == Some(id) {
            self.main_event(event);
        } else if self.dev.as_ref().is_some_and(|d| d.surf.window.id() == id) {
            self.dev_event(event);
        }
        self.after_callback(el);
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if let Some(drop) = self.input.take_drop() {
            self.rt.core.want_frame |= self.rt.core.ui.handle(drop, now);
            self.rt.deliver();
        }
        if let Some(dev) = &mut self.dev
            && let Some(drop) = dev.input.take_drop()
        {
            dev.redraw |= dev.ui.handle(drop, now);
        }
        self.after_callback(el);

        let mut wake = self.next_frame;
        if self.next_frame.is_some_and(|t| t <= now) {
            self.rt.core.want_frame = true;
            self.next_frame = None;
            wake = None;
        }
        if let Some(w) = &self.rt.core.win
            && (self.rt.core.want_frame || self.rt.core.ui.needs_frame(now))
        {
            w.surf.window.request_redraw();
        }

        if self.dev.is_some() {
            if self.dev_pending {
                let due = self.dev_updated + DEVTOOLS_INTERVAL;
                if due <= now {
                    self.update_dev(now);
                } else {
                    wake = wake.map_or(Some(due), |t| Some(t.min(due)));
                }
            }
            if let Some(dev) = &mut self.dev {
                let mut redraw = dev.redraw || dev.ui.needs_frame(now);
                if dev.next_frame.is_some_and(|t| t <= now) {
                    dev.next_frame = None;
                    redraw = true;
                }
                if redraw {
                    dev.surf.window.request_redraw();
                }
                if let Some(t) = dev.next_frame {
                    wake = wake.map_or(Some(t), |w| Some(w.min(t)));
                }
            }
        }
        el.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

/// The harness `Host` over the live window.
struct LiveHost<'a, A: App> {
    r: &'a mut Runner<A>,
    el: &'a ActiveEventLoop,
}

impl<A: App> Host for LiveHost<'_, A> {
    fn ui(&mut self) -> &mut Ui {
        &mut self.r.rt.core.ui
    }

    fn pump(&mut self) {
        self.r.rt.deliver();
        self.r.redraw_main();
        self.r.after_callback(self.el);
        let now = Instant::now();
        if self.r.dev.is_some() {
            if self.r.dev_pending {
                self.r.update_dev(now);
            }
            self.r.redraw_dev();
        }
    }

    fn screenshot(&mut self) -> RgbaImage {
        self.r.rt.deliver();
        let out = self.r.rt.begin_frame(Instant::now());
        let Core { ui, win, .. } = &mut self.r.rt.core;
        let w = win.as_mut().expect("the live host has a window");
        let (device, queue) = (w.surf.device().clone(), w.surf.queue().clone());
        w.surf
            .renderer
            .render_to_image(&device, &queue, ui.fonts(), &out.list)
    }

    fn resize(&mut self, size: Size) {
        let Some(w) = &self.r.rt.core.win else { return };
        let _ = w
            .surf
            .window
            .request_inner_size(LogicalSize::new(f64::from(size.w), f64::from(size.h)));
        let sf = w.scale_factor;
        self.r.resize_main(
            (size.w * sf).round().max(1.0) as u32,
            (size.h * sf).round().max(1.0) as u32,
        );
    }

    fn render_stats(&self) -> FrameStats {
        self.r.render_stats
    }

    fn wait(&mut self, d: Duration) {
        let end = Instant::now() + d;
        loop {
            self.pump();
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(Duration::from_millis(8)));
        }
    }
}
