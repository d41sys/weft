// The foil of a scratch card. Values 0..2 are its colour, 3 how much its light bands stand out,
// 4.. the wiped cells: 48 across and 30 down, one bit each, 24 to a value.

const CELLS = vec2f(48.0, 30.0);

fn wiped(col: i32, row: i32) -> f32 {
    let c = u32(clamp(col, 0, 47));
    let r = u32(clamp(row, 0, 29));
    let bit = r * 48u + c;
    let word = u32(value(4u + bit / 24u));
    return f32((word >> (bit % 24u)) & 1u);
}

// A number from 0 to 1 for a cell. In whole numbers, which every GPU works out alike: a hash made
// of `sin` is another pattern on another GPU.
fn speck(cell: vec2f) -> f32 {
    let c = bitcast<vec2u>(vec2i(cell));
    var h = (c.x * 1597334677u) ^ (c.y * 3812015801u);
    h = (h ^ (h >> 15u)) * 2246822519u;
    h = (h ^ (h >> 13u)) * 3266489917u;
    return f32((h ^ (h >> 16u)) & 0xffffu) / 65535.0;
}

// The specks run into each other: from 0 to 1 with no steps.
fn grown(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let top = mix(speck(i), speck(i + vec2f(1.0, 0.0)), u.x);
    let low = mix(speck(i + vec2f(0.0, 1.0)), speck(i + vec2f(1.0, 1.0)), u.x);
    return mix(top, low, u.y);
}

fn spline(f: f32) -> vec4f {
    let g = 1.0 - f;
    return vec4f(
        g * g * g,
        3.0 * f * f * f - 6.0 * f * f + 4.0,
        3.0 * g * g * g - 6.0 * g * g + 4.0,
        f * f * f,
    ) / 6.0;
}

// How far off the foil is, 0 to 1, torn at a half. The sixteen cells round the point make the
// edge a curve, and what is added to it a torn one.
fn off(at: vec2f) -> f32 {
    let p = at / frame.size * CELLS - vec2f(0.5);
    let i = vec2i(floor(p));
    let wx = spline(fract(p.x));
    let wy = spline(fract(p.y));
    var sum = 0.0;
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            sum += wiped(i.x + x - 1, i.y + y - 1) * wx[x] * wy[y];
        }
    }
    let torn = (grown(at / 9.0) - 0.5) * 0.36 + (grown(at / 2.6 + vec2f(40.0)) - 0.5) * 0.2;
    return sum + torn;
}

// A soft band of light across the foil, `wide` about `middle`.
fn band(along: f32, middle: f32, wide: f32) -> f32 {
    let d = (along - middle) / wide;
    return exp(-d * d);
}

fn paint(at: vec2f) -> vec4f {
    let here = off(at);
    let soft = 0.09 / max(frame.scale, 1.0);
    let foil = 1.0 - smoothstep(0.5 - soft, 0.5 + soft, here);

    // Metal: bands of light that lean, and a breath of colour that goes from cool to warm.
    let along = (at.x + at.y * 0.6) / (frame.size.x + frame.size.y * 0.6);
    let light = band(along, 0.22, 0.13) + 0.6 * band(along, 0.55, 0.06)
        + 0.85 * band(along, 0.84, 0.12) - 0.45 * band(along, 0.40, 0.10);
    let hue = vec3f(0.013, -0.002, -0.015) * sin(6.2832 * (along * 1.4 - 0.1));

    // Engraved: fine waves side by side, each a line of light with a dark one under it.
    let wave = at.y + 2.6 * sin(at.x * 0.115);
    let near = fract(wave / 6.0) * 6.0;
    let cut = smoothstep(1.6, 0.6, abs(near - 2.0)) - smoothstep(1.6, 0.6, abs(near - 3.4));

    let base = vec3f(value(0u), value(1u), value(2u));
    var metal = base + vec3f(light * value(3u)) + hue + vec3f(cut * 0.018);
    metal += vec3f((speck(floor(at)) - 0.5) * 0.02);
    // The torn edge has a thickness: lit where it faces up, dark where it faces down.
    let lip = off(at + vec2f(1.0, 1.4)) - off(at - vec2f(1.0, 1.4));
    let rim = smoothstep(0.2, 0.5, here);
    metal -= vec3f(clamp(lip * 0.7, -0.2, 0.16) * rim);

    // What the foil leaves in the open: its shadow.
    let shade = 0.2 * (1.0 - smoothstep(0.3, 0.75, off(at - vec2f(0.6, 2.2))));
    let alpha = foil + shade * (1.0 - foil);
    let color = clamp(metal, vec3f(0.0), vec3f(1.0)) * foil / max(alpha, 0.0001);
    return vec4f(color, alpha);
}
