fn paint(at: vec2f) -> vec4f {
    let p = vec2f(place(at).x, 1.0 - at.y / frame.size.y);
    let t = now() * 0.7;
    let q = vec2f(p.x * 3.2, p.y * 1.7 - t);
    let n = fbm(q + vec2f(fbm(q * 1.4 + t * 0.3) * 0.9, 0.0));
    let k = smoothstep(0.0, 0.55, n * 1.15 - p.y * 0.95);
    return over(along(clamp(1.1 - k, 0.0, 1.0)) + 0.25 * k * k * value(15u), k);
}
