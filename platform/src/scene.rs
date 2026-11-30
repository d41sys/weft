//! Hosts anything that can say what to draw and take pointer and key input, in a window or
//! offscreen.

use std::sync::Arc;
use std::time::Instant;

use weft_base::{Point, Size};
use weft_gfx::{DisplayList, Renderer, RgbaImage};
use weft_text::FontSystem;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Theme, Window, WindowId};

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

    /// The primary button went down at `at`.
    fn pointer_down(&mut self, at: Point);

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

    /// `seconds` of real time passed since the last frame in which the scene was animating.
    fn advance(&mut self, _seconds: f32) {}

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
}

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
            self.scene.advance(dt.min(MAX_FRAME_SECONDS));
        }
        let (list, fonts) = self.scene.frame();
        live.surf.draw(fonts, list);
        if self.scene.is_animating() {
            self.last_tick = Some(now);
            live.surf.window.request_redraw();
        } else {
            self.last_tick = None;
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
            live.surf.window.request_redraw();
        }
    }
}

impl<S: Scene> ApplicationHandler for Host<'_, S> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_none()
            && let Err(e) = self.open(el)
        {
            self.error = Some(e);
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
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
                    ElementState::Pressed => self.scene.pointer_down(self.pointer),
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
    let event_loop = EventLoop::new().map_err(|e| format!("cannot start the event loop: {e}"))?;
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
    };
    event_loop
        .run_app(&mut host)
        .map_err(|e| format!("event loop: {e}"))?;
    host.error.take().map_or(Ok(()), Err)
}
