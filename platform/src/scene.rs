//! Hosts anything that can say what to draw and take pointer and key input, in a window or
//! offscreen.

use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

use accesskit::{ActionRequest, TreeUpdate};
use weft_base::{Point, Rect, Size};
use weft_gfx::{DisplayList, Renderer, RgbaImage};
use weft_text::FontSystem;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Theme, Window, WindowId};

use crate::a11y::{HostEvent, Tool};
use crate::gpu::{Gpu, Surf};
use crate::system;

/// The pointer shape an element asks for while the pointer is over it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cursor {
    #[default]
    Default,
    Pointer,
    Text,
    Grab,
    Grabbing,
    Crosshair,
    NotAllowed,
    /// Resizes along the x axis (a vertical divider).
    ResizeX,
    /// Resizes along the y axis (a horizontal divider).
    ResizeY,
}

/// Which modifier keys are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Command on macOS.
    pub cmd: bool,
}

/// A key going down. `key` is the name of the key: the character it types (`"a"`, `"A"`,
/// `"/"`) or, for the others, `"Enter"`, `"Escape"`, `"Tab"`, `"Space"`, `"Backspace"`,
/// `"Delete"`, `"ArrowUp"`, `"ArrowDown"`, `"ArrowLeft"`, `"ArrowRight"`, `"Home"`, `"End"`,
/// `"PageUp"`, `"PageDown"`, `"F1"`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct KeyEvent {
    pub key: String,
    pub mods: Mods,
}

impl KeyEvent {
    pub fn new(key: impl Into<String>) -> KeyEvent {
        KeyEvent {
            key: key.into(),
            mods: Mods::default(),
        }
    }

    pub fn shift(mut self) -> KeyEvent {
        self.mods.shift = true;
        self
    }

    pub fn ctrl(mut self) -> KeyEvent {
        self.mods.ctrl = true;
        self
    }

    pub fn alt(mut self) -> KeyEvent {
        self.mods.alt = true;
        self
    }

    pub fn cmd(mut self) -> KeyEvent {
        self.mods.cmd = true;
        self
    }
}

/// What a window shows and how it reacts. All methods run on the main thread. Positions are
/// logical px from the window's top left.
pub trait Scene {
    /// The window's logical size and display scale changed (also called once at the start).
    fn resize(&mut self, size: Size, scale: f32);

    /// The system appearance is dark (also called once at the start).
    fn set_dark(&mut self, dark: bool);

    /// The person's wish for less motion changed (also called once at the start).
    fn set_reduced_motion(&mut self, reduced: bool);

    /// The pointer moved to `at`.
    fn pointer_move(&mut self, at: Point);

    /// The pointer left the window.
    fn pointer_leave(&mut self);

    /// The primary button went down at `at`, with `mods` held. `clicks` counts the presses in
    /// a row at about the same place and time: 1 for a single click, 2 for the second of a
    /// double click, and so on.
    fn pointer_down(&mut self, at: Point, clicks: u8, mods: Mods);

    /// The primary button went up at `at`.
    fn pointer_up(&mut self, at: Point);

    /// The wheel or trackpad scrolled by `(dx, dy)` logical px at `at`, as the system reports it.
    fn wheel(&mut self, at: Point, dx: f32, dy: f32);

    /// A key went down (also for each repeat while it is held).
    fn key_down(&mut self, key: &KeyEvent);

    /// The pointer shape for where the pointer is now.
    fn cursor(&self) -> Cursor;

    /// Whether `frame` would return something new. Input that leaves this false draws nothing.
    fn is_dirty(&self) -> bool;

    /// Whether something moves with time: while it does the window asks for a frame after
    /// each frame, and tells the scene how much real time passed with `advance`.
    fn is_animating(&self) -> bool {
        false
    }

    /// When `is_animating` is true only for something that changes at set times (the blink of
    /// a caret): the seconds until the next change. The window then sleeps until then instead of
    /// drawing frame after frame. `None` while anything else moves, and for a scene that does
    /// not blink.
    fn frame_delay(&self) -> Option<f32> {
        None
    }

    /// `seconds` of real time passed since the last frame in which the scene was animating.
    fn advance(&mut self, _seconds: f32) {}

    /// The input method is composing `text`; `cursor` is a byte range in it that it marks (its
    /// own caret). An empty `text` ends the composition.
    fn ime_preedit(&mut self, _text: &str, _cursor: Option<Range<usize>>) {}

    /// The input method committed `text`.
    fn ime_commit(&mut self, _text: &str) {}

    /// The input method was switched off or gave up: what it composes is dropped.
    fn ime_cancel(&mut self) {}

    /// Where text goes in, in logical px from the window's top left, when something takes text
    /// from an input method now: the window enables the input method then, and puts its
    /// candidate list beside this. `None` when nothing does.
    fn ime_cursor_rect(&mut self) -> Option<Rect> {
        None
    }

    /// An assistive tool attached (`true`) or went away (`false`). The scene builds the tree
    /// for it only while one is attached.
    fn a11y_set_active(&mut self, _active: bool) {}

    /// The whole tree, for a tool that attached.
    fn a11y_tree(&mut self) -> Option<TreeUpdate> {
        None
    }

    /// What changed in the tree since the last call; `None` when nothing did. Called after
    /// every frame and every input while a tool is attached.
    fn a11y_update(&mut self) -> Option<TreeUpdate> {
        None
    }

    /// A tool asked for something to be done to a node.
    fn a11y_action(&mut self, _request: ActionRequest) {}

    /// The seconds until the tree changes with no input (a live region that waits for its
    /// text to stop changing), for the window to wake at; `None` when nothing waits.
    fn a11y_delay(&self) -> Option<f32> {
        None
    }

    /// What to draw now, with the fonts its text needs. Called for every redraw; a scene with
    /// nothing new returns the list it returned before.
    fn frame(&mut self) -> (&DisplayList, &mut FontSystem);
}

/// Draws `list` offscreen at `list.size × list.scale` and reads it back, with no window.
/// `Err` when the machine has no GPU to draw with.
pub fn render_image(fonts: &mut FontSystem, list: &DisplayList) -> Result<RgbaImage, String> {
    let gpu = Gpu::headless()?;
    let mut renderer = Renderer::new(&gpu.device, &gpu.queue, wgpu::TextureFormat::Rgba8Unorm);
    Ok(renderer.render_to_image(&gpu.device, &gpu.queue, fonts, list))
}

struct Live {
    surf: Surf,
    scale: f32,
}

struct Host<'a, S: Scene> {
    title: String,
    size: Size,
    scene: &'a mut S,
    live: Option<Live>,
    pointer: Point,
    mods: Mods,
    /// The shape the window shows now.
    cursor: Cursor,
    error: Option<String>,
    /// The system's reduce-motion setting as the scene was last told.
    reduced: bool,
    /// When the last frame was drawn while the scene was animating; `None` while it is not,
    /// so the first frame of a movement has no time behind it.
    last_tick: Option<Instant>,
    /// The scene is animating only for a blink: when it is to be drawn next.
    wake_at: Option<Instant>,
    /// The last press of the primary button: when, where, and how many in a row.
    last_click: Option<(Instant, Point, u8)>,
    /// An input method is enabled, and where it was last told text goes.
    ime: Option<Rect>,
    proxy: EventLoopProxy<HostEvent>,
    /// The adapter for assistive tools, once the window exists.
    tool: Option<Tool>,
}

/// Presses of the primary button in a row count as one click each when they are this close in
/// time and in place.
const MULTI_CLICK_SECONDS: f32 = 0.5;
const MULTI_CLICK_SLOP: f32 = 4.0;

/// The longest time one frame advances the scene: a stall (a dragged window, a sleeping
/// machine) must not make a movement jump.
const MAX_FRAME_SECONDS: f32 = 0.1;

/// How many logical px one line of a wheel that counts in lines is, and how many lines a notch
/// of it moves.
const LINE_PX: f32 = 40.0;
const LINES_PER_NOTCH: f32 = 3.0;

fn icon(c: Cursor) -> CursorIcon {
    match c {
        Cursor::Default => CursorIcon::Default,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::Text => CursorIcon::Text,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::ResizeX => CursorIcon::ColResize,
        Cursor::ResizeY => CursorIcon::RowResize,
    }
}

fn mods(state: ModifiersState) -> Mods {
    Mods {
        shift: state.shift_key(),
        ctrl: state.control_key(),
        alt: state.alt_key(),
        cmd: state.super_key(),
    }
}

/// The name a key goes by in a `KeyEvent`; `None` for keys with no name (dead keys, unknown).
fn key_name(key: &Key) -> Option<String> {
    match key {
        Key::Character(s) => Some(s.to_string()),
        Key::Named(NamedKey::Space) => Some("Space".to_string()),
        Key::Named(n) => Some(format!("{n:?}")),
        Key::Dead(_) | Key::Unidentified(_) => None,
    }
}

fn dark(theme: Theme) -> bool {
    theme == Theme::Dark
}

impl<S: Scene> Host<'_, S> {
    fn open(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let attrs = Window::default_attributes()
            .with_title(self.title.clone())
            .with_inner_size(LogicalSize::new(
                f64::from(self.size.w),
                f64::from(self.size.h),
            ))
            .with_visible(false);
        let window = Arc::new(
            el.create_window(attrs)
                .map_err(|e| format!("cannot create the window: {e}"))?,
        );
        let (gpu, surface) = Gpu::with_window(&window)?;
        let surf = Surf::new(&gpu, window.clone(), surface)?;
        // The adapter is made while the window is not yet shown.
        self.tool = Some(Tool::new(el, &window, self.proxy.clone()));
        let scale = window.scale_factor() as f32;
        self.scene.set_dark(window.theme().is_some_and(dark));
        self.reduced = system::reduce_motion();
        self.scene.set_reduced_motion(self.reduced);
        self.live = Some(Live { surf, scale });
        self.sync_size();
        window.set_visible(true);
        window.request_redraw();
        Ok(())
    }

    /// Reads the system's reduce-motion setting again and tells the scene if it changed. The
    /// setting is changed in the system's settings, which takes the focus from the window, so
    /// the window looks again when it gets the focus back and when the appearance changes.
    fn sync_reduced_motion(&mut self) {
        let reduced = system::reduce_motion();
        if reduced != self.reduced {
            self.reduced = reduced;
            self.scene.set_reduced_motion(reduced);
            if let Some(live) = &self.live {
                live.surf.window.request_redraw();
            }
        }
    }

    /// Tells the scene the window's logical size.
    fn sync_size(&mut self) {
        let Some(live) = &self.live else { return };
        let (pw, ph) = live.surf.size();
        let scale = live.scale;
        self.scene
            .resize(Size::new(pw as f32 / scale, ph as f32 / scale), scale);
    }

    fn redraw(&mut self) {
        let Some(live) = &mut self.live else { return };
        let now = Instant::now();
        if let Some(last) = self.last_tick {
            let dt = now.duration_since(last).as_secs_f32();
            // A scene that slept until its next blink was not stalled: it gets the time it slept.
            let dt = if self.wake_at.is_some() {
                dt
            } else {
                dt.min(MAX_FRAME_SECONDS)
            };
            self.scene.advance(dt);
        }
        self.wake_at = None;
        let (list, fonts) = self.scene.frame();
        live.surf.draw(fonts, list);
        if self.scene.is_animating() {
            self.last_tick = Some(now);
            match self.scene.frame_delay() {
                Some(delay) => self.wake_at = Some(now + Duration::from_secs_f32(delay)),
                None => live.surf.window.request_redraw(),
            }
        } else {
            self.last_tick = None;
        }
        self.sync_a11y();
    }

    /// Gives an attached assistive tool what changed in the tree, and arranges to wake up for
    /// a change that comes with time. The time it waits is on the scene's clock, which moves
    /// only as frames pass it real time, so a frame is asked for when it is due.
    fn sync_a11y(&mut self) {
        let Some(tool) = &mut self.tool else { return };
        tool.push(self.scene);
        if let Some(delay) = self.scene.a11y_delay() {
            let now = Instant::now();
            let at = now + Duration::from_secs_f32(delay.max(0.001));
            self.wake_at = Some(self.wake_at.map_or(at, |w| w.min(at)));
            self.last_tick.get_or_insert(now);
        }
    }

    /// After input: the pointer shape follows the scene, and a frame is asked for only when
    /// the scene has something new to draw.
    fn after_input(&mut self) {
        let Some(live) = &self.live else { return };
        let cursor = self.scene.cursor();
        if cursor != self.cursor {
            self.cursor = cursor;
            live.surf.window.set_cursor(icon(cursor));
        }
        if self.scene.is_dirty() {
            // What came in restarts a blink: time before it does not count towards the next.
            if self.wake_at.is_some() {
                self.last_tick = None;
            }
            live.surf.window.request_redraw();
        }
        self.sync_ime();
        self.sync_a11y();
    }

    /// The input method is on while a field that takes text has the focus, and told where the
    /// caret is.
    fn sync_ime(&mut self) {
        let Some(live) = &self.live else { return };
        let area = self.scene.ime_cursor_rect();
        match (area, self.ime) {
            (Some(r), old) => {
                if old.is_none() {
                    live.surf.window.set_ime_allowed(true);
                }
                if old != Some(r) {
                    live.surf.window.set_ime_cursor_area(
                        LogicalPosition::new(f64::from(r.x), f64::from(r.y)),
                        LogicalSize::new(f64::from(r.w), f64::from(r.h)),
                    );
                    self.ime = Some(r);
                }
            }
            (None, Some(_)) => {
                live.surf.window.set_ime_allowed(false);
                self.ime = None;
            }
            (None, None) => {}
        }
    }

    /// How many presses in a row this one is.
    fn count_click(&mut self) -> u8 {
        let now = Instant::now();
        let clicks = match self.last_click {
            Some((at, p, n))
                if now.duration_since(at).as_secs_f32() <= MULTI_CLICK_SECONDS
                    && (p.x - self.pointer.x).abs() <= MULTI_CLICK_SLOP
                    && (p.y - self.pointer.y).abs() <= MULTI_CLICK_SLOP =>
            {
                n.saturating_add(1)
            }
            _ => 1,
        };
        self.last_click = Some((now, self.pointer, clicks));
        clicks
    }
}

impl<S: Scene> ApplicationHandler<HostEvent> for Host<'_, S> {
    fn user_event(&mut self, _el: &ActiveEventLoop, event: HostEvent) {
        let HostEvent::Access(event) = event;
        if let Some(tool) = &mut self.tool {
            tool.handle(self.scene, event);
        }
        self.after_input();
    }

    fn new_events(&mut self, _el: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. })
            && let Some(live) = &self.live
        {
            live.surf.window.request_redraw();
        }
    }

    /// While a scene waits for its next blink the loop sleeps until it is due.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        el.set_control_flow(match self.wake_at {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_none()
            && let Err(e) = self.open(el)
        {
            self.error = Some(e);
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(tool), Some(live)) = (&mut self.tool, &self.live) {
            tool.process_event(&live.surf.window, &event);
        }
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                if let Some(live) = &mut self.live
                    && live.surf.resize(size.width, size.height)
                {
                    self.sync_size();
                    self.redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(live) = &mut self.live {
                    live.scale = scale_factor as f32;
                    live.surf.renderer.invalidate();
                    self.sync_size();
                    if let Some(live) = &self.live {
                        live.surf.window.request_redraw();
                    }
                }
            }
            WindowEvent::Focused(true) => self.sync_reduced_motion(),
            WindowEvent::ThemeChanged(theme) => {
                self.sync_reduced_motion();
                self.scene.set_dark(dark(theme));
                if let Some(live) = &mut self.live {
                    live.surf.renderer.invalidate();
                    live.surf.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(live) = &self.live {
                    self.pointer = Point::new(
                        position.x as f32 / live.scale,
                        position.y as f32 / live.scale,
                    );
                    self.scene.pointer_move(self.pointer);
                    self.after_input();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.scene.pointer_leave();
                self.after_input();
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                match state {
                    ElementState::Pressed => {
                        let clicks = self.count_click();
                        self.scene.pointer_down(self.pointer, clicks, self.mods);
                    }
                    ElementState::Released => self.scene.pointer_up(self.pointer),
                }
                self.after_input();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(live) = &self.live {
                    let (dx, dy) = match delta {
                        MouseScrollDelta::LineDelta(x, y) => {
                            (x * LINE_PX * LINES_PER_NOTCH, y * LINE_PX * LINES_PER_NOTCH)
                        }
                        MouseScrollDelta::PixelDelta(p) => {
                            (p.x as f32 / live.scale, p.y as f32 / live.scale)
                        }
                    };
                    self.scene.wheel(self.pointer, dx, dy);
                    self.after_input();
                }
            }
            WindowEvent::ModifiersChanged(m) => self.mods = mods(m.state()),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed
                    && let Some(key) = key_name(&event.logical_key)
                {
                    self.scene.key_down(&KeyEvent {
                        key,
                        mods: self.mods,
                    });
                    self.after_input();
                }
            }
            WindowEvent::Ime(event) => {
                match event {
                    Ime::Preedit(text, cursor) => self
                        .scene
                        .ime_preedit(&text, cursor.map(|(from, to)| from..to)),
                    Ime::Commit(text) => self.scene.ime_commit(&text),
                    Ime::Disabled => self.scene.ime_cancel(),
                    Ime::Enabled => {}
                }
                self.after_input();
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Occluded(false) => {
                if let Some(live) = &self.live {
                    live.surf.window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

/// Opens a window of logical `size` and runs `scene` in it until the window closes.
/// Frames are drawn on demand: after input that made the scene dirty, a resize, a change of
/// scale, of the system appearance or of reduced motion, and, while the scene says it is animating, one after
/// another with the real time between them passed to `Scene::advance`.
pub fn run_scene<S: Scene>(title: &str, size: Size, mut scene: S) -> Result<(), String> {
    if objc2_foundation::MainThreadMarker::new().is_none() {
        return Err("weft_platform::run_scene must be called on the main thread".to_string());
    }
    let event_loop = EventLoop::<HostEvent>::with_user_event()
        .build()
        .map_err(|e| format!("cannot start the event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut host = Host {
        title: title.to_string(),
        size,
        scene: &mut scene,
        live: None,
        pointer: Point::ZERO,
        mods: Mods::default(),
        cursor: Cursor::Default,
        error: None,
        reduced: false,
        last_tick: None,
        wake_at: None,
        last_click: None,
        ime: None,
        proxy: event_loop.create_proxy(),
        tool: None,
    };
    event_loop
        .run_app(&mut host)
        .map_err(|e| format!("event loop: {e}"))?;
    host.error.take().map_or(Ok(()), Err)
}
