fn paint(at: vec2f) -> vec4f {
    let p = place(at) * 44.0;
    let t = now() * 0.05;
    let a = sin(turned(p, 0.07 * sin(t)).x * 1.6);
    let b = sin(turned(p, 0.12 + 0.09 * cos(t * 0.8)).x * 1.6 + t);
    let c = sin(length(p * 0.9 + vec2f(9.0 * sin(t), 5.0 * cos(t))) * 1.7);
    let k = smoothstep(-0.1, 0.9, a * b + 0.6 * a * c);
    return over(along(0.5 + 0.5 * b * c), k * 0.6);
}
