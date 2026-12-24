// Values as in the other live backgrounds, and 16 which one it is. A field gives each cell of a grid
// how bright it is, and the cell shows the letter of that weight.

// Letters 5 wide and 7 high, from light to heavy, two numbers each: the rows from the top, five
// bits a row, four rows in the first and three in the second.
const LETTERS: array<vec2u, 10> = array<vec2u, 10>(
    vec2u(0u, 0u),
    vec2u(0u, 4u),
    vec2u(128u, 4096u),
    vec2u(14u, 0u),
    vec2u(448u, 14336u),
    vec2u(4255u, 4224u),
    vec2u(17732u, 10784u),
    vec2u(153055u, 15012u),
    vec2u(845892u, 8563u),
    vec2u(476917u, 24079u),
);

fn letter(which: i32, f: vec2f) -> f32 {
    let x = i32(floor(f.x * 7.0)) - 1;
    let y = i32(floor(f.y * 9.0)) - 1;
    if x < 0 || x > 4 || y < 0 || y > 6 {
        return 0.0;
    }
    let bits = LETTERS[clamp(which, 0, 9)];
    let row_ = select((bits.y >> u32((6 - y) * 5)) & 31u, (bits.x >> u32((3 - y) * 5)) & 31u, y < 4);
    return f32((row_ >> u32(4 - x)) & 1u);
}

fn weight(p: vec2f, cell: vec2f, t: f32) -> f32 {
    let r = length(p);
    let a = atan2(p.y, p.x);
    switch i32(value(16u)) {
        case 0: {
            let speed = 5.0 + 9.0 * hash1(vec2f(cell.x, 1.0));
            let fall = fract((cell.y - t * speed) / 42.0 + hash1(vec2f(cell.x, 7.0)));
            return pow(fall, 5.0) * 1.1;
        }
        case 1: {
            let y = p.y + 0.09 * sin(p.x * 4.0 + t) + 0.05 * sin(p.x * 9.0 - t * 1.4);
            return smoothstep(-0.12, 0.5, y) * (0.65 + 0.35 * noise(vec2f(p.x * 6.0 - t, p.y * 12.0)));
        }
        case 2: { return (0.5 + 0.5 * sin(3.0 * a + 9.0 * log(r + 0.05) - t * 1.6)) * (1.0 - smoothstep(0.1, 0.75, r)) * smoothstep(0.02, 0.16, r); }
        case 3: { return (0.5 + 0.5 * sin(r * 34.0 - t * 3.0)) * exp(-r * 2.4); }
        case 4: {
            let y = fract(t * 0.16) * 1.4 - 0.7;
            let d = p.y - y;
            return exp(-max(-d, 0.0) * 6.0) * step(d, 0.0) * 0.8 + 0.14 * noise(p * 20.0) + 0.6 * exp(-abs(d) * 70.0);
        }
        case 5: {
            let n = fbm(p * 2.6 + vec2f(t * 0.25, 0.0));
            let hit = step(0.93, noise(vec2f(floor(t * 5.0), 3.0)));
            return smoothstep(0.3, 0.75, n) + hit * 0.45 * smoothstep(0.42, 0.6, n);
        }
        case 6: { return (1.0 - smoothstep(0.1, 0.72, distance(p, vec2f(0.0, 0.5 - 0.06 * sin(t * 0.4))))) + 0.2 * fbm(p * 4.0 - vec2f(0.0, t * 0.2)); }
        case 7: {
            let moon = distance(p, vec2f(0.24 * sin(t * 0.25), 0.02));
            let ring = exp(-abs(r - 0.3) * 16.0) * (0.75 + 0.4 * noise(vec2f(a * 5.0, t * 0.4)));
            return ring * smoothstep(0.24, 0.32, moon);
        }
        case 8: { return smoothstep(0.35, 0.95, fbm(vec2f(p.x * 5.0, p.y * 3.0 + t * 0.7)) + 0.9 * p.y + 0.12); }
        default: {
            var k = 0.0;
            for (var i = 0; i < 12; i++) {
                let ago = t - f32(i) * 0.13;
                let q = vec2f(0.7 * sin(ago * 0.5), 0.26 * sin(ago * 0.83));
                k = max(k, (1.0 - f32(i) / 12.0) * exp(-distance(p, q) * (7.0 + f32(i) * 0.5)));
            }
            return k * 1.25;
        }
    }
}

fn paint(at: vec2f) -> vec4f {
    let size = vec2f(9.0, 13.0) * max(value(7u), 0.3);
    let cell = floor(at / size);
    let mid = (cell + 0.5) * size;
    let k = clamp(weight((mid - frame.size * 0.5) / max(frame.size.y, 1.0), cell, now()), 0.0, 1.0);
    let on = letter(i32(floor(k * 9.99)), at / size - cell);
    return over(along(k), on * (0.25 + 0.75 * k));
}
