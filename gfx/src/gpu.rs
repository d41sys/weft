//! GPU objects shared by the whole renderer: instance layouts, pipelines, bind-group
//! layouts, the texture pool and grow-only buffers.

use std::num::NonZeroU64;

use bytemuck::{Pod, Zeroable};

/// Internal frame format: premultiplied, sRGB-encoded 8-bit RGBA (blending happens in encoded space).
pub(crate) const FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Rounded clips a single draw can test.
pub(crate) const MAX_CLIPS: usize = 6;

/// Solid/gradient fills, borders, shadows (160 bytes).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct PrimInst {
    pub quad: [f32; 4],
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub p: [[f32; 4]; 6],
    pub meta: [u32; 4],
}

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

const PRIM_ATTRS: [wgpu::VertexAttribute; 10] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4,
    5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Uint32x4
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

pub(crate) struct Gpu {
    /// Group 0: pass uniform (dynamic offset), clip sets, gradient stops.
    pub bgl0: wgpu::BindGroupLayout,
    /// Group 1: one texture + the shared sampler.
    pub bgl_tex: wgpu::BindGroupLayout,
    /// Group 1 for separable blend modes: source and a copy of the destination.
    pub bgl_adv: wgpu::BindGroupLayout,
    pub sampler: wgpu::Sampler,
    pipes: Vec<wgpu::RenderPipeline>,
    pub blit: wgpu::RenderPipeline,
    /// Stride of per-pass uniform slots.
    pub uniform_stride: u64,
    pub max_dim: u32,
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

        let module = |label: &str, src: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            })
        };
        let common = include_str!("shaders/common.wgsl");
        let prim = module(
            "weft prim",
            format!("{common}\n{}", include_str!("shaders/prim.wgsl")),
        );
        let glyph = module(
            "weft glyph",
            format!("{common}\n{}", include_str!("shaders/glyph.wgsl")),
        );
        let image = module(
            "weft image",
            format!("{common}\n{}", include_str!("shaders/image.wgsl")),
        );
        let comp = module(
            "weft comp",
            format!("{common}\n{}", include_str!("shaders/comp.wgsl")),
        );
        let fx = module(
            "weft fx",
            format!("{common}\n{}", include_str!("shaders/fx.wgsl")),
        );
        let blit = module("weft blit", include_str!("shaders/blit.wgsl").to_string());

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

        let pl = |p: &Pipe| -> wgpu::RenderPipeline {
            match p {
                Pipe::Prim => make(
                    "prim",
                    &layout_prim,
                    &prim,
                    "vs_prim",
                    "fs_prim",
                    instance_layout(160, &PRIM_ATTRS),
                    over,
                ),
                Pipe::Erase => make(
                    "erase",
                    &layout_prim,
                    &prim,
                    "vs_prim",
                    "fs_prim",
                    instance_layout(160, &PRIM_ATTRS),
                    dest_out,
                ),
                Pipe::PathFill => make(
                    "path fill",
                    &layout_tex,
                    &prim,
                    "vs_prim",
                    "fs_path",
                    instance_layout(160, &PRIM_ATTRS),
                    over,
                ),
                Pipe::MaskIn => make(
                    "mask in",
                    &layout_tex,
                    &prim,
                    "vs_prim",
                    "fs_mask_in",
                    instance_layout(160, &PRIM_ATTRS),
                    dest_in,
                ),
                Pipe::Fill => make(
                    "fill",
                    &layout_prim,
                    &prim,
                    "vs_prim",
                    "fs_fill",
                    instance_layout(160, &PRIM_ATTRS),
                    replace,
                ),
                Pipe::GlyphMask => make(
                    "glyph mask",
                    &layout_tex,
                    &glyph,
                    "vs_glyph",
                    "fs_mask",
                    instance_layout(48, &GLYPH_ATTRS),
                    over,
                ),
                Pipe::GlyphColor => make(
                    "glyph color",
                    &layout_tex,
                    &glyph,
                    "vs_glyph",
                    "fs_color",
                    instance_layout(48, &GLYPH_ATTRS),
                    over,
                ),
                Pipe::Image => make(
                    "image",
                    &layout_tex,
                    &image,
                    "vs_image",
                    "fs_image",
                    instance_layout(size_of::<ImageInst>(), &IMAGE_ATTRS),
                    over,
                ),
                Pipe::Normal => make(
                    "comp normal",
                    &layout_tex,
                    &comp,
                    "vs_comp",
                    "fs_comp",
                    instance_layout(144, &COMP_ATTRS),
                    over,
                ),
                Pipe::Plus => make(
                    "comp plus",
                    &layout_tex,
                    &comp,
                    "vs_comp",
                    "fs_comp",
                    instance_layout(144, &COMP_ATTRS),
                    plus,
                ),
                Pipe::DstIn => make(
                    "comp dst-in",
                    &layout_tex,
                    &comp,
                    "vs_comp",
                    "fs_comp",
                    instance_layout(144, &COMP_ATTRS),
                    dest_in,
                ),
                Pipe::DstOut => make(
                    "comp dst-out",
                    &layout_tex,
                    &comp,
                    "vs_comp",
                    "fs_comp",
                    instance_layout(144, &COMP_ATTRS),
                    dest_out,
                ),
                Pipe::Adv => make(
                    "comp adv",
                    &layout_adv,
                    &comp,
                    "vs_comp",
                    "fs_adv",
                    instance_layout(144, &COMP_ATTRS),
                    over,
                ),
                Pipe::Replace => make(
                    "comp replace",
                    &layout_tex,
                    &comp,
                    "vs_comp",
                    "fs_comp",
                    instance_layout(144, &COMP_ATTRS),
                    replace,
                ),
                Pipe::Blur => make(
                    "blur",
                    &layout_tex,
                    &fx,
                    "vs_fx",
                    "fs_blur",
                    instance_layout(48, &FX_ATTRS),
                    replace,
                ),
                Pipe::Down => make(
                    "down",
                    &layout_tex,
                    &fx,
                    "vs_fx",
                    "fs_down",
                    instance_layout(48, &FX_ATTRS),
                    replace,
                ),
            }
        };
        let order = [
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
        ];
        debug_assert_eq!(order.len(), PIPE_COUNT);
        let pipes: Vec<wgpu::RenderPipeline> = order.iter().map(pl).collect();

        let fs_blit = if format.is_srgb() {
            "fs_blit_srgb"
        } else {
            "fs_blit"
        };
        let blit_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit"),
            layout: Some(&layout_blit),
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
                    format,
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
        });

        let limits = device.limits();
        Gpu {
            bgl0,
            bgl_tex,
            bgl_adv,
            sampler,
            pipes,
            blit: blit_pipe,
            uniform_stride: u64::from(limits.min_uniform_buffer_offset_alignment).max(16),
            max_dim: limits.max_texture_dimension_2d,
        }
    }

    pub fn pipe(&self, p: Pipe) -> &wgpu::RenderPipeline {
        &self.pipes[p as usize]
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
/// and the gradient stops): `DATA_W` texels to a row, rows added as it grows, rewritten each frame.
pub(crate) struct DataTex {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    rows: u32,
    label: &'static str,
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

/// A buffer that only grows; `upload` rewrites its contents each frame.
pub(crate) struct GrowBuf {
    pub buf: wgpu::Buffer,
    cap: u64,
    usage: wgpu::BufferUsages,
    label: &'static str,
}

impl GrowBuf {
    pub fn new(device: &wgpu::Device, label: &'static str, usage: wgpu::BufferUsages) -> GrowBuf {
        let cap = 4096;
        GrowBuf {
            buf: Self::make(device, label, usage, cap),
            cap,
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

    /// Writes `data` (length a multiple of 4) at offset 0. Returns true when the buffer was recreated.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) -> bool {
        let need = data.len() as u64;
        let mut replaced = false;
        if need > self.cap {
            self.cap = need.next_power_of_two();
            self.buf = Self::make(device, self.label, self.usage, self.cap);
            replaced = true;
        }
        if !data.is_empty() {
            queue.write_buffer(&self.buf, 0, data);
        }
        replaced
    }
}
