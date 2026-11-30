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
}

const PIPE_COUNT: usize = 14;

/// The shader files; each is compiled when the first pipeline made from it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shader {
    Prim,
    Glyph,
    Image,
    Comp,
    Fx,
    Blit,
}

const SHADER_COUNT: usize = 6;

/// Which bind groups a pipeline reads.
#[derive(Clone, Copy)]
enum Layout {
    Prim,
    Tex,
    Adv,
}

/// How a pipeline blends what it draws with what is there.
#[derive(Clone, Copy)]
enum Blend {
    Over,
    DestOut,
    Plus,
    DestIn,
    Replace,
}

impl Blend {
    fn state(self) -> wgpu::BlendState {
        use wgpu::BlendFactor as F;
        match self {
            Blend::Over => wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            Blend::DestOut => blend(F::Zero, F::OneMinusSrcAlpha),
            Blend::Plus => blend(F::One, F::One),
            Blend::DestIn => blend(F::Zero, F::SrcAlpha),
            Blend::Replace => wgpu::BlendState::REPLACE,
        }
    }
}

/// What a pipeline is made of.
struct Spec {
    label: &'static str,
    layout: Layout,
    shader: Shader,
    vs: &'static str,
    fs: &'static str,
    attrs: &'static [wgpu::VertexAttribute],
    blend: Blend,
}

impl Pipe {
    /// Every pipeline, in the order of their numbers.
    pub const ALL: [Pipe; PIPE_COUNT] = [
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
    ];

    /// Bytes per instance of this pipeline's vertex layout.
    pub fn stride(self) -> usize {
        match self {
            Pipe::Prim | Pipe::Erase | Pipe::Fill => size_of::<PrimInst>(),
            Pipe::GlyphMask | Pipe::GlyphColor => size_of::<GlyphInst>(),
            Pipe::Image => size_of::<ImageInst>(),
            Pipe::Normal | Pipe::Plus | Pipe::DstIn | Pipe::DstOut | Pipe::Adv | Pipe::Replace => {
                size_of::<CompInst>()
            }
            Pipe::Blur | Pipe::Down => size_of::<FxInst>(),
        }
    }

    fn spec(self) -> Spec {
        let (label, layout, shader, vs, fs, attrs, blend): (_, _, _, _, _, &[_], _) = match self {
            Pipe::Prim => (
                "prim",
                Layout::Prim,
                Shader::Prim,
                "vs_prim",
                "fs_prim",
                &PRIM_ATTRS,
                Blend::Over,
            ),
            Pipe::Erase => (
                "erase",
                Layout::Prim,
                Shader::Prim,
                "vs_prim",
                "fs_prim",
                &PRIM_ATTRS,
                Blend::DestOut,
            ),
            Pipe::Fill => (
                "fill",
                Layout::Prim,
                Shader::Prim,
                "vs_prim",
                "fs_fill",
                &PRIM_ATTRS,
                Blend::Replace,
            ),
            Pipe::GlyphMask => (
                "glyph mask",
                Layout::Tex,
                Shader::Glyph,
                "vs_glyph",
                "fs_mask",
                &GLYPH_ATTRS,
                Blend::Over,
            ),
            Pipe::GlyphColor => (
                "glyph color",
                Layout::Tex,
                Shader::Glyph,
                "vs_glyph",
                "fs_color",
                &GLYPH_ATTRS,
                Blend::Over,
            ),
            Pipe::Image => (
                "image",
                Layout::Tex,
                Shader::Image,
                "vs_image",
                "fs_image",
                &IMAGE_ATTRS,
                Blend::Over,
            ),
            Pipe::Normal => (
                "comp normal",
                Layout::Tex,
                Shader::Comp,
                "vs_comp",
                "fs_comp",
                &COMP_ATTRS,
                Blend::Over,
            ),
            Pipe::Plus => (
                "comp plus",
                Layout::Tex,
                Shader::Comp,
                "vs_comp",
                "fs_comp",
                &COMP_ATTRS,
                Blend::Plus,
            ),
            Pipe::DstIn => (
                "comp dst-in",
                Layout::Tex,
                Shader::Comp,
                "vs_comp",
                "fs_comp",
                &COMP_ATTRS,
                Blend::DestIn,
            ),
            Pipe::DstOut => (
                "comp dst-out",
                Layout::Tex,
                Shader::Comp,
                "vs_comp",
                "fs_comp",
                &COMP_ATTRS,
                Blend::DestOut,
            ),
            Pipe::Adv => (
                "comp adv",
                Layout::Adv,
                Shader::Comp,
                "vs_comp",
                "fs_adv",
                &COMP_ATTRS,
                Blend::Over,
            ),
            Pipe::Replace => (
                "comp replace",
                Layout::Tex,
                Shader::Comp,
                "vs_comp",
                "fs_comp",
                &COMP_ATTRS,
                Blend::Replace,
            ),
            Pipe::Blur => (
                "blur",
                Layout::Tex,
                Shader::Fx,
                "vs_fx",
                "fs_blur",
                &FX_ATTRS,
                Blend::Replace,
            ),
            Pipe::Down => (
                "down",
                Layout::Tex,
                Shader::Fx,
                "vs_fx",
                "fs_down",
                &FX_ATTRS,
                Blend::Replace,
            ),
        };
        Spec {
            label,
            layout,
            shader,
            vs,
            fs,
            attrs,
            blend,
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
    layout_prim: wgpu::PipelineLayout,
    layout_tex: wgpu::PipelineLayout,
    layout_adv: wgpu::PipelineLayout,
    layout_blit: wgpu::PipelineLayout,
    /// Shader modules, made when the first pipeline from the file is.
    modules: [Option<wgpu::ShaderModule>; SHADER_COUNT],
    /// Pipelines, made when the first draw with them is (`ensure`).
    pipes: [Option<wgpu::RenderPipeline>; PIPE_COUNT],
    blit: Option<wgpu::RenderPipeline>,
    /// The format of the final blit's target.
    format: wgpu::TextureFormat,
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

fn storage_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl Gpu {
    /// Makes the layouts and the sampler, which are small; no shader is compiled and no
    /// pipeline made until a draw needs it (`ensure`). `format` is the target of the final blit.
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
                storage_entry(1),
                storage_entry(2),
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

        let limits = device.limits();
        Gpu {
            bgl0,
            bgl_tex,
            bgl_adv,
            sampler,
            layout_prim,
            layout_tex,
            layout_adv,
            layout_blit,
            modules: std::array::from_fn(|_| None),
            pipes: std::array::from_fn(|_| None),
            blit: None,
            format,
            uniform_stride: u64::from(limits.min_uniform_buffer_offset_alignment).max(16),
            max_dim: limits.max_texture_dimension_2d,
        }
    }

    /// The module of a shader file, compiled the first time a pipeline needs it.
    fn module(&mut self, device: &wgpu::Device, s: Shader) -> &wgpu::ShaderModule {
        self.modules[s as usize].get_or_insert_with(|| {
            let common = include_str!("shaders/common.wgsl");
            let (label, body) = match s {
                Shader::Prim => ("weft prim", include_str!("shaders/prim.wgsl")),
                Shader::Glyph => ("weft glyph", include_str!("shaders/glyph.wgsl")),
                Shader::Image => ("weft image", include_str!("shaders/image.wgsl")),
                Shader::Comp => ("weft comp", include_str!("shaders/comp.wgsl")),
                Shader::Fx => ("weft fx", include_str!("shaders/fx.wgsl")),
                Shader::Blit => ("weft blit", include_str!("shaders/blit.wgsl")),
            };
            // The blit shader stands alone; the others share the common definitions.
            let src = if s == Shader::Blit {
                body.to_string()
            } else {
                format!("{common}\n{body}")
            };
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            })
        })
    }

    /// Makes pipeline `p` if it does not exist yet. Called for every pipeline a frame draws
    /// with, before its passes are recorded.
    pub fn ensure(&mut self, device: &wgpu::Device, p: Pipe) {
        if self.pipes[p as usize].is_some() {
            return;
        }
        let spec = p.spec();
        self.module(device, spec.shader);
        let module = self.modules[spec.shader as usize]
            .as_ref()
            .expect("the module was just made");
        let layout = match spec.layout {
            Layout::Prim => &self.layout_prim,
            Layout::Tex => &self.layout_tex,
            Layout::Adv => &self.layout_adv,
        };
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(spec.label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(spec.vs),
                buffers: &[Some(instance_layout(p.stride(), spec.attrs))],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(spec.fs),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FMT,
                    blend: Some(spec.blend.state()),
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
        });
        self.pipes[p as usize] = Some(pipe);
    }

    /// Makes the pipeline of the final blit if it does not exist yet.
    pub fn ensure_blit(&mut self, device: &wgpu::Device) {
        if self.blit.is_some() {
            return;
        }
        let fs_blit = if self.format.is_srgb() {
            "fs_blit_srgb"
        } else {
            "fs_blit"
        };
        let format = self.format;
        self.module(device, Shader::Blit);
        let module = self.modules[Shader::Blit as usize]
            .as_ref()
            .expect("the module was just made");
        self.blit = Some(
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("blit"),
                layout: Some(&self.layout_blit),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_blit"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module,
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
            }),
        );
    }

    /// How many pipelines exist (the blit's included).
    pub fn pipelines_built(&self) -> usize {
        self.pipes.iter().filter(|p| p.is_some()).count() + usize::from(self.blit.is_some())
    }

    /// Pipeline `p`, which `ensure` made before the pass that uses it was recorded.
    pub fn pipe(&self, p: Pipe) -> &wgpu::RenderPipeline {
        self.pipes[p as usize]
            .as_ref()
            .expect("a pipeline is made before the pass that draws with it")
    }

    /// The blit pipeline, which `ensure_blit` made.
    pub fn blit(&self) -> &wgpu::RenderPipeline {
        self.blit
            .as_ref()
            .expect("the blit pipeline is made before the blit")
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

    /// Drops idle textures that have not been used for a while.
    pub fn trim(&mut self, frame: u64) {
        for s in &mut self.slots {
            if matches!(s, Some(t) if !t.busy && frame.saturating_sub(t.last_used) > POOL_IDLE_FRAMES)
            {
                *s = None;
            }
        }
    }

    /// Drops every texture nothing holds, whatever its age: for a window that stopped drawing.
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
}

/// A buffer that only grows; `upload` rewrites its contents each frame. It is made by the
/// first `upload`, and `release` gives it back until the next.
pub(crate) struct GrowBuf {
    buf: Option<wgpu::Buffer>,
    cap: u64,
    usage: wgpu::BufferUsages,
    label: &'static str,
}

/// The size of the first buffer made, in bytes.
const FIRST_BUF: u64 = 4096;

impl GrowBuf {
    pub fn new(label: &'static str, usage: wgpu::BufferUsages) -> GrowBuf {
        GrowBuf {
            buf: None,
            cap: 0,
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

    /// The buffer, which `upload` made.
    pub fn buf(&self) -> &wgpu::Buffer {
        self.buf
            .as_ref()
            .expect("a buffer is uploaded before it is used")
    }

    /// Writes `data` (length a multiple of 4) at offset 0. Returns true when the buffer was made or recreated.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) -> bool {
        let need = data.len() as u64;
        let mut replaced = false;
        if self.buf.is_none() || need > self.cap {
            self.cap = need.next_power_of_two().max(FIRST_BUF);
            self.buf = Some(Self::make(device, self.label, self.usage, self.cap));
            replaced = true;
        }
        if !data.is_empty() {
            queue.write_buffer(self.buf(), 0, data);
        }
        replaced
    }

    /// Gives the buffer back; the next `upload` makes one of the size it needs.
    pub fn release(&mut self) {
        self.buf = None;
        self.cap = 0;
    }

    /// Bytes held.
    pub fn bytes(&self) -> u64 {
        if self.buf.is_some() { self.cap } else { 0 }
    }
}
