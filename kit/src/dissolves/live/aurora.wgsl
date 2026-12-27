fn paint(at: vec2f) -> vec4f {
    let p = place(at);
    let t = now() * 0.12;
    var light = 0.0;
    var hue = 0.0;
    for (var i = 0; i < 4; i++) {
        let n = f32(i);
        let y = -0.22 + 0.13 * n + 0.16 * sin(p.x * (1.1 + 0.3 * n) + t * (2.0 + n)) + 0.22 * (fbm(vec2f(p.x * 1.2 + n * 7.0, t + n)) - 0.5);
        let d = p.y - y;
        let strand = exp(-max(d, 0.0) * 26.0) * exp(-max(-d, 0.0) * (3.2 + n));
        let rays = 0.55 + 0.45 * noise(vec2f(p.x * 16.0 + n * 11.0, t * 3.0 + n));
        light += strand * rays * 0.5;
        hue += strand * rays * n / 3.0;
    }
    return over(along(hue / max(light * 2.0, 0.001)), light);
}
