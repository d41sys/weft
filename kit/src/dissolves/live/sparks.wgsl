fn paint(at: vec2f) -> vec4f {
    let p = place(at) - vec2f(0.0, 0.34);
    let t = now();
    var k = 0.0;
    for (var i = 0; i < 40; i++) {
        let life = 1.1 + 0.9 * hash1(vec2f(f32(i), 2.0));
        let age = t / life + hash1(vec2f(f32(i), 5.0));
        let r = hash2(vec2f(f32(i), floor(age)));
        let a = fract(age);
        let way = vec2f((r.x - 0.5) * 1.5, -0.65 - 0.65 * r.y);
        let o = way * a + vec2f(0.0, 0.85 * a * a);
        let v = normalize(way + vec2f(0.0, 1.7 * a));
        let q = p - o;
        let s = dot(q, v);
        let d = length(q - v * clamp(s, -0.045 * (1.0 - a), 0.0));
        k += (1.0 - a) * 0.0032 / max(d, 0.0016);
    }
    let glow = 0.3 * exp(-length(p) * 6.0);
    return over(along(clamp(1.0 - k, 0.0, 1.0)), k * 0.6 + glow);
}
