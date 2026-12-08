//! The wgpu device and per-window surfaces.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::frames::{Vsync, present_mode, waits_at_present};
use crate::scene::DrawReport;
use web_time::Instant;
use weft_gfx::{DisplayList, FrameTimer, OutputSpace, Renderer};
use weft_text::FontSystem;
use winit::window::Window;

/// The size, in physical px, of what a window draws on. It is the window's inner size, except on
/// iOS, where the window library says the part the system keeps free (the safe area) and the
/// view that is drawn on is the whole screen.
pub(crate) fn surface_size(window: &Window) -> winit::dpi::PhysicalSize<u32> {
    #[cfg(target_os = "ios")]
    {
        window.outer_size()
    }
    #[cfg(not(target_os = "ios"))]
    {
        window.inner_size()
    }
}

/// Process-wide lock serializing Vulkan/driver instance creation, adapter enumeration, and
/// instance destruction so concurrent threads do not race inside `dlopen`/`dlclose` in the
/// system Vulkan loader on Linux.
#[cfg(not(target_family = "wasm"))]
fn vulkan_loader_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Process-wide lock serializing GPU submissions, pipeline creation, and resource teardown on the
/// shared headless device so concurrent threads do not hit Mesa/lavapipe multithreaded queue or
/// teardown races.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn shared_headless_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Holds a `wgpu::Instance` and serializes its drop (which invokes `vkDestroyInstance` /
/// `dlclose` on Linux) against concurrent Vulkan loader initialization.
struct GuardedInstance(Option<wgpu::Instance>);

impl GuardedInstance {
    fn new(instance: wgpu::Instance) -> Self {
        Self(Some(instance))
    }

    #[cfg(not(target_family = "wasm"))]
    fn get(&self) -> &wgpu::Instance {
        self.0.as_ref().expect("wgpu instance alive until drop")
    }
}

impl Drop for GuardedInstance {
    fn drop(&mut self) {
        #[cfg(not(target_family = "wasm"))]
        {
            let _guard = vulkan_loader_lock();
            drop(self.0.take());
        }
        #[cfg(target_family = "wasm")]
        {
            drop(self.0.take());
        }
    }
}

/// One adapter and device shared by every window of the process.
///
/// Field declaration order matches Vulkan's child-before-parent teardown hierarchy:
/// `queue` -> `device` -> `adapter` -> `instance`.
pub struct Gpu {
    pub queue: wgpu::Queue,
    pub device: wgpu::Device,
    pub adapter: wgpu::Adapter,
    /// The instance the adapter came from, which every surface is made from.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    instance: GuardedInstance,
    /// Set when the device is lost (the driver reset, the GPU was removed, the system took it
    /// back): everything made with it is gone, and `recover` makes it again.
    lost: Arc<AtomicBool>,
}

#[cfg(not(target_family = "wasm"))]
impl Drop for Gpu {
    fn drop(&mut self) {
        if !self.lost.load(Ordering::Acquire) {
            let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        }
    }
}

/// Has `lost` set when `device` is lost, and keeps the device's errors from ending the process
/// while it is: a device that is gone answers every call with an error, and the window is
/// about to make a new one. Any other error ends the process as wgpu's own handler does.
fn watch_loss(device: &wgpu::Device) -> Arc<AtomicBool> {
    let lost = Arc::new(AtomicBool::new(false));
    let flag = lost.clone();
    device.set_device_lost_callback(move |reason, message| {
        eprintln!("weft: the GPU device was lost ({reason:?}): {message}");
        flag.store(true, Ordering::Release);
    });
    let flag = lost.clone();
    device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
        if !flag.load(Ordering::Acquire) {
            panic!("wgpu error: {error}");
        }
    }));
    lost
}

impl Gpu {
    /// Whether the device was lost since it was made (or last recovered). The loss is told by
    /// the device when it is polled, so this polls it: a turn of the event loop is not a
    /// reason to wait for the GPU.
    pub fn is_lost(&self) -> bool {
        let _ = self.device.poll(wgpu::PollType::Poll);
        self.lost.load(Ordering::Acquire)
    }
}

fn device_description(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
        required_limits: wgpu::Limits::downlevel_webgl2_defaults()
            .using_resolution(adapter.limits())
            .using_alignment(adapter.limits()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }
}

#[cfg(not(target_family = "wasm"))]
fn request_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), String> {
    pollster::block_on(adapter.request_device(&device_description(adapter)))
        .map_err(|e| format!("no GPU device: {e}"))
}

#[cfg(not(target_family = "wasm"))]
impl Gpu {
    /// The device for a window: the adapter is chosen to present to `window`'s surface, which is returned.
    pub fn with_window(window: &Arc<Window>) -> Result<(Gpu, wgpu::Surface<'static>), String> {
        let _guard = vulkan_loader_lock();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("cannot create the surface: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
        let (device, queue) = request_device(&adapter)?;
        Ok((
            Gpu {
                lost: watch_loss(&device),
                queue,
                device,
                adapter,
                instance: GuardedInstance::new(instance),
            },
            surface,
        ))
    }

    /// A surface for a further window, to present with this device: the instance and the
    /// adapter are the ones every window of the process shares. `Err` when the adapter cannot
    /// present to it.
    pub fn surface(&self, window: &Arc<Window>) -> Result<wgpu::Surface<'static>, String> {
        let surface = self.bare_surface(window)?;
        if !self.adapter.is_surface_supported(&surface) {
            return Err("the GPU cannot present to the window".to_string());
        }
        Ok(surface)
    }

    /// Makes the device again after it was lost: from the same adapter when that still gives
    /// one, else from a new adapter (`compatible` is a surface it is to present to). Whatever
    /// was made with the old device (surfaces configured with it, renderers, textures) is to be
    /// made again by their owners (`Surf::rebuild`).
    pub fn recover(&mut self, compatible: Option<&wgpu::Surface<'_>>) -> Result<(), String> {
        let _guard = vulkan_loader_lock();
        let (device, queue) = match request_device(&self.adapter) {
            Ok(made) => made,
            Err(_) => {
                self.adapter = pollster::block_on(self.instance.get().request_adapter(
                    &wgpu::RequestAdapterOptions {
                        power_preference: wgpu::PowerPreference::HighPerformance,
                        compatible_surface: compatible,
                        ..Default::default()
                    },
                ))
                .map_err(|e| format!("no GPU adapter: {e}"))?;
                request_device(&self.adapter)?
            }
        };
        self.lost = watch_loss(&device);
        self.device = device;
        self.queue = queue;
        Ok(())
    }

    /// A surface for `window` that nothing has asked the adapter about.
    pub fn bare_surface(&self, window: &Arc<Window>) -> Result<wgpu::Surface<'static>, String> {
        self.instance
            .get()
            .create_surface(window.clone())
            .map_err(|e| format!("cannot create the surface: {e}"))
    }

    /// The device offscreen pictures are drawn with, made the first time it is asked for and
    /// shared by the whole process. An `Err` (no adapter) is kept too, so a process with no GPU
    /// asks the system once.
    ///
    /// It is one device, not one for each caller, because the system's Vulkan library is not
    /// safe to start and stop from several threads at once: it loads and unloads the drivers
    /// while another thread is inside one, which ended test processes (a thread of the test
    /// harness for each picture) with SIGSEGV now and then on Linux. A device is for any number
    /// of threads, and this one is never dropped.
    pub fn shared_headless() -> Result<&'static Gpu, String> {
        static SHARED: std::sync::OnceLock<Result<Gpu, String>> = std::sync::OnceLock::new();
        SHARED
            .get_or_init(Gpu::headless)
            .as_ref()
            .map_err(Clone::clone)
    }

    /// A device of its own without any surface, for offscreen rendering. Serializes Vulkan/driver
    /// initialization across threads so concurrent callers do not race inside the loader.
    pub fn headless() -> Result<Gpu, String> {
        let _guard = vulkan_loader_lock();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
        let (device, queue) = request_device(&adapter)?;
        Ok(Gpu {
            lost: watch_loss(&device),
            queue,
            device,
            adapter,
            instance: GuardedInstance::new(instance),
        })
    }
}

/// The device of the page, made once for its canvas. A browser has no blocking calls, so it is
/// asked for with `await`.
#[cfg(target_family = "wasm")]
impl Gpu {
    /// The device for `canvas` and the surface that presents to it: WebGPU where the browser has
    /// it, else WebGL2. A canvas takes one kind of context for good, so WebGPU is tried to the
    /// end (an adapter and a device) before the canvas is asked for its context, and the fallback
    /// meets a canvas no one has taken.
    pub async fn for_canvas(
        canvas: &web_sys::HtmlCanvasElement,
    ) -> Result<(Gpu, wgpu::Surface<'static>), String> {
        match Gpu::webgpu(canvas).await {
            Ok(found) => Ok(found),
            Err(webgpu) => Gpu::webgl(canvas).await.map_err(|webgl| {
                format!("this browser has neither WebGPU ({webgpu}) nor WebGL2 ({webgl})")
            }),
        }
    }

    fn instance(backends: wgpu::Backends) -> wgpu::Instance {
        wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
    }

    async fn request(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                ..Default::default()
            })
            .await
            .map_err(|e| format!("no GPU adapter: {e}"))?;
        let (device, queue) = adapter
            .request_device(&device_description(&adapter))
            .await
            .map_err(|e| format!("no GPU device: {e}"))?;
        Ok((adapter, device, queue))
    }

    async fn webgpu(
        canvas: &web_sys::HtmlCanvasElement,
    ) -> Result<(Gpu, wgpu::Surface<'static>), String> {
        let instance = Gpu::instance(wgpu::Backends::BROWSER_WEBGPU);
        let (adapter, device, queue) = Gpu::request(&instance, None).await?;
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| format!("cannot create the surface: {e}"))?;
        Ok((
            Gpu {
                lost: watch_loss(&device),
                queue,
                device,
                adapter,
                instance: GuardedInstance::new(instance),
            },
            surface,
        ))
    }

    async fn webgl(
        canvas: &web_sys::HtmlCanvasElement,
    ) -> Result<(Gpu, wgpu::Surface<'static>), String> {
        let instance = Gpu::instance(wgpu::Backends::GL);
        // WebGL2 makes the adapter from the canvas's own context.
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| format!("cannot create the surface: {e}"))?;
        let (adapter, device, queue) = Gpu::request(&instance, Some(&surface)).await?;
        Ok((
            Gpu {
                lost: watch_loss(&device),
                queue,
                device,
                adapter,
                instance: GuardedInstance::new(instance),
            },
            surface,
        ))
    }
}

/// A window's GPU surface and the renderer that draws into it.
///
/// Field declaration order drops child resources before parents: `timer` (its query set and
/// buffers) -> `renderer` (which also joins its pipeline prewarm thread) -> `surface` -> `queue`
/// -> `device` -> `window`.
pub struct Surf {
    timer: Option<FrameTimer>,
    pub renderer: Renderer,
    surface: wgpu::Surface<'static>,
    queue: wgpu::Queue,
    device: wgpu::Device,
    pub window: Arc<Window>,
    config: wgpu::SurfaceConfiguration,
    /// The ways the surface can be composited with what is behind the window.
    alpha_modes: Vec<wgpu::CompositeAlphaMode>,
    /// The ways it can present, and the choice of vsync the present mode is made from.
    present_modes: Vec<wgpu::PresentMode>,
    vsync: Vsync,
    /// The surface can present in Display P3 in the format it has.
    p3: bool,
}

impl Surf {
    pub fn new(
        gpu: &Gpu,
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
    ) -> Result<Surf, String> {
        let caps = surface.get_capabilities(&gpu.adapter);
        // The renderer writes sRGB-encoded values, so a non-sRGB format.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| *f == wgpu::TextureFormat::Bgra8Unorm)
            .or_else(|| caps.formats.iter().copied().find(|f| !f.is_srgb()))
            .or_else(|| caps.formats.first().copied())
            .ok_or("the surface offers no texture format")?;
        let p3 = caps
            .color_spaces(format)
            .contains(wgpu::SurfaceColorSpaces::DISPLAY_P3);
        let size = surface_size(&window);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
                wgpu::CompositeAlphaMode::Opaque
            } else {
                caps.alpha_modes.first().copied().unwrap_or_default()
            },
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);
        let renderer = Renderer::new(&gpu.device, &gpu.queue, format);
        renderer.prewarm(&gpu.device);
        Ok(Surf {
            window,
            surface,
            config,
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            renderer,
            timer: None,
            alpha_modes: caps.alpha_modes,
            present_modes: caps.present_modes,
            vsync: Vsync::On,
            p3,
        })
    }

    /// Draws in Display P3 (`wide`) or in sRGB, as far as the surface can present it: the
    /// colour space is the system's own for the format, and a screen or an API with no Display
    /// P3 stays in sRGB. True when what the window draws in changed, so that it has to be drawn
    /// again whole.
    pub fn set_wide_color(&mut self, wide: bool) -> bool {
        let space = if wide && self.p3 {
            OutputSpace::DisplayP3
        } else {
            OutputSpace::Srgb
        };
        if self.renderer.output_space() == space {
            return false;
        }
        self.config.color_space = match space {
            OutputSpace::DisplayP3 => space.surface(),
            OutputSpace::Srgb => wgpu::SurfaceColorSpace::Auto,
        };
        self.surface.configure(&self.device, &self.config);
        self.renderer.set_output_space(space);
        true
    }

    /// Presents in the way `vsync` asks for, among the ways the surface has. True when the
    /// present mode changed.
    pub fn set_vsync(&mut self, vsync: Vsync) -> bool {
        self.vsync = vsync;
        let mode = present_mode(vsync, &self.present_modes);
        if self.config.present_mode == mode {
            return false;
        }
        self.config.present_mode = mode;
        self.surface.configure(&self.device, &self.config);
        true
    }

    /// Whether a present waits for the display's next refresh, which then paces the frames.
    pub fn waits_at_present(&self) -> bool {
        waits_at_present(self.config.present_mode)
    }

    /// Makes the surface, the renderer and what they hold again with the device `gpu` made
    /// after the old one was lost. The next frame is drawn whole.
    #[cfg(not(target_family = "wasm"))]
    pub fn rebuild(&mut self, gpu: &Gpu) -> Result<(), String> {
        let surface = gpu.surface(&self.window)?;
        let caps = surface.get_capabilities(&gpu.adapter);
        if !caps.formats.contains(&self.config.format) {
            self.config.format = caps
                .formats
                .iter()
                .copied()
                .find(|f| *f == wgpu::TextureFormat::Bgra8Unorm)
                .or_else(|| caps.formats.iter().copied().find(|f| !f.is_srgb()))
                .or_else(|| caps.formats.first().copied())
                .ok_or("the new device offers no texture format")?;
        }
        let p3 = caps
            .color_spaces(self.config.format)
            .contains(wgpu::SurfaceColorSpaces::DISPLAY_P3);
        self.alpha_modes = caps.alpha_modes;
        self.present_modes = caps.present_modes;
        if !self.alpha_modes.contains(&self.config.alpha_mode) {
            self.config.alpha_mode = self.alpha_modes.first().copied().unwrap_or_default();
        }
        self.config.present_mode = present_mode(self.vsync, &self.present_modes);
        self.p3 = p3;
        if !p3 {
            self.config.color_space = wgpu::SurfaceColorSpace::Auto;
        }
        surface.configure(&gpu.device, &self.config);
        self.timer = None;
        self.surface = surface;
        self.device = gpu.device.clone();
        self.queue = gpu.queue.clone();
        self.renderer = Renderer::new(&gpu.device, &gpu.queue, self.config.format);
        self.renderer.prewarm(&gpu.device);
        if self.config.color_space == wgpu::SurfaceColorSpace::DisplayP3 {
            self.renderer.set_output_space(OutputSpace::DisplayP3);
        }
        self.window.request_redraw();
        Ok(())
    }

    /// Gives back everything the window holds on the GPU that can be made again, for a window
    /// that is hidden or minimised (see `Renderer::release`).
    pub fn release(&mut self) {
        self.renderer.release();
    }

    /// Lets what is behind the window show through the parts of the picture that are
    /// transparent (the frame is premultiplied, as the renderer makes it), or draws it opaque
    /// again. True when the surface is transparent now: false when the system offers no way to
    /// composite it so.
    pub fn set_transparent(&mut self, transparent: bool) -> bool {
        let mode = if transparent {
            [
                wgpu::CompositeAlphaMode::PreMultiplied,
                wgpu::CompositeAlphaMode::Inherit,
            ]
            .into_iter()
            .find(|m| self.alpha_modes.contains(m))
        } else {
            [wgpu::CompositeAlphaMode::Opaque]
                .into_iter()
                .find(|m| self.alpha_modes.contains(m))
        };
        let Some(mode) = mode else {
            return false;
        };
        if self.config.alpha_mode != mode {
            self.config.alpha_mode = mode;
            self.surface.configure(&self.device, &self.config);
            self.renderer.invalidate();
        }
        transparent
    }

    /// Physical size of the surface.
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Gives back what the renderer keeps for frames that are coming (see
    /// `Renderer::trim_idle`): for a window that has drawn nothing for a while.
    pub fn trim_idle(&mut self) {
        self.renderer.trim_idle();
    }

    /// Reconfigures for a new physical size. False when nothing changed.
    pub fn resize(&mut self, width: u32, height: u32) -> bool {
        let (width, height) = (width.max(1), height.max(1));
        if (self.config.width, self.config.height) == (width, height) {
            return false;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.renderer.invalidate();
        true
    }

    /// Draws `list` and presents it. `None` when no frame could be acquired (occluded, or the
    /// surface was stale and is reconfigured; a redraw is requested then).
    pub fn draw(
        &mut self,
        fonts: &mut FontSystem,
        list: &DisplayList,
        time_gpu: bool,
    ) -> Option<DrawReport> {
        if let Some(timer) = &mut self.timer {
            timer.poll(&self.device, &self.queue);
        }
        let started = Instant::now();
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.surface.configure(&self.device, &self.config);
                self.renderer.invalidate();
                self.window.request_redraw();
                frame
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                self.renderer.invalidate();
                self.window.request_redraw();
                return None;
            }
            // Occluded or timed out: winit reports when drawing can resume; asking again here would spin.
            _ => return None,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let (width, height) = (frame.texture.width(), frame.texture.height());
        let timer = if time_gpu {
            if self.timer.is_none() {
                self.timer = FrameTimer::new(&self.device, &self.queue);
            }
            self.timer.as_mut()
        } else {
            None
        };
        let (_, gpu_timing) = self.renderer.render_with_timing(
            &self.device,
            &self.queue,
            fonts,
            list,
            &view,
            width,
            height,
            timer,
        );
        self.window.pre_present_notify();
        self.queue.present(frame);
        Some(DrawReport {
            ms: started.elapsed().as_secs_f32() * 1e3,
            gpu: self.renderer.usage(),
            gpu_timing,
        })
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use weft_base::{Color, Radii, Rect, Size};
    use weft_gfx::{Cmd, DisplayList, Paint};

    use super::*;

    fn picture() -> DisplayList {
        DisplayList {
            cmds: vec![Cmd::Rect {
                rect: Rect::new(10.0, 10.0, 60.0, 40.0),
                radii: Radii::all(6.0),
                paint: Paint::Solid(Color::new(0.8, 0.3, 0.2, 1.0)),
            }],
            clear: Color::WHITE,
            size: Size::new(96.0, 64.0),
            scale: 1.0,
        }
    }

    /// A lost device is noticed, a new one is made, and what is drawn with it is the picture the
    /// old one drew.
    #[test]
    fn a_lost_device_is_made_again_and_draws_the_same_picture() {
        let Ok(mut gpu) = Gpu::headless() else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let mut fonts = FontSystem::new();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut renderer = Renderer::new(&gpu.device, &gpu.queue, format);
        let before = renderer.render_to_image(&gpu.device, &gpu.queue, &mut fonts, &picture());
        assert!(!gpu.is_lost());
        // The system takes the device away.
        gpu.device.destroy();
        assert!(gpu.is_lost(), "the loss was not reported");
        gpu.recover(None).expect("a new device");
        assert!(!gpu.is_lost(), "the new device is not lost");
        renderer = Renderer::new(&gpu.device, &gpu.queue, format);
        let after = renderer.render_to_image(&gpu.device, &gpu.queue, &mut fonts, &picture());
        assert_eq!(before, after);
    }

    #[test]
    fn a_frame_and_a_retained_blit_return_gpu_timestamps() {
        let gpu = match Gpu::shared_headless() {
            Ok(gpu) => gpu,
            Err(reason) if reason.starts_with("no GPU adapter:") => {
                eprintln!("{reason}: skipped");
                return;
            }
            Err(reason) => panic!("could not create the test device: {reason}"),
        };
        let (device, queue) = (&gpu.device, &gpu.queue);
        let supported = gpu
            .adapter
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY);
        let mut timer = FrameTimer::new(device, queue);
        assert_eq!(timer.is_some(), supported);
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let (width, height) = (96, 64);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("timestamp test target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let target = texture.create_view(&Default::default());
        let mut renderer = Renderer::new(device, queue, format);
        let mut fonts = FontSystem::new();
        let list = picture();
        let mut render = |timer: Option<&mut FrameTimer>| {
            renderer.render_with_timing(
                device, queue, &mut fonts, &list, &target, width, height, timer,
            )
        };
        let (first, full) = render(timer.as_mut());
        let (second, busy) = render(timer.as_mut());
        assert!(first.damage.is_some(), "the first frame draws the list");
        assert!(second.damage.is_none(), "the unchanged frame only blits");
        assert!(
            busy.is_none(),
            "a frame can draw while its predecessor's timing is pending"
        );
        let Some(timer) = timer.as_mut() else {
            assert!(full.is_none(), "a device without queries reports no timing");
            eprintln!("GPU adapter has no timestamp queries; checked the untimed draw");
            return;
        };
        let read = |timer: &mut FrameTimer, timing: weft_gfx::GpuTiming| {
            for _ in 0..2 {
                device
                    .poll(wgpu::PollType::Wait {
                        submission_index: None,
                        timeout: Some(std::time::Duration::from_secs(5)),
                    })
                    .expect("test work completes");
                timer.poll(device, queue);
            }
            let ms = timing.get().copied().flatten().expect("GPU elapsed time");
            assert!(ms.is_finite() && ms > 0.0, "GPU elapsed time: {ms}");
        };
        read(timer, full.expect("the first frame has a timing"));
        let (_, blit) = render(Some(timer));
        read(timer, blit.expect("the blit also has a timing"));
    }

    /// A device lost after the timestamps were read back but before the timer looked at them
    /// leaves that frame without a timing; it does not end the window thread.
    #[test]
    fn a_device_lost_during_readback_gives_no_timing() {
        let Ok(gpu) = Gpu::headless() else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let (device, queue) = (&gpu.device, &gpu.queue);
        let Some(mut timer) = FrameTimer::new(device, queue) else {
            eprintln!("GPU adapter has no timestamp queries: skipped");
            return;
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("timestamp loss target"),
            size: wgpu::Extent3d {
                width: 96,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let target = texture.create_view(&Default::default());
        let mut renderer = Renderer::new(device, queue, format);
        let mut fonts = FontSystem::new();
        let (_, timing) = renderer.render_with_timing(
            device,
            queue,
            &mut fonts,
            &picture(),
            &target,
            96,
            64,
            Some(&mut timer),
        );
        let timing = timing.expect("the frame is timed");
        let wait = || {
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(std::time::Duration::from_secs(5)),
                })
                .expect("test work completes");
        };
        wait();
        timer.poll(device, queue);
        // The readback's map completes here, then the system takes the device away.
        wait();
        device.destroy();
        timer.poll(device, queue);
        assert_eq!(timing.get(), Some(&None), "a lost readback has no timing");
    }
}
