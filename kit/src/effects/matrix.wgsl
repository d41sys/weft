// A grid of square dots that light up in a wave.
//
// Values: 0 px from a dot to the next, 1 the size of a dot, 2 how far the wave is (0..1), 3 the
// seed, 4 where it starts (the order of `RevealFrom`), 5 the step of the twinkle or -1, 6 how many
// colours there are; 8..12 the colour of an unlit dot, then the colours, four values each.

fn stir(n: u32) -> u32 {
    let a = (n ^ (n >> 16u)) * 0x45d9f3bu;
    let b = (a ^ (a >> 16u)) * 0x45d9f3bu;
    return b ^ (b >> 16u);
}

// A number in 0..1 for a dot; another `salt` gives numbers that have nothing to do with these.
fn random(cell: vec2f, salt: f32) -> f32 {
    let row = stir(u32(cell.y) + stir(u32(salt) + stir(u32(value(3)) + 1u)));
    return f32(stir(u32(cell.x) + row) >> 8u) / 16777216.0;
}

fn colour(i: u32) -> vec4f {
    return vec4f(value(i), value(i + 1u), value(i + 2u), value(i + 3u));
}

// When the dot lights, as a share of the wave; a little noise breaks the front up.
fn delay(cell: vec2f, grid: vec2f) -> f32 {
    let at = (cell + 0.5) / grid;
    let noise = random(cell, 11.0);
    var d = 0.0;
    switch u32(value(4)) {
        case 0u: { d = min(length((at - 0.5) * vec2f(1.0, grid.y / grid.x)) * 2.0, 1.0); }
        case 1u: { d = at.y; }
        case 2u: { d = 1.0 - at.y; }
        case 3u: { d = at.x; }
        case 4u: { d = 1.0 - at.x; }
        default: { return noise; }
    }
    return clamp(d * 0.85 + noise * 0.15, 0.0, 1.0);
}

// How lit it is: off before the front, a flash as it passes, then steady. The front crosses the
// grid over the first 70 % of the wave; a dot takes 30 % to settle.
fn light(delay: f32) -> f32 {
    let t = (value(2) - delay * 0.7) / 0.3;
    if t <= 0.0 { return 0.0; }
    if t < 0.33 { return t / 0.33; }
    return 1.0 - 0.45 * min((t - 0.33) / 0.67, 1.0);
}

fn paint(at: vec2f) -> vec4f {
    let step = value(0);
    let grid = max(floor(frame.size / step), vec2f(1.0));
    let first = (frame.size - (grid - 1.0) * step) * 0.5;
    let cell = clamp(round((at - first) / step), vec2f(0.0), grid - 1.0);
    let off = abs(at - first - cell * step) - value(1) * 0.5;
    let inside = clamp(0.5 - off * frame.scale, vec2f(0.0), vec2f(1.0));
    if inside.x * inside.y <= 0.0 {
        return vec4f(0.0);
    }
    var lit = light(delay(cell, grid));
    if value(5) >= 0.0 && random(cell, 100.0 + value(5)) < 0.04 {
        lit = 1.0;
    }
    var c = colour(8u);
    if lit > 0.0 {
        let hue = min(floor(random(cell, 13.0) * value(6)), value(6) - 1.0);
        c = colour(12u + 4u * u32(hue));
        // The front glints toward white; the steady glow keeps its colour.
        c = vec4f(mix(c.rgb, vec3f(1.0), max((lit - 0.7) * 1.6, 0.0)), c.a * lit);
    }
    // The grid falls away toward the corners.
    let out = length((at / frame.size - 0.5) * 2.0) / sqrt(2.0);
    let fade = 1.0 - 0.6 * clamp((out - 0.6) / 0.4, 0.0, 1.0);
    return vec4f(c.rgb, c.a * inside.x * inside.y * fade);
}
