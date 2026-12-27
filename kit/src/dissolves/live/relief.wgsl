fn height(p: vec2f, t: f32) -> f32 {
    let n = fbm(p * 1.7 + vec2f(t, -t * 0.5));
    return floor(n * 9.0) / 9.0 + 0.012 * smoothstep(0.8, 1.0, fract(n * 9.0));
}

fn paint(at: vec2f) -> vec4f {
    let p = place(at);
    let t = now() * 0.04;
    let h = height(p, t);
    let lit = h - height(p + vec2f(-0.016, -0.022), t);
    let shade = clamp(0.5 - lit * 3.2, 0.0, 1.0);
    let c = over(along(h * 1.3), 0.2 + h * 0.7);
    return vec4f(c.rgb * (0.84 + 0.32 * shade), 1.0);
}
