fn paint(at: vec2f) -> vec4f {
    let p = place(at);
    let t = now() * 0.2;
    var pull = vec2f(0.0);
    for (var i = 0; i < 4; i++) {
        let n = f32(i);
        let o = vec2f(cos(t * (0.5 + n * 0.17) + n * 1.9), 0.62 * sin(t * (0.7 - n * 0.11) + n * 2.6)) * 0.62;
        let d = p - o;
        pull += select(-1.0, 1.0, (i & 1) == 0) * d / (dot(d, d) + 0.02);
    }
    let size = 0.06;
    let mid = (floor(p / size) + 0.5) * size;
    let way = pull / max(length(pull), 0.001);
    let q = p - mid;
    let across = abs(dot(q, vec2f(-way.y, way.x)));
    let down = abs(dot(q, way));
    let px = 1.0 / 360.0;
    let line = (1.0 - smoothstep(px * 0.7, px * 1.9, across)) * (1.0 - smoothstep(size * 0.34, size * 0.38, down));
    let strong = clamp(length(pull) * 0.12, 0.12, 1.0);
    return over(along(strong), line * strong);
}
