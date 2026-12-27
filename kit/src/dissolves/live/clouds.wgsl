fn paint(at: vec2f) -> vec4f {
    let p = place(at);
    let t = now() * 0.05;
    let warp = vec2f(fbm(p * 1.6 + t), fbm(p * 1.6 - t + 5.0));
    let n = fbm(p * 1.8 + warp * 1.3 + vec2f(t * 1.4, 0.0));
    let k = smoothstep(0.28, 0.75, n + 0.16 * p.y);
    return over(along(0.2 + 0.8 * warp.y), k * 0.75);
}
