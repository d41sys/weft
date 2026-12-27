// A ring of hues round a triangle or a disc of the chosen hue's tints and shades.
// value 0: the hue in degrees, clockwise from the top of the ring; 1: 0 triangle, 1 disc;
// 2: the ring's outer radius, 3: its width, 4: the radius of the shape inside (px).
fn hue_rgb(h: f32) -> vec3f {
    let k = (vec3f(5.0, 3.0, 1.0) + h / 60.0) % vec3f(6.0);
    return 1.0 - max(vec3f(0.0), min(min(k, 4.0 - k), vec3f(1.0)));
}

fn corner(deg: f32) -> vec2f {
    let a = radians(deg);
    return vec2f(sin(a), -cos(a));
}

fn cross2(a: vec2f, b: vec2f) -> f32 {
    return a.x * b.y - a.y * b.x;
}

fn root(v: f32) -> f32 {
    return sqrt(max(v, 0.0));
}

fn paint(at: vec2f) -> vec4f {
    let p = at - frame.size * 0.5;
    let r = length(p);
    let hue = value(0);
    let outer = value(2);
    let inner = outer - value(3);
    let ring = clamp(0.5 - (r - outer), 0.0, 1.0) * clamp(0.5 + (r - inner), 0.0, 1.0);
    if ring > 0.0 {
        let turn = fract(atan2(p.x, -p.y) / 6.28318530718);
        return vec4f(hue_rgb(turn * 360.0), ring);
    }
    let size = value(4);
    let full = hue_rgb(hue);
    let q = p / size;
    if value(1) > 0.5 {
        let cover = clamp(0.5 - (r - size), 0.0, 1.0);
        var d = q;
        if length(d) > 1.0 {
            d = normalize(d);
        }
        let x = d.x;
        let y = -d.y;
        let k = 2.0 * sqrt(2.0);
        let u = 0.5 * (root(2.0 + x * x - y * y + k * x) - root(2.0 + x * x - y * y - k * x));
        let w = 0.5 * (root(2.0 - x * x + y * y + k * y) - root(2.0 - x * x + y * y - k * y));
        let s = clamp((u + 1.0) * 0.5, 0.0, 1.0);
        let v = clamp((w + 1.0) * 0.5, 0.0, 1.0);
        return vec4f(v * mix(vec3f(1.0), full, s), cover);
    }
    let a = corner(hue);
    let b = corner(hue + 240.0);
    let c = corner(hue + 120.0);
    let whole = cross2(b - a, c - a);
    let wa = cross2(b - q, c - q) / whole;
    let wb = cross2(c - q, a - q) / whole;
    let wc = 1.0 - wa - wb;
    // Each side is half the corner radius from the middle.
    let edge = min(wa, min(wb, wc)) * 1.5 * size;
    let cover = clamp(0.5 + edge, 0.0, 1.0);
    var m = max(vec3f(wa, wb, wc), vec3f(0.0));
    m /= m.x + m.y + m.z;
    return vec4f(full * m.x + vec3f(m.y), cover);
}
