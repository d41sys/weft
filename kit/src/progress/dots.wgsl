// The spinners made of dots: five on a five by five board and two of points on a ball.
// 0 which, 1..5 the colour.

const TURN = 6.28318530718;

fn luck(cell: vec2f) -> f32 {
    let c = vec2u(cell);
    var h = (c.x * 1597334677u) ^ (c.y * 3812015801u);
    h = (h ^ (h >> 15u)) * 2246822519u;
    return f32((h ^ (h >> 13u)) & 0xffffu) / 65535.0;
}

// How far round the edge of the board a cell is, 0 to 16 from the top left; below 0 inside it.
fn round_edge(c: vec2f) -> f32 {
    if c.y < 0.5 { return c.x; }
    if c.x > 3.5 { return 4.0 + c.y; }
    if c.y > 3.5 { return 12.0 - c.x; }
    if c.x < 0.5 { return 16.0 - c.y; }
    return -1.0;
}

fn arrow(c: vec2f) -> f32 {
    let off = abs(c.x - 2.0);
    return step(0.0, c.y) * step(c.y, 4.0) * max(step(off, 0.0), step(abs(off - c.y), 0.0) * step(c.y, 2.0));
}

fn lit(which: i32, c: vec2f) -> f32 {
    let t = frame.time;
    switch which {
        case 0: {
            let n = luck(c);
            let v = 0.5 + 0.5 * sin(t * (2.4 + 2.6 * n) + n * 40.0);
            return v * v;
        }
        case 1: {
            let to = 2.0 - 3.0 * cos(t * 3.0 + 0.9);
            return max(1.0 - abs(c.x - to) / 1.7, 0.0);
        }
        case 2: {
            let k = round_edge(c);
            if k < 0.0 {
                return 0.0;
            }
            // Two heads, one after the other round the edge, each with a tail.
            let lag = fract((t * 9.0 - k) / 8.0);
            return pow(1.0 - lag, 1.8);
        }
        case 3: {
            // The arrow goes up a row at a time and comes in again from below.
            let up = floor(t * 9.0);
            let row = c.y + up;
            return arrow(vec2f(c.x, row - floor(row / 7.0) * 7.0));
        }
        default: {
            let off = abs(c - 2.0);
            let v = 0.5 + 0.5 * cos((off.x + off.y) * 1.5 - t * 5.0);
            return v * v;
        }
    }
}

fn paint(at: vec2f) -> vec4f {
    let side = min(frame.size.x, frame.size.y);
    let soft = 0.5 / frame.scale;
    let which = i32(value(0u));
    var ink = 0.0;
    if which < 5 {
        let gap = side / 5.0;
        let cell = clamp(floor(at / gap), vec2f(0.0), vec2f(4.0));
        let half = gap * 0.38;
        let corner = half * 0.45;
        let q = abs(at - (cell + 0.5) * gap) - (half - corner);
        let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - corner;
        ink = (1.0 - smoothstep(-soft, soft, d)) * (0.14 + 0.86 * lit(which, cell));
    } else {
        const COUNT = 44;
        let t = frame.time;
        let point = max(side / 13.0, 1.4) * 0.5;
        let radius = side * 0.5 - point;
        for (var i = 0; i < COUNT; i++) {
            var down = (f32(i) + 0.5) / f32(COUNT);
            var angle = f32(i) * 2.399963 + t * 1.1;
            var reach = 1.0;
            if which == 5 {
                reach = 0.8 + 0.2 * sin(down * TURN * 1.5 - t * 3.4);
            } else {
                // The points run from one pole to the other, quicker round near them.
                down = fract(down + t * 0.16);
                angle += 3.0 * (down - 0.5) * abs(down - 0.5) * 4.0;
            }
            let y = 1.0 - 2.0 * down;
            let wide = sqrt(1.0 - y * y);
            let z = wide * cos(angle);
            let tip = vec2f(wide * sin(angle), 0.94 * y + 0.34 * z) * reach * radius;
            let near = 0.5 + 0.5 * z;
            let r = point * (0.45 + 0.55 * near);
            let dot_ink = 1.0 - smoothstep(r - soft, r + soft, distance(at - frame.size * 0.5, tip));
            ink = max(ink, dot_ink * (0.15 + 0.85 * near * near));
        }
    }
    return vec4f(value(1u), value(2u), value(3u), value(4u) * ink);
}
