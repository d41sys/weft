fn paint(at: vec2f) -> vec4f {
    let p = place(at) * mat2x2f(1.0, 0.35, -0.35, 1.7);
    let t = now() * 0.05;
    let r = length(p);
    let a = atan2(p.y, p.x);
    let arm = 0.5 + 0.5 * cos(2.0 * (a + 3.4 * log(r + 0.06) - t * 2.0));
    let cloud = fbm(turned(p, t) * 5.0);
    let disc = exp(-r * 2.7);
    let core = exp(-r * 13.0);
    let cell = floor(turned(p, t) * 90.0);
    let star = step(0.965, hash1(cell)) * hash1(cell + 5.0) * (0.35 + disc * 2.0);
    let k = disc * pow(arm, 2.0) * (0.5 + cloud) * 1.3 + core + star * 0.8;
    return over(mix(along(r * 1.6), vec3f(1.0), clamp(core + star * 0.5, 0.0, 1.0) * value(15u)), k);
}
