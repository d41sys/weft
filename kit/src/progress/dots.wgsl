// The spinners and the bar with no end that are drawn whole on the GPU's own clock.
// Values: 0 which, 1..4 the colour, 5 whether it moves (1) or is held still (0), 6..8 what only
// that one reads.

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

// How much of a box `half` from its middle to its sides covers `p`, seen from its middle.
fn boxed(p: vec2f, half: vec2f, corner: f32) -> f32 {
    let q = abs(p) - (half - corner);
    let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - corner;
    let soft = 0.5 / frame.scale;
    return 1.0 - smoothstep(-soft, soft, d);
}

// Lights that run round `count` places in `secs`: how lit place `i` is, 1 as the head gets to it
// and then fading over the whole round. The head comes up over the last place before it.
fn chased(i: f32, count: f32, secs: f32) -> f32 {
    let age = fract(frame.time / secs - i / count) * count;
    return max(1.0 - age / count, smoothstep(count - 1.0, count, age));
}

// A wave from 0 to 1 and back every `secs`, `lag` of a round behind; held half way.
fn swell(secs: f32, lag: f32) -> f32 {
    return select(0.5, 0.5 - 0.5 * cos((frame.time / secs - lag) * TURN), value(5u) > 0.5);
}

fn ring(p: vec2f, side: f32) -> f32 {
    let dot = max(side / 5.0, 2.0);
    let r = (side - dot) * 0.5;
    var ink = 0.0;
    for (var i = 0; i < 8; i++) {
        let a = f32(i) * TURN / 8.0;
        let on = boxed(p - vec2f(sin(a), -cos(a)) * r, vec2f(dot * 0.5), dot * 0.5);
        ink = max(ink, on * (0.2 + 0.8 * chased(f32(i), 8.0, 0.8)));
    }
    return ink;
}

fn segments(p: vec2f, side: f32) -> f32 {
    let half = vec2f(max(side / 12.0, 1.5), side * 0.26) * 0.5;
    var ink = 0.0;
    for (var i = 0; i < 12; i++) {
        let a = f32(i) * TURN / 12.0;
        let c = cos(a);
        let s = sin(a);
        // The place seen from a tick that stands upright.
        let q = vec2f(c * p.x + s * p.y, c * p.y - s * p.x) + vec2f(0.0, side * 0.5 - half.y);
        let lit = select(0.55, 0.16 + 0.84 * chased(f32(i), 12.0, 1.2), value(5u) > 0.5);
        ink = max(ink, boxed(q, half, half.x) * lit);
    }
    return ink;
}

fn three_dots(at: vec2f) -> f32 {
    let d = frame.size.y;
    let pitch = d + max(d * 0.7, 3.0);
    let i = clamp(floor(at.x / pitch), 0.0, 2.0);
    let v = swell(1.08, i / 3.0);
    let lit = select(0.6, 0.28 + 0.72 * v * v, value(5u) > 0.5);
    return boxed(at - vec2f(i * pitch + d * 0.5, d * 0.5), vec2f(d * 0.5), d * 0.5) * lit;
}

fn bars(at: vec2f, side: f32) -> f32 {
    let wide = max(side / 8.0, 2.0);
    let pitch = (side - wide) / 4.0;
    let i = clamp(round((at.x - wide * 0.5) / pitch), 0.0, 4.0);
    let v = swell(1.2, i / 6.0);
    let half = vec2f(wide, side * 0.9 * (0.35 + 0.65 * v)) * 0.5;
    return boxed(at - vec2f(i * pitch + wide * 0.5, side * 0.5), half, wide * 0.5) * (0.45 + 0.55 * v);
}

fn grid(at: vec2f, side: f32) -> f32 {
    let size = side / 3.6;
    let pitch = (side - size) * 0.5;
    let cell = clamp(round((at - size * 0.5) / pitch), vec2f(0.0), vec2f(2.0));
    let v = swell(1.4, (cell.x + cell.y) / 7.0);
    let half = size * 0.5 * (0.55 + 0.45 * v);
    let corner = min(min(size / 3.0, value(6u)), half);
    return boxed(at - size * 0.5 - cell * pitch, vec2f(half), corner) * (0.25 + 0.75 * v);
}

// The part of a bar with no end that runs from one side to the other and back.
fn run(at: vec2f) -> vec4f {
    let long = frame.size.x * 0.35;
    let left = (frame.size.x - long) * swell(3.6, 0.0);
    let p = at - vec2f(left, 0.0);
    let half = vec2f(long, frame.size.y) * 0.5;
    let ink = boxed(p - half, half, min(half.x, half.y));
    // From the colour to where the theme's gradient ends.
    let along = clamp((p.x + p.y) / (long + frame.size.y), 0.0, 1.0);
    let near = vec3f(value(1u), value(2u), value(3u));
    return vec4f(mix(near, vec3f(value(6u), value(7u), value(8u)), along), value(4u) * ink);
}

fn paint(at: vec2f) -> vec4f {
    let side = min(frame.size.x, frame.size.y);
    let soft = 0.5 / frame.scale;
    let which = i32(value(0u));
    let mid = at - frame.size * 0.5;
    var ink = 0.0;
    if which == 12 {
        return run(at);
    } else if which == 7 {
        ink = ring(mid, side);
    } else if which == 8 {
        ink = segments(mid, side);
    } else if which == 9 {
        ink = three_dots(at);
    } else if which == 10 {
        ink = bars(at, side);
    } else if which == 11 {
        ink = grid(at, side);
    } else if which < 5 {
        let gap = side / 5.0;
        let cell = clamp(floor(at / gap), vec2f(0.0), vec2f(4.0));
        let half = gap * 0.38;
        ink = boxed(at - (cell + 0.5) * gap, vec2f(half), half * 0.45) * (0.14 + 0.86 * lit(which, cell));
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
