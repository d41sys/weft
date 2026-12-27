fn paint(at: vec2f) -> vec4f {
    let p = place(at);
    let t = now() * 0.3;
    var k = 0.0;
    var hue = 0.0;
    for (var i = 22; i > 0; i--) {
        let z = (f32(i) - fract(t)) * 0.16 + 0.12;
        let id = f32(i) + floor(t);
        let x = p.x * z * 2.1;
        let ridge = fbm(vec2f(x * 1.7, id * 0.31)) * (0.3 + min(x * x * 0.35, 0.9));
        let y = 0.06 + (0.3 - ridge) / z * 0.42;
        let d = p.y - y;
        let px = 1.0 / 360.0;
        let line = 1.0 - smoothstep(px, px * 2.6, abs(d));
        let fog = exp(-z * 0.55) * smoothstep(0.1, 0.4, z);
        let hidden = smoothstep(0.0, px, d);
        k = mix(k, 0.0, hidden) + line * fog;
        hue = mix(hue, z / 3.5, line);
    }
    return over(along(1.0 - hue), k);
}
