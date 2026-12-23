fn paint(at: vec2f) -> vec4f {
    let size = 9.0 * max(value(7u), 0.2);
    let q = turned(at, 0.5);
    let cell = (floor(q / size) + 0.5) * size;
    let p = place(turned(cell, -0.5));
    let t = now() * 0.12;
    let bend = sin(p.x * 1.9 + t * 1.5) * 0.3 + fbm(p * 1.4 + t);
    let n = 0.5 + 0.5 * sin((p.y + bend) * 6.0);
    let dot_ = 1.0 - smoothstep(-0.6, 0.6, distance(q, cell) - size * 0.52 * n);
    return over(along(n), dot_ * 0.8);
}
