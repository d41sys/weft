//! GPU objects shared by the whole renderer: instance layouts, pipelines, bind-group
//! layouts, the texture pool and the buffers.

use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

#[cfg(not(target_family = "wasm"))]
type Shared<T> = std::sync::Arc<T>;
#[cfg(target_family = "wasm")]
type Shared<T> = std::rc::Rc<T>;

use bytemuck::{Pod, Zeroable};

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

/// Bytes of a pass's uniform (`PassU` in common.wgsl).
pub(crate) const PASS_BYTES: u64 = 16;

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

const fn attrs_size(attrs: &[wgpu::VertexAttribute]) -> usize {
    let mut end = 0;
    let mut i = 0;
    while i < attrs.len() {
        let a_end = attrs[i].offset as usize + attrs[i].format.size() as usize;
        if a_end > end {
            end = a_end;
        }
        i += 1;
    }
    end
}

const _: () = assert!(attrs_size(&PRIM_ATTRS) == size_of::<PrimInst>());
const _: () = assert!(attrs_size(&GLYPH_ATTRS) == size_of::<GlyphInst>());
const _: () = assert!(attrs_size(&IMAGE_ATTRS) == size_of::<ImageInst>());
const _: () = assert!(attrs_size(&COMP_ATTRS) == size_of::<CompInst>());
const _: () = assert!(attrs_size(&FX_ATTRS) == size_of::<FxInst>());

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
    format: wgpu::TextureFormat,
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
    prewarm_done: AtomicBool,
    prewarm_failed: AtomicBool,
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
                        format: self.format,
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
                instance_layout(size_of::<GlyphInst>(), &GLYPH_ATTRS),
                over,
            ),
            Pipe::GlyphColor => make(
                "glyph color",
                &self.layout_tex,
                self.glyph_mod(device),
                "vs_glyph",
                "fs_color",
                instance_layout(size_of::<GlyphInst>(), &GLYPH_ATTRS),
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
                instance_layout(size_of::<CompInst>(), &COMP_ATTRS),
                over,
            ),
            Pipe::Plus => make(
                "comp plus",
                &self.layout_tex,
                self.comp_mod(device),
                "vs_comp",
                "fs_comp",
                instance_layout(size_of::<CompInst>(), &COMP_ATTRS),
                plus,
            ),
            Pipe::DstIn => make(
                "comp dst-in",
                &self.layout_tex,
                self.comp_mod(device),
                "vs_comp",
                "fs_comp",
                instance_layout(size_of::<CompInst>(), &COMP_ATTRS),
                dest_in,
            ),
            Pipe::DstOut => make(
                "comp dst-out",
                &self.layout_tex,
                self.comp_mod(device),
                "vs_comp",
                "fs_comp",
                instance_layout(size_of::<CompInst>(), &COMP_ATTRS),
                dest_out,
            ),
            Pipe::Adv => make(
                "comp adv",
                &self.layout_adv,
                self.comp_mod(device),
                "vs_comp",
                "fs_adv",
                instance_layout(size_of::<CompInst>(), &COMP_ATTRS),
                over,
            ),
            Pipe::Replace => make(
                "comp replace",
                &self.layout_tex,
                self.comp_mod(device),
                "vs_comp",
                "fs_comp",
                instance_layout(size_of::<CompInst>(), &COMP_ATTRS),
                replace,
            ),
            Pipe::Blur => make(
                "blur",
                &self.layout_tex,
                self.fx_mod(device),
                "vs_fx",
                "fs_blur",
                instance_layout(size_of::<FxInst>(), &FX_ATTRS),
                replace,
            ),
            Pipe::Down => make(
                "down",
                &self.layout_tex,
                self.fx_mod(device),
                "vs_fx",
                "fs_down",
                instance_layout(size_of::<FxInst>(), &FX_ATTRS),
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
    /// Internal frame format: premultiplied, sRGB-encoded, 8 bits a channel (blending happens in
    /// encoded space), in the order of the target where that is one, so that it can be drawn into.
    pub format: wgpu::TextureFormat,
    pub blit_format: wgpu::TextureFormat,
    pub sampler: wgpu::Sampler,
    bank: Shared<PipelineBank>,
    blit: OnceLock<wgpu::RenderPipeline>,
    /// Stride of per-pass uniform slots.
    pub uniform_stride: u64,
    pub max_dim: u32,
    /// Which renderer this is, for what draws itself to keep things by.
    pub renderer: crate::RendererId,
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
                        min_binding_size: NonZeroU64::new(PASS_BYTES),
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

        let blit_format = format;
        let format = match blit_format {
            wgpu::TextureFormat::Bgra8Unorm => blit_format,
            _ => wgpu::TextureFormat::Rgba8Unorm,
        };
        let bank = Shared::new(PipelineBank {
            format,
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
            prewarm_done: AtomicBool::new(false),
            prewarm_failed: AtomicBool::new(false),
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
            format,
            blit_format,
            sampler,
            bank,
            blit: OnceLock::new(),
            uniform_stride: u64::from(limits.min_uniform_buffer_offset_alignment).max(PASS_BYTES),
            max_dim: limits.max_texture_dimension_2d,
            renderer: crate::RendererId(crate::drawn::Apart::new(format).into()),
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
            struct PrewarmGuard<'a>(&'a PipelineBank);
            impl Drop for PrewarmGuard<'_> {
                fn drop(&mut self) {
                    if std::thread::panicking() {
                        self.0.prewarm_failed.store(true, Ordering::Release);
                    }
                    self.0.prewarm_done.store(true, Ordering::Release);
                }
            }

            let bank = Shared::clone(&self.bank);
            let device = device.clone();
            let spawned = std::thread::Builder::new()
                .name("weft-gpu-prewarm".into())
                .spawn(move || {
                    let _guard = PrewarmGuard(&bank);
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
                self.bank.prewarm_failed.store(true, Ordering::Release);
                self.bank.prewarm_done.store(true, Ordering::Release);
            }
        }
        #[cfg(target_family = "wasm")]
        {
            let _ = device;
            self.bank.prewarm_done.store(true, Ordering::Release);
        }
    }

    pub fn is_prewarmed(&self) -> bool {
        self.bank.all_warm()
    }

    pub fn prewarm_done(&self) -> bool {
        self.bank.prewarm_done.load(Ordering::Acquire)
    }

    pub fn prewarm_failed(&self) -> bool {
        self.bank.prewarm_failed.load(Ordering::Acquire)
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

impl Pool {
    pub fn new() -> Pool {
        Pool { slots: Vec::new() }
    }

    pub fn alloc(&mut self, device: &wgpu::Device, gpu: &Gpu, w: u32, h: u32, frame: u64) -> usize {
        let rw = (w.max(1).div_ceil(32) * 32).min(gpu.max_dim);
        let rh = (h.max(1).div_ceil(32) * 32).min(gpu.max_dim);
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
            format: gpu.format,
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

/// A table of 16-byte texels, read by the shaders in the place of a storage buffer (the clip sets
/// and the gradient stops): `DATA_W` texels to a row, rows added as it grows, written when it changes.
pub(crate) struct DataTex {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    rows: u32,
    label: &'static str,
    /// What it holds.
    last: Vec<u8>,
}

impl DataTex {
    pub fn new(device: &wgpu::Device, label: &'static str) -> DataTex {
        let rows = 1;
        let (texture, view) = Self::make(device, label, rows);
        DataTex {
            texture,
            view,
            rows,
            label,
            last: Vec::new(),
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
        const TEXEL: usize = 16;
        // Most frames have the clips and the gradients of the last one.
        if self.last == data {
            return false;
        }
        self.last.clear();
        self.last.extend_from_slice(data);
        let texels = data.len() / TEXEL;
        let need = (texels as u32).div_ceil(DATA_W).max(1);
        let replaced = need > self.rows;
        if replaced {
            self.rows = need.next_power_of_two();
            (self.texture, self.view) = Self::make(device, self.label, self.rows);
        }
        let row = DATA_W as usize;
        let (full, rest) = (texels / row, texels % row);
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
                    bytes_per_row: Some(DATA_W * TEXEL as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        };
        if full > 0 {
            write(0, DATA_W, full as u32, &data[..full * row * TEXEL]);
        }
        if rest > 0 {
            write(full as u32, rest as u32, 1, &data[full * row * TEXEL..]);
        }
        replaced
    }
}

impl DataTex {
    /// Bytes the table holds.
    pub fn bytes(&self) -> u64 {
        u64::from(DATA_W) * u64::from(self.rows) * 16
    }
}

/// A buffer written anew for each submission.
///
/// Where the CPU and the GPU share their memory the instances are written straight into a buffer
/// of theirs, one of a few that take turns: mapped again once the GPU is done with it. Elsewhere
/// there is one, which the queue copies to.
pub(crate) struct StreamBuf {
    buf: wgpu::Buffer,
    usage: wgpu::BufferUsages,
    label: &'static str,
    shared: bool,
    /// Whether `buf` was given to the GPU, and is not mapped.
    given: bool,
    /// Buffers mapped again, to be written.
    ready: Arc<Mutex<Vec<wgpu::Buffer>>>,
    /// What was written last, where it is kept as it is until it changes.
    last: Option<Vec<u8>>,
}

/// Buffers kept mapped: with the ones the GPU has, enough for the frames in flight.
const READY: usize = 3;
const STREAM_BYTES: u64 = 4096;

impl StreamBuf {
    /// `keep` for what is often the same as the last time, which is then not written again.
    pub fn new(
        device: &wgpu::Device,
        label: &'static str,
        usage: wgpu::BufferUsages,
        keep: bool,
    ) -> StreamBuf {
        let shared = !keep
            && device
                .features()
                .contains(wgpu::Features::MAPPABLE_PRIMARY_BUFFERS);
        let usage = usage
            | if shared {
                wgpu::BufferUsages::MAP_WRITE
            } else {
                wgpu::BufferUsages::COPY_DST
            };
        StreamBuf {
            buf: Self::make(device, label, usage, STREAM_BYTES, false),
            usage,
            label,
            shared,
            given: false,
            ready: Arc::default(),
            last: keep.then(Vec::new),
        }
    }

    fn make(
        device: &wgpu::Device,
        label: &'static str,
        usage: wgpu::BufferUsages,
        size: u64,
        mapped: bool,
    ) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: mapped,
        })
    }

    pub fn buf(&self) -> &wgpu::Buffer {
        &self.buf
    }

    /// Bytes of the buffer in use.
    pub fn bytes(&self) -> u64 {
        self.buf.size()
    }

    /// Writes the `parts` one after another from offset 0 (`need` bytes, a multiple of 4). What
    /// was written before must be submitted by now. Returns true when the buffer is another one.
    pub fn upload<'p>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        need: u64,
        parts: impl Iterator<Item = &'p [u8]>,
    ) -> bool {
        let Some(size) = NonZeroU64::new(need) else {
            return false;
        };
        if self.shared {
            self.next(device, need);
            if let Ok(mut to) = self.buf.get_mapped_range_mut(..need) {
                fill(to.slice(..), parts);
            }
            self.buf.unmap();
            self.given = true;
            return true;
        }
        let grown = need > self.buf.size();
        if grown {
            let size = need.next_power_of_two();
            self.buf = Self::make(device, self.label, self.usage, size, false);
        }
        if let Some(last) = &mut self.last {
            let parts: Vec<&[u8]> = parts.collect();
            let now = parts.concat();
            if grown || *last != now {
                queue.write_buffer(&self.buf, 0, &now);
                *last = now;
            }
        } else if let Some(mut to) = queue.write_buffer_with(&self.buf, 0, size) {
            fill(to.slice(..), parts);
        }
        grown
    }

    /// Takes a mapped buffer of at least `need` bytes for `buf`, and has the one that was there
    /// mapped again when the GPU has read it.
    fn next(&mut self, device: &wgpu::Device, need: u64) {
        let found = {
            let mut ready = self.ready.lock().unwrap_or_else(PoisonError::into_inner);
            // One that is too small is not needed again.
            ready.retain(|b| b.size() >= need);
            ready.pop()
        };
        let next = found.unwrap_or_else(|| {
            let size = need.next_power_of_two().max(STREAM_BYTES);
            Self::make(device, self.label, self.usage, size, true)
        });
        let old = std::mem::replace(&mut self.buf, next);
        if self.given {
            let ready = Arc::downgrade(&self.ready);
            let back = old.clone();
            old.map_async(wgpu::MapMode::Write, .., move |mapped| {
                if let (Ok(()), Some(ready)) = (mapped, ready.upgrade()) {
                    let mut ready = ready.lock().unwrap_or_else(PoisonError::into_inner);
                    if ready.len() < READY {
                        ready.push(back);
                    }
                }
            });
        }
    }
}

fn fill<'p>(mut to: wgpu::WriteOnly<'_, [u8]>, parts: impl Iterator<Item = &'p [u8]>) {
    let mut at = 0;
    for part in parts {
        to.slice(at..at + part.len()).copy_from_slice(part);
        at += part.len();
    }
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
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
        let offset = self.cpu.len().next_multiple_of(align);
        self.cpu.resize(offset, 0);
        let src_row = (w * bpp) as usize;
        let dst_row = (w * bpp).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) as usize;
        let total = dst_row * h as usize;
        self.cpu.reserve(total);
        if src_row == dst_row {
            self.cpu.extend_from_slice(&src[..src_row * h as usize]);
        } else {
            let start = self.cpu.len();
            self.cpu.resize(start + total, 0);
            for row in 0..h as usize {
                let s = row * src_row;
                let d = start + row * dst_row;
                self.cpu[d..d + src_row].copy_from_slice(&src[s..s + src_row]);
            }
        }
        self.copies.push(StagedCopy {
            texture: texture.clone(),
            x,
            y,
            w,
            h,
            offset: offset as u64,
            bytes_per_row: dst_row as u32,
        });
    }

    /// Flushes all staged texture uploads into `encoder`, in one reusable GPU staging buffer or,
    /// when they are more than a buffer of the device holds, in several.
    pub fn flush(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        if self.copies.is_empty() {
            return;
        }
        // Rows begin at multiples of this, in the staged bytes and in a buffer, and the longest
        // row there is is far below the smallest limit.
        let align = u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let most = device.limits().max_buffer_size / align * align;
        let copies = std::mem::take(&mut self.copies);
        let mut batch = Vec::with_capacity(copies.len());
        let mut from = 0u64;
        for mut c in copies {
            loop {
                let row = u64::from(c.bytes_per_row);
                let fit = from.saturating_add(most).saturating_sub(c.offset) / row;
                let fit = u32::try_from(fit).map_or(c.h, |fit| fit.min(c.h));
                if fit == c.h {
                    batch.push(c);
                    break;
                }
                let end = c.offset + u64::from(fit) * row;
                if fit > 0 {
                    batch.push(StagedCopy {
                        texture: c.texture.clone(),
                        h: fit,
                        ..c
                    });
                    (c.y, c.h, c.offset) = (c.y + fit, c.h - fit, end);
                }
                self.send(device, queue, encoder, from..end, &mut batch);
                // What is written to a buffer is there before any copy of this encoder is made.
                self.upload_buf = None;
                from = end;
            }
        }
        let end = self.cpu.len() as u64;
        self.send(device, queue, encoder, from..end, &mut batch);
        self.copies = batch;
        self.cpu.clear();
    }

    /// Makes the copies of `batch`, whose pixels are `bytes` of the staged ones.
    fn send(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        bytes: std::ops::Range<u64>,
        batch: &mut Vec<StagedCopy>,
    ) {
        let need = (bytes.end - bytes.start).next_multiple_of(4);
        if need > self.upload_cap || self.upload_buf.is_none() {
            let cap = need.max(16 * 1024).next_multiple_of(16 * 1024);
            let cap = cap.min(device.limits().max_buffer_size);
            self.upload_buf = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("weft upload staging"),
                size: cap,
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.upload_cap = cap;
        }
        let buf = self.upload_buf.as_ref().expect("upload staging buffer");
        let (start, end) = (bytes.start as usize, bytes.end as usize);
        queue.write_buffer(buf, 0, &self.cpu[start..end]);
        for c in batch.drain(..) {
            encoder.copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer: buf,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: c.offset - bytes.start,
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
    }

    /// Returns a reusable `MAP_READ | COPY_DST` buffer large enough for `need` bytes.
    pub fn readback(&mut self, device: &wgpu::Device, need: u64) -> &wgpu::Buffer {
        if need > self.readback_cap || self.readback_buf.is_none() {
            let cap = need.max(4096).next_multiple_of(4096);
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
