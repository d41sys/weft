// Values: 0 the way of going, 1 and 2 where it starts (0..1 of the box), 3 the size of a grain
// in px, 4 the seed, 5..7 the colour of what glows.

fn wipe_order(at: vec2f, from_x: f32) -> f32 {
    let x = at.x / frame.size.x;
    return select(1.0 - x, x, from_x < 0.5);
}

// 0 until `order` has its turn, 1 when it is over; every place takes `share` of the whole.
fn turn_of(order: f32, share: f32) -> f32 {
    return clamp((progress() - order * (1.0 - share)) / share, 0.0, 1.0);
}

fn faded(c: vec4f, a: f32) -> vec4f {
    return vec4f(c.rgb, c.a * clamp(a, 0.0, 1.0));
}

fn dust(at: vec2f, start: vec2f, grain: f32, seed: f32) -> vec4f {
    let cell = floor(at / grain);
    let r = hash2(cell + seed);
    let order = wipe_order(at, start.x) * 0.75 + 0.25 * noise(at / 26.0 + seed);
    let k = turn_of(order, 0.45);
    let away = select(-1.0, 1.0, start.x < 0.5);
    let wind = vec2f(away * (24.0 + 60.0 * r.x), -18.0 - 46.0 * r.y + 20.0 * noise(at / 40.0));
    let c = content(at - wind * k * k);
    let gone = step(k * 1.15, r.x + 0.15 * (1.0 - k));
    return faded(c, gone * (1.0 - k * k));
}

fn pixels(at: vec2f, start: vec2f, grain: f32, seed: f32) -> vec4f {
    let size = grain * 4.0;
    let cell = floor(at / size);
    let middle = (cell + 0.5) * size;
    let order = 0.55 * hash1(cell + seed) + 0.45 * distance(middle, start * frame.size)
        / max(length(frame.size), 1.0);
    let k = turn_of(order, 0.3);
    let c = mix(content(at), content(middle), step(0.02, k));
    let q = abs(at - middle) / (size * 0.5);
    return faded(c, step(max(q.x, q.y), 1.0 - k));
}

fn wipe(at: vec2f, start: vec2f) -> vec4f {
    let k = turn_of(wipe_order(at, start.x), 0.35);
    return faded(content(at + vec2f(select(1.0, -1.0, start.x < 0.5) * -10.0 * k, 0.0)), 1.0 - k);
}

fn iris(at: vec2f, start: vec2f) -> vec4f {
    let o = start * frame.size;
    let far = length(max(o, frame.size - o));
    let edge = far * (1.0 - progress());
    return faded(content(at), smoothstep(0.0, 1.5, edge - distance(at, o)));
}

fn burst(at: vec2f, start: vec2f, grain: f32, seed: f32) -> vec4f {
    let o = start * frame.size;
    let r = hash2(floor(at / grain) + seed);
    let d = at - o;
    let k = progress();
    let push = k * (1.2 + 1.6 * r.x);
    let c = content(o + d / (1.0 + push) + (r - 0.5) * 26.0 * k);
    return faded(c, step(k * 1.1, r.y + 0.1) * (1.0 - k * k));
}

fn ripple(at: vec2f, start: vec2f) -> vec4f {
    let o = start * frame.size;
    let d = distance(at, o);
    let far = length(max(o, frame.size - o));
    let front = progress() * (far + 90.0);
    let behind = front - d;
    let wave = sin(behind * 0.16) * exp(-abs(behind - 30.0) / 28.0) * step(0.0, behind);
    let away = (at - o) / max(d, 1.0);
    let c = content(at - away * wave * 9.0);
    let lit = vec4f(c.rgb + 0.18 * wave, c.a);
    return faded(lit, 1.0 - smoothstep(20.0, 80.0, behind));
}

fn melt(at: vec2f, grain: f32, seed: f32) -> vec4f {
    let column = at.x / (grain * 5.0);
    let lag = 0.45 * noise(vec2f(column, seed)) + 0.15 * noise(vec2f(column * 3.0, seed + 7.0));
    let k = max(progress() * 1.6 - lag, 0.0);
    let fall = k * k * frame.size.y;
    let c = content(at - vec2f(0.0, fall * (0.55 + 0.45 * at.y / frame.size.y)));
    return faded(c, 1.0 - smoothstep(0.55, 1.0, progress()));
}

fn blinds(at: vec2f, start: vec2f) -> vec4f {
    let slat = max(frame.size.x / 12.0, 8.0);
    let i = floor(at.x / slat);
    let n = max(ceil(frame.size.x / slat), 1.0);
    let order = select(1.0 - i / n, i / n, start.x < 0.5);
    let k = turn_of(order, 0.5);
    let x = abs(at.x - (i + 0.5) * slat) / (slat * 0.5);
    let open = max(1.0 - k, 0.001);
    let c = content(vec2f((i + 0.5) * slat + (at.x - (i + 0.5) * slat) / open, at.y));
    return faded(vec4f(c.rgb * (1.0 - 0.35 * k), c.a), step(x, 1.0 - k));
}

struct Shard {
    middle: vec2f,
    id: vec2f,
    edge: f32,
}

fn shard_at(at: vec2f, size: f32, seed: f32) -> Shard {
    let g = floor(at / size);
    var best = Shard(vec2f(0.0), vec2f(0.0), 1.0e9);
    var second = 1.0e9;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let id = g + vec2f(f32(x), f32(y));
            let m = (id + 0.15 + 0.7 * hash2(id + seed)) * size;
            let d = distance(at, m);
            if d < best.edge {
                second = best.edge;
                best = Shard(m, id, d);
            } else {
                second = min(second, d);
            }
        }
    }
    best.edge = second - best.edge;
    return best;
}

fn shards(at: vec2f, start: vec2f, grain: f32, seed: f32) -> vec4f {
    let s = shard_at(at, grain * 14.0, seed);
    let order = distance(s.middle, start * frame.size) / max(length(frame.size), 1.0);
    let k = turn_of(clamp(order, 0.0, 1.0), 0.55);
    let r = hash2(s.id + seed);
    let size = max(1.0 - k * k, 0.001);
    let source = s.middle + turned(at - s.middle, (r.x - 0.5) * 1.6 * k) / size;
    let c = content(source - vec2f((r.y - 0.5) * 30.0 * k, 0.0));
    let cut = smoothstep(0.0, 1.0, s.edge - 60.0 * k * k * grain / 3.0 - select(0.0, 0.8, k > 0.0));
    return faded(c, cut * (1.0 - k * k * k));
}

fn ember(at: vec2f, start: vec2f, seed: f32, glow: vec3f) -> vec4f {
    let order = 0.55 * wipe_order(at, start.x) + 0.6 * fbm(at / 34.0 + seed) - 0.05;
    let left = order - progress() * 1.2;
    let c = content(at);
    let burn = 1.0 - smoothstep(0.0, 0.08, left);
    let hot = 1.0 - smoothstep(0.0, 0.035, left);
    let lit = mix(mix(c.rgb, c.rgb * 0.25, burn), mix(glow, vec3f(1.0), 0.35 * hot), hot * step(0.001, progress()));
    return vec4f(lit, c.a * smoothstep(-0.01, 0.0, left));
}

fn glitch(at: vec2f, seed: f32) -> vec4f {
    let k = progress();
    let step_ = floor(k * 14.0);
    let band = floor(at.y / (6.0 + 14.0 * hash1(vec2f(step_, seed))));
    let r = hash2(vec2f(band, step_ + seed));
    let push = (r.x - 0.5) * 90.0 * k * step(0.35, r.y);
    let split = 5.0 * k;
    let a = content(at + vec2f(push - split, 0.0));
    let b = content(at + vec2f(push, 0.0));
    let c = content(at + vec2f(push + split, 0.0));
    let out = vec4f(a.r, b.g, c.b, max(b.a, max(a.a, c.a) * 0.7));
    return faded(out, step(k * k, hash1(vec2f(band + 40.0, step_)) + 0.02));
}

fn swirl(at: vec2f, start: vec2f) -> vec4f {
    let o = start * frame.size;
    let k = progress();
    let d = (at - o) / max(1.0 - k, 0.001);
    let r = length(d) / max(length(frame.size) * 0.5, 1.0);
    let c = content(o + turned(d, 5.0 * k * k * max(1.0 - r, 0.0)));
    return faded(c, 1.0 - smoothstep(0.6, 1.0, k));
}

fn screen_off(at: vec2f, glow: vec3f) -> vec4f {
    let k = progress();
    let middle = frame.size * 0.5;
    let tall = max(1.0 - smoothstep(0.0, 0.55, k), 0.006);
    let wide = max(1.0 - smoothstep(0.5, 1.0, k), 0.001);
    let source = middle + (at - middle) / vec2f(wide, tall);
    let c = content(source);
    let q = abs(at - middle) / (middle * vec2f(wide, tall));
    let inside = step(max(q.x, q.y), 1.0);
    let hot = smoothstep(0.2, 0.55, k);
    return vec4f(mix(c.rgb, mix(glow, vec3f(1.0), 0.6), hot), mix(c.a, 1.0, hot) * inside);
}

fn halftone(at: vec2f, start: vec2f, grain: f32) -> vec4f {
    let size = grain * 3.0;
    let q = turned(at, 0.4);
    let cell = (floor(q / size) + 0.5) * size;
    let order = wipe_order(at, start.x);
    let k = turn_of(order, 0.55);
    let radius = size * 0.75 * (1.0 - k);
    return faded(content(at), select(1.0, (1.0 - smoothstep(-0.7, 0.7, distance(q, cell) - radius)), k > 0.0));
}

fn ink(at: vec2f, start: vec2f, seed: f32) -> vec4f {
    let d = distance(at, start * frame.size) / max(length(frame.size), 1.0);
    let order = 0.7 * d + 0.45 * fbm(at / 48.0 + seed);
    let left = order - progress() * 1.2;
    let c = content(at);
    return vec4f(c.rgb * (0.55 + 0.45 * smoothstep(0.0, 0.1, left)), c.a * smoothstep(-0.012, 0.012, left));
}

fn weave(at: vec2f, grain: f32) -> vec4f {
    let size = grain * 5.0;
    let row_ = floor(at.y / size);
    let side = select(-1.0, 1.0, (i32(row_) & 1) == 0);
    let k = progress();
    let c = content(at + vec2f(side * k * k * frame.size.x * 1.1, 0.0));
    return faded(c, 1.0 - 0.6 * k);
}

fn paint(at: vec2f) -> vec4f {
    if progress() <= 0.0 {
        return content(at);
    }
    let start = vec2f(value(1u), value(2u));
    let grain = max(value(3u), 1.0);
    let seed = value(4u);
    let glow = vec3f(value(5u), value(6u), value(7u));
    switch i32(value(0u)) {
        case 0: { return dust(at, start, grain, seed); }
        case 1: { return pixels(at, start, grain, seed); }
        case 2: { return wipe(at, start); }
        case 3: { return iris(at, start); }
        case 4: { return burst(at, start, grain, seed); }
        case 5: { return ripple(at, start); }
        case 6: { return melt(at, grain, seed); }
        case 7: { return blinds(at, start); }
        case 8: { return shards(at, start, grain, seed); }
        case 9: { return ember(at, start, seed, glow); }
        case 10: { return glitch(at, seed); }
        case 11: { return swirl(at, start); }
        case 12: { return screen_off(at, glow); }
        case 13: { return halftone(at, start, grain); }
        case 14: { return ink(at, start, seed); }
        default: { return weave(at, grain); }
    }
}
