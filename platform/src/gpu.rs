//! The wgpu device and per-window surfaces.

use std::sync::Arc;

use weft_gfx::{DisplayList, FrameStats, Renderer};
use weft_ui::FontSystem;
use winit::window::Window;

/// One adapter and device shared by every window of the process.
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    instance: wgpu::Instance,
}

fn request_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), String> {
    let desc = wgpu::DeviceDescriptor {
        required_limits: adapter.limits(),
        ..Default::default()
    };
    pollster::block_on(adapter.request_device(&desc)).map_err(|e| format!("no GPU device: {e}"))
}

impl Gpu {
    /// The device for a window: the adapter is chosen to present to `window`'s surface, which is returned.
    pub fn with_window(window: &Arc<Window>) -> Result<(Gpu, wgpu::Surface<'static>), String> {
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
                adapter,
                device,
                queue,
                instance,
            },
            surface,
        ))
    }

    /// A device without any surface, for offscreen rendering.
    pub fn headless() -> Result<Gpu, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
        let (device, queue) = request_device(&adapter)?;
        Ok(Gpu {
            adapter,
            device,
            queue,
            instance,
        })
    }

    /// A second window's surface on the same device.
    pub fn surface_for(&self, window: &Arc<Window>) -> Result<wgpu::Surface<'static>, String> {
        self.instance
            .create_surface(window.clone())
            .map_err(|e| format!("cannot create the surface: {e}"))
    }
}

/// A window's Metal surface and the renderer that draws into it.
pub struct Surf {
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// A composite mode that lets what is behind the window show through, if the surface has one.
    translucent: Option<wgpu::CompositeAlphaMode>,
    pub renderer: Renderer,
}

impl Surf {
    pub fn new(
        gpu: &Gpu,
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
        transparent: bool,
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
        let translucent = caps.alpha_modes.iter().copied().find(|m| {
            matches!(
                m,
                wgpu::CompositeAlphaMode::PreMultiplied | wgpu::CompositeAlphaMode::PostMultiplied
            )
        });
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: if transparent {
                translucent.unwrap_or(wgpu::CompositeAlphaMode::Opaque)
            } else {
                wgpu::CompositeAlphaMode::Opaque
            },
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);
        let renderer = Renderer::new(&gpu.device, &gpu.queue, format);
        Ok(Surf {
            window,
            surface,
            config,
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            translucent,
            renderer,
        })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Physical size of the surface.
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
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

    /// Lets the desktop show through (`on`) or draws opaque. False when the surface has no alpha mode.
    pub fn set_translucent(&mut self, on: bool) -> bool {
        let mode = if on {
            self.translucent
        } else {
            Some(wgpu::CompositeAlphaMode::Opaque)
        };
        let Some(mode) = mode else { return false };
        if self.config.alpha_mode != mode {
            self.config.alpha_mode = mode;
            self.surface.configure(&self.device, &self.config);
            self.renderer.invalidate();
        }
        true
    }

    /// Draws `list` and presents it. `None` when no frame could be acquired (occluded, or the
    /// surface was stale and is reconfigured; a redraw is requested then).
    pub fn draw(&mut self, fonts: &mut FontSystem, list: &DisplayList) -> Option<FrameStats> {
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
        let stats =
            self.renderer
                .render(&self.device, &self.queue, fonts, list, &view, width, height);
        self.window.pre_present_notify();
        self.queue.present(frame);
        Some(stats)
    }
}
