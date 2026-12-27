fn paint(at: vec2f) -> vec4f {
    let p = turned(place(at), -0.45);
    let t = now() * 0.16;
    let bend = sin(p.x * 2.1 + t) * 0.24 + fbm(p * 1.1 + t * 0.6) * 0.7;
    let fold = sin((p.y + bend) * 7.0 + sin(p.x * 1.7 - t));
    let sheen = pow(0.5 + 0.5 * fold, 3.0);
    let depth = 0.5 + 0.5 * sin((p.y + bend) * 7.0 - 1.1);
    return over(along(depth) + 0.16 * sheen, 0.35 + 0.6 * sheen);
}
