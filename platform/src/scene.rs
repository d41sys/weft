//! Hosts anything that can say what to draw and take a press, in a window or offscreen,
//! with no `weft_ui` document: the host of the code-built element tree.

use std::sync::Arc;

use weft_base::{Point, Size};
use weft_gfx::{DisplayList, Renderer, RgbaImage};
use weft_text::FontSystem;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Theme, Window, WindowId};

use crate::gpu::{Gpu, Surf};

/// What a window shows and how it reacts. All methods run on the main thread.
pub trait Scene {
    /// The window's logical size and display scale changed (also called once at the start).
    fn resize(&mut self, size: Size, scale: f32);

    /// The system appearance is dark (also called once at the start).
    fn set_dark(&mut self, dark: bool);

    /// A primary button press at `at`, logical px. True when something changed and a frame is due.
    fn press(&mut self, at: Point) -> bool;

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
    cursor: Point,
    error: Option<String>,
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
        let surf = Surf::new(&gpu, window.clone(), surface, false)?;
        let scale = window.scale_factor() as f32;
        self.scene.set_dark(window.theme().is_some_and(dark));
        self.live = Some(Live { surf, scale });
        self.sync_size();
        window.set_visible(true);
        window.request_redraw();
        Ok(())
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
        let (list, fonts) = self.scene.frame();
        live.surf.draw(fonts, list);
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
            WindowEvent::ThemeChanged(theme) => {
                self.scene.set_dark(dark(theme));
                if let Some(live) = &mut self.live {
                    live.surf.renderer.invalidate();
                    live.surf.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(live) = &self.live {
                    self.cursor = Point::new(
                        position.x as f32 / live.scale,
                        position.y as f32 / live.scale,
                    );
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if self.scene.press(self.cursor)
                    && let Some(live) = &self.live
                {
                    live.surf.window.request_redraw();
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
/// Frames are drawn on demand: after a press that changed something, a resize, a change of
/// scale or of the system appearance.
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
        cursor: Point::ZERO,
        error: None,
    };
    event_loop
        .run_app(&mut host)
        .map_err(|e| format!("event loop: {e}"))?;
    host.error.take().map_or(Ok(()), Err)
}
