// A character made of grains: many along its outline, few inside it.
// 0 the shape, 1 what it is doing (0 idle, 1 listening, 2 thinking, 3 speaking, 4 error), 2 the
// level, 3..7 the colour, 7 how open its eyes are (below 0
// they are drawn over it, and turn), 8 and 9 where they look.

fn scatter(cell: vec2f) -> vec4f {
    let c = vec2u(vec2i(cell));
    var h = (c.x * 1597334677u) ^ (c.y * 3812015801u);
    h = (h ^ (h >> 15u)) * 2246822519u;
    h = (h ^ (h >> 13u)) * 3266489917u;
    h = h ^ (h >> 16u);
    return vec4f(vec4u(h, h >> 8u, h >> 16u, h >> 24u) & vec4u(255u)) / 255.0;
}

fn merged(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

fn oval(p: vec2f, half: vec2f) -> f32 {
    return (length(p / half) - 1.0) * min(half.x, half.y);
}

fn turned(p: vec2f, by: f32) -> vec2f {
    let s = sin(by);
    let c = cos(by);
    return vec2f(p.x * c + p.y * s, p.y * c - p.x * s);
}

fn triangle(p: vec2f, a: vec2f, b: vec2f, c: vec2f) -> f32 {
    let e0 = b - a;
    let e1 = c - b;
    let e2 = a - c;
    let v0 = p - a;
    let v1 = p - b;
    let v2 = p - c;
    let q0 = v0 - e0 * clamp(dot(v0, e0) / dot(e0, e0), 0.0, 1.0);
    let q1 = v1 - e1 * clamp(dot(v1, e1) / dot(e1, e1), 0.0, 1.0);
    let q2 = v2 - e2 * clamp(dot(v2, e2) / dot(e2, e2), 0.0, 1.0);
    let s = sign(e0.x * e2.y - e0.y * e2.x);
    let d = min(
        min(
            vec2f(dot(q0, q0), s * (v0.x * e0.y - v0.y * e0.x)),
            vec2f(dot(q1, q1), s * (v1.x * e1.y - v1.y * e1.x)),
        ),
        vec2f(dot(q2, q2), s * (v2.x * e2.y - v2.y * e2.x)),
    );
    return -sqrt(d.x) * sign(d.y);
}

// How far `p` is from the outline, below 0 inside it. The box is 1 across, its middle at 0.
fn outline(at: vec2f) -> f32 {
    let p = vec2f(abs(at.x), at.y);
    switch i32(value(0u)) {
        case 0: {
            // A cat.
            let ear = triangle(p, vec2f(0.33, 0.0), vec2f(0.30, -0.37), vec2f(0.08, -0.18)) - 0.02;
            return merged(oval(p - vec2f(0.0, 0.08), vec2f(0.38, 0.31)), ear, 0.06);
        }
        case 1: {
            // A ghost: round above, three waves below.
            let head = length(vec2f(p.x, min(p.y + 0.08, 0.0))) - 0.31;
            return max(head, p.y - 0.34 - 0.035 * cos(at.x * 30.4 + frame.time * 1.6));
        }
        case 2: {
            // A sprout: a bulb with two leaves.
            let bulb = oval(p - vec2f(0.0, 0.14), vec2f(0.31, 0.28));
            let leaf = oval(turned(p - vec2f(0.15, -0.32), -0.45), vec2f(0.15, 0.07));
            let stem = max(p.x - 0.018, max(p.y - 0.0, -0.27 - p.y));
            return min(bulb, min(leaf, stem));
        }
        default: {
            // A drop.
            let q = vec2f(p.x, 0.13 - p.y);
            let b = (0.30 - 0.02) / 0.52;
            let a = sqrt(1.0 - b * b);
            let k = dot(q, vec2f(-b, a));
            if k < 0.0 {
                return length(q) - 0.30;
            }
            if k > a * 0.52 {
                return length(q - vec2f(0.0, 0.52)) - 0.02;
            }
            return dot(q, vec2f(a, b)) - 0.30;
        }
    }
}

// Where the middle of an eye is, from the middle of the box.
fn eye() -> vec2f {
    switch i32(value(0u)) {
        case 0: { return vec2f(0.135, 0.07); }
        case 1: { return vec2f(0.11, -0.05); }
        case 2: { return vec2f(0.11, 0.12); }
        default: { return vec2f(0.105, 0.12); }
    }
}

// How much ink one sheet of grains has at `at`: a grain to a cell, somewhere in it and all of it
// inside.
fn grains(at: vec2f, side: f32, sheet: f32, doing: i32, level: f32, soft: f32) -> f32 {
    let time = frame.time;
    let look = vec2f(value(8u), value(9u));
    let cell = clamp(side / 84.0, 1.4, 3.0);
    let lean = 0.35 + 0.8 * sheet;
    let q = turned(at, lean);
    let id = floor(q / cell);
    let luck = scatter(id + sheet * 512.0);
    let radius = cell * (0.26 + 0.14 * luck.z);
    let grain = turned((id + 0.5) * cell + (luck.xy - 0.5) * (cell - 2.0 * radius), -lean);
    var g = (grain / side - 0.5) / (1.0 + 0.012 * sin(time * 1.9));
    if doing == 3 {
        g.x += 0.014 * (0.3 + level) * sin(g.y * 34.0 - time * 9.0);
    }
    let away = outline(g);
    var many = 0.0;
    if away < 0.0 {
        let rim = exp(away / 0.032);
        many = 0.09 + 0.16 * exp(away / 0.12) + 0.8 * rim;
        if doing == 2 {
            // A light that runs round the outline.
            let lag = fract((atan2(g.x, -g.y) - time * 2.6) / 6.28318530718);
            many = 0.09 + (rim + 0.25 * exp(away / 0.12)) * (0.22 + 1.15 * lag * lag);
        }
        many *= mix(1.0, 0.35, smoothstep(0.16, 0.42, g.y));
        let clear = oval(vec2f(abs(g.x - look.x), g.y - look.y) - eye(),
            select(vec2f(0.05, 0.065), vec2f(0.07, 0.08), value(7u) < 0.0));
        many *= smoothstep(0.0, 0.03, clear);
    } else if doing == 1 {
        // Rings that come in from what it hears.
        let ring = away - 0.13 * (1.0 - fract(time * 0.8));
        many = (0.25 + 0.6 * level) * exp(-ring * ring / 0.0002) * (1.0 - smoothstep(0.07, 0.13, away));
    }
    let chance = 0.04 + 0.92 * clamp(luck.w + 0.1 * sin(time * 2.2 + luck.z * 40.0), 0.0, 1.0);
    let shown = smoothstep(chance - 0.06, chance + 0.06, many);
    let ink = 1.0 - smoothstep(radius - soft, radius + soft, distance(at, grain));
    return ink * shown * (0.5 + 0.5 * clamp(many, 0.0, 1.0));
}

fn paint(at: vec2f) -> vec4f {
    let side = min(frame.size.x, frame.size.y);
    let color = vec3f(value(3u), value(4u), value(5u));
    let doing = i32(value(1u));
    let level = value(2u);
    let time = frame.time;
    let soft = 0.5 / frame.scale;

    // The face: two eyes, and a mouth as it speaks.
    let look = vec2f(value(8u), value(9u));
    let p = at / side - 0.5;
    let blink = 1.0 - smoothstep(0.03, 0.0, abs(fract(time / 4.6 + 0.4) - 0.5));
    var half = vec2f(0.032, max(0.046 * value(7u) * blink, 0.008));
    var q = vec2f(abs(p.x - look.x), p.y - look.y) - eye();
    if doing == 4 {
        half = vec2f(0.05, 0.012);
        q = turned(q, 0.5);
    }
    var face = oval(q, half);
    if doing == 3 {
        let open = 0.012 + 0.04 * (0.35 + 0.65 * level) * (0.5 + 0.5 * sin(time * 13.0) * sin(time * 5.0));
        face = min(face, oval(p - vec2f(0.0, eye().y + 0.12), vec2f(0.042, open)));
    }
    if value(7u) >= 0.0 && face * side < soft {
        return vec4f(color, value(6u) * (1.0 - smoothstep(-soft, soft, face * side)));
    }

    // Two sheets of grains, turned against each other so that no rows show.
    let first = grains(at, side, 0.0, doing, level, soft);
    let second = grains(at, side, 1.0, doing, level, soft);
    return vec4f(color, value(6u) * max(first, second));
}
