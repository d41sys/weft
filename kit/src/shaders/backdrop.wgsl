// The backdrops of `ShaderPreset`, drawn in one pass on the GPU's own clock.
// Values: 0 which preset, 1 the phase it starts from, 2 the intensity, 3 frosted (0 or 1).
// Colours are premultiplied until `paint` returns.

const TURN = 6.28318530718;
// Seconds of one round of the phase.
const ROUND = 12.0;

// A colour of 8 bit channels whose alpha follows the intensity.
fn ink(r: f32, g: f32, b: f32, a: f32) -> vec4f {
    let k = min(a * value(2u), 255.0) / 255.0;
    return vec4f(vec3f(r, g, b) / 255.0 * k, k);
}

fn solid(r: f32, g: f32, b: f32) -> vec4f {
    return vec4f(vec3f(r, g, b) / 255.0, 1.0);
}

fn over(under: vec4f, top: vec4f) -> vec4f {
    return top + under * (1.0 - top.a);
}

fn between(t: f32, a: f32, b: f32) -> f32 {
    return clamp((t - a) / (b - a), 0.0, 1.0);
}

// How far `at` is from `c` (a share of the box), 1 at the ellipse through the farthest corner.
fn spread(at: vec2f, c: vec2f) -> f32 {
    return length((at / frame.size - c) / (max(c, 1.0 - c) * 1.41421356));
}

// How far along a line at `degrees` clockwise from up `at` is, 0 to 1 across the box.
fn along(at: vec2f, degrees: f32) -> f32 {
    let r = radians(degrees);
    let dir = vec2f(sin(r), -cos(r));
    return 0.5 + dot(at - frame.size * 0.5, dir) / dot(abs(dir), frame.size);
}

// A glow of `core` that falls to `mid` at `at_mid` and to nothing at `end`.
fn glow(d: f32, core: vec4f, mid: vec4f, at_mid: f32, end: f32) -> vec4f {
    return mix(mix(core, mid, between(d, 0.0, at_mid)), vec4f(0.0), between(d, at_mid, end));
}

fn ribbon(x: f32, a: f32, band: f32) -> f32 {
    return 78.0 + band * 22.0 + sin(x * TURN * 1.2 + a + band * 0.8) * 24.0;
}

fn contour(x: f32, a: f32, band: f32, bands: f32) -> f32 {
    let amp = 10.0 + band * 2.5;
    return 220.0 * (0.14 + (band + 0.5) / bands * 0.76)
        + sin(x * TURN * 1.5 + a + band * 0.55) * amp
        + cos(x * TURN * 3.0 - a * 0.7) * amp * 0.35;
}

// How much a line `wide` px thick covers, whose height at x is `y` and a little on `next`, both
// of a picture 220 high.
fn stroke(at: vec2f, y: f32, next: f32, step: f32, wide: f32) -> f32 {
    let k = frame.size.y / 220.0;
    let slope = (next - y) * k / step;
    let d = abs(at.y - y * k) / sqrt(1.0 + slope * slope);
    let soft = 0.5 / frame.scale;
    return 1.0 - smoothstep(wide * 0.5 - soft, wide * 0.5 + soft, d);
}

fn borealis(at: vec2f, a: f32) -> vec4f {
    let t = along(at, 160.0);
    var c = mix(mix(solid(6.0, 14.0, 26.0), solid(9.0, 28.0, 36.0), between(t, 0.0, 0.55)),
        solid(14.0, 10.0, 30.0), between(t, 0.55, 1.0));
    c = over(c, glow(spread(at, vec2f(0.28 + 0.16 * cos(a), 0.30 + 0.12 * sin(a))),
        ink(34.0, 211.0, 153.0, 175.0), ink(16.0, 185.0, 129.0, 75.0), 0.45, 1.0));
    c = over(c, glow(spread(at, vec2f(0.74 - 0.14 * sin(a), 0.42 + 0.15 * cos(a))),
        ink(56.0, 189.0, 248.0, 165.0), ink(99.0, 102.0, 241.0, 90.0), 0.5, 1.0));
    let violet = ink(168.0, 85.0, 247.0, 120.0);
    c = over(c, glow(spread(at, vec2f(0.52 + 0.18 * sin(a * 0.7), 0.78)), violet, violet * 0.5, 0.35, 0.7));
    let x = at.x / frame.size.x;
    let step = 1.0 / frame.size.x;
    var line = 0.0;
    for (var i = 0; i < 3; i++) {
        let band = f32(i);
        line = max(line, stroke(at, ribbon(x, a, band), ribbon(x + step, a, band), 1.0, 1.6));
    }
    return over(c, ink(167.0, 243.0, 208.0, 85.0) * line);
}

fn silk(at: vec2f, a: f32) -> vec4f {
    let s = sin(a);
    let k = cos(a);
    let indigo = ink(99.0, 102.0, 241.0, 220.0);
    let pink = ink(244.0, 114.0, 182.0, 205.0);
    let teal = ink(45.0, 212.0, 191.0, 190.0);
    let amber = ink(251.0, 191.0, 36.0, 150.0);
    var c = solid(15.0, 14.0, 24.0);
    c = over(c, indigo * (1.0 - between(spread(at, vec2f(0.20 + 0.14 * k, 0.22 + 0.14 * s)), 0.0, 0.75)));
    c = over(c, pink * (1.0 - between(spread(at, vec2f(0.80 - 0.14 * k, 0.28 - 0.12 * s)), 0.0, 0.72)));
    c = over(c, teal * (1.0 - between(spread(at, vec2f(0.32 + 0.16 * s, 0.82 - 0.10 * k)), 0.0, 0.75)));
    return over(c, amber * (1.0 - between(spread(at, vec2f(0.78 - 0.12 * s, 0.78 + 0.10 * k)), 0.0, 0.72)));
}

// The share of a turn from `a` clockwise to where `at` is seen from `c`.
fn round_from(at: vec2f, c: vec2f, a: f32) -> f32 {
    let d = at - c * frame.size;
    return fract((atan2(d.x, -d.y + 0.0001) - a) / TURN);
}

fn mercury(at: vec2f, a: f32) -> vec4f {
    let t = round_from(at, vec2f(0.50 + 0.08 * cos(a), 0.48 + 0.08 * sin(a)), a);
    let dark = solid(24.0, 26.0, 32.0);
    var m = mix(dark, ink(226.0, 232.0, 240.0, 215.0), between(t, 0.0, 0.18));
    m = mix(m, solid(30.0, 34.0, 42.0), between(t, 0.18, 0.32));
    m = mix(m, ink(148.0, 163.0, 184.0, 195.0), between(t, 0.32, 0.54));
    m = mix(m, solid(18.0, 20.0, 26.0), between(t, 0.54, 0.72));
    m = mix(m, ink(248.0, 250.0, 252.0, 210.0), between(t, 0.72, 0.88));
    m = mix(m, dark, between(t, 0.88, 1.0));
    let light = ink(255.0, 255.0, 255.0, 81.6);
    let d = spread(at, vec2f(0.34 + 0.12 * sin(a), 0.28));
    return over(over(solid(12.0, 13.0, 16.0), m), light * (1.0 - between(d, 0.0, 0.65)));
}

fn sunset(at: vec2f, a: f32) -> vec4f {
    let t = along(at, 135.0);
    var sky = mix(solid(38.0, 16.0, 56.0), ink(190.0, 48.0, 92.0, 215.0), between(t, 0.0, 0.45));
    sky = mix(sky, ink(249.0, 115.0, 22.0, 220.0), between(t, 0.45, 0.82));
    sky = mix(sky, ink(253.0, 224.0, 71.0, 190.0), between(t, 0.82, 1.0));
    var c = over(solid(24.0, 12.0, 28.0), sky);
    c = over(c, glow(spread(at, vec2f(0.50 + 0.18 * cos(a), 0.42 + 0.08 * sin(a))),
        ink(254.0, 240.0, 138.0, 220.0), ink(251.0, 146.0, 60.0, 120.0), 0.45, 1.0));
    // Eight flutes of glass, each light at its left edge and dark at its right.
    let rib = fract(at.x / frame.size.x * 8.0);
    let light = vec4f(0.09 * (1.0 - between(rib, 0.0, 0.44)));
    let dark = vec4f(0.0, 0.0, 0.0, 0.09 * between(rib, 0.44, 0.92));
    return over(over(c, light), dark);
}

fn contours(at: vec2f, a: f32) -> vec4f {
    var c = over(solid(10.0, 12.0, 16.0),
        glow(spread(at, vec2f(0.50 + 0.16 * cos(a), 0.50 + 0.10 * sin(a))),
            ink(59.0, 130.0, 246.0, 125.0), ink(16.0, 185.0, 129.0, 55.0), 0.55, 1.0));
    let x = at.x / frame.size.x;
    let step = 1.0 / frame.size.x;
    var low = 0.0;
    for (var i = 0; i < 7; i++) {
        let b = f32(i);
        low = max(low, stroke(at, contour(x, a, b, 7.0), contour(x + step, a, b, 7.0), 1.0, 1.1));
    }
    var high = 0.0;
    let ahead = a + 0.08 * TURN;
    for (var i = 0; i < 4; i++) {
        let b = f32(i);
        high = max(high, stroke(at, contour(x, ahead, b, 4.0), contour(x + step, ahead, b, 4.0), 1.0, 1.4));
    }
    c = over(c, ink(148.0, 163.0, 184.0, 95.0) * low);
    return over(c, ink(96.0, 165.0, 250.0, 150.0) * high);
}

fn iris(at: vec2f, a: f32) -> vec4f {
    let d = spread(at, vec2f(0.5));
    var orb = mix(ink(56.0, 189.0, 248.0, 180.0), ink(139.0, 92.0, 246.0, 140.0), between(d, 0.0, 0.32));
    orb = mix(orb, ink(236.0, 72.0, 153.0, 70.0), between(d, 0.32, 0.60));
    orb = mix(orb, vec4f(0.0), between(d, 0.60, 1.0));
    let t = round_from(at, vec2f(0.5), a);
    let sky = ink(56.0, 189.0, 248.0, 115.0);
    var wheel = mix(sky, ink(168.0, 85.0, 247.0, 115.0), between(t, 0.0, 0.33));
    wheel = mix(wheel, ink(244.0, 114.0, 182.0, 115.0), between(t, 0.33, 0.66));
    wheel = mix(wheel, sky, between(t, 0.66, 1.0));
    var c = over(over(solid(8.0, 9.0, 14.0), orb), wheel);
    // The pupil, and the ring of light round it.
    let r = min(48.0, min(frame.size.x, frame.size.y) * 0.36);
    let far = distance(at, frame.size * 0.5);
    let soft = 0.5 / frame.scale;
    let inside = 1.0 - smoothstep(r - soft, r + soft, far);
    let ring = inside * smoothstep(r - 1.5 - soft, r - 1.5 + soft, far);
    c = over(c, vec4f(vec3f(10.0, 12.0, 22.0) / 255.0, 1.0) * 0.43 * inside);
    return over(c, ink(255.0, 255.0, 255.0, 114.75) * ring);
}

// The threshold of an ordered 4 by 4 dither at a cell, 0 to 1.
fn bayer(col: i32, row: i32) -> f32 {
    var m = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0,
        3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    return m[(row % 4) * 4 + col % 4] / 16.0;
}

fn dithered(at: vec2f, a: f32) -> vec4f {
    let t = along(at, 125.0);
    let c = over(solid(11.0, 11.0, 20.0), mix(mix(solid(24.0, 24.0, 48.0),
        ink(49.0, 46.0, 129.0, 180.0), between(t, 0.0, 0.6)), solid(15.0, 23.0, 42.0), between(t, 0.6, 1.0)));
    // Eight rows of cells whatever the height, and as many columns as fit the width.
    let k = frame.size.y / 160.0;
    let pitch = 18.86 * k;
    let columns = max(floor((frame.size.x - 28.0 * k) / pitch), 1.0);
    let edge = vec2f((frame.size.x - columns * pitch) * 0.5, 14.0 * k);
    let cell = clamp(round((at - edge) / pitch), vec2f(0.0), vec2f(columns, 7.0));
    let u = cell.x / columns;
    let v = cell.y / 7.0;
    let wave = 0.5 + 0.5 * sin(u * 4.5 + a) * cos(v * 3.5 - a * 0.6);
    let on = smoothstep(-0.05, 0.05, wave - bayer(i32(cell.x), i32(cell.y)));
    let q = abs(at - edge - cell * pitch);
    let soft = 0.5 / frame.scale;
    let half = mix(1.5, 3.2, on) * k;
    let dot = 1.0 - smoothstep(half - soft, half + soft, max(q.x, q.y));
    return over(c, mix(vec4f(36.0 / 255.0), ink(129.0, 140.0, 248.0, 220.0), on) * dot);
}

fn embers(at: vec2f, a: f32) -> vec4f {
    var c = over(solid(14.0, 10.0, 10.0), glow(spread(at, vec2f(0.30 + 0.14 * cos(a), 0.78)),
        ink(251.0, 146.0, 60.0, 230.0), ink(220.0, 38.0, 38.0, 155.0), 0.42, 1.0));
    c = over(c, glow(spread(at, vec2f(0.72 - 0.14 * sin(a), 0.66)),
        ink(250.0, 204.0, 21.0, 195.0), ink(234.0, 88.0, 12.0, 125.0), 0.45, 1.0));
    // Sparks that rise out of the glow, fading in and out on their way.
    let k = frame.size.y / 160.0;
    let soft = 0.5 / frame.scale;
    var spark = 0.0;
    for (var i = 0; i < 7; i++) {
        let up = fract(f32(i) * 0.29 + a / TURN);
        let place = vec2f(0.14 + f32(i) / 6.0 * 0.72, 0.74 - up * 0.52) * frame.size;
        let r = 2.2 * k;
        let lit = 1.0 - smoothstep(r - soft, r + soft, distance(at, place));
        spark = max(spark, lit * between(up, 0.0, 0.15) * (1.0 - between(up, 0.75, 1.0)));
    }
    return over(c, vec4f(vec3f(254.0, 240.0, 138.0) / 255.0, 1.0) * 0.86 * spark);
}

fn paint(at: vec2f) -> vec4f {
    let a = (value(1u) + frame.time / ROUND) * TURN;
    var c = vec4f(0.0);
    switch i32(value(0u)) {
        case 0: { c = borealis(at, a); }
        case 1: { c = silk(at, a); }
        case 2: { c = mercury(at, a); }
        case 3: { c = sunset(at, a); }
        case 4: { c = contours(at, a); }
        case 5: { c = iris(at, a); }
        case 6: { c = dithered(at, a); }
        default: { c = embers(at, a); }
    }
    if value(3u) > 0.5 {
        // A satin veil.
        let t = along(at, 145.0);
        c = over(c, vec4f(mix(mix(0.14, 0.06, between(t, 0.0, 0.5)), 0.12, between(t, 0.5, 1.0))));
    }
    // One level of noise, so the long gradients show no steps.
    let grain = fract(sin(dot(floor(at * frame.scale), vec2f(12.9898, 78.233))) * 43758.5453) - 0.5;
    return vec4f(c.rgb + grain / 255.0, 1.0);
}
