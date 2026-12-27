// Randomness every shader of these parts draws from: the same place gives the same number.
fn hash1(p: vec2f) -> f32 {
    var q = fract(p * vec2f(0.1031, 0.1030));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x + q.y * 0.7);
}

fn hash2(p: vec2f) -> vec2f {
    return vec2f(hash1(p), hash1(p + vec2f(19.19, 73.7)));
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash1(i), hash1(i + vec2f(1.0, 0.0)), u.x);
    let b = mix(hash1(i + vec2f(0.0, 1.0)), hash1(i + vec2f(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}

fn fbm(p: vec2f) -> f32 {
    var q = p;
    var sum = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 4; i++) {
        sum += amp * noise(q);
        q = mat2x2f(1.6, 1.2, -1.2, 1.6) * q;
        amp *= 0.5;
    }
    return sum;
}

fn turned(p: vec2f, angle: f32) -> vec2f {
    let c = cos(angle);
    let s = sin(angle);
    return vec2f(c * p.x - s * p.y, s * p.x + c * p.y);
}
