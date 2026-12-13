// Instanced SDF primitives: solid/gradient fills, borders, box shadows.
// Instance: quad (area to cover), rect (the shape), radii, six payload vec4s, mt.
//   mt.x = kind (0 solid, 1 linear, 2 radial, 3 border, 4 shadow, 5 conic), mt.y = clip set,
//   mt.z/w = gradient stop base/count (border: dash kind in z).
//   solid:  p0 = straight colour.
//   linear: p0 = (start.xy, dir/|dir|^2), p1 = (repeat, first, last, 0).
//   radial: p0 = (centre.xy, 1/radius.xy), p1 as linear.
//   conic:  p0 = (centre.xy, start angle, 0), p1 as linear.
//   Gradients are dithered: noise of one level of 8 bits, triangular, so that a slow change of
//   colour does not show steps.
//   path (fs_path): quad = where the coverage mask is; radii = atlas sub-rect (x, y, w, h);
//   the paint as above, times the mask.
//   mask in (fs_mask_in): quad = the layer; rect = where the mask is;
//   radii = atlas sub-rect (x, y, w, h); p0.x = 1 for the part the mask leaves instead of
//   the part it covers.
//   border: p0 = widths (t r b l), p1 = packed f16x4 colours (top, right),
//           p2 = packed f16x4 colours (bottom, left), p3 = inner radii.
//   shadow: p0 = colour, p1 = (sigma, inset, 0, 0), p2 = element rect, p3 = element radii.

struct PI {
    @builtin(vertex_index) vi: u32,
    @location(0) quad: vec4<f32>,
    @location(1) rect: vec4<f32>,
    @location(2) radii: vec4<f32>,
    @location(3) p0: vec4<f32>,
    @location(4) p1: vec4<f32>,
    @location(5) p2: vec4<f32>,
    @location(6) p3: vec4<f32>,
    @location(7) mt: vec4<u32>,
};

struct PO {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) rect: vec4<f32>,
    @location(1) @interpolate(flat) radii: vec4<f32>,
    @location(2) @interpolate(flat) p0: vec4<f32>,
    @location(3) @interpolate(flat) p1: vec4<f32>,
    @location(4) @interpolate(flat) p2: vec4<f32>,
    @location(5) @interpolate(flat) p3: vec4<f32>,
    @location(6) @interpolate(flat) mt: vec4<u32>,
};

@vertex fn vs_prim(in: PI) -> PO {
    let c = corner_of(in.vi);
    // One pixel of slack on each side for the anti-aliased edge.
    let p = in.quad.xy - vec2<f32>(1.0) + c * (in.quad.zw + vec2<f32>(2.0));
    var o: PO;
    o.pos = to_ndc(p);
    o.rect = in.rect;
    o.radii = in.radii;
    o.p0 = in.p0;
    o.p1 = in.p1;
    o.p2 = in.p2;
    o.p3 = in.p3;
    o.mt = in.mt;
    return o;
}

fn stop_color(base: u32, i: u32) -> vec4<f32> {
    return data_at(stop_data, base + 2u * i);
}

fn stop_off(base: u32, i: u32) -> f32 {
    return data_at(stop_data, base + 2u * i + 1u).x;
}

fn gradient(t_in: f32, base: u32, count: u32, rep: bool, first: f32, last: f32) -> vec4<f32> {
    if count == 0u {
        return vec4<f32>(0.0);
    }
    var t = t_in;
    if rep {
        let span = max(last - first, 0.00001);
        let u = (t - first) / span;
        t = first + (u - floor(u)) * span;
    }
    if t <= stop_off(base, 0u) {
        return stop_color(base, 0u);
    }
    for (var i = 1u; i < count; i = i + 1u) {
        let o1 = stop_off(base, i);
        if t <= o1 {
            let o0 = stop_off(base, i - 1u);
            let f = clamp((t - o0) / max(o1 - o0, 0.000001), 0.0, 1.0);
            return mix(stop_color(base, i - 1u), stop_color(base, i), f);
        }
    }
    return stop_color(base, count - 1u);
}

fn hash_px(p: vec2<u32>) -> u32 {
    var h = p.x * 374761393u + p.y * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return h ^ (h >> 16u);
}

// A gradient colour with noise of triangular distribution and one level of 8 bits added to its
// colour (the same for the three channels, and not to its alpha), so that what is stored in 8
// bits has no steps. Premultiplied.
fn dither(c: vec4<f32>, p: vec2<f32>) -> vec4<f32> {
    let h = hash_px(vec2<u32>(vec2<i32>(floor(p))));
    let n = (f32(h & 0xffffu) + f32(h >> 16u)) / 65535.0 - 1.0;
    let d = n / 255.0;
    if c.a <= 0.0 {
        return c;
    }
    return vec4<f32>(clamp(c.rgb + vec3<f32>(d), vec3<f32>(0.0), vec3<f32>(c.a)), c.a);
}

// The colour of a gradient (kind 1, 2 or 5) or a solid (0) at pixel `p`, premultiplied.
fn paint_at(in: PO, p: vec2<f32>) -> vec4<f32> {
    let kind = in.mt.x;
    if kind == 0u {
        return premul(in.p0);
    }
    var t = 0.0;
    if kind == 1u {
        t = dot(p - in.p0.xy, in.p0.zw);
    } else if kind == 2u {
        t = length((p - in.p0.xy) * in.p0.zw);
    } else {
        let d = p - in.p0.xy;
        let angle = select(atan2(d.x, -d.y), 0.0, d.x == 0.0 && d.y == 0.0);
        t = fract((angle - in.p0.z) * 0.15915494);
    }
    return dither(gradient(t, in.mt.z, in.mt.w, in.p1.x > 0.5, in.p1.y, in.p1.z), p);
}

fn border_color(in: PO, p: vec2<f32>, hs: vec2<f32>, ctr: vec2<f32>) -> vec4<f32> {
    let w = in.rect.z;
    let h = in.rect.w;
    let lp = p - in.rect.xy;
    let t = in.p0.x;
    let r = in.p0.y;
    let b = in.p0.z;
    let l = in.p0.w;
    if t <= 0.0 && r <= 0.0 && b <= 0.0 && l <= 0.0 {
        return vec4<f32>(0.0);
    }
    let outer = cov_of(sd_rrect(p - ctr, hs, in.radii));
    let iw = w - l - r;
    let ih = h - t - b;
    var inner = 0.0;
    if iw > 0.0 && ih > 0.0 {
        let ictr = in.rect.xy + vec2<f32>(l + iw * 0.5, t + ih * 0.5);
        inner = cov_of(sd_rrect(p - ictr, vec2<f32>(iw, ih) * 0.5, in.p3));
    }
    var ring = max(outer - inner, 0.0);

    // The side whose normalised distance is smallest owns the pixel: the same split as mitred joins.
    let big = 1.0e9;
    let dt = select(big, lp.y / max(t, 0.000001), t > 0.0);
    let dr = select(big, (w - lp.x) / max(r, 0.000001), r > 0.0);
    let db = select(big, (h - lp.y) / max(b, 0.000001), b > 0.0);
    let dl = select(big, lp.x / max(l, 0.000001), l > 0.0);
    var side = 0u;
    var m = dt;
    if dr < m { m = dr; side = 1u; }
    if db < m { m = db; side = 2u; }
    if dl < m { m = dl; side = 3u; }
    var packed = in.p1.xy;
    if side == 1u { packed = in.p1.zw; }
    if side == 2u { packed = in.p2.xy; }
    if side == 3u { packed = in.p2.zw; }
    let col = vec4<f32>(
        unpack2x16float(bitcast<u32>(packed.x)),
        unpack2x16float(bitcast<u32>(packed.y)),
    );

    if in.mt.z != 0u {
        // Dashes and dots run along the perimeter (rounded corners are approximated by the box edges).
        var s = lp.x;
        var wd = t;
        var perp = lp.y - t * 0.5;
        if side == 1u { s = w + lp.y; wd = r; perp = lp.x - (w - r * 0.5); }
        if side == 2u { s = w + h + (w - lp.x); wd = b; perp = lp.y - (h - b * 0.5); }
        if side == 3u { s = 2.0 * w + h + (h - lp.y); wd = l; perp = lp.x - l * 0.5; }
        wd = max(wd, 1.0);
        var a = 1.0;
        if in.mt.z == 1u {
            let period = 3.0 * wd;
            let dash = 2.0 * wd;
            let ph = s - floor(s / period) * period;
            a = clamp(0.5 + min(ph, dash - ph), 0.0, 1.0);
        } else {
            let period = 2.0 * wd;
            let ph = s - floor(s / period) * period;
            a = cov_of(length(vec2<f32>(ph - period * 0.5, perp)) - wd * 0.5);
        }
        ring = ring * a;
    }
    return premul(col) * ring;
}

fn erf2(x: vec2<f32>) -> vec2<f32> {
    let sg = sign(x);
    let a = abs(x);
    var y = 1.0 + (0.278393 + (0.230389 + 0.078108 * (a * a)) * a) * a;
    y = y * y;
    return sg - sg / (y * y);
}

fn gauss(x: f32, sigma: f32) -> f32 {
    return exp(-(x * x) / (2.0 * sigma * sigma)) / (2.5066283 * sigma);
}

fn shadow_x(x: f32, y: f32, sigma: f32, corner: f32, hs: vec2<f32>) -> f32 {
    let delta = min(hs.y - corner - abs(y), 0.0);
    let curved = hs.x - corner + sqrt(max(0.0, corner * corner - delta * delta));
    let integral = 0.5 + 0.5 * erf2((x + vec2<f32>(-curved, curved)) * (0.70710678 / sigma));
    return integral.y - integral.x;
}

// Gaussian-blurred rounded box, analytic in x and sampled in y (after Evan Wallace).
fn shadow_rrect(p: vec2<f32>, hs: vec2<f32>, r4: vec4<f32>, sigma: f32) -> f32 {
    let corner = min(corner_r(p, r4), min(hs.x, hs.y));
    let low = p.y - hs.y;
    let high = p.y + hs.y;
    let y0 = clamp(-3.0 * sigma, low, high);
    let y1 = clamp(3.0 * sigma, low, high);
    let dy = (y1 - y0) / 6.0;
    var y = y0 + dy * 0.5;
    var value = 0.0;
    for (var i = 0; i < 6; i = i + 1) {
        value = value + shadow_x(p.x, p.y - y, sigma, corner, hs) * gauss(y, sigma) * dy;
        y = y + dy;
    }
    return clamp(value, 0.0, 1.0);
}

fn shadow_color(in: PO, p: vec2<f32>, hs: vec2<f32>, ctr: vec2<f32>) -> vec4<f32> {
    let sigma = in.p1.x;
    var val = 0.0;
    if in.rect.z > 0.0 && in.rect.w > 0.0 {
        if sigma < 0.3 {
            val = cov_of(sd_rrect(p - ctr, hs, in.radii));
        } else {
            val = shadow_rrect(p - ctr, hs, in.radii, sigma);
        }
    }
    let ehs = in.p2.zw * 0.5;
    let ecov = cov_of(sd_rrect(p - (in.p2.xy + ehs), ehs, in.p3));
    var a = val * (1.0 - ecov);
    if in.p1.y > 0.5 {
        a = (1.0 - val) * ecov;
    }
    return premul(in.p0) * a;
}

@fragment fn fs_prim(in: PO) -> @location(0) vec4<f32> {
    let p = in.pos.xy;
    let kind = in.mt.x;
    let hs = in.rect.zw * 0.5;
    let ctr = in.rect.xy + hs;
    var col = vec4<f32>(0.0);
    if kind == 3u {
        col = border_color(in, p, hs, ctr);
    } else if kind == 4u {
        col = shadow_color(in, p, hs, ctr);
    } else {
        let cov = cov_of(sd_rrect(p - ctr, hs, in.radii));
        let c = paint_at(in, p);
        col = c * cov;
    }
    return col * clip_cov(p, in.mt.y);
}

// Replaces the pixels (damage clear): the colour as given, no coverage, scissor-bound.
@fragment fn fs_fill(in: PO) -> @location(0) vec4<f32> {
    return premul(in.p0);
}

@group(1) @binding(0) var mask_tex: texture_2d<f32>;

fn mask_cov(origin: vec2<f32>, subrect: vec4<f32>, p: vec2<f32>) -> f32 {
    let dim = vec2<i32>(textureDimensions(mask_tex));
    let sub_xy = vec2<i32>(subrect.xy);
    let sub_wh = vec2<i32>(subrect.zw);
    let rel = vec2<i32>(floor(p - origin));
    if rel.x < 0 || rel.y < 0 || rel.x >= sub_wh.x || rel.y >= sub_wh.y {
        return 0.0;
    }
    let t = sub_xy + rel;
    if t.x < 0 || t.y < 0 || t.x >= dim.x || t.y >= dim.y {
        return 0.0;
    }
    return textureLoad(mask_tex, t, 0).r;
}

// A path: the paint where the mask says it is covered.
@fragment fn fs_path(in: PO) -> @location(0) vec4<f32> {
    let p = in.pos.xy;
    let cov = mask_cov(in.rect.xy, in.radii, p);
    if cov <= 0.0 {
        return vec4<f32>(0.0);
    }
    return paint_at(in, p) * (cov * clip_cov(p, in.mt.y));
}

// What a path leaves of a layer: the layer's pixels times the coverage (or what is not covered).
@fragment fn fs_mask_in(in: PO) -> @location(0) vec4<f32> {
    var cov = mask_cov(in.rect.xy, in.radii, in.pos.xy);
    if in.p0.x > 0.5 {
        cov = 1.0 - cov;
    }
    return vec4<f32>(cov);
}
