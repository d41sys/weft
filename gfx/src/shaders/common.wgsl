// Shared by every pass: pass uniform, clip sets, gradient stops, SDF helpers.
// All colours are premultiplied, sRGB-encoded (blending happens in encoded space, like browsers).

struct PassU {
    size: vec2<f32>,
    // x: 1 when the frame is in Display P3 and what is sampled from sRGB pictures is converted.
    wide: f32,
    pad: f32,
};

// The clip sets and the gradient stops are in textures of 4 x 32 bits per texel, DATA_W texels
// wide, because a storage buffer is not there on every GPU API weft draws with. A texel holds
// the bits of 4 floats (or of 4 u32s).
//
// A clip set is a chain of up to 6 rounded clips: 13 texels, the first with the count in its
// first component, then 6 rects in target px (left, top, right, bottom), then 6 sets of corner
// radii.
const DATA_W: u32 = 2048u;
const CLIP_TEXELS: u32 = 13u;

@group(0) @binding(0) var<uniform> gu: PassU;
@group(0) @binding(1) var clip_data: texture_2d<u32>;
@group(0) @binding(2) var stop_data: texture_2d<u32>;

fn data_bits(t: texture_2d<u32>, i: u32) -> vec4<u32> {
    let dim = textureDimensions(t);
    let x = i % DATA_W;
    let y = i / DATA_W;
    if x >= dim.x || y >= dim.y {
        return vec4<u32>(0u);
    }
    return textureLoad(t, vec2<u32>(x, y), 0);
}

fn data_at(t: texture_2d<u32>, i: u32) -> vec4<f32> {
    return bitcast<vec4<f32>>(data_bits(t, i));
}

// Small layers share a texture: `at` is where the (0, 0) of the one an instance is in is there.
// An instance holds it in two times 12 bits.
fn at_of(bits: u32) -> vec2<f32> {
    return vec2<f32>(f32(bits & 0xfffu), f32((bits >> 12u) & 0xfffu));
}

fn to_ndc(p: vec2<f32>, at: vec2<f32>) -> vec4<f32> {
    let size = max(gu.size, vec2<f32>(1.0));
    let q = p + at;
    return vec4<f32>(q.x / size.x * 2.0 - 1.0, 1.0 - q.y / size.y * 2.0, 0.0, 1.0);
}

// The place of a fragment in the target's own pixels, which the instances and the clips are in.
fn here(pos: vec4<f32>, at: vec2<f32>) -> vec2<f32> {
    return pos.xy - at;
}

fn corner_of(vi: u32) -> vec2<f32> {
    return vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
}

// Radius of the corner of the quadrant `p` (relative to the box centre, y down) lies in.
// r4 = top-left, top-right, bottom-right, bottom-left.
fn corner_r(p: vec2<f32>, r4: vec4<f32>) -> f32 {
    if p.x < 0.0 {
        if p.y < 0.0 { return r4.x; }
        return r4.w;
    }
    if p.y < 0.0 { return r4.y; }
    return r4.z;
}

fn sd_rrect(p: vec2<f32>, hs: vec2<f32>, r4: vec4<f32>) -> f32 {
    let r = min(corner_r(p, r4), min(hs.x, hs.y));
    let q = abs(p) - hs + vec2<f32>(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

// Pixel coverage from a signed distance measured at the pixel centre.
fn cov_of(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}

fn clip_cov(p: vec2<f32>, idx: u32) -> f32 {
    if idx == 0u {
        return 1.0;
    }
    let base = idx * CLIP_TEXELS;
    let n = min(data_bits(clip_data, base).x, 6u);
    var c = 1.0;
    for (var i = 0u; i < n; i = i + 1u) {
        let r = data_at(clip_data, base + 1u + i);
        let hs = (r.zw - r.xy) * 0.5;
        let ctr = (r.xy + r.zw) * 0.5;
        c = c * cov_of(sd_rrect(p - ctr, hs, data_at(clip_data, base + 7u + i)));
    }
    return c;
}

fn premul(c: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(c.rgb * c.a, c.a);
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow(max((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(0.0)), vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

// A premultiplied sRGB colour as the frame holds it: unchanged for an sRGB frame, in Display P3
// for a wide one.
fn to_frame_space(c: vec4<f32>) -> vec4<f32> {
    if gu.wide == 0.0 || c.a <= 0.0 {
        return c;
    }
    let straight = clamp(c.rgb / c.a, vec3<f32>(0.0), vec3<f32>(1.0));
    let lin = srgb_to_linear(straight);
    let p3 = vec3<f32>(
        dot(lin, vec3<f32>(0.8224621, 0.1775380, 0.0)),
        dot(lin, vec3<f32>(0.0331941, 0.9668058, 0.0)),
        dot(lin, vec3<f32>(0.0170827, 0.0723974, 0.9105199)),
    );
    return vec4<f32>(linear_to_srgb(clamp(p3, vec3<f32>(0.0), vec3<f32>(1.0))) * c.a, c.a);
}
