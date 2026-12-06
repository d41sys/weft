//! GPU objects shared by the whole renderer: instance layouts, pipelines, bind-group
//! layouts, the texture pool and grow-only buffers.

use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use bytemuck::{Pod, Zeroable};

/// Internal frame format: premultiplied, sRGB-encoded 8-bit RGBA (blending happens in encoded space).
pub(crate) const FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Rounded clips a single draw can test.
pub(crate) const MAX_CLIPS: usize = 6;

/// Solid/gradient fills, borders, shadows (128 bytes).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct PrimInst {
    pub quad: [f32; 4],
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub p: [[f32; 4]; 4],
    pub meta: [u32; 4],
}

const _: () = assert!(size_of::<PrimInst>() == 128);

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct GlyphInst {
    pub pos: [f32; 4],
    pub color: [f32; 4],
    pub meta: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct ImageInst {
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub params: [f32; 4],
    pub tint: [f32; 4],
    pub meta: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct CompInst {
    pub m0: [f32; 4],
    pub m1: [f32; 4],
    pub tex: [f32; 4],
    pub cm: [[f32; 4]; 4],
    pub off: [f32; 4],
    pub meta: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct FxInst {
    pub quad: [f32; 4],
    pub a: [f32; 4],
    pub b: [f32; 4],
}

/// A chain of rounded clips, tested in the fragment shader (matches `ClipSet` in common.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct ClipSet {
    pub n: [u32; 4],
    pub rect: [[f32; 4]; MAX_CLIPS],
    pub radii: [[f32; 4]; MAX_CLIPS],
}

/// One pipeline per (shader entry, blend state).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pipe {
    Prim,
    Erase,
    Fill,
    GlyphMask,
    GlyphColor,
    Image,
    Normal,
    Plus,
    DstIn,
    DstOut,
    Adv,
    Replace,
    Blur,
    Down,
    /// A path's coverage mask, painted.
    PathFill,
    /// Multiplies what is there by a path's coverage mask (or by what the mask leaves).
    MaskIn,
}

const PIPE_COUNT: usize = 16;

impl Pipe {
    /// Bytes per instance of this pipeline's vertex layout.
    pub fn stride(self) -> usize {
        match self {
            Pipe::Prim | Pipe::Erase | Pipe::Fill | Pipe::PathFill | Pipe::MaskIn => {
                size_of::<PrimInst>()
            }
            Pipe::GlyphMask | Pipe::GlyphColor => size_of::<GlyphInst>(),
            Pipe::Image => size_of::<ImageInst>(),
            Pipe::Normal | Pipe::Plus | Pipe::DstIn | Pipe::DstOut | Pipe::Adv | Pipe::Replace => {
                size_of::<CompInst>()
            }
            Pipe::Blur | Pipe::Down => size_of::<FxInst>(),
        }
    }
}

const PRIM_ATTRS: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
    4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Uint32x4
];
const GLYPH_ATTRS: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Uint32x4];
const IMAGE_ATTRS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Uint32x4
];
const COMP_ATTRS: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4,
    5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Uint32x4
];
const FX_ATTRS: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

fn instance_layout(stride: usize, attrs: &[wgpu::VertexAttribute]) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout {
        array_stride: stride as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: attrs,
    }
}

fn blend(src: wgpu::BlendFactor, dst: wgpu::BlendFactor) -> wgpu::BlendState {
    let c = wgpu::BlendComponent {
        src_factor: src,
        dst_factor: dst,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState { color: c, alpha: c }
}

struct PipelineBank {
    layout_prim: wgpu::PipelineLayout,
    layout_tex: wgpu::PipelineLayout,
    layout_adv: wgpu::PipelineLayout,
    mod_prim: OnceLock<wgpu::ShaderModule>,
    mod_glyph: OnceLock<wgpu::ShaderModule>,
    mod_image: OnceLock<wgpu::ShaderModule>,
    mod_comp: OnceLock<wgpu::ShaderModule>,
    mod_fx: OnceLock<wgpu::ShaderModule>,
    pipes: [OnceLock<wgpu::RenderPipeline>; PIPE_COUNT],
    prewarm_started: AtomicBool,
    cancelled: AtomicBool,
}

impl PipelineBank {
    fn module(device: &wgpu::Device, label: &str, body: &str) -> wgpu::ShaderModule {
        let common = include_str!("shaders/common.wgsl");
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(format!("{common}\n{body}").into()),
        })
    }

    fn prim_mod(&self, device: &wgpu::Device) -> &wgpu::ShaderModule {
        self.mod_prim
            .get_or_init(|| Self::module(device, "weft prim", include_str!("shaders/prim.wgsl")))
    }

    fn glyph_mod(&self, device: &wgpu::Device) -> &wgpu::ShaderModule {
        self.mod_glyph
            .get_or_init(|| Self::module(device, "weft glyph", include_str!("shaders/glyph.wgsl")))
    }

    fn image_mod(&self, device: &wgpu::Device) -> &wgpu::ShaderModule {
        self.mod_image
            .get_or_init(|| Self::module(device, "weft image", include_str!("shaders/image.wgsl")))
    }

    fn comp_mod(&self, device: &wgpu::Device) -> &wgpu::ShaderModule {
        self.mod_comp
            .get_or_init(|| Self::module(device, "weft comp", include_str!("shaders/comp.wgsl")))
    }

    fn fx_mod(&self, device: &wgpu::Device) -> &wgpu::ShaderModule {
        self.mod_fx
            .get_or_init(|| Self::module(device, "weft fx", include_str!("shaders/fx.wgsl")))
    }

    fn build(&self, device: &wgpu::Device, p: Pipe) -> wgpu::RenderPipeline {
        use wgpu::BlendFactor as F;
        let over = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let dest_out = blend(F::Zero, F::OneMinusSrcAlpha);
        let plus = blend(F::One, F::One);
        let dest_in = blend(F::Zero, F::SrcAlpha);
        let replace = wgpu::BlendState::REPLACE;

        let make = |label: &str,
                    layout: &wgpu::PipelineLayout,
                    module: &wgpu::ShaderModule,
                    vs: &str,
                    fs: &str,
                    buffer: wgpu::VertexBufferLayout<'_>,
                    state: wgpu::BlendState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs),
                    buffers: &[Some(buffer)],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FMT,
                        blend: Some(state),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                cache: None,
                multiview_mask: None,
            })
        };

        match p {
            Pipe::Prim => make(
                "prim",
                &self.layout_prim,
                self.prim_mod(device),
                "vs_prim",
                "fs_prim",
                instance_layout(size_of::<PrimInst>(), &PRIM_ATTRS),
                over,
            ),
            Pipe::Erase => make(
                "erase",
                &self.layout_prim,
                self.prim_mod(device),
                "vs_prim",
                "fs_prim",
                instance_layout(size_of::<PrimInst>(), &PRIM_ATTRS),
                dest_out,
            ),
            Pipe::PathFill => make(
                "path fill",
                &self.layout_tex,
                self.prim_mod(device),
                "vs_prim",
                "fs_path",
                instance_layout(size_of::<PrimInst>(), &PRIM_ATTRS),
                over,
            ),
            Pipe::MaskIn => make(
                "mask in",
                &self.layout_tex,
                self.prim_mod(device),
                "vs_prim",
                "fs_mask_in",
                instance_layout(size_of::<PrimInst>(), &PRIM_ATTRS),
                dest_in,
            ),
            Pipe::Fill => make(
                "fill",
                &self.layout_prim,
                self.prim_mod(device),
                "vs_prim",
                "fs_fill",
                instance_layout(size_of::<PrimInst>(), &PRIM_ATTRS),
                replace,
            ),
            Pipe::GlyphMask => make(
                "glyph mask",
                &self.layout_tex,
                self.glyph_mod(device),
                "vs_glyph",
                "fs_mask",
                instance_layout(48, &GLYPH_ATTRS),
                over,
            ),
            Pipe::GlyphColor => make(
                "glyph color",
                &self.layout_tex,
                self.glyph_mod(device),
                "vs_glyph",
                "fs_color",
                instance_layout(48, &GLYPH_ATTRS),
                over,
            ),
            Pipe::Image => make(
                "image",
                &self.layout_tex,
                self.image_mod(device),
                "vs_image",
                "fs_image",
                instance_layout(size_of::<ImageInst>(), &IMAGE_ATTRS),
                over,
            ),
            Pipe::Normal => make(
                "comp normal",
                &self.layout_tex,
                self.comp_mod(device),
                "vs_comp",
                "fs_comp",
                instance_layout(144, &COMP_ATTRS),
                over,
            ),
            Pipe::Plus => make(
                "comp plus",
                &self.layout_tex,
                self.comp_mod(device),
                "vs_comp",
                "fs_comp",
                instance_layout(144, &COMP_ATTRS),
                plus,
            ),
            Pipe::DstIn => make(
                "comp dst-in",
                &self.layout_tex,
                self.comp_mod(device),
                "vs_comp",
                "fs_comp",
                instance_layout(144, &COMP_ATTRS),
                dest_in,
            ),
            Pipe::DstOut => make(
                "comp dst-out",
                &self.layout_tex,
                self.comp_mod(device),
                "vs_comp",
                "fs_comp",
                instance_layout(144, &COMP_ATTRS),
                dest_out,
            ),
            Pipe::Adv => make(
                "comp adv",
                &self.layout_adv,
                self.comp_mod(device),
                "vs_comp",
                "fs_adv",
                instance_layout(144, &COMP_ATTRS),
                over,
            ),
            Pipe::Replace => make(
                "comp replace",
                &self.layout_tex,
                self.comp_mod(device),
                "vs_comp",
                "fs_comp",
                instance_layout(144, &COMP_ATTRS),
                replace,
            ),
            Pipe::Blur => make(
                "blur",
                &self.layout_tex,
                self.fx_mod(device),
                "vs_fx",
                "fs_blur",
                instance_layout(48, &FX_ATTRS),
                replace,
            ),
            Pipe::Down => make(
                "down",
                &self.layout_tex,
                self.fx_mod(device),
                "vs_fx",
                "fs_down",
                instance_layout(48, &FX_ATTRS),
                replace,
            ),
        }
    }

    fn get(&self, device: &wgpu::Device, p: Pipe) -> &wgpu::RenderPipeline {
        self.pipes[p as usize].get_or_init(|| self.build(device, p))
    }

    fn all_warm(&self) -> bool {
        self.pipes.iter().all(|slot| slot.get().is_some())
    }
}

pub(crate) struct Gpu {
    /// Group 0: pass uniform (dynamic offset), clip sets, gradient stops.
    pub bgl0: wgpu::BindGroupLayout,
    /// Group 1: one texture + the shared sampler.
    pub bgl_tex: wgpu::BindGroupLayout,
    /// Group 1 for separable blend modes: source and a copy of the destination.
    pub bgl_adv: wgpu::BindGroupLayout,
    layout_blit: wgpu::PipelineLayout,
    blit_format: wgpu::TextureFormat,
    pub sampler: wgpu::Sampler,
    bank: Arc<PipelineBank>,
    blit: OnceLock<wgpu::RenderPipeline>,
    /// Stride of per-pass uniform slots.
    pub uniform_stride: u64,
    pub max_dim: u32,
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.bank.cancelled.store(true, Ordering::Release);
    }
}

fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn data_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Uint,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

impl Gpu {
    /// Builds every pipeline (so shader validation runs at startup). `format` is the target of the final blit.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Gpu {
        let bgl0 = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("weft pass"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(16),
                    },
                    count: None,
                },
                data_entry(1),
                data_entry(2),
            ],
        });
        let bgl_tex = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("weft tex"),
            entries: &[tex_entry(0), sampler_entry(1)],
        });
        let bgl_adv = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("weft tex2"),
            entries: &[tex_entry(0), sampler_entry(1), tex_entry(2)],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("weft linear"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let layout_prim = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("weft prim"),
            bind_group_layouts: &[Some(&bgl0)],
            immediate_size: 0,
        });
        let layout_tex = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("weft tex"),
            bind_group_layouts: &[Some(&bgl0), Some(&bgl_tex)],
            immediate_size: 0,
        });
        let layout_adv = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("weft adv"),
            bind_group_layouts: &[Some(&bgl0), Some(&bgl_adv)],
            immediate_size: 0,
        });
        let layout_blit = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("weft blit"),
            bind_group_layouts: &[Some(&bgl_tex)],
            immediate_size: 0,
        });

        let bank = Arc::new(PipelineBank {
            layout_prim,
            layout_tex,
            layout_adv,
            mod_prim: OnceLock::new(),
            mod_glyph: OnceLock::new(),
            mod_image: OnceLock::new(),
            mod_comp: OnceLock::new(),
            mod_fx: OnceLock::new(),
            pipes: std::array::from_fn(|_| OnceLock::new()),
            prewarm_started: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
        });

        // Build only the essential first-frame pipelines synchronously on the UI thread (rects and
        // text masks); the present blit compiles on first window present, and the remaining 14
        // pipelines compile on demand or via `Gpu::prewarm` on a background worker thread.
        let _ = bank.get(device, Pipe::Prim);
        let _ = bank.get(device, Pipe::GlyphMask);

        let limits = device.limits();
        Gpu {
            bgl0,
            bgl_tex,
            bgl_adv,
            layout_blit,
            blit_format: format,
            sampler,
            bank,
            blit: OnceLock::new(),
            uniform_stride: u64::from(limits.min_uniform_buffer_offset_alignment).max(16),
            max_dim: limits.max_texture_dimension_2d.max(1),
        }
    }

    pub fn blit_pipe(&self, device: &wgpu::Device) -> &wgpu::RenderPipeline {
        self.blit.get_or_init(|| {
            let blit = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("weft blit"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shaders/blit.wgsl").into()),
            });
            let fs_blit = if self.blit_format.is_srgb() {
                "fs_blit_srgb"
            } else {
                "fs_blit"
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("blit"),
                layout: Some(&self.layout_blit),
                vertex: wgpu::VertexState {
                    module: &blit,
                    entry_point: Some("vs_blit"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &blit,
                    entry_point: Some(fs_blit),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.blit_format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                cache: None,
                multiview_mask: None,
            })
        })
    }

    /// Compiles the remaining non-critical render pipelines on a background worker thread so the
    /// UI thread is not blocked on startup. Safe to call more than once.
    pub fn prewarm(&self, device: &wgpu::Device) {
        if self.bank.prewarm_started.swap(true, Ordering::AcqRel) {
            return;
        }
        #[cfg(not(target_family = "wasm"))]
        {
            let bank = Arc::clone(&self.bank);
            let device = device.clone();
            let spawned = std::thread::Builder::new()
                .name("weft-gpu-prewarm".into())
                .spawn(move || {
                    const REST: [Pipe; 14] = [
                        Pipe::Image,
                        Pipe::GlyphColor,
                        Pipe::Normal,
                        Pipe::Fill,
                        Pipe::Erase,
                        Pipe::PathFill,
                        Pipe::MaskIn,
                        Pipe::Blur,
                        Pipe::Down,
                        Pipe::Replace,
                        Pipe::DstOut,
                        Pipe::DstIn,
                        Pipe::Plus,
                        Pipe::Adv,
                    ];
                    for p in REST {
                        if bank.cancelled.load(Ordering::Acquire) {
                            break;
                        }
                        let _ = bank.get(&device, p);
                    }
                });
            if spawned.is_err() {
                self.bank.prewarm_started.store(false, Ordering::Release);
            }
        }
        #[cfg(target_family = "wasm")]
        {
            let _ = device;
        }
    }

    pub fn is_prewarmed(&self) -> bool {
        self.bank.all_warm()
    }

    pub fn pipe(&self, device: &wgpu::Device, p: Pipe) -> &wgpu::RenderPipeline {
        self.bank.get(device, p)
    }

    pub fn tex_bind(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("weft tex"),
            layout: &self.bgl_tex,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    pub fn adv_bind(
        &self,
        device: &wgpu::Device,
        src: &wgpu::TextureView,
        dst: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("weft tex2"),
            layout: &self.bgl_adv,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(src),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(dst),
                },
            ],
        })
    }
}

/// An offscreen colour texture of the internal format, with its sampling bind group.
pub(crate) struct Tex {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub bind: wgpu::BindGroup,
    /// Actual texture size (>= the region drawn).
    pub w: u32,
    pub h: u32,
    pub busy: bool,
    pub last_used: u64,
}

/// Pooled offscreen textures (layer content, filter ping-pong, destination copies, the retained frame).
/// Sizes round up to 32 px so near-equal layers reuse each other's textures.
pub(crate) struct Pool {
    slots: Vec<Option<Tex>>,
}

/// Unused pooled textures are dropped after this many frames.
const POOL_IDLE_FRAMES: u64 = 90;

/// Rounds a pooled texture dimension up to a 32 px bucket within `1..=max_dim.max(1)`
/// without overflowing `u32` or producing a zero extent.
fn round_pool_dim(dim: u32, max_dim: u32) -> u32 {
    let max = max_dim.max(1);
    dim.clamp(1, max).div_ceil(32).saturating_mul(32).min(max)
}

impl Pool {
    pub fn new() -> Pool {
        Pool { slots: Vec::new() }
    }

    pub fn alloc(&mut self, device: &wgpu::Device, gpu: &Gpu, w: u32, h: u32, frame: u64) -> usize {
        let rw = round_pool_dim(w, gpu.max_dim);
        let rh = round_pool_dim(h, gpu.max_dim);
        let mut free_slot = None;
        for (i, s) in self.slots.iter_mut().enumerate() {
            match s {
                Some(t) if !t.busy && t.w == rw && t.h == rh => {
                    t.busy = true;
                    t.last_used = frame;
                    return i;
                }
                None if free_slot.is_none() => free_slot = Some(i),
                _ => {}
            }
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("weft layer"),
            size: wgpu::Extent3d {
                width: rw,
                height: rh,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FMT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = gpu.tex_bind(device, &view);
        let tex = Tex {
            texture,
            view,
            bind,
            w: rw,
            h: rh,
            busy: true,
            last_used: frame,
        };
        match free_slot {
            Some(i) => {
                self.slots[i] = Some(tex);
                i
            }
            None => {
                self.slots.push(Some(tex));
                self.slots.len() - 1
            }
        }
    }

    pub fn free(&mut self, id: usize, frame: u64) {
        if let Some(Some(t)) = self.slots.get_mut(id) {
            t.busy = false;
            t.last_used = frame;
        }
    }

    /// Releases a single pooled texture slot immediately (used by transient offscreen readback).
    pub fn drop_slot(&mut self, id: usize) {
        if let Some(slot) = self.slots.get_mut(id) {
            *slot = None;
        }
        while matches!(self.slots.last(), Some(None)) {
            self.slots.pop();
        }
    }

    pub fn get(&self, id: usize) -> &Tex {
        self.slots[id].as_ref().expect("pooled texture in use")
    }

    /// Drops every texture that is not in use, however recently it was: for a window that has
    /// gone idle, whose layers are made again when it next draws them.
    pub fn trim_idle(&mut self) {
        for s in &mut self.slots {
            if matches!(s, Some(t) if !t.busy) {
                *s = None;
            }
        }
        while matches!(self.slots.last(), Some(None)) {
            self.slots.pop();
        }
    }

    /// How many textures are held, and their bytes.
    pub fn usage(&self) -> (usize, u64) {
        self.slots.iter().flatten().fold((0, 0), |(n, b), t| {
            (n + 1, b + u64::from(t.w) * u64::from(t.h) * 4)
        })
    }

    /// Drops idle textures that have not been used for a while.
    pub fn trim(&mut self, frame: u64) {
        for s in &mut self.slots {
            if matches!(s, Some(t) if !t.busy && frame.saturating_sub(t.last_used) > POOL_IDLE_FRAMES)
            {
                *s = None;
            }
        }
    }
}

/// Width, in texels, of a `DataTex` (`DATA_W` in common.wgsl): the width every GPU API weft draws
/// with allows a texture to have.
const DATA_W: u32 = 2048;
/// Bytes per `DataTex` texel (`Rgba32Uint` = 4 × 4 bytes).
const DATA_TEXEL: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct DataTexPlan {
    texels: usize,
    next_rows: u32,
    replaced: bool,
    full_rows: u32,
    rest_texels: u32,
}

fn plan_data_tex_upload(data_len: usize, cur_rows: u32, max_dim: u32) -> DataTexPlan {
    let max_dim = max_dim.max(1);
    let row = DATA_W as usize;
    let max_texels = (max_dim as usize).saturating_mul(row);
    let texels = (data_len / DATA_TEXEL).min(max_texels);
    let need = u32::try_from(texels.div_ceil(row))
        .unwrap_or(max_dim)
        .clamp(1, max_dim);
    let replaced = need > cur_rows;
    let next_rows = if replaced {
        need.checked_next_power_of_two()
            .unwrap_or(max_dim)
            .min(max_dim)
            .max(need)
    } else {
        cur_rows
    };
    let full_rows = (texels / row) as u32;
    let rest_texels = (texels % row) as u32;
    DataTexPlan {
        texels,
        next_rows,
        replaced,
        full_rows,
        rest_texels,
    }
}

/// A table of 16-byte texels, read by the shaders in the place of a storage buffer (the clip sets
/// and the gradient stops): `DATA_W` texels to a row, rows added as it grows, rewritten each frame.
pub(crate) struct DataTex {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    rows: u32,
    max_dim: u32,
    label: &'static str,
}

impl DataTex {
    pub fn new(device: &wgpu::Device, label: &'static str) -> DataTex {
        let rows = 1;
        let max_dim = device.limits().max_texture_dimension_2d.max(1);
        let (texture, view) = Self::make(device, label, rows);
        DataTex {
            texture,
            view,
            rows,
            max_dim,
            label,
        }
    }

    fn make(
        device: &wgpu::Device,
        label: &'static str,
        rows: u32,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: DATA_W,
                height: rows,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// Writes `data` (a whole number of texels) from the first texel. Returns true when the
    /// texture was recreated, which is when a bind group naming its view is out of date.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) -> bool {
        let plan = plan_data_tex_upload(data.len(), self.rows, self.max_dim);
        if plan.replaced {
            self.rows = plan.next_rows;
            (self.texture, self.view) = Self::make(device, self.label, self.rows);
        }
        let row_bytes = DATA_W as usize * DATA_TEXEL;
        let write = |y: u32, width: u32, height: u32, bytes: &[u8]| {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(DATA_W * DATA_TEXEL as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        };
        let full_bytes = plan.full_rows as usize * row_bytes;
        if plan.full_rows > 0 {
            write(0, DATA_W, plan.full_rows, &data[..full_bytes]);
        }
        if plan.rest_texels > 0 {
            let end_bytes = plan.texels * DATA_TEXEL;
            write(
                plan.full_rows,
                plan.rest_texels,
                1,
                &data[full_bytes..end_bytes],
            );
        }
        plan.replaced
    }
}

impl DataTex {
    /// Bytes the table holds.
    pub fn bytes(&self) -> u64 {
        u64::from(DATA_W) * u64::from(self.rows) * DATA_TEXEL as u64
    }
}

/// Computes the 4-byte aligned upload byte length and next buffer capacity for [`GrowBuf`],
/// clamped to `max_buffer_size` (aligned down to 4 bytes, at least 4).
fn grow_buf_plan(data_len: usize, cur_cap: u64, max_buffer_size: u64) -> (u64, u64) {
    let max_aligned = (max_buffer_size & !3).max(4);
    let clamped = (data_len as u64).min(max_aligned);
    let need = clamped
        .checked_next_multiple_of(4)
        .unwrap_or(max_aligned)
        .min(max_aligned);
    if need > cur_cap {
        let next = need
            .checked_next_power_of_two()
            .unwrap_or(max_aligned)
            .min(max_aligned)
            .max(need);
        (need, next)
    } else {
        (need, cur_cap)
    }
}

/// A buffer that only grows; `upload` rewrites its contents each frame.
pub(crate) struct GrowBuf {
    pub buf: wgpu::Buffer,
    cap: u64,
    max_size: u64,
    usage: wgpu::BufferUsages,
    label: &'static str,
}

impl GrowBuf {
    pub fn new(device: &wgpu::Device, label: &'static str, usage: wgpu::BufferUsages) -> GrowBuf {
        let max_size = (device.limits().max_buffer_size & !3).max(4);
        let cap = 4096u64.min(max_size);
        GrowBuf {
            buf: Self::make(device, label, usage, cap),
            cap,
            max_size,
            usage,
            label,
        }
    }

    fn make(
        device: &wgpu::Device,
        label: &'static str,
        usage: wgpu::BufferUsages,
        cap: u64,
    ) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: cap,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Bytes the buffer holds.
    pub fn bytes(&self) -> u64 {
        self.cap
    }

    /// Writes `data` at offset 0 (padding trailing bytes to 4-byte alignment if needed and
    /// clamping to the device's `max_buffer_size`). Returns true when the buffer was recreated.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) -> bool {
        let (need, new_cap) = grow_buf_plan(data.len(), self.cap, self.max_size);
        let mut replaced = false;
        if new_cap > self.cap {
            self.cap = new_cap;
            self.buf = Self::make(device, self.label, self.usage, self.cap);
            replaced = true;
        }
        if need > 0 {
            let max_bytes = self.max_size.min(data.len() as u64) as usize;
            let slice = &data[..max_bytes];
            let aligned = slice.len() & !3;
            if aligned > 0 {
                queue.write_buffer(&self.buf, 0, &slice[..aligned]);
            }
            let rem = slice.len() - aligned;
            if rem > 0 {
                let mut tail = [0u8; 4];
                tail[..rem].copy_from_slice(&slice[aligned..]);
                queue.write_buffer(&self.buf, aligned as u64, &tail);
            }
        }
        replaced
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct StagedLayout {
    offset: usize,
    src_row: usize,
    dst_row: usize,
    dst_row_u32: u32,
    needed_src: usize,
    total_dst: usize,
    new_cpu_len: usize,
}

fn plan_stage_texture(
    cpu_len: usize,
    w: u32,
    h: u32,
    bpp: u32,
    src_len: usize,
) -> Option<StagedLayout> {
    if w == 0 || h == 0 || bpp == 0 {
        return None;
    }
    let align_u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let align = align_u32 as usize;
    let src_row_u32 = w.checked_mul(bpp)?;
    let dst_row_u32 = src_row_u32.checked_next_multiple_of(align_u32)?;
    let src_row = usize::try_from(src_row_u32).ok()?;
    let dst_row = usize::try_from(dst_row_u32).ok()?;
    let h_usize = usize::try_from(h).ok()?;
    let needed_src = src_row.checked_mul(h_usize)?;
    if src_len < needed_src {
        return None;
    }
    let total_dst = dst_row.checked_mul(h_usize)?;
    let offset = cpu_len.checked_next_multiple_of(align)?;
    let new_cpu_len = offset.checked_add(total_dst)?;
    Some(StagedLayout {
        offset,
        src_row,
        dst_row,
        dst_row_u32,
        needed_src,
        total_dst,
        new_cpu_len,
    })
}

fn round_staging_cap(need: u64, min_cap: u64, align: u64, max_buffer_size: u64) -> u64 {
    let max_aligned = (max_buffer_size & !3).max(4);
    let clamped_need = need.min(max_aligned);
    let target = clamped_need.max(min_cap);
    target
        .checked_next_multiple_of(align)
        .unwrap_or(max_aligned)
        .min(max_aligned)
        .max(clamped_need)
}

/// One pending texture upload queued into [`StagingPool`].
struct StagedCopy {
    texture: wgpu::Texture,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    offset: u64,
    bytes_per_row: u32,
}

/// Reusable CPU + GPU staging buffers for batched glyph/image uploads and offscreen readback.
///
/// Packs 256-byte row-aligned pixel data into one growable staging buffer and issues all
/// `copy_buffer_to_texture` commands on the frame's command encoder before render passes run.
pub(crate) struct StagingPool {
    cpu: Vec<u8>,
    copies: Vec<StagedCopy>,
    upload_buf: Option<wgpu::Buffer>,
    upload_cap: u64,
    readback_buf: Option<wgpu::Buffer>,
    readback_cap: u64,
}

impl StagingPool {
    pub fn new() -> StagingPool {
        StagingPool {
            cpu: Vec::new(),
            copies: Vec::new(),
            upload_buf: None,
            upload_cap: 0,
            readback_buf: None,
            readback_cap: 0,
        }
    }

    /// Stages a `w × h` pixel sub-rectangle (`bpp` bytes per pixel) for upload to `texture`.
    #[allow(clippy::too_many_arguments)]
    pub fn stage_texture(
        &mut self,
        texture: &wgpu::Texture,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        bpp: u32,
        src: &[u8],
    ) {
        let Some(layout) = plan_stage_texture(self.cpu.len(), w, h, bpp, src.len()) else {
            return;
        };
        self.cpu.resize(layout.offset, 0);
        self.cpu.reserve(layout.total_dst);
        if layout.src_row == layout.dst_row {
            self.cpu.extend_from_slice(&src[..layout.needed_src]);
        } else {
            let start = self.cpu.len();
            self.cpu.resize(layout.new_cpu_len, 0);
            for row in 0..h as usize {
                let s = row * layout.src_row;
                let d = start + row * layout.dst_row;
                self.cpu[d..d + layout.src_row].copy_from_slice(&src[s..s + layout.src_row]);
            }
        }
        self.copies.push(StagedCopy {
            texture: texture.clone(),
            x,
            y,
            w,
            h,
            offset: layout.offset as u64,
            bytes_per_row: layout.dst_row_u32,
        });
    }

    /// Flushes all staged texture uploads into `encoder` using one reusable GPU staging buffer.
    pub fn flush(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        if self.copies.is_empty() {
            return;
        }
        let padded_len = self
            .cpu
            .len()
            .checked_next_multiple_of(4)
            .unwrap_or(self.cpu.len() & !3);
        if padded_len > self.cpu.len() {
            self.cpu.resize(padded_len, 0);
        }
        let need = self.cpu.len() as u64;
        let max_buf = (device.limits().max_buffer_size & !3).max(4);
        if need > max_buf {
            self.copies.clear();
            self.cpu.clear();
            return;
        }
        if need > self.upload_cap || self.upload_buf.is_none() {
            let cap = round_staging_cap(need, 16 * 1024, 16 * 1024, max_buf);
            self.upload_buf = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("weft upload staging"),
                size: cap,
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.upload_cap = cap;
        }
        let buf = self.upload_buf.as_ref().expect("upload staging buffer");
        if !self.cpu.is_empty() {
            queue.write_buffer(buf, 0, &self.cpu);
        }
        for c in self.copies.drain(..) {
            encoder.copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer: buf,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: c.offset,
                        bytes_per_row: Some(c.bytes_per_row),
                        rows_per_image: Some(c.h),
                    },
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &c.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: c.x,
                        y: c.y,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: c.w,
                    height: c.h,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.cpu.clear();
    }

    /// Returns a reusable `MAP_READ | COPY_DST` buffer large enough for `need` bytes.
    pub fn readback(&mut self, device: &wgpu::Device, need: u64) -> &wgpu::Buffer {
        let max_buf = (device.limits().max_buffer_size & !3).max(4);
        let aligned_need = need
            .checked_next_multiple_of(4)
            .unwrap_or(max_buf)
            .min(max_buf);
        if aligned_need > self.readback_cap || self.readback_buf.is_none() {
            let cap = round_staging_cap(aligned_need, 4096, 4096, max_buf);
            self.readback_buf = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("weft readback staging"),
                size: cap,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.readback_cap = cap;
        }
        self.readback_buf.as_ref().expect("readback staging buffer")
    }

    /// Drops CPU staging slack when idle; GPU upload staging stays warm while large one-shot
    /// readback buffers are released.
    pub fn trim_cpu(&mut self) {
        self.cpu.clear();
        self.cpu.shrink_to_fit();
        self.copies.clear();
        self.copies.shrink_to_fit();
        self.readback_buf = None;
        self.readback_cap = 0;
    }

    pub fn gpu_bytes(&self) -> u64 {
        self.upload_cap + self.readback_cap
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Wake, Waker};
    use std::thread::{self, Thread};

    struct ThreadWaker(Thread);

    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }

    fn block_on<F: Future>(fut: F) -> F::Output {
        let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
        let mut cx = Context::from_waker(&waker);
        let mut fut = pin!(fut);
        loop {
            match fut.as_mut().poll(&mut cx) {
                Poll::Ready(out) => return out,
                Poll::Pending => thread::park(),
            }
        }
    }

    fn headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::default();
        let adapter =
            block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
        block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
    }

    fn read_pixel(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        staging: &mut StagingPool,
        tex: &wgpu::Texture,
        x: u32,
        y: u32,
    ) -> [u8; 4] {
        let row = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let read_buf = staging.readback(device, u64::from(row));
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: read_buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(1),
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(enc.finish()));
        let slice = read_buf.slice(..4);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU poll");
        let px = {
            let mapped = slice.get_mapped_range().expect("mapped pixel");
            [mapped[0], mapped[1], mapped[2], mapped[3]]
        };
        read_buf.unmap();
        px
    }

    #[test]
    fn round_pool_dim_handles_zero_overflow_and_max_bounds() {
        assert_eq!(round_pool_dim(0, 8192), 32);
        assert_eq!(round_pool_dim(1, 8192), 32);
        assert_eq!(round_pool_dim(32, 8192), 32);
        assert_eq!(round_pool_dim(33, 8192), 64);
        assert_eq!(round_pool_dim(8192, 8192), 8192);
        assert_eq!(round_pool_dim(8193, 8192), 8192);
        assert_eq!(round_pool_dim(u32::MAX, 8192), 8192);
        assert_eq!(round_pool_dim(u32::MAX - 31, 8192), 8192);
        assert_eq!(round_pool_dim(u32::MAX, u32::MAX), u32::MAX);
        assert_eq!(round_pool_dim(u32::MAX - 1, u32::MAX), u32::MAX);
        assert_eq!(round_pool_dim(0, 0), 1);
        assert_eq!(round_pool_dim(10, 16), 16);
        assert_eq!(round_pool_dim(40, 50), 50);
    }

    #[test]
    fn data_tex_plan_caps_height_guards_overflow_and_ignores_unaligned_tail() {
        // Empty and sub-texel payloads write nothing.
        let p0 = plan_data_tex_upload(0, 1, 8192);
        assert_eq!(p0.texels, 0);
        assert_eq!((p0.full_rows, p0.rest_texels, p0.replaced), (0, 0, false));

        let p_sub = plan_data_tex_upload(DATA_TEXEL - 1, 1, 8192);
        assert_eq!(p_sub.texels, 0);
        assert_eq!((p_sub.full_rows, p_sub.rest_texels), (0, 0));

        // Partial row with trailing unaligned bytes only counts whole texels.
        let p_tail = plan_data_tex_upload(3 * DATA_TEXEL + 7, 1, 8192);
        assert_eq!(p_tail.texels, 3);
        assert_eq!(p_tail.full_rows, 0);
        assert_eq!(p_tail.rest_texels, 3);
        assert!(!p_tail.replaced);

        // Multi-row growth with unaligned tail.
        let p_grow =
            plan_data_tex_upload(DATA_W as usize * DATA_TEXEL + 5 * DATA_TEXEL + 9, 1, 8192);
        assert_eq!(p_grow.texels, DATA_W as usize + 5);
        assert_eq!(p_grow.full_rows, 1);
        assert_eq!(p_grow.rest_texels, 5);
        assert_eq!(p_grow.next_rows, 2);
        assert!(p_grow.replaced);

        // Exceeding max_dim * DATA_W caps texels and height cleanly.
        let max_dim = 3;
        let huge_bytes = (max_dim as usize + 5) * DATA_W as usize * DATA_TEXEL + 11;
        let p_cap = plan_data_tex_upload(huge_bytes, 1, max_dim);
        assert_eq!(p_cap.texels, max_dim as usize * DATA_W as usize);
        assert_eq!(p_cap.next_rows, max_dim);
        assert_eq!(p_cap.full_rows, max_dim);
        assert_eq!(p_cap.rest_texels, 0);
        assert!(p_cap.replaced);

        // Extreme max_dim / data_len cannot panic on next_power_of_two or u32 cast.
        let p_extreme = plan_data_tex_upload(usize::MAX, 1, u32::MAX);
        assert!(p_extreme.replaced);
        assert!(p_extreme.next_rows >= 1);

        // Zero max_dim is floored to 1.
        let p_zero_max = plan_data_tex_upload(DATA_W as usize * DATA_TEXEL * 4, 1, 0);
        assert_eq!(p_zero_max.next_rows, 1);
        assert_eq!(p_zero_max.full_rows, 1);
        assert_eq!(p_zero_max.rest_texels, 0);
    }

    #[test]
    fn grow_buf_plan_enforces_alignment_and_max_buffer_size() {
        let max_256m = 256 * 1024 * 1024;
        assert_eq!(grow_buf_plan(0, 4096, max_256m), (0, 4096));
        assert_eq!(grow_buf_plan(1, 4096, max_256m), (4, 4096));
        assert_eq!(grow_buf_plan(5, 4096, max_256m), (8, 4096));
        assert_eq!(grow_buf_plan(4096, 4096, max_256m), (4096, 4096));
        assert_eq!(grow_buf_plan(4097, 4096, max_256m), (4100, 8192));

        // Clamps to 4-byte-aligned max_buffer_size.
        assert_eq!(grow_buf_plan(5000, 4096, 6003), (5000, 6000));
        assert_eq!(grow_buf_plan(7000, 4096, 6003), (6000, 6000));
        assert_eq!(grow_buf_plan(5, 4, 5), (4, 4));
        assert_eq!(grow_buf_plan(5, 4, 2), (4, 4));

        // Extreme sizes do not overflow or panic.
        let (need, cap) = grow_buf_plan(usize::MAX, 4096, u64::MAX);
        assert_eq!(need % 4, 0);
        assert_eq!(cap % 4, 0);
        assert!(cap >= need);
    }

    #[test]
    fn stage_texture_plan_rejects_zero_overflow_and_short_src() {
        // Zero extents / bpp rejected.
        assert_eq!(plan_stage_texture(0, 0, 4, 4, 64), None);
        assert_eq!(plan_stage_texture(0, 4, 0, 4, 64), None);
        assert_eq!(plan_stage_texture(0, 4, 4, 0, 64), None);

        // u32 multiplication overflow (`w * bpp`).
        assert_eq!(plan_stage_texture(0, u32::MAX, 1, 4, 1024), None);
        // `next_multiple_of(256)` overflow (`u32::MAX - 3`).
        assert_eq!(plan_stage_texture(0, u32::MAX / 4, 1, 4, 1024), None);

        // Short `src` rejected without panicking.
        assert_eq!(plan_stage_texture(0, 10, 4, 4, 159), None);

        // Overflowing `cpu_len` rejected.
        assert_eq!(plan_stage_texture(usize::MAX - 10, 1, 1, 4, 4), None);

        // Valid unaligned row pads to 256 bytes.
        let padded = plan_stage_texture(13, 10, 4, 4, 160).expect("valid padded layout");
        assert_eq!(padded.offset, 256);
        assert_eq!(padded.src_row, 40);
        assert_eq!(padded.dst_row, 256);
        assert_eq!(padded.needed_src, 160);
        assert_eq!(padded.total_dst, 1024);
        assert_eq!(padded.new_cpu_len, 1280);

        // Valid already-aligned row keeps src_row == dst_row.
        let exact = plan_stage_texture(0, 64, 2, 4, 512).expect("valid exact layout");
        assert_eq!(exact.src_row, 256);
        assert_eq!(exact.dst_row, 256);
        assert_eq!(exact.needed_src, 512);
        assert_eq!(exact.total_dst, 512);

        // Staging capacity rounding never overflows.
        assert_eq!(round_staging_cap(0, 4096, 4096, 256 * 1024 * 1024), 4096);
        assert_eq!(round_staging_cap(5000, 4096, 4096, 256 * 1024 * 1024), 8192);
        assert_eq!(round_staging_cap(u64::MAX, 4096, 4096, 10_003), 10_000);
        let extreme_cap = round_staging_cap(u64::MAX, 16 * 1024, 16 * 1024, u64::MAX);
        assert_eq!(extreme_cap % 4, 0);
    }

    #[test]
    fn gpu_pool_buffers_staging_and_shader_edge_cases() {
        let Some((device, queue)) = headless_device() else {
            return;
        };

        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);

        let gpu = Gpu::new(&device, FMT);
        // Compile all shaders/pipelines (including fx.wgsl and comp.wgsl).
        for p in [
            Pipe::Prim,
            Pipe::Erase,
            Pipe::Fill,
            Pipe::GlyphMask,
            Pipe::GlyphColor,
            Pipe::Image,
            Pipe::Normal,
            Pipe::Plus,
            Pipe::DstIn,
            Pipe::DstOut,
            Pipe::Adv,
            Pipe::Replace,
            Pipe::Blur,
            Pipe::Down,
            Pipe::PathFill,
            Pipe::MaskIn,
        ] {
            let _ = gpu.pipe(&device, p);
        }

        // 1. Pool::alloc handles 0 and u32::MAX without overflow or 0-width texture.
        let mut pool = Pool::new();
        let p_zero = pool.alloc(&device, &gpu, 0, 0, 1);
        assert_eq!((pool.get(p_zero).w, pool.get(p_zero).h), (32, 32));
        let p_max = pool.alloc(&device, &gpu, u32::MAX, 16, 1);
        assert_eq!(pool.get(p_max).w, gpu.max_dim);
        assert_eq!(pool.get(p_max).h, 32);
        pool.drop_slot(p_max);
        pool.drop_slot(p_zero);

        // 2. DataTex::upload ignores unaligned tail bytes across 1 and >1 rows.
        let mut clip_tex = DataTex::new(&device, "test clips");
        let mut stop_tex = DataTex::new(&device, "test stops");
        let unaligned_small = vec![0u8; 3 * DATA_TEXEL + 5];
        assert!(!clip_tex.upload(&device, &queue, &unaligned_small));
        let unaligned_multi = vec![0u8; DATA_W as usize * DATA_TEXEL + 2 * DATA_TEXEL + 7];
        assert!(stop_tex.upload(&device, &queue, &unaligned_multi));

        // 3. GrowBuf::upload handles unaligned sizes and growth.
        let mut grow = GrowBuf::new(&device, "test grow", wgpu::BufferUsages::VERTEX);
        assert!(!grow.upload(&device, &queue, &[1]));
        assert!(!grow.upload(&device, &queue, &[1, 2, 3, 4, 5]));
        let big_unaligned = vec![7u8; 4099];
        assert!(grow.upload(&device, &queue, &big_unaligned));
        assert_eq!(grow.bytes(), 8192);

        // 4. StagingPool guards zero/overflow/short inputs and flushes valid data cleanly.
        let mut staging = StagingPool::new();
        let src_id = pool.alloc(&device, &gpu, 4, 4, 1);
        let src_tex = pool.get(src_id).texture.clone();
        staging.stage_texture(&src_tex, 0, 0, 0, 4, 4, &[255; 64]);
        staging.stage_texture(&src_tex, 0, 0, 4, 0, 4, &[255; 64]);
        staging.stage_texture(&src_tex, 0, 0, 4, 4, 0, &[255; 64]);
        staging.stage_texture(&src_tex, 0, 0, u32::MAX, 1, 4, &[255; 64]);
        staging.stage_texture(&src_tex, 0, 0, 4, 4, 4, &[255; 10]);
        assert!(staging.copies.is_empty());
        assert!(staging.cpu.is_empty());

        let mut solid_src = Vec::with_capacity(4 * 4 * 4);
        for _ in 0..16 {
            solid_src.extend_from_slice(&[200, 100, 50, 255]);
        }
        staging.stage_texture(&src_tex, 0, 0, 4, 4, 4, &solid_src);
        assert_eq!(staging.copies.len(), 1);
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        staging.flush(&device, &queue, &mut enc);
        queue.submit(Some(enc.finish()));
        assert_eq!(
            read_pixel(&device, &queue, &mut staging, &src_tex, 1, 1),
            [200, 100, 50, 255]
        );

        // Unaligned readback need is handled cleanly.
        let _ = staging.readback(&device, 13);

        // Shared group-0 bind group for fx.wgsl and comp.wgsl draws.
        let mut pass_buf = GrowBuf::new(&device, "test pass", wgpu::BufferUsages::UNIFORM);
        let stride = gpu.uniform_stride as usize;
        let mut pass_data = vec![0u8; stride];
        pass_data[..12].copy_from_slice(bytemuck::cast_slice(&[32.0f32, 32.0, 0.0]));
        pass_buf.upload(&device, &queue, &pass_data);
        let bg0 = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("test bg0"),
            layout: &gpu.bgl0,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &pass_buf.buf,
                        offset: 0,
                        size: NonZeroU64::new(16),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&clip_tex.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&stop_tex.view),
                },
            ],
        });

        let dst_id = pool.alloc(&device, &gpu, 32, 32, 1);
        let mut inst_buf = GrowBuf::new(&device, "test inst", wgpu::BufferUsages::VERTEX);

        // 5a. fx.wgsl fs_blur with sigma = 0.0 returns source texel (not NaN/black).
        let fx_zero_sigma = FxInst {
            quad: [0.0, 0.0, 4.0, 4.0],
            a: [0.0, 0.0, 4.0, 4.0],
            b: [0.0, 1.0, 0.0, 1.0],
        };
        inst_buf.upload(&device, &queue, bytemuck::bytes_of(&fx_zero_sigma));
        {
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("fx zero sigma"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &pool.get(dst_id).view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(gpu.pipe(&device, Pipe::Blur));
                pass.set_bind_group(0, &bg0, &[0]);
                pass.set_bind_group(1, &pool.get(src_id).bind, &[]);
                pass.set_vertex_buffer(0, inst_buf.buf.slice(..size_of::<FxInst>() as u64));
                pass.draw(0..4, 0..1);
            }
            queue.submit(Some(enc.finish()));
        }
        assert_eq!(
            read_pixel(
                &device,
                &queue,
                &mut staging,
                &pool.get(dst_id).texture,
                1,
                1
            ),
            [200, 100, 50, 255]
        );

        // 5b. fx.wgsl fs_blur with valid = (0, 0) and edge_clamp = 1 returns transparent black.
        let fx_zero_valid = FxInst {
            quad: [0.0, 0.0, 4.0, 4.0],
            a: [0.0, 0.0, 0.0, 0.0],
            b: [1.0, 1.0, 0.0, 1.0],
        };
        inst_buf.upload(&device, &queue, bytemuck::bytes_of(&fx_zero_valid));
        {
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("fx zero valid"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &pool.get(dst_id).view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(gpu.pipe(&device, Pipe::Blur));
                pass.set_bind_group(0, &bg0, &[0]);
                pass.set_bind_group(1, &pool.get(src_id).bind, &[]);
                pass.set_vertex_buffer(0, inst_buf.buf.slice(..size_of::<FxInst>() as u64));
                pass.draw(0..4, 0..1);
            }
            queue.submit(Some(enc.finish()));
        }
        assert_eq!(
            read_pixel(
                &device,
                &queue,
                &mut staging,
                &pool.get(dst_id).texture,
                1,
                1
            ),
            [0, 0, 0, 0]
        );

        // 5c. fx.wgsl fs_blur with negative sigma returns source texel; fs_down with valid=(0,0) returns zero.
        let fx_neg_sigma = FxInst {
            quad: [0.0, 0.0, 4.0, 4.0],
            a: [0.0, 0.0, 4.0, 4.0],
            b: [-2.0, 0.0, 1.0, 1.0],
        };
        inst_buf.upload(&device, &queue, bytemuck::bytes_of(&fx_neg_sigma));
        {
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("fx neg sigma"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &pool.get(dst_id).view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(gpu.pipe(&device, Pipe::Blur));
                pass.set_bind_group(0, &bg0, &[0]);
                pass.set_bind_group(1, &pool.get(src_id).bind, &[]);
                pass.set_vertex_buffer(0, inst_buf.buf.slice(..size_of::<FxInst>() as u64));
                pass.draw(0..4, 0..1);
            }
            queue.submit(Some(enc.finish()));
        }
        assert_eq!(
            read_pixel(
                &device,
                &queue,
                &mut staging,
                &pool.get(dst_id).texture,
                1,
                1
            ),
            [200, 100, 50, 255]
        );

        let fx_down_zero = FxInst {
            quad: [0.0, 0.0, 4.0, 4.0],
            a: [0.0, 0.0, 0.0, 0.0],
            b: [0.0, 0.0, 0.0, 1.0],
        };
        inst_buf.upload(&device, &queue, bytemuck::bytes_of(&fx_down_zero));
        {
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("fx down zero valid"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &pool.get(dst_id).view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(gpu.pipe(&device, Pipe::Down));
                pass.set_bind_group(0, &bg0, &[0]);
                pass.set_bind_group(1, &pool.get(src_id).bind, &[]);
                pass.set_vertex_buffer(0, inst_buf.buf.slice(..size_of::<FxInst>() as u64));
                pass.draw(0..4, 0..1);
            }
            queue.submit(Some(enc.finish()));
        }
        assert_eq!(
            read_pixel(
                &device,
                &queue,
                &mut staging,
                &pool.get(dst_id).texture,
                1,
                1
            ),
            [0, 0, 0, 0]
        );

        // 6a. comp.wgsl fs_comp with sub-1px region (0.5, 0.5) and edge AA avoids clamp(lo > hi).
        let comp_sub1 = CompInst {
            m0: [4.0, 0.0, 0.0, 4.0],
            m1: [2.0, 2.0, 0.5, 0.5],
            tex: [32.0, 32.0, 1.0, 1.0],
            cm: [[0.0; 4]; 4],
            off: [0.0; 4],
            meta: [0, 0, 0, 0],
        };
        inst_buf.upload(&device, &queue, bytemuck::bytes_of(&comp_sub1));
        {
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("comp sub1px"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &pool.get(dst_id).view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(gpu.pipe(&device, Pipe::Replace));
                pass.set_bind_group(0, &bg0, &[0]);
                pass.set_bind_group(1, &pool.get(src_id).bind, &[]);
                pass.set_vertex_buffer(0, inst_buf.buf.slice(..size_of::<CompInst>() as u64));
                pass.draw(0..4, 0..1);
            }
            queue.submit(Some(enc.finish()));
        }
        let px_sub = read_pixel(
            &device,
            &queue,
            &mut staging,
            &pool.get(dst_id).texture,
            3,
            3,
        );
        assert!(
            px_sub[3] > 0,
            "sub-1px composite should produce visible coverage"
        );

        // 6b. comp.wgsl fs_adv with edge AA and out-of-range dest copy offset clamps dstc cleanly.
        let dstc_id = pool.alloc(&device, &gpu, 32, 32, 1);
        let dstc_tex = pool.get(dstc_id).texture.clone();
        staging.stage_texture(&dstc_tex, 0, 0, 4, 4, 4, &[255u8; 4 * 4 * 4]);
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        staging.flush(&device, &queue, &mut enc);
        queue.submit(Some(enc.finish()));

        let adv_bg = gpu.adv_bind(&device, &pool.get(src_id).view, &pool.get(dstc_id).view);
        let comp_adv_fringe = CompInst {
            m0: [1.0, 0.0, 0.0, 1.0],
            m1: [0.0, 0.0, 4.0, 4.0],
            tex: [32.0, 32.0, 1.0, 1.0],
            cm: [[0.0; 4]; 4],
            off: [0.0; 4],
            // Blend mode 1 (Multiply), dest copy offset shifted so AA fringe lands at negative coords.
            meta: [0, 1u32 << 8, 2u32, 2u32],
        };
        inst_buf.upload(&device, &queue, bytemuck::bytes_of(&comp_adv_fringe));
        {
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("comp adv fringe"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &pool.get(dst_id).view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(gpu.pipe(&device, Pipe::Adv));
                pass.set_bind_group(0, &bg0, &[0]);
                pass.set_bind_group(1, &adv_bg, &[]);
                pass.set_vertex_buffer(0, inst_buf.buf.slice(..size_of::<CompInst>() as u64));
                pass.draw(0..4, 0..1);
            }
            queue.submit(Some(enc.finish()));
        }
        // Pixel (0, 0) had dc = (-2, -2), clamped to (0, 0) in dstc (white) -> multiply yields source colour.
        let px_adv = read_pixel(
            &device,
            &queue,
            &mut staging,
            &pool.get(dst_id).texture,
            0,
            0,
        );
        assert_eq!(px_adv, [200, 100, 50, 255]);

        let err = block_on(scope.pop());
        assert!(err.is_none(), "unexpected wgpu validation error: {err:?}");
    }
}
