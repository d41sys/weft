//! The wgpu device and per-window surfaces.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::frames::{Vsync, present_mode, waits_at_present};
use crate::scene::DrawReport;
use web_time::{Duration, Instant};
use weft_gfx::{DisplayList, FrameTimer, OutputSpace, Renderer, Target};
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

/// One adapter and device shared by every window of the process.
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The instance the adapter came from, which every surface is made from.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    instance: wgpu::Instance,
    /// Set when the device is lost (the driver reset, the GPU was removed, the system took it
    /// back): everything made with it is gone and has to be made again.
    lost: Arc<AtomicBool>,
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
    let mut wanted = wgpu::Features::TIMESTAMP_QUERY;
    // Elsewhere such a buffer is in memory the GPU is slow to read.
    if adapter.get_info().device_type == wgpu::DeviceType::IntegratedGpu {
        wanted |= wgpu::Features::MAPPABLE_PRIMARY_BUFFERS;
    }
    wgpu::DeviceDescriptor {
        required_features: adapter.features() & wanted,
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
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("cannot create the surface: {e}"))?;
        let adapter = pollster::block_on(request_adapter(&instance, Some(&surface)))?;
        let (device, queue) = pollster::block_on(request_device(&adapter))?;
        Ok((
            Gpu {
                lost: watch_loss(&device, || {}),
                adapter,
                device,
                queue,
                instance,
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
        let (device, queue) = pollster::block_on(async {
            match request_device(&self.adapter).await {
                Ok(made) => Ok(made),
                Err(_) => {
                    self.adapter = request_adapter(&self.instance, compatible).await?;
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
        static INIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = INIT.lock().unwrap_or_else(|e| e.into_inner());
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(request_adapter(&instance, None))?;
        let (device, queue) = pollster::block_on(request_device(&adapter))?;
        Ok(Gpu {
            lost: watch_loss(&device, || {}),
            adapter,
            device,
            queue,
            instance,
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
        let instance = self.instance.clone();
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
                adapter,
                device,
                queue,
                instance,
            },
            surface,
        ))
    }
}

/// Has `renderer` compile on threads what `window` would wait for.
fn make_ready(renderer: &Renderer, device: &wgpu::Device, window: &Arc<Window>) {
    renderer.prewarm(device);
    let window = Arc::downgrade(window);
    renderer.compile_apart(move || {
        if let Some(window) = window.upgrade() {
            window.request_redraw();
        }
    });
}

/// The pictures the window of `surface` shows its frames with; they are of one format.
#[cfg(target_os = "macos")]
fn pool_of(
    surface: &wgpu::Surface<'static>,
    format: wgpu::TextureFormat,
) -> Option<crate::pool::Pool> {
    (format == wgpu::TextureFormat::Bgra8Unorm)
        .then(|| crate::pool::Pool::new(surface))
        .flatten()
}

/// A window's Metal surface and the renderer that draws into it.
pub struct Surf {
    /// Hardware timestamps of the frames it draws, where the device has them.
    timer: Option<FrameTimer>,
    /// The window is covered or hidden, as far as is known: there may be no drawable, so the
    /// next frame asks for one before it draws anything.
    unseen: bool,
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    /// The pictures the frames are shown with, in place of the surface's.
    #[cfg(target_os = "macos")]
    pool: Option<crate::pool::Pool>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub renderer: Renderer,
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
        make_ready(&renderer, &gpu.device, &window);
        Ok(Surf {
            #[cfg(target_os = "macos")]
            pool: pool_of(&surface, format),
            window,
            surface,
            config,
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            lost: gpu.lost.clone(),
            renderer,
            timer: None,
            unseen: false,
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

    /// Lets `frames` frames wait to be shown behind the one on screen
    /// (`frames::frame_latency`). True when that changed.
    pub fn set_frame_latency(&mut self, frames: u32) -> bool {
        #[cfg(target_os = "macos")]
        if self.pool.is_some() {
            // No frame waits for a drawable.
            return false;
        }
        if self.config.desired_maximum_frame_latency == frames {
            return false;
        }
        self.config.desired_maximum_frame_latency = frames;
        self.configure();
        true
    }

    /// Whether a present waits for the display's next refresh, which then paces the frames.
    pub fn waits_at_present(&self) -> bool {
        waits_at_present(self.config.present_mode)
    }

    /// Whether the next frame would be drawn at once although the display has not shown the last:
    /// who asks for frames in step with the display has to wait for it. The first frame of a
    /// new size waits for nothing.
    pub fn runs_ahead(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            self.waits_at_present() && self.pool.as_ref().is_some_and(|p| p.is_of(self.kind()))
        }
        #[cfg(not(target_os = "macos"))]
        false
    }

    /// The pictures the window's frames are.
    #[cfg(target_os = "macos")]
    fn kind(&self) -> crate::pool::Kind {
        crate::pool::Kind {
            size: (self.config.width, self.config.height),
            p3: self.config.color_space == wgpu::SurfaceColorSpace::DisplayP3,
            opaque: self.config.alpha_mode == wgpu::CompositeAlphaMode::Opaque,
        }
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
        #[cfg(target_os = "macos")]
        {
            self.pool = pool_of(&surface, self.config.format);
        }
        self.timer = None;
        self.surface = surface;
        self.device = gpu.device.clone();
        self.queue = gpu.queue.clone();
        self.lost = gpu.lost.clone();
        self.renderer = Renderer::new(&gpu.device, &gpu.queue, self.config.format);
        make_ready(&self.renderer, &gpu.device, &self.window);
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
        #[cfg(target_os = "macos")]
        if let Some(pool) = &mut self.pool {
            pool.trim();
        }
        // Or the next frame would take it all again before it asked for a drawable.
        self.unseen = true;
    }

    /// Lets what is behind the window show through the parts of the picture that are
    /// transparent (the frame is premultiplied, as the renderer makes it), or draws it opaque
    /// again. True when the surface is transparent now: false when the system offers no way to
    /// composite it so.
    pub fn set_transparent(&mut self, transparent: bool) -> bool {
        let mode = if transparent {
            see_through(&self.alpha_modes)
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
        #[cfg(target_os = "macos")]
        if let Some(pool) = &mut self.pool {
            pool.trim();
        }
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
    /// surface was stale and is reconfigured; a redraw is requested then). With `new_glyphs`, the
    /// time it may take for glyphs never drawn before, it may be left unfinished
    /// (`weft_gfx::FrameStats::unfinished`).
    pub fn draw(
        &mut self,
        fonts: &mut FontSystem,
        list: &DisplayList,
        time_gpu: bool,
        new_glyphs: Option<Duration>,
    ) -> Option<DrawReport> {
        self.renderer.limit_new_glyphs(new_glyphs);
        if let Some(timer) = &mut self.timer {
            timer.poll(&self.device, &self.queue);
        }
        if time_gpu && self.timer.is_none() {
            self.timer = FrameTimer::new(&self.device, &self.queue);
        }
        #[cfg(target_os = "macos")]
        let kind = self.kind();
        let timer = self.timer.as_mut().filter(|_| time_gpu);
        let Surf {
            surface,
            device,
            queue,
            config,
            renderer,
            ..
        } = self;
        let started = Instant::now();
        let mut waited = Duration::ZERO;
        #[cfg(target_os = "macos")]
        if let Some(pool) = &mut self.pool {
            // The system says when it is seen again.
            if self.unseen && !crate::panel::is_seen(&self.window) {
                return None;
            }
            self.unseen = false;
            let asked = Instant::now();
            let frame = loop {
                match pool.take(device, kind) {
                    Ok(Some(frame)) => break frame,
                    Ok(None) if asked.elapsed() > Duration::from_secs(1) => {
                        self.window.request_redraw();
                        return None;
                    }
                    Err(crate::pool::NoPicture) => {
                        // From now on the surface's own are drawn into.
                        self.pool = None;
                        self.window.request_redraw();
                        return None;
                    }
                    Ok(None) => pool.wait(device),
                }
            };
            waited = asked.elapsed();
            let view = frame.view();
            let (width, height) = kind.size;
            let target = Target::Here(view);
            let gpu_timing = renderer
                .render_with_timing(device, queue, fonts, list, target, width, height, timer)
                .1;
            let scale = self.window.scale_factor();
            pool.show(queue, renderer.submitted(), frame, scale);
            return Some(DrawReport {
                ms: started.elapsed().as_secs_f32() * 1e3,
                wait_ms: waited.as_secs_f32() * 1e3,
                gpu: self.renderer.usage(),
                gpu_timing,
                input_ms: None,
            });
        }
        let mut got = None;
        let mut take = || {
            let asked = Instant::now();
            let got = got.insert(surface.get_current_texture());
            waited = asked.elapsed();
            match got {
                wgpu::CurrentSurfaceTexture::Success(frame)
                | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(
                    frame
                        .texture
                        .create_view(&wgpu::TextureViewDescriptor::default()),
                ),
                _ => None,
            }
        };
        let target = if self.unseen {
            take().map(Target::Here)
        } else {
            Some(Target::Late(&mut take))
        };
        let gpu_timing = target.and_then(|target| {
            let (width, height) = (config.width, config.height);
            renderer
                .render_with_timing(device, queue, fonts, list, target, width, height, timer)
                .1
        });
        self.unseen = false;
        let frame = match got? {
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
            _ => {
                self.unseen = true;
                return None;
            }
        };
        self.window.pre_present_notify();
        self.queue.present(frame);
        Some(DrawReport {
            ms: started.elapsed().as_secs_f32() * 1e3,
            wait_ms: waited.as_secs_f32() * 1e3,
            gpu: self.renderer.usage(),
            gpu_timing,
            input_ms: None,
        })
    }
}

/// The mode in which what is behind the window shows through a premultiplied frame. wgpu calls a
/// Metal layer that is not opaque `PostMultiplied`, though Core Animation reads what is in it as
/// premultiplied; elsewhere that mode is what it says, and would draw the frame too bright.
fn see_through(modes: &[wgpu::CompositeAlphaMode]) -> Option<wgpu::CompositeAlphaMode> {
    use wgpu::CompositeAlphaMode::{Inherit, PostMultiplied, PreMultiplied};
    [PreMultiplied, Inherit]
        .into_iter()
        .chain(cfg!(target_os = "macos").then_some(PostMultiplied))
        .find(|m| modes.contains(m))
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use weft_base::{Color, Radii, Rect, Size};
    use weft_gfx::{Cmd, DisplayList, Paint};

    use super::*;

    #[test]
    fn a_metal_window_can_be_seen_through() {
        use wgpu::CompositeAlphaMode::{Inherit, Opaque, PostMultiplied, PreMultiplied};
        // What wgpu says of every Metal layer.
        let metal = see_through(&[Opaque, PostMultiplied]);
        assert_eq!(metal, cfg!(target_os = "macos").then_some(PostMultiplied));
        assert_eq!(
            see_through(&[Opaque, PostMultiplied, PreMultiplied]),
            Some(PreMultiplied)
        );
        assert_eq!(see_through(&[Opaque, Inherit]), Some(Inherit));
        assert_eq!(see_through(&[Opaque]), None);
    }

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

    /// The pixels of `texture`, 4 bytes each, row after row.
    fn pixels(gpu: &Gpu, texture: &wgpu::Texture) -> Vec<u8> {
        let (width, height) = (texture.width(), texture.height());
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let pixels = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("test pixels"),
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &pixels,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        gpu.queue.submit(Some(encoder.finish()));
        pixels.map_async(wgpu::MapMode::Read, .., |read| read.expect("the pixels"));
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the copy completes");
        let bytes = pixels.slice(..).get_mapped_range().expect("the pixels");
        let rows = bytes.chunks_exact(row as usize);
        rows.flat_map(|r| &r[..width as usize * 4])
            .copied()
            .collect()
    }

    /// Frames of a scroll are drawn into the picture of the window itself. Each shows what a
    /// renderer that never drew one before makes of it, as does a small change after them, which
    /// has no frame before it to be drawn onto, and a frame that reads what is under a layer.
    #[test]
    fn a_frame_drawn_straight_into_its_target_is_the_one_that_is_copied() {
        let Ok(gpu) = Gpu::headless() else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let (device, queue) = (&gpu.device, &gpu.queue);
        let format = wgpu::TextureFormat::Bgra8Unorm;
        // Not a multiple of what the renderer rounds the size of its own textures to.
        let (width, height) = (250, 130);
        let target = || {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("window picture"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        };
        let list = |y: f32, dot: f32, glass: bool| {
            let rect = |rect: Rect, radius: f32, color: Color| Cmd::Rect {
                rect,
                radii: Radii::all(radius),
                paint: Paint::Solid(color),
            };
            let mut cmds: Vec<Cmd> = (0..8)
                .map(|i| {
                    let row = Rect::new(-2.0, i as f32 * 20.0 - y, 254.0, 17.3);
                    rect(row, 5.0, Color::new(0.1 * i as f32, 0.5, 0.3, 0.8))
                })
                .collect();
            cmds.push(rect(Rect::new(dot, 50.0, 9.0, 9.0), 4.5, Color::BLACK));
            if glass {
                cmds.push(Cmd::PushLayer(weft_gfx::Layer {
                    id: 1,
                    bounds: Rect::new(30.0, 30.0, 120.0, 60.0),
                    radii: Radii::all(8.0),
                    opacity: 0.9,
                    transform: weft_base::Transform::IDENTITY.into(),
                    blend: weft_base::BlendMode::Normal,
                    filters: Vec::new(),
                    effect: None,
                    backdrop: vec![weft_base::Filter::Blur(4.0)],
                }));
                cmds.push(Cmd::PopLayer);
            }
            DisplayList {
                cmds,
                clear: Color::WHITE,
                size: Size::new(250.0, 130.0),
                scale: 1.0,
            }
        };
        let mut fonts = FontSystem::new();
        let mut renderer = Renderer::new(device, queue, format);
        let mut timer = FrameTimer::new(device, queue);
        let mut frame = |renderer: &mut Renderer, list: &DisplayList, timer: Option<&mut _>| {
            let picture = target();
            let view = Target::Here(picture.create_view(&Default::default()));
            let (stats, timing) = renderer
                .render_with_timing(device, queue, &mut fonts, list, view, width, height, timer);
            (pixels(&gpu, &picture), stats, timing)
        };
        let (mut calls, mut damage) = (Vec::new(), Vec::new());
        for (n, list) in [
            list(0.0, 10.0, false),
            list(1.5, 10.0, false),
            list(3.0, 10.0, false),
            list(3.0, 14.0, false),
            list(3.0, 18.0, false),
            list(4.5, 18.0, false),
            list(6.0, 18.0, true),
            list(7.5, 18.0, true),
            list(9.0, 18.0, true),
        ]
        .iter()
        .enumerate()
        {
            let (got, drawn, _) = frame(&mut renderer, list, None);
            let mut new = Renderer::new(device, queue, format);
            let (want, copied, _) = frame(&mut new, list, None);
            assert!(got == want, "frame {n}");
            calls.push(i64::from(copied.draw_calls) - i64::from(drawn.draw_calls));
            damage.push(drawn.damage);
        }
        // The copy is one draw, the only one a frame that is drawn whole can do without.
        assert_eq!(calls[..3], [0, 1, 1]);
        // The first small change is drawn whole, onto the retained frame, and the next onto that.
        assert_eq!(damage[3], Some(Rect::new(0.0, 0.0, 250.0, 130.0)));
        assert!(damage[4].is_some_and(|d| d.w < 20.0), "{:?}", damage[4]);
        let copied = calls[6..].iter().all(|&saved| saved <= 0);
        assert!(copied, "the layer reads what is under it: {calls:?}");

        let Some(timer) = timer.as_mut() else {
            return;
        };
        for y in [20.0, 21.5] {
            frame(&mut renderer, &list(y, 18.0, false), None);
        }
        let (.., timing) = frame(&mut renderer, &list(23.0, 18.0, false), Some(timer));
        for _ in 0..2 {
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("test work completes");
            timer.poll(device, queue);
        }
        let ms = timing.expect("a timing").get().copied().flatten();
        assert!(ms.is_some_and(|ms| ms > 0.0), "GPU elapsed time: {ms:?}");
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
        let mut renderer = Renderer::new(&gpu.device, &gpu.queue, format);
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
                device,
                queue,
                &mut fonts,
                &list,
                Target::Here(target.clone()),
                width,
                height,
                timer,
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

    /// A frame with nowhere to be shown is kept: the next one shows it without drawing it
    /// again, and a timer it was given is free for that one. One that finds its drawable late
    /// is shown in it.
    #[test]
    fn a_frame_without_a_drawable_is_shown_by_the_next() {
        let Ok(gpu) = Gpu::headless() else {
            eprintln!("no GPU adapter: skipped");
            return;
        };
        let (device, queue) = (&gpu.device, &gpu.queue);
        let (width, height) = (96, 64);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("late target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut renderer = Renderer::new(device, queue, texture.format());
        let mut fonts = FontSystem::new();
        let first = picture();
        let mut next = picture();
        next.clear = Color::BLACK;
        let mut timer = FrameTimer::new(device, queue);
        let mut render = |list: &DisplayList, seen: bool, timer: Option<&mut FrameTimer>| {
            let mut ask = || seen.then(|| texture.create_view(&Default::default()));
            let target = Target::Late(&mut ask);
            renderer.render_with_timing(
                device, queue, &mut fonts, list, target, width, height, timer,
            )
        };
        assert!(
            render(&first, false, None).0.damage.is_some(),
            "it is drawn"
        );
        assert!(render(&first, false, timer.as_mut()).1.is_none());
        let (shown, timing) = render(&first, true, timer.as_mut());
        assert!(shown.damage.is_none(), "it is not drawn again");
        assert_eq!(timing.is_some(), timer.is_some(), "the timer is free");
        assert!(render(&next, true, None).0.damage.is_some());

        let bytes = pixels(&gpu, &texture);
        let at = |x: u32, y: u32| {
            let i = ((y * width + x) * 4) as usize;
            [bytes[i], bytes[i + 1], bytes[i + 2]]
        };
        assert_eq!(at(2, 2), [0, 0, 0], "the ground of the next");
        assert_ne!(at(40, 30), [0, 0, 0], "its box");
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
            Target::Here(target),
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
