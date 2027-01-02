//! Native Apple Silicon Metal renderer (`objc2-metal`, zero `wgpu`/`naga` overhead).
//!
//! Renders a [`weft_gfx::DisplayList`] directly on Metal using `MTLStorageModeShared` unified
//! memory buffers and textures: CPU writes instances straight into shared GPU memory and Metal
//! renders straight into a shared `RGBA8Unorm` target texture with zero staging copies.
//! On non-macOS platforms, [`MetalRenderer::new`] returns an error.

/// Statistics for one frame rendered by [`MetalRenderer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MetalFrameStats {
    /// Number of `PrimInst` rounded rects, borders, gradients, and shadows drawn.
    pub prims: usize,
    /// Number of instanced glyphs drawn.
    pub glyphs: usize,
    /// Number of Metal draw calls encoded.
    pub draw_calls: usize,
}

#[cfg(target_os = "macos")]
pub use mac::MetalRenderer;

#[cfg(not(target_os = "macos"))]
pub use stub::MetalRenderer;

#[cfg(not(target_os = "macos"))]
mod stub {
    use weft_gfx::{DisplayList, RgbaImage};
    use weft_text::FontSystem;

    use super::MetalFrameStats;

    /// Direct Apple Silicon Metal renderer (unavailable on non-macOS targets).
    pub struct MetalRenderer;

    impl MetalRenderer {
        /// Returns an error because Metal is only available on macOS.
        pub fn new() -> Result<Self, String> {
            Err("native Metal backend is only available on macOS".to_string())
        }

        /// Returns the name of the active Metal GPU.
        pub fn device_name(&self) -> String {
            String::new()
        }

        /// Returns bytes currently allocated on the Metal device.
        pub fn gpu_allocated_bytes(&self) -> u64 {
            0
        }

        /// Renders `list` into the Metal target texture.
        pub fn render_list(
            &mut self,
            _list: &DisplayList,
            _fonts: &mut FontSystem,
        ) -> Result<MetalFrameStats, String> {
            Err("native Metal backend is only available on macOS".to_string())
        }

        /// Renders `list` and reads back an RGBA8 image.
        pub fn render_image(
            &mut self,
            _list: &DisplayList,
            _fonts: &mut FontSystem,
        ) -> Result<RgbaImage, String> {
            Err("native Metal backend is only available on macOS".to_string())
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::collections::HashMap;
    use std::ptr::NonNull;

    use super::MetalFrameStats;

    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_foundation::NSString;
    use objc2_metal::{
        MTLBlendFactor, MTLBlendOperation, MTLBuffer, MTLClearColor, MTLCommandBuffer,
        MTLCommandEncoder, MTLCommandQueue, MTLCreateSystemDefaultDevice, MTLDevice, MTLLibrary,
        MTLLoadAction, MTLOrigin, MTLPixelFormat, MTLPrimitiveType, MTLRegion,
        MTLRenderCommandEncoder, MTLRenderPassDescriptor, MTLRenderPipelineDescriptor,
        MTLRenderPipelineState, MTLResourceOptions, MTLScissorRect, MTLSize, MTLStorageMode,
        MTLStoreAction, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
    };
    use weft_base::{Color, Rect};
    use weft_gfx::{Cmd, DisplayList, Paint, RgbaImage};
    use weft_text::{FontSystem, GlyphRasterKey};

    /// Native Metal Shading Language source for rounded primitives (solid, linear/radial/conic
    /// gradients, analytic 4-sided rounded borders, and analytic Gaussian drop shadows) and
    /// instanced bitmap glyphs (R8 alpha + RGBA8 emoji).
    const METAL_SHADERS: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct Viewport {
    float2 size;
    float2 inv_size;
};

struct PrimInst {
    float4 rect;       // x, y, w, h (physical px)
    float4 radii;      // tl, tr, br, bl (physical px)
    float4 color0;     // premul RGBA (fill / stop0 / shadow / border)
    float4 color1;     // premul RGBA (stop1 / border right)
    float4 params;     // kind, param0, param1, param2
    float4 extra;      // widths (t, r, b, l) or grad (x0, y0, x1, y1)
    float4 clip_rect;  // active rounded clip (x, y, w, h)
    float4 clip_radii; // active rounded clip radii (tl, tr, br, bl)
};

struct PrimOut {
    float4 pos [[position]];
    float2 local;
    uint idx [[flat]];
};

static inline float rrect_sdf(float2 p, float2 half_sz, float4 r) {
    float rad = (p.x > 0.0) ? ((p.y > 0.0) ? r.z : r.y) : ((p.y > 0.0) ? r.w : r.x);
    rad = min(rad, min(half_sz.x, half_sz.y));
    float2 q = abs(p) - half_sz + rad;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - rad;
}

static inline float erf_approx(float x) {
    float s = sign(x);
    float a = abs(x);
    float t = 1.0 + a * (0.278393 + a * (0.230389 + a * (0.000972 + a * 0.078108)));
    float t2 = t * t;
    return s * (1.0 - 1.0 / (t2 * t2));
}

static inline float shadow_box_alpha(float2 p, float2 half_sz, float sigma) {
    if (sigma <= 0.25) {
        float2 d = abs(p) - half_sz;
        return (d.x <= 0.0 && d.y <= 0.0) ? 1.0 : 0.0;
    }
    float inv = 0.70710678 / sigma;
    float ax = 0.5 * (erf_approx((half_sz.x - p.x) * inv) + erf_approx((half_sz.x + p.x) * inv));
    float ay = 0.5 * (erf_approx((half_sz.y - p.y) * inv) + erf_approx((half_sz.y + p.y) * inv));
    return clamp(ax * ay, 0.0, 1.0);
}

vertex PrimOut prim_vert(
    uint vid [[vertex_id]],
    uint iid [[instance_id]],
    constant Viewport& vp [[buffer(0)]],
    const device PrimInst* insts [[buffer(1)]]
) {
    const float2 corners[6] = {
        float2(0.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0),
        float2(1.0, 0.0), float2(1.0, 1.0), float2(0.0, 1.0)
    };
    PrimInst inst = insts[iid];
    float2 uv = corners[vid];
    float pad = (inst.params.x > 3.5) ? (inst.params.y * 3.0 + 2.0) : 1.0;
    float2 origin = inst.rect.xy - pad;
    float2 sz = inst.rect.zw + pad * 2.0;
    float2 p = origin + uv * sz;
    float2 ndc = float2(p.x * vp.inv_size.x * 2.0 - 1.0, 1.0 - p.y * vp.inv_size.y * 2.0);
    PrimOut out;
    out.pos = float4(ndc, 0.0, 1.0);
    out.local = p;
    out.idx = iid;
    return out;
}

fragment float4 prim_frag(
    PrimOut in [[stage_in]],
    const device PrimInst* insts [[buffer(1)]]
) {
    PrimInst inst = insts[in.idx];
    float kind = inst.params.x;
    float2 center = inst.rect.xy + inst.rect.zw * 0.5;
    float2 half_sz = inst.rect.zw * 0.5;
    float2 p = in.local - center;

    float clip_alpha = 1.0;
    if (inst.clip_rect.z > 0.0 && inst.clip_rect.w > 0.0) {
        float2 c_center = inst.clip_rect.xy + inst.clip_rect.zw * 0.5;
        float2 c_half = inst.clip_rect.zw * 0.5;
        float cd = rrect_sdf(in.local - c_center, c_half, inst.clip_radii);
        clip_alpha = clamp(0.5 - cd, 0.0, 1.0);
        if (clip_alpha <= 0.001) {
            discard_fragment();
        }
    }

    // kind == 4: analytic Gaussian drop shadow
    if (kind > 3.5) {
        float sigma = max(inst.params.y, 0.0);
        float a = shadow_box_alpha(p, max(half_sz, float2(0.0)), sigma) * clip_alpha;
        return inst.color0 * a;
    }

    float d_outer = rrect_sdf(p, half_sz, inst.radii);
    float outer_cov = clamp(0.5 - d_outer, 0.0, 1.0);
    if (outer_cov <= 0.001) {
        discard_fragment();
    }

    // kind == 3: rounded border
    if (kind > 2.5) {
        float4 w = inst.extra; // top, right, bottom, left
        float2 inner_tl = inst.rect.xy + float2(w.w, w.x);
        float2 inner_br = inst.rect.xy + inst.rect.zw - float2(w.y, w.z);
        float2 inner_sz = max(inner_br - inner_tl, float2(0.0));
        float2 inner_center = inner_tl + inner_sz * 0.5;
        float4 inner_r = max(inst.radii - float4(max(w.x, w.w), max(w.x, w.y), max(w.z, w.y), max(w.z, w.w)), float4(0.0));
        float d_inner = rrect_sdf(in.local - inner_center, inner_sz * 0.5, inner_r);
        float inner_cov = clamp(0.5 - d_inner, 0.0, 1.0);
        float cov = max(outer_cov - inner_cov, 0.0) * clip_alpha;
        return inst.color0 * cov;
    }

    // kind == 0: solid, kind == 1: linear gradient, kind == 2: radial/conic gradient
    float4 col = inst.color0;
    if (kind > 0.5 && kind < 1.5) {
        float2 a = inst.extra.xy;
        float2 b = inst.extra.zw;
        float2 ab = b - a;
        float denom = max(dot(ab, ab), 1e-6);
        float t = clamp(dot(in.local - a, ab) / denom, 0.0, 1.0);
        col = mix(inst.color0, inst.color1, t);
    } else if (kind >= 1.5) {
        float2 c = inst.extra.xy;
        float2 rad = max(inst.extra.zw, float2(1e-4));
        float t = clamp(length((in.local - c) / rad), 0.0, 1.0);
        col = mix(inst.color0, inst.color1, t);
    }
    return col * (outer_cov * clip_alpha);
}

struct GlyphInst {
    float4 dst;      // x, y, w, h (physical px)
    float4 uv;       // u0, v0, u1, v1 (normalized atlas coords)
    float4 color;    // premul RGBA
    uint4  meta;     // x: 0 = R8 mono, 1 = RGBA8 color
};

struct GlyphOut {
    float4 pos [[position]];
    float2 uv;
    float4 color;
    uint is_color [[flat]];
};

vertex GlyphOut glyph_vert(
    uint vid [[vertex_id]],
    uint iid [[instance_id]],
    constant Viewport& vp [[buffer(0)]],
    const device GlyphInst* insts [[buffer(1)]]
) {
    const float2 corners[6] = {
        float2(0.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0),
        float2(1.0, 0.0), float2(1.0, 1.0), float2(0.0, 1.0)
    };
    GlyphInst g = insts[iid];
    float2 c = corners[vid];
    float2 p = g.dst.xy + c * g.dst.zw;
    float2 ndc = float2(p.x * vp.inv_size.x * 2.0 - 1.0, 1.0 - p.y * vp.inv_size.y * 2.0);
    GlyphOut out;
    out.pos = float4(ndc, 0.0, 1.0);
    out.uv = mix(g.uv.xy, g.uv.zw, c);
    out.color = g.color;
    out.is_color = g.meta.x;
    return out;
}

fragment float4 glyph_frag(
    GlyphOut in [[stage_in]],
    texture2d<float> mono_atlas [[texture(0)]],
    texture2d<float> color_atlas [[texture(1)]]
) {
    constexpr sampler s(mag_filter::nearest, min_filter::nearest, address::clamp_to_edge);
    if (in.is_color != 0u) {
        return color_atlas.sample(s, in.uv) * in.color.a;
    }
    float cov = mono_atlas.sample(s, in.uv).r;
    return in.color * cov;
}
"#;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ViewportUniform {
        size: [f32; 2],
        inv_size: [f32; 2],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct PrimInst {
        rect: [f32; 4],
        radii: [f32; 4],
        color0: [f32; 4],
        color1: [f32; 4],
        params: [f32; 4],
        extra: [f32; 4],
        clip_rect: [f32; 4],
        clip_radii: [f32; 4],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct GlyphInst {
        dst: [f32; 4],
        uv: [f32; 4],
        color: [f32; 4],
        meta: [u32; 4],
    }

    #[derive(Clone, Copy)]
    enum BatchKind {
        Prim,
        Glyph,
    }

    struct DrawBatch {
        kind: BatchKind,
        start: usize,
        count: usize,
        scissor: MTLScissorRect,
    }

    #[derive(Clone, Copy)]
    struct GlyphSlot {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        left: i32,
        top: i32,
        color: bool,
    }

    struct ShelfAtlas {
        tex: Retained<ProtocolObject<dyn MTLTexture>>,
        side: u32,
        cur_x: u32,
        cur_y: u32,
        row_h: u32,
        bpp: u32,
    }

    impl ShelfAtlas {
        fn new(
            device: &ProtocolObject<dyn MTLDevice>,
            side: u32,
            color: bool,
        ) -> Result<Self, String> {
            let fmt = if color {
                MTLPixelFormat::RGBA8Unorm
            } else {
                MTLPixelFormat::R8Unorm
            };
            let desc = create_texture_desc(fmt, side, side, MTLTextureUsage::ShaderRead);
            let tex = device
                .newTextureWithDescriptor(&desc)
                .ok_or_else(|| "metal: failed to allocate glyph atlas texture".to_string())?;
            Ok(Self {
                tex,
                side,
                cur_x: 1,
                cur_y: 1,
                row_h: 0,
                bpp: if color { 4 } else { 1 },
            })
        }

        /// Whether a glyph of this size has room in an empty atlas.
        fn fits(&self, w: u32, h: u32) -> bool {
            w != 0 && h != 0 && w + 2 <= self.side && h + 2 <= self.side
        }

        fn alloc_and_upload(&mut self, w: u32, h: u32, data: &[u8]) -> Option<(u32, u32)> {
            if !self.fits(w, h) {
                return None;
            }
            if self.cur_x + w + 1 > self.side {
                self.cur_x = 1;
                self.cur_y += self.row_h + 1;
                self.row_h = 0;
            }
            if self.cur_y + h + 1 > self.side {
                // Simple wrap reset when full; the caller draws what is queued, which still
                // points at the old glyphs, and clears the glyph map for this atlas.
                return None;
            }
            let (x, y) = (self.cur_x, self.cur_y);
            self.cur_x += w + 1;
            self.row_h = self.row_h.max(h);

            let region = MTLRegion {
                origin: MTLOrigin {
                    x: x as usize,
                    y: y as usize,
                    z: 0,
                },
                size: MTLSize {
                    width: w as usize,
                    height: h as usize,
                    depth: 1,
                },
            };
            let ptr = NonNull::new(data.as_ptr().cast_mut().cast()).expect("non-empty glyph slice");
            // SAFETY: `region` fits inside `self.side x self.side`, `data` contains at least
            // `w * h * bpp` bytes, and `self.tex` uses `MTLStorageModeShared`.
            unsafe {
                self.tex.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
                    region,
                    0,
                    ptr,
                    (w * self.bpp) as usize,
                );
            }
            Some((x, y))
        }

        fn clear_cursor(&mut self) {
            self.cur_x = 1;
            self.cur_y = 1;
            self.row_h = 0;
        }
    }

    /// A frame being drawn, in one pass or in several when a glyph atlas fills up on the way.
    struct Frame {
        /// The size of the target in physical px.
        size: (u32, u32),
        /// What the first pass clears the target to; the later ones draw over what is there.
        clear: Option<MTLClearColor>,
        stats: MetalFrameStats,
    }

    type MetalTex = Retained<ProtocolObject<dyn MTLTexture>>;
    type MetalBuf = Retained<ProtocolObject<dyn MTLBuffer>>;

    /// Direct Apple Silicon Metal renderer for [`DisplayList`] with zero `wgpu` dependency.
    pub struct MetalRenderer {
        device: Retained<ProtocolObject<dyn MTLDevice>>,
        queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
        prim_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
        glyph_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
        target: Option<(u32, u32, MetalTex)>,
        prim_buf: Option<(usize, MetalBuf)>,
        glyph_buf: Option<(usize, MetalBuf)>,
        mono_atlas: ShelfAtlas,
        color_atlas: ShelfAtlas,
        glyph_cache: HashMap<GlyphRasterKey, Option<GlyphSlot>>,
        prims: Vec<PrimInst>,
        glyphs: Vec<GlyphInst>,
        batches: Vec<DrawBatch>,
    }

    fn create_texture_desc(
        format: MTLPixelFormat,
        width: u32,
        height: u32,
        usage: MTLTextureUsage,
    ) -> Retained<MTLTextureDescriptor> {
        // SAFETY: `width` and `height` are non-zero positive dimensions for a 2D texture descriptor.
        let desc = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                format,
                width.max(1) as usize,
                height.max(1) as usize,
                false,
            )
        };
        desc.setUsage(usage);
        desc.setStorageMode(MTLStorageMode::Shared);
        desc
    }

    fn premul(c: Color, opacity: f32) -> [f32; 4] {
        let a = (c.a * opacity).clamp(0.0, 1.0);
        [c.r * a, c.g * a, c.b * a, a]
    }

    fn make_pso(
        device: &ProtocolObject<dyn MTLDevice>,
        lib: &ProtocolObject<dyn MTLLibrary>,
        vert: &str,
        frag: &str,
    ) -> Result<Retained<ProtocolObject<dyn MTLRenderPipelineState>>, String> {
        let vname = NSString::from_str(vert);
        let fname = NSString::from_str(frag);
        let vfn = lib
            .newFunctionWithName(&vname)
            .ok_or_else(|| format!("metal: missing vertex function `{vert}`"))?;
        let ffn = lib
            .newFunctionWithName(&fname)
            .ok_or_else(|| format!("metal: missing fragment function `{frag}`"))?;

        let desc = MTLRenderPipelineDescriptor::new();
        desc.setVertexFunction(Some(&vfn));
        desc.setFragmentFunction(Some(&ffn));
        // SAFETY: Color attachment index 0 is always valid on `MTLRenderPipelineDescriptor`.
        let att = unsafe { desc.colorAttachments().objectAtIndexedSubscript(0) };
        att.setPixelFormat(MTLPixelFormat::RGBA8Unorm);
        att.setBlendingEnabled(true);
        att.setSourceRGBBlendFactor(MTLBlendFactor::One);
        att.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
        att.setRgbBlendOperation(MTLBlendOperation::Add);
        att.setSourceAlphaBlendFactor(MTLBlendFactor::One);
        att.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
        att.setAlphaBlendOperation(MTLBlendOperation::Add);

        device
            .newRenderPipelineStateWithDescriptor_error(&desc)
            .map_err(|e| format!("metal: pipeline creation failed: {e}"))
    }

    impl MetalRenderer {
        /// Creates a native Metal renderer on the system default GPU (`MTLCreateSystemDefaultDevice`).
        pub fn new() -> Result<Self, String> {
            let device = MTLCreateSystemDefaultDevice()
                .ok_or_else(|| "metal: no system default Metal device".to_string())?;
            let queue = device
                .newCommandQueue()
                .ok_or_else(|| "metal: failed to create command queue".to_string())?;
            let src = NSString::from_str(METAL_SHADERS);
            let lib = device
                .newLibraryWithSource_options_error(&src, None)
                .map_err(|e| format!("metal: shader compilation failed: {e}"))?;
            let prim_pso = make_pso(&device, &lib, "prim_vert", "prim_frag")?;
            let glyph_pso = make_pso(&device, &lib, "glyph_vert", "glyph_frag")?;
            let mono_atlas = ShelfAtlas::new(&device, 1024, false)?;
            let color_atlas = ShelfAtlas::new(&device, 512, true)?;
            Ok(Self {
                device,
                queue,
                prim_pso,
                glyph_pso,
                target: None,
                prim_buf: None,
                glyph_buf: None,
                mono_atlas,
                color_atlas,
                glyph_cache: HashMap::new(),
                prims: Vec::new(),
                glyphs: Vec::new(),
                batches: Vec::new(),
            })
        }

        /// Returns the name of the active Metal GPU (for example, `"Apple M4 Pro"`).
        pub fn device_name(&self) -> String {
            self.device.name().to_string()
        }

        /// Returns bytes currently allocated on this Metal device (`MTLDevice::currentAllocatedSize`).
        pub fn gpu_allocated_bytes(&self) -> u64 {
            self.device.currentAllocatedSize() as u64
        }

        fn ensure_target(&mut self, w: u32, h: u32) -> Result<(), String> {
            if let Some((tw, th, _)) = &self.target
                && *tw == w
                && *th == h
            {
                return Ok(());
            }
            let desc = create_texture_desc(
                MTLPixelFormat::RGBA8Unorm,
                w,
                h,
                MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead,
            );
            let tex = self
                .device
                .newTextureWithDescriptor(&desc)
                .ok_or_else(|| "metal: failed to allocate render target texture".to_string())?;
            self.target = Some((w, h, tex));
            Ok(())
        }

        fn ensure_buf<T: Copy>(
            device: &ProtocolObject<dyn MTLDevice>,
            slot: &mut Option<(usize, MetalBuf)>,
            data: &[T],
        ) -> Result<Option<MetalBuf>, String> {
            if data.is_empty() {
                return Ok(None);
            }
            let need = std::mem::size_of_val(data);
            let realloc = match slot {
                Some((cap, _)) => *cap < need,
                None => true,
            };
            if realloc {
                let cap = need.next_power_of_two().max(4096);
                let buf = device
                    .newBufferWithLength_options(cap, MTLResourceOptions::StorageModeShared)
                    .ok_or_else(|| {
                        "metal: failed to allocate shared instance buffer".to_string()
                    })?;
                *slot = Some((cap, buf));
            }
            let (_, buf) = slot.as_ref().unwrap();
            // SAFETY: `buf` is `StorageModeShared` with capacity `>= need`, and no GPU command buffer
            // is currently reading it because `flush` waits for GPU completion.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    data.as_ptr().cast::<u8>(),
                    buf.contents().as_ptr().cast::<u8>(),
                    need,
                );
            }
            Ok(Some(buf.clone()))
        }

        fn push_batch(
            &mut self,
            kind: BatchKind,
            start: usize,
            count: usize,
            scissor: MTLScissorRect,
        ) {
            if count == 0 {
                return;
            }
            if let Some(last) = self.batches.last_mut()
                && std::mem::discriminant(&last.kind) == std::mem::discriminant(&kind)
                && last.start + last.count == start
                && last.scissor.x == scissor.x
                && last.scissor.y == scissor.y
                && last.scissor.width == scissor.width
                && last.scissor.height == scissor.height
            {
                last.count += count;
                return;
            }
            self.batches.push(DrawBatch {
                kind,
                start,
                count,
                scissor,
            });
        }

        fn raster_glyph(
            &mut self,
            fonts: &mut FontSystem,
            key: GlyphRasterKey,
            frame: &mut Frame,
        ) -> Result<Option<GlyphSlot>, String> {
            if let Some(slot) = self.glyph_cache.get(&key) {
                return Ok(*slot);
            }
            let Some(bmp) = fonts.rasterize(key) else {
                return Ok(None);
            };
            if !self.atlas(bmp.color).fits(bmp.width, bmp.height) {
                self.glyph_cache.insert(key, None);
                return Ok(None);
            }
            let mut xy = self
                .atlas(bmp.color)
                .alloc_and_upload(bmp.width, bmp.height, &bmp.data);
            if xy.is_none() {
                // The glyphs queued so far are read from the atlas as it is now.
                self.flush(frame)?;
                self.glyph_cache
                    .retain(|_, v| v.is_some_and(|s| s.color != bmp.color));
                let atlas = self.atlas(bmp.color);
                atlas.clear_cursor();
                xy = atlas.alloc_and_upload(bmp.width, bmp.height, &bmp.data);
            }
            let Some(xy) = xy else {
                return Ok(None);
            };
            let slot = GlyphSlot {
                x: xy.0,
                y: xy.1,
                w: bmp.width,
                h: bmp.height,
                left: bmp.left,
                top: bmp.top,
                color: bmp.color,
            };
            self.glyph_cache.insert(key, Some(slot));
            Ok(Some(slot))
        }

        fn atlas(&mut self, color: bool) -> &mut ShelfAtlas {
            if color {
                &mut self.color_atlas
            } else {
                &mut self.mono_atlas
            }
        }

        /// Renders `list` on Metal into the internal shared target texture and waits for GPU
        /// completion (without allocating or copying an [`RgbaImage`]).
        pub fn render_list(
            &mut self,
            list: &DisplayList,
            fonts: &mut FontSystem,
        ) -> Result<MetalFrameStats, String> {
            let s = list.scale.max(0.1);
            let w = (list.size.w * s).round().max(1.0) as u32;
            let h = (list.size.h * s).round().max(1.0) as u32;
            self.ensure_target(w, h)?;

            self.prims.clear();
            self.glyphs.clear();
            self.batches.clear();
            let clear = premul(list.clear, 1.0);
            let mut frame = Frame {
                size: (w, h),
                clear: Some(MTLClearColor {
                    red: f64::from(clear[0]),
                    green: f64::from(clear[1]),
                    blue: f64::from(clear[2]),
                    alpha: f64::from(clear[3]),
                }),
                stats: MetalFrameStats::default(),
            };

            let full_scissor = MTLScissorRect {
                x: 0,
                y: 0,
                width: w as usize,
                height: h as usize,
            };
            let mut clip_stack: Vec<(MTLScissorRect, [f32; 4], [f32; 4])> = Vec::new();
            let mut opacity_stack: Vec<f32> = vec![1.0];

            let cur_clip = |stack: &[(MTLScissorRect, [f32; 4], [f32; 4])]| {
                stack
                    .last()
                    .copied()
                    .unwrap_or((full_scissor, [0.0; 4], [0.0; 4]))
            };

            for cmd in &list.cmds {
                let opacity = *opacity_stack.last().unwrap_or(&1.0);
                let (scissor, clip_rect, clip_radii) = cur_clip(&clip_stack);
                if scissor.width == 0 || scissor.height == 0 {
                    match cmd {
                        Cmd::PushClip { .. } => clip_stack.push((scissor, clip_rect, clip_radii)),
                        Cmd::PopClip => {
                            clip_stack.pop();
                        }
                        Cmd::PushLayer(l) => opacity_stack.push(opacity * l.opacity),
                        Cmd::PopLayer => {
                            if opacity_stack.len() > 1 {
                                opacity_stack.pop();
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                match cmd {
                    Cmd::Rect { rect, radii, paint } => {
                        let (kind, color0, color1, extra) = match paint {
                            Paint::Solid(c) => (0.0, premul(*c, opacity), [0.0; 4], [0.0; 4]),
                            Paint::Linear {
                                start, end, stops, ..
                            } => {
                                let c0 = stops.first().map_or(Color::TRANSPARENT, |st| st.color);
                                let c1 = stops.last().map_or(c0, |st| st.color);
                                (
                                    1.0,
                                    premul(c0, opacity),
                                    premul(c1, opacity),
                                    [start.x * s, start.y * s, end.x * s, end.y * s],
                                )
                            }
                            Paint::Radial {
                                center,
                                radius,
                                stops,
                                ..
                            } => {
                                let c0 = stops.first().map_or(Color::TRANSPARENT, |st| st.color);
                                let c1 = stops.last().map_or(c0, |st| st.color);
                                (
                                    2.0,
                                    premul(c0, opacity),
                                    premul(c1, opacity),
                                    [center.x * s, center.y * s, radius.w * s, radius.h * s],
                                )
                            }
                            Paint::Conic { stops, .. } => {
                                let c0 = stops.first().map_or(Color::TRANSPARENT, |st| st.color);
                                (0.0, premul(c0, opacity), [0.0; 4], [0.0; 4])
                            }
                        };
                        let start = self.prims.len();
                        self.prims.push(PrimInst {
                            rect: [rect.x * s, rect.y * s, rect.w * s, rect.h * s],
                            radii: [radii.tl * s, radii.tr * s, radii.br * s, radii.bl * s],
                            color0,
                            color1,
                            params: [kind, 0.0, 0.0, 0.0],
                            extra,
                            clip_rect,
                            clip_radii,
                        });
                        self.push_batch(BatchKind::Prim, start, 1, scissor);
                    }
                    Cmd::Border {
                        rect,
                        radii,
                        widths,
                        colors,
                        ..
                    } => {
                        let start = self.prims.len();
                        self.prims.push(PrimInst {
                            rect: [rect.x * s, rect.y * s, rect.w * s, rect.h * s],
                            radii: [radii.tl * s, radii.tr * s, radii.br * s, radii.bl * s],
                            color0: premul(colors.top, opacity),
                            color1: premul(colors.right, opacity),
                            params: [3.0, 0.0, 0.0, 0.0],
                            extra: [
                                widths.top * s,
                                widths.right * s,
                                widths.bottom * s,
                                widths.left * s,
                            ],
                            clip_rect,
                            clip_radii,
                        });
                        self.push_batch(BatchKind::Prim, start, 1, scissor);
                    }
                    Cmd::Shadow {
                        rect,
                        radii,
                        offset,
                        blur,
                        spread,
                        color,
                        inset,
                    } => {
                        if *inset {
                            continue;
                        }
                        let sx = (rect.x + offset.x - spread) * s;
                        let sy = (rect.y + offset.y - spread) * s;
                        let sw = (rect.w + spread * 2.0).max(0.0) * s;
                        let sh = (rect.h + spread * 2.0).max(0.0) * s;
                        let start = self.prims.len();
                        self.prims.push(PrimInst {
                            rect: [sx, sy, sw, sh],
                            radii: [radii.tl * s, radii.tr * s, radii.br * s, radii.bl * s],
                            color0: premul(*color, opacity),
                            color1: [0.0; 4],
                            params: [4.0, (blur * s).max(0.0), 0.0, 0.0],
                            extra: [0.0; 4],
                            clip_rect,
                            clip_radii,
                        });
                        self.push_batch(BatchKind::Prim, start, 1, scissor);
                    }
                    Cmd::Text {
                        origin,
                        layout,
                        colors,
                    } => {
                        if colors.is_empty() {
                            continue;
                        }
                        let mono_inv = 1.0 / self.mono_atlas.side as f32;
                        let color_inv = 1.0 / self.color_atlas.side as f32;
                        for g in &layout.glyphs {
                            let color = colors[(g.run as usize).min(colors.len() - 1)];
                            if color.a <= 0.0 {
                                continue;
                            }
                            let phys_x = (origin.x + g.x) * s;
                            let phys_y = (origin.y + g.y) * s;
                            let subpixel = ((phys_x - phys_x.floor()) * 4.0) as u8 & 3;
                            let key = GlyphRasterKey {
                                font: g.font,
                                id: g.id,
                                size_64: ((g.size * s) * 64.0).round().max(1.0) as u32,
                                subpixel,
                            };
                            let Some(slot) = self.raster_glyph(fonts, key, &mut frame)? else {
                                continue;
                            };
                            let gx = phys_x.floor() + slot.left as f32;
                            let gy = phys_y.round() - slot.top as f32;
                            let inv = if slot.color { color_inv } else { mono_inv };
                            let start = self.glyphs.len();
                            self.glyphs.push(GlyphInst {
                                dst: [gx, gy, slot.w as f32, slot.h as f32],
                                uv: [
                                    slot.x as f32 * inv,
                                    slot.y as f32 * inv,
                                    (slot.x + slot.w) as f32 * inv,
                                    (slot.y + slot.h) as f32 * inv,
                                ],
                                color: premul(color, opacity),
                                meta: [u32::from(slot.color), 0, 0, 0],
                            });
                            // One by one: the next glyph may flush what is queued.
                            self.push_batch(BatchKind::Glyph, start, 1, scissor);
                        }
                    }
                    Cmd::PushClip { rect, radii } => {
                        let next = intersect_scissor(scissor, *rect, s, w, h);
                        let r_phys = [rect.x * s, rect.y * s, rect.w * s, rect.h * s];
                        let rad_phys = [radii.tl * s, radii.tr * s, radii.br * s, radii.bl * s];
                        clip_stack.push((next, r_phys, rad_phys));
                    }
                    Cmd::PopClip => {
                        clip_stack.pop();
                    }
                    Cmd::PushLayer(l) => {
                        opacity_stack.push(opacity * l.opacity);
                    }
                    Cmd::PopLayer => {
                        if opacity_stack.len() > 1 {
                            opacity_stack.pop();
                        }
                    }
                    Cmd::Image { .. }
                    | Cmd::Path { .. }
                    | Cmd::PushPathClip { .. }
                    | Cmd::PopPathClip => {}
                }
            }
            self.flush(&mut frame)?;
            Ok(frame.stats)
        }

        /// Draws what is queued into the target over what `frame` has drawn there, waits for the
        /// GPU, and empties the queues. The instance buffers and the atlases are free to be
        /// written again then.
        fn flush(&mut self, frame: &mut Frame) -> Result<(), String> {
            let (w, h) = frame.size;
            let prim_buf = Self::ensure_buf(&self.device, &mut self.prim_buf, &self.prims)?;
            let glyph_buf = Self::ensure_buf(&self.device, &mut self.glyph_buf, &self.glyphs)?;

            let (_, _, target_tex) = self.target.as_ref().unwrap();
            let pass = MTLRenderPassDescriptor::renderPassDescriptor();
            // SAFETY: Color attachment 0 is always valid on `MTLRenderPassDescriptor`.
            let att = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
            att.setTexture(Some(target_tex));
            if let Some(clear) = frame.clear.take() {
                att.setLoadAction(MTLLoadAction::Clear);
                att.setClearColor(clear);
            } else {
                att.setLoadAction(MTLLoadAction::Load);
            }
            att.setStoreAction(MTLStoreAction::Store);

            let cmd_buf = self
                .queue
                .commandBuffer()
                .ok_or_else(|| "metal: failed to allocate command buffer".to_string())?;
            let enc = cmd_buf
                .renderCommandEncoderWithDescriptor(&pass)
                .ok_or_else(|| "metal: failed to create render encoder".to_string())?;

            let vp = ViewportUniform {
                size: [w as f32, h as f32],
                inv_size: [1.0 / w as f32, 1.0 / h as f32],
            };
            let vp_ptr = NonNull::from(&vp).cast();

            let mut active_kind: Option<BatchKind> = None;
            let mut draw_calls = 0usize;

            for batch in &self.batches {
                enc.setScissorRect(batch.scissor);
                match batch.kind {
                    BatchKind::Prim => {
                        if !matches!(active_kind, Some(BatchKind::Prim)) {
                            enc.setRenderPipelineState(&self.prim_pso);
                            // SAFETY: `vp` is alive for this call (`setVertexBytes` copies it),
                            // and `prim_buf` is bound for the duration of the command buffer.
                            unsafe {
                                enc.setVertexBytes_length_atIndex(
                                    vp_ptr,
                                    std::mem::size_of::<ViewportUniform>(),
                                    0,
                                );
                                if let Some(buf) = &prim_buf {
                                    enc.setVertexBuffer_offset_atIndex(Some(buf), 0, 1);
                                    enc.setFragmentBuffer_offset_atIndex(Some(buf), 0, 1);
                                }
                            }
                            active_kind = Some(BatchKind::Prim);
                        }
                        // SAFETY: `batch.start + batch.count <= self.prims.len()` and `prim_buf` is bound.
                        unsafe {
                            enc.drawPrimitives_vertexStart_vertexCount_instanceCount_baseInstance(
                                MTLPrimitiveType::Triangle,
                                0,
                                6,
                                batch.count,
                                batch.start,
                            );
                        }
                        draw_calls += 1;
                    }
                    BatchKind::Glyph => {
                        if !matches!(active_kind, Some(BatchKind::Glyph)) {
                            enc.setRenderPipelineState(&self.glyph_pso);
                            // SAFETY: `vp`, `glyph_buf`, and both glyph atlases are valid for this pass.
                            unsafe {
                                enc.setVertexBytes_length_atIndex(
                                    vp_ptr,
                                    std::mem::size_of::<ViewportUniform>(),
                                    0,
                                );
                                if let Some(buf) = &glyph_buf {
                                    enc.setVertexBuffer_offset_atIndex(Some(buf), 0, 1);
                                }
                                enc.setFragmentTexture_atIndex(Some(&self.mono_atlas.tex), 0);
                                enc.setFragmentTexture_atIndex(Some(&self.color_atlas.tex), 1);
                            }
                            active_kind = Some(BatchKind::Glyph);
                        }
                        // SAFETY: `batch.start + batch.count <= self.glyphs.len()` and `glyph_buf` is bound.
                        unsafe {
                            enc.drawPrimitives_vertexStart_vertexCount_instanceCount_baseInstance(
                                MTLPrimitiveType::Triangle,
                                0,
                                6,
                                batch.count,
                                batch.start,
                            );
                        }
                        draw_calls += 1;
                    }
                }
            }

            enc.endEncoding();
            cmd_buf.commit();
            cmd_buf.waitUntilCompleted();

            frame.stats.prims += self.prims.len();
            frame.stats.glyphs += self.glyphs.len();
            frame.stats.draw_calls += draw_calls;
            self.prims.clear();
            self.glyphs.clear();
            self.batches.clear();
            Ok(())
        }

        /// Renders `list` on Metal and reads back the resulting RGBA8 pixels directly from the
        /// shared unified-memory target texture (zero staging buffer copy).
        pub fn render_image(
            &mut self,
            list: &DisplayList,
            fonts: &mut FontSystem,
        ) -> Result<RgbaImage, String> {
            self.render_list(list, fonts)?;
            let (w, h, tex) = self
                .target
                .as_ref()
                .ok_or_else(|| "metal: target texture missing".to_string())?;
            let (w, h) = (*w, *h);
            let row_bytes = (w as usize) * 4;
            let mut rgba = vec![0u8; row_bytes * (h as usize)];
            let region = MTLRegion {
                origin: MTLOrigin { x: 0, y: 0, z: 0 },
                size: MTLSize {
                    width: w as usize,
                    height: h as usize,
                    depth: 1,
                },
            };
            let ptr = NonNull::new(rgba.as_mut_ptr().cast()).expect("non-empty pixel buffer");
            // SAFETY: `rgba` has exact capacity `w * h * 4` bytes, `tex` is `MTLStorageModeShared`
            // `RGBA8Unorm`, and the GPU command buffer has already completed.
            unsafe {
                tex.getBytes_bytesPerRow_fromRegion_mipmapLevel(ptr, row_bytes, region, 0);
            }
            Ok(RgbaImage {
                width: w,
                height: h,
                data: rgba,
                space: weft_gfx::OutputSpace::Srgb,
            })
        }
    }

    fn intersect_scissor(
        cur: MTLScissorRect,
        rect: Rect,
        scale: f32,
        max_w: u32,
        max_h: u32,
    ) -> MTLScissorRect {
        let x0 = (rect.x * scale).floor().max(0.0) as usize;
        let y0 = (rect.y * scale).floor().max(0.0) as usize;
        let x1 = ((rect.x + rect.w) * scale).ceil().max(0.0) as usize;
        let y1 = ((rect.y + rect.h) * scale).ceil().max(0.0) as usize;

        let nx0 = cur.x.max(x0).min(max_w as usize);
        let ny0 = cur.y.max(y0).min(max_h as usize);
        let nx1 = (cur.x + cur.width).min(x1).min(max_w as usize);
        let ny1 = (cur.y + cur.height).min(y1).min(max_h as usize);

        MTLScissorRect {
            x: nx0,
            y: ny0,
            width: nx1.saturating_sub(nx0),
            height: ny1.saturating_sub(ny0),
        }
    }
}
