fn paint(at: vec2f) -> vec4f {
    let p = place(at);
    let t = now() * 0.5;
    var k = 0.0;
    var hue = 0.0;
    for (var i = 0; i < 9; i++) {
        let n = f32(i) / 8.0;
        let y = 0.17 * sin(p.x * (1.3 + n * 0.8) + t * (0.6 + 0.5 * n) + n * 2.2) * cos(p.x * 0.6 - t * 0.3 + n);
        let d = abs(p.y - y);
        let line = 0.0022 / max(d, 0.0012) * (0.35 + 0.65 * n);
        k += min(line, 0.9) + 0.03 * exp(-d * 9.0);
        hue += line * n;
    }
    return over(along(hue / max(k, 0.001)), k);
}
