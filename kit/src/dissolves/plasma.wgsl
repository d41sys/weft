// A bar of flowing colour. Values: 0..2 what most of it is, 3 the px of glow round the bar,
// 4..6 what flows through it, 7 the share of it that is lit, 8..10 the glow, 11 the seed, 12 how
// many sparks, 13 the corner radius.

fn plasma(at: vec2f, high: f32) -> vec3f {
    let t = frame.time + value(11u) * 13.0;
    // Long and flat: the streaks lie along the bar.
    let p = vec2f(at.x / (high * 2.6) - t * 0.35, at.y / high * 1.7);
    let bend = vec2f(fbm(p + vec2f(t * 0.22, 3.1)), fbm(p * 1.3 - vec2f(t * 0.3, 7.7)));
    let k = fbm(vec2f(p.x + bend.x * 1.4, p.y + bend.y * 2.2 + t * 0.12));
    let body = vec3f(value(0u), value(1u), value(2u));
    let vein = vec3f(value(4u), value(5u), value(6u));
    let lit = mix(body, vein, smoothstep(0.42, 0.74, k));
    // The crests are brighter still.
    return mix(lit, vec3f(1.0), smoothstep(0.42, 0.2, k) * 0.45);
}

fn sparks(at: vec2f, high: f32) -> f32 {
    let t = frame.time + value(11u) * 13.0;
    var sum = 0.0;
    for (var i = 0; i < 2; i++) {
        let step = 7.0 + f32(i) * 4.0;
        let moved = vec2f(at.x - t * (9.0 + f32(i) * 7.0), at.y);
        let cell = floor(moved / step);
        let seed = hash2(cell + vec2f(f32(i) * 31.0, 5.0));
        if (hash1(cell * 1.7 + 11.0) < value(12u) * 0.16) {
            let place = (cell + 0.25 + 0.5 * seed) * step;
            let on = pow(0.5 + 0.5 * sin(t * (2.0 + 3.0 * seed.x) + seed.y * 40.0), 3.0);
            sum += on * (1.0 - smoothstep(0.5, 1.3, distance(moved, place)));
        }
    }
    return min(sum, 1.0);
}

fn paint(at: vec2f) -> vec4f {
    let room = value(3u);
    let size = frame.size - vec2f(room * 2.0);
    let here = at - vec2f(room);
    let half = size * 0.5;
    let r = min(value(13u), min(half.x, half.y));
    let share = clamp(value(7u), 0.0, 1.0);
    // The glow is of the lit part alone.
    let lit = vec2f(max(size.x * share, r * 2.0), size.y);
    let q = abs(here - half) - half + vec2f(r);
    let outside = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
    let ql = abs(here - lit * 0.5) - lit * 0.5 + vec2f(r);
    let past = length(max(ql, vec2f(0.0))) + min(max(ql.x, ql.y), 0.0) - r;
    let halo_ink = vec3f(value(8u), value(9u), value(10u));
    let breath = 0.85 + 0.15 * noise(vec2f(at.x / 60.0 - frame.time * 0.8, frame.time * 0.5));
    let reach = max(room, 0.01);
    let fall = clamp(1.0 - max(past, 0.0) / reach, 0.0, 1.0);
    let on = select(0.0, 1.0, share > 0.0);
    let halo = fall * fall * 0.75 * breath * on;

    let inside = 1.0 - smoothstep(-0.5, 0.5, outside);
    let burning = inside * (1.0 - smoothstep(-0.5, 0.5, past)) * on;
    let ink = mix(plasma(here, size.y), vec3f(1.0), sparks(here, size.y));
    // The rest of the bar is its trough.
    let trough = inside * 0.16;
    let under = max(halo * (1.0 - inside * 0.5), trough);
    return vec4f(mix(halo_ink, ink, burning), max(under, burning));
}
