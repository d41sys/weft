//! Headless GPU regression tests for SDF glyph atlas 1 px zeroed gutters, half-texel UV clamping,
//! and dedicated SDF atlas pages.

#![forbid(unsafe_code)]
#![cfg(not(target_family = "wasm"))]

use std::num::NonZeroU64;
use std::pin::pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use bytemuck::{Pod, Zeroable};
use weft_base::{Color, Point, Size};
use weft_gfx::{Cmd, DisplayList, Renderer, RgbaImage};
use weft_text::{FontSystem, LayoutOptions, TextRun, TextStyle};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PassUniform {
    size: [f32; 2],
    wide: f32,
    pad: f32,
    at: [f32; 2],
    pad2: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GlyphInstance {
    pos: [f32; 4],
    color: [f32; 4],
    meta: [u32; 4],
}

fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    struct ThreadWaker(Thread);
    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }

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

fn shared_device() -> Option<(&'static wgpu::Device, &'static wgpu::Queue)> {
    static DEVICE: OnceLock<Option<(wgpu::Device, wgpu::Queue)>> = OnceLock::new();
    DEVICE
        .get_or_init(|| {
            let instance =
                wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
            let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                ..Default::default()
            }))
            .ok()?;
            let desc = wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits())
                    .using_alignment(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            };
            block_on(adapter.request_device(&desc)).ok()
        })
        .as_ref()
        .map(|(d, q)| (d, q))
}

struct Rig {
    device: &'static wgpu::Device,
    queue: &'static wgpu::Queue,
    fonts: FontSystem,
    renderer: Renderer,
}

fn rig() -> Option<Rig> {
    let Some((device, queue)) = shared_device() else {
        eprintln!("no GPU adapter: skipped");
        return None;
    };
    let renderer = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
    Some(Rig {
        device,
        queue,
        fonts: FontSystem::new(),
        renderer,
    })
}

impl Rig {
    fn draw(&mut self, w: f32, h: f32, clear: Color, cmds: Vec<Cmd>) -> RgbaImage {
        let list = DisplayList {
            cmds,
            clear,
            size: Size::new(w, h),
            scale: 1.0,
        };
        self.renderer
            .render_to_image(self.device, self.queue, &mut self.fonts, &list)
    }
}

fn px(img: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * img.width + x) * 4) as usize;
    [
        img.data[i],
        img.data[i + 1],
        img.data[i + 2],
        img.data[i + 3],
    ]
}

/// Builds a synthetic `sw × sh` R8 SDF square matching `atlas::bitmap_to_sdf`'s encoding:
/// `0.5` (`128`) at the square contour, `> 128` inside, `< 128` outside, and `0` along the outer
/// `pad`-pixel boundary.
fn synthetic_square_sdf(inner: u32, pad: u32) -> Vec<u8> {
    let dim = (inner + pad * 2) as usize;
    let lo = pad as f32;
    let hi = (pad + inner) as f32;
    let spread = (pad as f32).max(1.0);
    let mut out = vec![0u8; dim * dim];
    for y in 0..dim {
        for x in 0..dim {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = (lo - fx).max(0.0).max(fx - hi);
            let dy = (lo - fy).max(0.0).max(fy - hi);
            let signed = if dx > 0.0 || dy > 0.0 {
                -(dx * dx + dy * dy).sqrt()
            } else {
                (fx - lo).min(hi - fx).min(fy - lo).min(hi - fy)
            };
            let norm = (0.5 + signed / (2.0 * spread)).clamp(0.0, 1.0);
            out[y * dim + x] = (norm * 255.0).round() as u8;
        }
    }
    out
}

/// Renders one `GlyphInstance` through the real `common.wgsl` + `glyph.wgsl` `fs_mask` pipeline
/// against `atlas_texels` (`atlas_dim × atlas_dim` R8Unorm) with `FilterMode::Linear` and returns
/// the `target_dim × target_dim` RGBA8 pixels.
fn render_sdf_with_glyph_shader(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    atlas_dim: u32,
    atlas_texels: &[u8],
    target_dim: u32,
    inst: GlyphInstance,
) -> Vec<u8> {
    let common = include_str!("../src/shaders/common.wgsl");
    let glyph = include_str!("../src/shaders/glyph.wgsl");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("sdf gutter test glyph"),
        source: wgpu::ShaderSource::Wgsl(format!("{common}\n{glyph}").into()),
    });

    let bgl0 = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("test pass"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(size_of::<PassUniform>() as u64),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    });
    let bgl1 = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("test atlas"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("test sdf layout"),
        bind_group_layouts: &[Some(&bgl0), Some(&bgl1)],
        immediate_size: 0,
    });
    const ATTRS: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Uint32x4];
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("test sdf mask"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_glyph"),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<GlyphInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &ATTRS,
            })],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_mask"),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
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

    let uniform = PassUniform {
        size: [target_dim as f32, target_dim as f32],
        wide: 0.0,
        pad: 0.0,
        at: [0.0; 2],
        pad2: [0.0; 2],
    };
    let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("test pass u"),
        size: size_of::<PassUniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&ubuf, 0, bytemuck::bytes_of(&uniform));

    let ibuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("test glyph inst"),
        size: size_of::<GlyphInstance>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&ibuf, 0, bytemuck::bytes_of(&inst));

    let dummy_u32 = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test data tex"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let dummy_view = dummy_u32.create_view(&wgpu::TextureViewDescriptor::default());

    let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test sdf atlas"),
        size: wgpu::Extent3d {
            width: atlas_dim,
            height: atlas_dim,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &atlas_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        atlas_texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(atlas_dim),
            rows_per_image: Some(atlas_dim),
        },
        wgpu::Extent3d {
            width: atlas_dim,
            height: atlas_dim,
            depth_or_array_layers: 1,
        },
    );
    let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("test linear"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..Default::default()
    });

    let bg0 = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("test bg0"),
        layout: &bgl0,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&dummy_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&dummy_view),
            },
        ],
    });
    let bg1 = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("test bg1"),
        layout: &bgl1,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&atlas_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });

    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test target"),
        size: wgpu::Extent3d {
            width: target_dim,
            height: target_dim,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());

    let row_bytes = (target_dim * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback_size = u64::from(row_bytes) * u64::from(target_dim);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("test readback"),
        size: readback_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("test sdf pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target_view,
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
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bg0, &[]);
        pass.set_bind_group(1, &bg1, &[]);
        pass.set_vertex_buffer(0, ibuf.slice(..));
        pass.draw(0..4, 0..1);
    }
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes),
                rows_per_image: Some(target_dim),
            },
        },
        wgpu::Extent3d {
            width: target_dim,
            height: target_dim,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(enc.finish()));

    let slice = readback.slice(..readback_size);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU poll while reading back test frame");
    let mapped = slice.get_mapped_range().expect("mapped readback buffer");
    let tight_row = (target_dim * 4) as usize;
    let mut out = Vec::with_capacity(tight_row * target_dim as usize);
    for y in 0..target_dim as usize {
        let s = y * row_bytes as usize;
        out.extend_from_slice(&mapped[s..s + tight_row]);
    }
    drop(mapped);
    readback.unmap();
    out
}

#[test]
fn sdf_shader_clamps_uv_against_adjacent_opaque_texels() {
    let Some((device, queue)) = shared_device() else {
        eprintln!("no GPU adapter: skipped");
        return;
    };
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);

    let atlas_dim = 64u32;
    let sdf_dim = 20u32; // 8x8 filled square + 6 px pad on each side.
    let sdf = synthetic_square_sdf(8, 6);

    // Case A: worst-case zero-gap opaque 255 texels immediately bordering the SDF slot on all 4
    // sides — proves `glyph.wgsl`'s half-texel UV clamp prevents bilinear bleed along every edge.
    let mut atlas_zero_gap = vec![255u8; (atlas_dim * atlas_dim) as usize];
    for y in 0..sdf_dim as usize {
        for x in 0..sdf_dim as usize {
            atlas_zero_gap[(y + 1) * atlas_dim as usize + (x + 1)] = sdf[y * sdf_dim as usize + x];
        }
    }

    // Case B: polluted 255-filled page simulating LRU recycle, followed by a 1 px zeroed gutter
    // upload around `(1, 1)` with an opaque 255 neighbor right across the gutter at `(22, 1)`.
    let mut atlas_gutter = vec![255u8; (atlas_dim * atlas_dim) as usize];
    let gutter_span = (sdf_dim + 2) as usize;
    for y in 0..gutter_span {
        let start = y * atlas_dim as usize;
        atlas_gutter[start..start + gutter_span].fill(0);
    }
    for y in 0..sdf_dim as usize {
        for x in 0..sdf_dim as usize {
            atlas_gutter[(y + 1) * atlas_dim as usize + (x + 1)] = sdf[y * sdf_dim as usize + x];
        }
    }

    let target_dim = 96u32;
    let quad_x = 8u32;
    let quad_y = 8u32;
    let quad_s = 80u32; // 4x upscaled SDF quad.
    let inst = GlyphInstance {
        pos: [quad_x as f32, quad_y as f32, quad_s as f32, quad_s as f32],
        color: [1.0, 1.0, 1.0, 1.0],
        meta: [1, 1, 0, (sdf_dim << 16) | sdf_dim],
    };

    for (label, texels) in [
        ("zero-gap adjacent 255", &atlas_zero_gap),
        ("recycled page + 1px zeroed gutter", &atlas_gutter),
    ] {
        let pixels =
            render_sdf_with_glyph_shader(device, queue, atlas_dim, texels, target_dim, inst);
        let at = |x: u32, y: u32| -> [u8; 4] {
            let i = ((y * target_dim + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };

        // Center of the scaled SDF square must be fully opaque.
        let center = at(quad_x + quad_s / 2, quad_y + quad_s / 2);
        assert_eq!(
            center[3], 255,
            "{label}: scaled SDF center alpha missing: {center:?}"
        );

        // Entire outer perimeter of the 4x scaled SDF quad (top, bottom, left, right) and the
        // surrounding margin must have strictly zero alpha — no bright fringe from adjacent 255s.
        for x in (quad_x - 1)..=(quad_x + quad_s) {
            for y in [quad_y - 1, quad_y, quad_y + quad_s - 1, quad_y + quad_s] {
                let p = at(x, y);
                assert_eq!(
                    p[3], 0,
                    "{label}: unexpected SDF top/bottom fringe alpha at ({x}, {y}): {p:?}"
                );
            }
        }
        for y in (quad_y - 1)..=(quad_y + quad_s) {
            for x in [quad_x - 1, quad_x, quad_x + quad_s - 1, quad_x + quad_s] {
                let p = at(x, y);
                assert_eq!(
                    p[3], 0,
                    "{label}: unexpected SDF left/right fringe alpha at ({x}, {y}): {p:?}"
                );
            }
        }
    }

    assert!(
        block_on(scope.pop()).is_none(),
        "wgpu validation error during SDF gutter shader test"
    );
}

#[test]
fn renderer_allocates_dedicated_sdf_pages_separate_from_mask_pages() {
    let Some(mut rig) = rig() else { return };

    let body_text = "Hello World 0123456789";
    let body_layout = rig.fonts.layout(
        body_text,
        &[TextRun {
            range: 0..body_text.len(),
            style: TextStyle {
                size: 16.0,
                ..TextStyle::default()
            },
        }],
        &LayoutOptions::default(),
    );
    let _ = rig.draw(
        240.0,
        48.0,
        Color::TRANSPARENT,
        vec![Cmd::Text {
            origin: Point::new(8.0, 8.0),
            layout: body_layout.clone(),
            colors: Arc::from([Color::WHITE]),
        }],
    );
    let after_mask = rig.renderer.usage();
    assert_eq!(
        after_mask.atlas_pages, 1,
        "small bitmap text should allocate exactly one Mask page"
    );
    assert_eq!(after_mask.atlas_bytes, 512 * 512);

    // >= 96 physical px routes through `Atlas::get_sdf` and MUST allocate a dedicated SDF page
    // rather than sharing the Mask page.
    let sdf_text = "H";
    let sdf_layout = rig.fonts.layout(
        sdf_text,
        &[TextRun {
            range: 0..sdf_text.len(),
            style: TextStyle {
                size: 128.0,
                ..TextStyle::default()
            },
        }],
        &LayoutOptions::default(),
    );
    let _ = rig.draw(
        200.0,
        200.0,
        Color::TRANSPARENT,
        vec![Cmd::Text {
            origin: Point::new(20.0, 20.0),
            layout: sdf_layout,
            colors: Arc::from([Color::WHITE]),
        }],
    );
    let after_sdf = rig.renderer.usage();
    assert_eq!(
        after_sdf.atlas_pages, 2,
        "SDF glyph must live on a dedicated SDF page separate from Mask pages"
    );
    assert_eq!(after_sdf.atlas_bytes, 2 * 512 * 512);

    // Zooming the same glyph across multiple large sizes reuses the cached SDF entry with zero
    // extra atlas pages and without disturbing the Mask page.
    for size in [144.0f32, 176.0, 208.0] {
        let zoomed = rig.fonts.layout(
            sdf_text,
            &[TextRun {
                range: 0..sdf_text.len(),
                style: TextStyle {
                    size,
                    ..TextStyle::default()
                },
            }],
            &LayoutOptions::default(),
        );
        let _ = rig.draw(
            240.0,
            240.0,
            Color::TRANSPARENT,
            vec![Cmd::Text {
                origin: Point::new(8.0, 8.0),
                layout: zoomed,
                colors: Arc::from([Color::WHITE]),
            }],
        );
    }
    let after_zoom = rig.renderer.usage();
    assert_eq!(after_zoom.atlas_pages, 2);
    assert_eq!(after_zoom.atlas_bytes, 2 * 512 * 512);
}

#[test]
fn renderer_sdf_glyph_adjacent_to_dense_glyphs_has_zero_edge_fringe() {
    let Some(mut fresh_rig) = rig() else { return };
    let Some(mut crowded_rig) = rig() else { return };

    // Crowd `crowded_rig` with dense bitmap glyphs and dense SDF glyphs packed right before the
    // target glyph on the SDF page.
    let dense_mask = crowded_rig.fonts.layout(
        "MWB@#0123456789",
        &[TextRun {
            range: 0..15,
            style: TextStyle {
                size: 24.0,
                ..TextStyle::default()
            },
        }],
        &LayoutOptions::default(),
    );
    let dense_sdf = crowded_rig.fonts.layout(
        "MWB@#",
        &[TextRun {
            range: 0..5,
            style: TextStyle {
                size: 112.0,
                ..TextStyle::default()
            },
        }],
        &LayoutOptions::default(),
    );
    let _ = crowded_rig.draw(
        600.0,
        200.0,
        Color::TRANSPARENT,
        vec![
            Cmd::Text {
                origin: Point::new(8.0, 8.0),
                layout: dense_mask,
                colors: Arc::from([Color::WHITE]),
            },
            Cmd::Text {
                origin: Point::new(8.0, 48.0),
                layout: dense_sdf,
                colors: Arc::from([Color::WHITE]),
            },
        ],
    );

    // Render the same scaled-up SDF glyph in both rigs at the exact same position.
    let target_text = "I";
    let target_style = TextStyle {
        size: 160.0,
        ..TextStyle::default()
    };
    let fresh_layout = fresh_rig.fonts.layout(
        target_text,
        &[TextRun {
            range: 0..target_text.len(),
            style: target_style.clone(),
        }],
        &LayoutOptions::default(),
    );
    let crowded_layout = crowded_rig.fonts.layout(
        target_text,
        &[TextRun {
            range: 0..target_text.len(),
            style: target_style,
        }],
        &LayoutOptions::default(),
    );

    let fresh_img = fresh_rig.draw(
        220.0,
        220.0,
        Color::TRANSPARENT,
        vec![Cmd::Text {
            origin: Point::new(80.0, 24.0),
            layout: fresh_layout,
            colors: Arc::from([Color::WHITE]),
        }],
    );
    let crowded_img = crowded_rig.draw(
        220.0,
        220.0,
        Color::TRANSPARENT,
        vec![Cmd::Text {
            origin: Point::new(80.0, 24.0),
            layout: crowded_layout,
            colors: Arc::from([Color::WHITE]),
        }],
    );

    let mut opaque_count = 0usize;
    for y in 0..fresh_img.height {
        for x in 0..fresh_img.width {
            let f = px(&fresh_img, x, y);
            let c = px(&crowded_img, x, y);
            if f[3] == 255 {
                opaque_count += 1;
            }
            if f[3] == 0 {
                assert_eq!(
                    c[3], 0,
                    "neighbor SDF glyph leaked edge-fringe alpha at ({x}, {y}): fresh={f:?} crowded={c:?}"
                );
            } else {
                for (ch, (&fc, &cc)) in f.iter().zip(c.iter()).enumerate() {
                    assert!(
                        fc.abs_diff(cc) <= 2,
                        "SDF glyph channel {ch} drifted at ({x}, {y}): fresh={f:?} crowded={c:?}"
                    );
                }
            }
        }
    }
    assert!(
        opaque_count > 100,
        "expected crisp opaque SDF interior pixels, got {opaque_count}"
    );
}
