fn paint(at: vec2f) -> vec4f {
    let p = place(at);
    let t = now() * 0.03;
    let h = fbm(p * 1.5 + vec2f(t, -t * 0.7)) * 14.0;
    let w = fwidth(h);
    let near = abs(fract(h - 0.5) - 0.5) / max(w, 0.0001);
    let major = select(0.5, 1.0, (i32(floor(h + 0.5)) % 4) == 0);
    let line = 1.0 - smoothstep(0.3, 1.3, near);
    return over(along(h / 10.0), line * major * 0.8);
}
