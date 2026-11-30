// Shared by every pass: pass uniform, clip sets, gradient stops, SDF helpers.
// All colours are premultiplied, sRGB-encoded (blending happens in encoded space, like browsers).

struct PassU {
    size: vec2<f32>,
    pad: vec2<f32>,
};

// A chain of up to 6 rounded clips, rects in target px (left, top, right, bottom).
struct ClipSet {
    n: u32,
    p0: u32,
    p1: u32,
    p2: u32,
    rect: array<vec4<f32>, 6>,
    radii: array<vec4<f32>, 6>,
};

@group(0) @binding(0) var<uniform> gu: PassU;
@group(0) @binding(1) var<storage, read> clips: array<ClipSet>;
@group(0) @binding(2) var<storage, read> stops: array<vec4<f32>>;

fn to_ndc(p: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(p.x / gu.size.x * 2.0 - 1.0, 1.0 - p.y / gu.size.y * 2.0, 0.0, 1.0);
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
    let n = clips[idx].n;
    var c = 1.0;
    for (var i = 0u; i < n; i = i + 1u) {
        let r = clips[idx].rect[i];
        let hs = (r.zw - r.xy) * 0.5;
        let ctr = (r.xy + r.zw) * 0.5;
        c = c * cov_of(sd_rrect(p - ctr, hs, clips[idx].radii[i]));
    }
    return c;
}

fn premul(c: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(c.rgb * c.a, c.a);
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}
