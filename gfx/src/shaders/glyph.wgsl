// Glyph quads sampled texel-for-texel from an atlas page (positions are whole pixels).
// Instance: pos (x, y, w, h px), colour (straight sRGB), mt = (atlas x, atlas y, clip set, 0).

@group(1) @binding(0) var atlas: texture_2d<f32>;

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
};

@vertex fn vs_glyph(in: GI) -> GO {
    let c = corner_of(in.vi);
    var o: GO;
    o.pos = to_ndc(in.pos.xy + c * in.pos.zw);
    o.gpos = in.pos;
    o.color = in.color;
    o.mt = in.mt;
    return o;
}

fn atlas_texel(in: GO) -> vec4<f32> {
    let rel = vec2<i32>(floor(in.pos.xy - in.gpos.xy));
    let t = vec2<i32>(i32(in.mt.x), i32(in.mt.y)) + rel;
    return textureLoad(atlas, t, 0);
}

// Coverage glyphs: light text on dark gets a stronger curve so it does not look thin.
@fragment fn fs_mask(in: GO) -> @location(0) vec4<f32> {
    var a = atlas_texel(in).r;
    let lum = dot(in.color.rgb, vec3<f32>(0.299, 0.587, 0.114));
    a = pow(a, mix(1.0, 0.72, lum));
    let alpha = a * in.color.a * clip_cov(in.pos.xy, in.mt.z);
    return vec4<f32>(in.color.rgb * alpha, alpha);
}

// Colour glyphs (emoji): premultiplied RGBA, only the opacity applies.
@fragment fn fs_color(in: GO) -> @location(0) vec4<f32> {
    return to_frame_space(atlas_texel(in)) * (in.color.a * clip_cov(in.pos.xy, in.mt.z));
}
