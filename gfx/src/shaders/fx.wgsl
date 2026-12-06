// Blur building blocks, exact texel reads (no filtering).
// Instance: quad (dest region px), a = (src offset x, y, src valid w, h), b = (sigma, dir x, dir y, edge: 0 zero / 1 clamp).
// A dest texel d reads src texel (d - offset) for blur, and the 2x2 block at (2d - offset) for the downsample.

@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct FI {
    @builtin(vertex_index) vi: u32,
    @location(0) quad: vec4<f32>,
    @location(1) a: vec4<f32>,
    @location(2) b: vec4<f32>,
};

struct FO {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) a: vec4<f32>,
    @location(1) @interpolate(flat) b: vec4<f32>,
};

@vertex fn vs_fx(in: FI) -> FO {
    let c = corner_of(in.vi);
    var o: FO;
    o.pos = to_ndc(in.quad.xy + c * in.quad.zw);
    o.a = in.a;
    o.b = in.b;
    return o;
}

fn load_src(ix: vec2<i32>, valid: vec2<i32>, edge_clamp: bool) -> vec4<f32> {
    let bound = min(valid, vec2<i32>(textureDimensions(src)));
    if bound.x <= 0 || bound.y <= 0 {
        return vec4<f32>(0.0);
    }
    if edge_clamp {
        let hi = max(bound - vec2<i32>(1), vec2<i32>(0));
        return textureLoad(src, clamp(ix, vec2<i32>(0), hi), 0);
    }
    if ix.x < 0 || ix.y < 0 || ix.x >= bound.x || ix.y >= bound.y {
        return vec4<f32>(0.0);
    }
    return textureLoad(src, ix, 0);
}

@fragment fn fs_blur(in: FO) -> @location(0) vec4<f32> {
    let d = vec2<i32>(floor(in.pos.xy));
    let off = vec2<i32>(i32(in.a.x), i32(in.a.y));
    let valid = vec2<i32>(i32(in.a.z), i32(in.a.w));
    let sigma = in.b.x;
    let dir = vec2<i32>(i32(in.b.y), i32(in.b.z));
    let clampm = in.b.w > 0.5;
    if !(sigma > 0.0001) {
        return load_src(d - off, valid, clampm);
    }
    let r = i32(ceil(3.0 * sigma));
    var acc = vec4<f32>(0.0);
    var wsum = 0.0;
    for (var i = -r; i <= r; i = i + 1) {
        let w = exp(-f32(i * i) / (2.0 * sigma * sigma));
        acc = acc + w * load_src(d - off + dir * i, valid, clampm);
        wsum = wsum + w;
    }
    return acc / wsum;
}

@fragment fn fs_down(in: FO) -> @location(0) vec4<f32> {
    let d = vec2<i32>(floor(in.pos.xy));
    let off = vec2<i32>(i32(in.a.x), i32(in.a.y));
    let valid = vec2<i32>(i32(in.a.z), i32(in.a.w));
    let clampm = in.b.w > 0.5;
    let base = d * 2 - off;
    let s = load_src(base, valid, clampm) + load_src(base + vec2<i32>(1, 0), valid, clampm)
        + load_src(base + vec2<i32>(0, 1), valid, clampm) + load_src(base + vec2<i32>(1, 1), valid, clampm);
    return s * 0.25;
}
