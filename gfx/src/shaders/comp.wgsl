// Draws an offscreen texture into a target through a 2D projective homography, with opacity, an
// optional colour matrix (CSS filter functions), clip coverage, and separable blend modes that read
// a copy of the destination.
// Instance:
//   m0 = (A, B, C, D), m1 = (E, F, Gx, Gy), tex = (W, opacity, x, y), where x and y are the place
//   of the copy of the destination, or (bit2) of the picture in a texture it shares with others:
//     w = Gx qx + Gy qy + W, target px = ((A qx + C qy + E) / w, (B qx + D qy + F) / w)
//   cm = matrix columns (straight RGBA), off = matrix offset
//   mt = (clip set | at.x << 20,
//         flags: bit0 colour matrix | bit1 edge aa | bit2 shared texture | bits 8..15 blend id |
//         at.y << 16,
//         packed tex w|h<<16, packed region w|h<<16)

@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
@group(1) @binding(2) var dstc: texture_2d<f32>;

struct CI {
    @builtin(vertex_index) vi: u32,
    @location(0) m0: vec4<f32>,
    @location(1) m1: vec4<f32>,
    @location(2) tex: vec4<f32>,
    @location(3) cm0: vec4<f32>,
    @location(4) cm1: vec4<f32>,
    @location(5) cm2: vec4<f32>,
    @location(6) cm3: vec4<f32>,
    @location(7) off: vec4<f32>,
    @location(8) mt: vec4<u32>,
};

struct CO {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) @interpolate(flat) region: vec2<f32>,
    @location(2) @interpolate(flat) tex: vec4<f32>,
    @location(3) @interpolate(flat) cm0: vec4<f32>,
    @location(4) @interpolate(flat) cm1: vec4<f32>,
    @location(5) @interpolate(flat) cm2: vec4<f32>,
    @location(6) @interpolate(flat) cm3: vec4<f32>,
    @location(7) @interpolate(flat) off: vec4<f32>,
    @location(8) @interpolate(flat) mt: vec4<u32>,
};

fn comp_at(mt: vec4<u32>) -> vec2<f32> {
    return vec2<f32>(f32(mt.x >> 20u), f32(mt.y >> 16u));
}

@vertex fn vs_comp(in: CI) -> CO {
    let c = corner_of(in.vi);
    let tex_dim = vec2<f32>(f32(in.mt.z & 0xffffu), f32(in.mt.z >> 16u));
    let region = vec2<f32>(f32(in.mt.w & 0xffffu), f32(in.mt.w >> 16u));
    let edge_aa = (in.mt.y & 2u) != 0u;
    let grow = select(0.0, 1.0, edge_aa);
    let q = c * (region + vec2<f32>(2.0 * grow)) - vec2<f32>(grow);
    let x = in.m0.x * q.x + in.m0.z * q.y + in.m1.x;
    let y = in.m0.y * q.x + in.m0.w * q.y + in.m1.y;
    let w = in.m1.z * q.x + in.m1.w * q.y + in.tex.x;
    let size = max(gu.size, vec2<f32>(1.0));
    var o: CO;
    let px = vec2<f32>(x, y) + comp_at(in.mt) * w;
    o.pos = vec4<f32>(px.x / size.x * 2.0 - w, w - px.y / size.y * 2.0, 0.0, w);
    o.q = q;
    o.region = region;
    o.tex = vec4<f32>(tex_dim, in.tex.y, select(0.0, 1.0, edge_aa));
    o.cm0 = in.cm0;
    o.cm1 = in.cm1;
    o.cm2 = in.cm2;
    o.cm3 = in.cm3;
    o.off = in.off;
    o.mt = vec4<u32>(in.mt.x, in.mt.y, bitcast<u32>(i32(in.tex.z)), bitcast<u32>(i32(in.tex.w)));
    return o;
}

fn shade(in: CO) -> vec4<f32> {
    var t = clamp(in.q, vec2<f32>(0.5), in.region - vec2<f32>(0.5));
    if (in.mt.y & 4u) != 0u {
        t = t + vec2<f32>(f32(bitcast<i32>(in.mt.z)), f32(bitcast<i32>(in.mt.w)));
    }
    let uv = t / in.tex.xy;
    var c = textureSampleLevel(src, samp, uv, 0.0);
    if (in.mt.y & 1u) != 0u {
        let a = c.a;
        let s = select(vec3<f32>(0.0), c.rgb / a, a > 0.0);
        let m = mat4x4<f32>(in.cm0, in.cm1, in.cm2, in.cm3);
        let v = clamp(m * vec4<f32>(s, a) + in.off, vec4<f32>(0.0), vec4<f32>(1.0));
        c = vec4<f32>(v.rgb * v.a, v.a);
    }
    var cov = 1.0;
    if in.tex.w > 0.5 {
        cov = clamp(in.q.x + 0.5, 0.0, 1.0) * clamp(in.region.x - in.q.x + 0.5, 0.0, 1.0)
            * clamp(in.q.y + 0.5, 0.0, 1.0) * clamp(in.region.y - in.q.y + 0.5, 0.0, 1.0);
    }
    return c * (cov * in.tex.z * clip_cov(here(in.pos, comp_at(in.mt)), in.mt.x & 0xfffffu));
}

@fragment fn fs_comp(in: CO) -> @location(0) vec4<f32> {
    return shade(in);
}

fn blend_fn(mode: u32, cb: vec3<f32>, cs: vec3<f32>) -> vec3<f32> {
    if mode == 1u { return cb * cs; }
    if mode == 2u { return cb + cs - cb * cs; }
    if mode == 3u {
        let lo = 2.0 * cb * cs;
        let k = 2.0 * cb - vec3<f32>(1.0);
        let hi = cs + k - cs * k;
        return select(hi, lo, cb <= vec3<f32>(0.5));
    }
    if mode == 4u { return min(cb, cs); }
    return max(cb, cs);
}

// W3C compositing: the output is premultiplied so that source-over blending onto the
// destination gives Cr = (1 - ab) Cs + ab B(Cb, Cs) with alpha sa + ab (1 - sa).
@fragment fn fs_adv(in: CO) -> @location(0) vec4<f32> {
    let s = shade(in);
    let d = textureLoad(dstc, vec2<i32>(here(in.pos, comp_at(in.mt))) - vec2<i32>(bitcast<i32>(in.mt.z), bitcast<i32>(in.mt.w)), 0);
    let sa = s.a;
    let ba = d.a;
    let cs = select(vec3<f32>(0.0), s.rgb / sa, sa > 0.0);
    let cb = select(vec3<f32>(0.0), d.rgb / ba, ba > 0.0);
    let bl = blend_fn((in.mt.y >> 8u) & 255u, cb, cs);
    let rgb = sa * (1.0 - ba) * cs + sa * ba * bl;
    return vec4<f32>(rgb, sa);
}
