//! The wgpu device and per-window surfaces.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::frames::{Vsync, present_mode, waits_at_present};
use weft_gfx::{DisplayList, FrameStats, OutputSpace, Renderer};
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
    instance: GuardedInstance,
    /// Set when the device is lost (the driver reset, the GPU was removed, the system took it
    /// back): everything made with it is gone and has to be made again.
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

/// Records device loss and wakes the host when the browser tells it between turns. A lost
/// device answers every call with an error; other errors still end the run as wgpu's own
/// handler does.
fn watch_loss(device: &wgpu::Device, wake: impl Fn() + Send + 'static) -> Arc<AtomicBool> {
    let lost = Arc::new(AtomicBool::new(false));
    let flag = lost.clone();
    device.set_device_lost_callback(move |reason, message| {
        eprintln!("weft: the GPU device was lost ({reason:?}): {message}");
        flag.store(true, Ordering::Release);
        wake();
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
        required_limits: wgpu::Limits::downlevel_webgl2_defaults()
            .using_resolution(adapter.limits())
            .using_alignment(adapter.limits()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }
}

async fn request_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, String> {
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|e| format!("no GPU adapter: {e}"))
}

async fn request_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), String> {
    adapter
        .request_device(&device_description(adapter))
        .await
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
        let adapter = pollster::block_on(request_adapter(&instance, Some(&surface)))?;
        let (device, queue) = pollster::block_on(request_device(&adapter))?;
        Ok((
            Gpu {
                lost: watch_loss(&device, || {}),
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
        let (device, queue) = pollster::block_on(async {
            match request_device(&self.adapter).await {
                Ok(made) => Ok(made),
                Err(_) => {
                    self.adapter = request_adapter(self.instance.get(), compatible).await?;
                    request_device(&self.adapter).await
                }
            }
        })?;
        self.lost = watch_loss(&device, || {});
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
        let adapter = pollster::block_on(request_adapter(&instance, None))?;
        let (device, queue) = pollster::block_on(request_device(&adapter))?;
        Ok(Gpu {
            lost: watch_loss(&device, || {}),
            queue,
            device,
            adapter,
            instance: GuardedInstance::new(instance),
        })
    }
}

/// Browser GPU requests must finish outside the event callback that started them.
#[cfg(target_family = "wasm")]
impl Gpu {
    /// The device for `canvas` and the surface that presents to it: WebGPU where the browser has
    /// it, else WebGL2. A canvas takes one kind of context for good, so WebGPU is tried to the
    /// end (an adapter and a device) before the canvas is asked for its context, and the fallback
    /// meets a canvas no one has taken.
    pub async fn for_canvas(
        canvas: &web_sys::HtmlCanvasElement,
        wake: impl Fn() + Clone + Send + 'static,
    ) -> Result<(Gpu, wgpu::Surface<'static>), String> {
        let instance = Gpu::instance(wgpu::Backends::BROWSER_WEBGPU);
        match Gpu::canvas_device(instance, canvas, true, wake.clone()).await {
            Ok(found) => Ok(found),
            Err(webgpu) => {
                let instance = Gpu::instance(wgpu::Backends::GL);
                Gpu::canvas_device(instance, canvas, false, wake)
                    .await
                    .map_err(|webgl| {
                        format!("this browser has neither WebGPU ({webgpu}) nor WebGL2 ({webgl})")
                    })
            }
        }
    }

    fn instance(backends: wgpu::Backends) -> wgpu::Instance {
        wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
    }

    /// Asks for another adapter and device without changing the canvas's kind of context.
    pub(crate) fn recover_canvas<F: Fn() + Send + 'static>(
        &self,
        canvas: web_sys::HtmlCanvasElement,
        wake: F,
    ) -> impl Future<Output = Result<(Gpu, wgpu::Surface<'static>), String>> + use<F> {
        let instance = self.instance.get().clone();
        let webgpu = self.adapter.get_info().backend == wgpu::Backend::BrowserWebGpu;
        async move { Gpu::canvas_device(instance, &canvas, webgpu, wake).await }
    }

    async fn canvas_device(
        instance: wgpu::Instance,
        canvas: &web_sys::HtmlCanvasElement,
        webgpu: bool,
        wake: impl Fn() + Send + 'static,
    ) -> Result<(Gpu, wgpu::Surface<'static>), String> {
        let surface = || {
            instance
                .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
                .map_err(|e| format!("cannot create the surface: {e}"))
        };
        let (adapter, device, queue, surface) = if webgpu {
            let adapter = request_adapter(&instance, None).await?;
            let (device, queue) = request_device(&adapter).await?;
            (adapter, device, queue, surface()?)
        } else {
            // WebGL2 makes the adapter from the canvas's own context.
            let surface = surface()?;
            let adapter = request_adapter(&instance, Some(&surface)).await?;
            let (device, queue) = request_device(&adapter).await?;
            (adapter, device, queue, surface)
        };
        Ok((
            Gpu {
                lost: watch_loss(&device, wake),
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
/// Field declaration order drops child resources before parents: `renderer` (which also joins its
/// pipeline prewarm thread) -> `surface` -> `queue` -> `device` -> `window`.
pub struct Surf {
    pub renderer: Renderer,
    surface: wgpu::Surface<'static>,
    queue: wgpu::Queue,
    device: wgpu::Device,
    pub window: Arc<Window>,
    config: wgpu::SurfaceConfiguration,
    lost: Arc<AtomicBool>,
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
            lost: gpu.lost.clone(),
            renderer,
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
        self.configure();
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
        self.configure();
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
        self.rebuild_on(gpu, gpu.surface(&self.window)?)
    }

    /// Gives the window a surface and renderer made with the replacement device.
    pub(crate) fn rebuild_on(
        &mut self,
        gpu: &Gpu,
        surface: wgpu::Surface<'static>,
    ) -> Result<(), String> {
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
        self.surface = surface;
        self.device = gpu.device.clone();
        self.queue = gpu.queue.clone();
        self.lost = gpu.lost.clone();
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
            self.configure();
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
        self.configure();
        self.renderer.invalidate();
        true
    }

    fn configure(&self) {
        // Keep changes to the configuration while the browser is making a new device.
        if !self.lost.load(Ordering::Acquire) {
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Draws `list` and presents it. `None` when no frame could be acquired (occluded, or the
    /// surface was stale and is reconfigured; a redraw is requested then).
    pub fn draw(&mut self, fonts: &mut FontSystem, list: &DisplayList) -> Option<FrameStats> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.configure();
                self.renderer.invalidate();
                self.window.request_redraw();
                frame
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.configure();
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
        let stats =
            self.renderer
                .render(&self.device, &self.queue, fonts, list, &view, width, height);
        self.window.pre_present_notify();
        self.queue.present(frame);
        Some(stats)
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

    #[test]
    fn device_loss_wakes_a_waiting_host_once() {
        let Ok(mut gpu) = Gpu::headless() else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let (wake, host) = std::sync::mpsc::channel();
        // As `recover` does, so `Drop for Gpu` sees the loss and does not wait on a gone device.
        gpu.lost = watch_loss(&gpu.device, move || wake.send(()).unwrap());
        let lost = gpu.lost.clone();
        assert!(host.try_recv().is_err(), "a live device woke the host");

        gpu.device.destroy();
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        host.try_recv().expect("device loss did not wake the host");
        assert!(lost.load(Ordering::Acquire));
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        assert!(host.try_recv().is_err(), "one loss woke the host twice");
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
}
