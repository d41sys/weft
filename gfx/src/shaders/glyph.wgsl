// Glyph quads sampled texel-for-texel from an atlas page (mt.w == 0) or bilinearly from a
// scale-independent R8 signed-distance-field entry (mt.w = (src_w << 16) | src_h).
// Instance: pos (x, y, w, h px), colour (straight sRGB), mt = (atlas x | at.x << 16,
// atlas y | at.y << 16, clip set, sdf_wh).

@group(1) @binding(0) var atlas: texture_2d<f32>;
@group(1) @binding(1) var atlas_samp: sampler;

struct GI {
    @builtin(vertex_index) vi: u32,
    @location(0) pos: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) mt: vec4<u32>,
};

struct GO {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) gpos: vec4<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(2) @interpolate(flat) mt: vec4<u32>,
    @location(3) uv: vec2<f32>,
};

fn glyph_at(mt: vec4<u32>) -> vec2<f32> {
    return vec2<f32>(f32(mt.x >> 16u), f32(mt.y >> 16u));
}

@vertex fn vs_glyph(in: GI) -> GO {
    let c = corner_of(in.vi);
    var o: GO;
    o.pos = to_ndc(in.pos.xy + c * in.pos.zw, glyph_at(in.mt));
    o.gpos = in.pos;
    o.color = in.color;
    o.mt = in.mt;
    o.uv = c;
    return o;
}

fn atlas_texel(in: GO) -> vec4<f32> {
    let dim = vec2<i32>(textureDimensions(atlas));
    let rel = vec2<i32>(floor(here(in.pos, glyph_at(in.mt)) - in.gpos.xy));
    let t = vec2<i32>(i32(in.mt.x & 0xffffu), i32(in.mt.y & 0xffffu)) + rel;
    if t.x < 0 || t.y < 0 || t.x >= dim.x || t.y >= dim.y {
        return vec4<f32>(0.0);
    }
    return textureLoad(atlas, t, 0);
}

// Coverage glyphs: bitmap texel-for-texel for UI sizes, or fwidth-antialiased SDF for large/zoomed glyphs.
@fragment fn fs_mask(in: GO) -> @location(0) vec4<f32> {
    let is_sdf = in.mt.w != 0u;
    var d = 0.0;
    if is_sdf {
        let dim = max(vec2<f32>(textureDimensions(atlas)), vec2<f32>(1.0));
        let base = vec2<f32>(f32(in.mt.x & 0xffffu), f32(in.mt.y & 0xffffu));
        let size = vec2<f32>(f32(in.mt.w >> 16u), f32(in.mt.w & 0xffffu));
        let lo = base + vec2<f32>(0.5);
        let hi = max(base + size - vec2<f32>(0.5), lo);
        let uv = clamp(base + in.uv * size, lo, hi) / dim;
        d = textureSampleLevel(atlas, atlas_samp, uv, 0.0).r - 0.5;
    }
    let w = max(fwidth(d), 0.008);
    var a: f32;
    if is_sdf {
        a = smoothstep(-w, w, d);
    } else {
        a = atlas_texel(in).r;
    }
    let lum = clamp(dot(in.color.rgb, vec3<f32>(0.299, 0.587, 0.114)), 0.0, 1.0);
    a = clamp(a, 0.0, 1.0);
    if a > 0.0 {
        a = pow(a, mix(1.0, 0.72, lum));
    }
    let alpha = a * in.color.a * clip_cov(here(in.pos, glyph_at(in.mt)), in.mt.z);
    return vec4<f32>(in.color.rgb * alpha, alpha);
}

// Colour glyphs (emoji): premultiplied RGBA, only the opacity applies.
@fragment fn fs_color(in: GO) -> @location(0) vec4<f32> {
    return to_frame_space(atlas_texel(in)) * (in.color.a * clip_cov(here(in.pos, glyph_at(in.mt)), in.mt.z));
}
