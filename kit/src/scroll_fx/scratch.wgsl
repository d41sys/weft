// The cover of a scratch card. Values 0..2 are its colour, 4.. the wiped cells: 48 across and
// 30 down, one bit each, 24 to a value.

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
    var h = u32(max(cell.x, 0.0)) * 1597334677u ^ u32(max(cell.y, 0.0)) * 3812015801u;
    h = (h ^ (h >> 15u)) * 2246822519u;
    h = (h ^ (h >> 13u)) * 3266489917u;
    return f32((h ^ (h >> 16u)) & 0xffffu) / 65535.0;
}

fn paint(at: vec2f) -> vec4f {
    // Between the four cells round the point, so that the edge of a wipe is smooth.
    let p = at / frame.size * vec2f(48.0, 30.0) - vec2f(0.5);
    let i = vec2i(floor(p));
    let f = fract(p);
    let top = mix(wiped(i.x, i.y), wiped(i.x + 1, i.y), f.x);
    let low = mix(wiped(i.x, i.y + 1), wiped(i.x + 1, i.y + 1), f.x);
    // The edge is ragged, as of something scraped off.
    let ragged = speck(floor(at / 2.0)) - 0.5;
    let gone = smoothstep(0.3, 0.7, mix(top, low, f.y) + ragged * 0.45);
    let base = vec3f(value(0u), value(1u), value(2u));
    let along = (at.x + at.y) / (frame.size.x + frame.size.y);
    let sheen = 0.10 * exp(-pow((along - 0.42) * 6.0, 2.0));
    let grain = speck(floor(at)) - 0.5;
    // A quarter px off the middles of the pixels, so that none is right on a stripe's edge.
    let stripe = 0.025 * step(0.5, fract((at.x - at.y + 0.25) / 14.0));
    let color = clamp(base + vec3f(sheen + stripe + grain * 0.045), vec3f(0.0), vec3f(1.0));
    return vec4f(color, 1.0 - gone);
}
