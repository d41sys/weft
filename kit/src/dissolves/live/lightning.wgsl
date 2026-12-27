fn paint(at: vec2f) -> vec4f {
    let p = place(at);
    let t = now();
    var k = 0.0;
    for (var i = 0; i < 3; i++) {
        let beat = t * (0.35 + 0.12 * f32(i)) + f32(i) * 0.37;
        let id = floor(beat);
        let life = fract(beat);
        let x = (hash1(vec2f(id, f32(i))) - 0.5) * 1.1;
        let bend = (fbm(vec2f(p.y * 3.0 + id * 9.0, id)) - 0.5) * 0.7 + (noise(vec2f(p.y * 24.0, id)) - 0.5) * 0.06;
        let d = abs(p.x - x - bend);
        let flash = exp(-life * 9.0) + 0.35 * exp(-abs(life - 0.14) * 60.0);
        k += flash * (0.0035 / max(d, 0.0025) + 0.1 * exp(-d * 5.0)) * step(p.y, 0.25 + hash1(vec2f(id, 4.0)) * 0.5);
    }
    let cloud = fbm(p * 2.0 + t * 0.04) * 0.3 * (0.8 - p.y);
    return over(mix(along(cloud + 0.3), vec3f(1.0), clamp(k - 0.6, 0.0, 0.7) * value(15u)), cloud + k);
}
