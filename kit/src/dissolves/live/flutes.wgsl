fn paint(at: vec2f) -> vec4f {
    let wide = 26.0 * max(value(7u), 0.1);
    let x = fract(at.x / wide) - 0.5;
    let source = vec2f((floor(at.x / wide) + 0.5 + x * 3.2) * wide, at.y);
    let p = place(source);
    let t = now() * 0.14;
    let n = fbm(p * 1.1 + vec2f(t, t * 0.6));
    let m = fbm(p * 1.3 - vec2f(t * 0.8, 3.0));
    let light = 0.16 * (0.5 - abs(x + 0.18)) * 2.0;
    return over(along(m * 1.3) + light, smoothstep(0.2, 0.7, n) * 0.85 + light);
}
