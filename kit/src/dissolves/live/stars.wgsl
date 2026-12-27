fn paint(at: vec2f) -> vec4f {
    let p = place(at);
    let t = now() * 0.1;
    var k = 0.0;
    var hue = 0.0;
    for (var i = 0; i < 4; i++) {
        let z = fract(f32(i) * 0.25 + t);
        let q = p * mix(16.0, 1.4, z) + f32(i) * 31.0;
        let id = floor(q);
        let f = fract(q) - 0.2 - 0.6 * hash2(id);
        let show = step(0.72, hash1(id + 3.0)) * smoothstep(0.0, 0.3, z) * (1.0 - smoothstep(0.8, 1.0, z));
        let s = show * (1.0 - smoothstep(0.0, 0.09 * z + 0.02, length(f)));
        k += s;
        hue += s * hash1(id + 9.0);
    }
    return over(mix(along(hue), vec3f(1.0), 0.45 * value(15u)), k);
}
