fn paint(at: vec2f) -> vec4f {
    let p = place(at) - vec2f(-0.55, -0.85);
    let t = now() * 0.18;
    let angle = atan2(p.x, p.y);
    let far = length(p);
    let a = noise(vec2f(angle * 9.0, t)) * noise(vec2f(angle * 21.0 + 4.0, -t * 1.3));
    let k = smoothstep(0.08, 0.62, a) * exp(-far * 0.75) * 1.3;
    return over(along(0.5 + 0.5 * sin(angle * 3.0)), k + 0.25 * exp(-far * 2.4));
}
