fn paint(at: vec2f) -> vec4f {
    let p = place(at);
    let t = now();
    var h = 0.0;
    for (var i = 0; i < 6; i++) {
        let life = 5.0;
        let age = t / life + f32(i) / 6.0;
        let turn = floor(age);
        let o = (hash2(vec2f(f32(i) * 3.7, turn)) - 0.5) * vec2f(frame.size.x / max(frame.size.y, 1.0) * 1.1, 1.1);
        let a = fract(age);
        let d = distance(p, o) - a * 0.95;
        h += sin(d * 60.0) * exp(-abs(d) * 16.0) * (1.0 - a) * smoothstep(0.0, 0.05, a);
    }
    let calm = 0.35 * fbm(p * 2.2 + t * 0.06);
    return over(along(0.4 + 0.5 * h + calm), 0.18 + calm * 0.5 + 0.5 * max(h, 0.0));
}
