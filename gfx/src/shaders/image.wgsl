// Images scaled into a rounded rect. Instance: rect, radii, params (opacity), tint (straight
// sRGB), mt (clip set, mode, at). Mode bit 0: only the image's opacity is used and the pixels take
// the tint; bit 1: each pixel takes the image pixel under it, with no filtering.

@group(1) @binding(0) var img: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct II {
    @builtin(vertex_index) vi: u32,
    @location(0) rect: vec4<f32>,
    @location(1) radii: vec4<f32>,
    @location(2) params: vec4<f32>,
    @location(3) tint: vec4<f32>,
    @location(4) mt: vec4<u32>,
};

struct IO {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) rect: vec4<f32>,
    @location(1) @interpolate(flat) radii: vec4<f32>,
    @location(2) @interpolate(flat) params: vec4<f32>,
    @location(3) @interpolate(flat) tint: vec4<f32>,
    @location(4) @interpolate(flat) mt: vec4<u32>,
};

@vertex fn vs_image(in: II) -> IO {
    let c = corner_of(in.vi);
    let p = in.rect.xy - vec2<f32>(1.0) + c * (in.rect.zw + vec2<f32>(2.0));
    var o: IO;
    o.pos = to_ndc(p, at_of(in.mt.z));
    o.rect = in.rect;
    o.radii = in.radii;
    o.params = in.params;
    o.tint = in.tint;
    o.mt = in.mt;
    return o;
}

@fragment fn fs_image(in: IO) -> @location(0) vec4<f32> {
    let p = here(in.pos, at_of(in.mt.z));
    let hs = in.rect.zw * 0.5;
    let cov = cov_of(sd_rrect(p - (in.rect.xy + hs), hs, in.radii));
    var c: vec4<f32>;
    if (in.mt.y & 2u) != 0u {
        let dim = vec2<i32>(textureDimensions(img));
        let t = clamp(vec2<i32>(floor(p - in.rect.xy)), vec2<i32>(0), dim - vec2<i32>(1));
        c = textureLoad(img, t, 0);
    } else {
        let uv = clamp((p - in.rect.xy) / in.rect.zw, vec2<f32>(0.0), vec2<f32>(1.0));
        c = textureSampleLevel(img, samp, uv, 0.0);
    }
    if (in.mt.y & 1u) != 0u {
        c = vec4<f32>(in.tint.rgb * c.a, c.a) * in.tint.a;
    } else {
        c = to_frame_space(c);
    }
    return c * (cov * in.params.x * clip_cov(p, in.mt.x));
}
