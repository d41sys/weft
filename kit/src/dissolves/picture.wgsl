// Values: 0 the look, 1 its size in px, 2 how strong it is, 3 plays, 4..6 the ink, 7..9 the paper.

fn grey(c: vec3f) -> f32 {
    return dot(c, vec3f(0.299, 0.587, 0.114));
}

// What is at `at`, or at the edge nearest to it.
fn near(at: vec2f) -> vec4f {
    return content(clamp(at, vec2f(1.0), frame.size - 1.0));
}

fn bayer(p: vec2f) -> f32 {
    let x = u32(i32(p.x)) & 3u;
    let y = u32(i32(p.y)) & 3u;
    let a = ((x ^ y) & 1u) * 8u + (y & 1u) * 4u + (((x ^ y) >> 1u) & 1u) * 2u + ((y >> 1u) & 1u);
    return (f32(a) + 0.5) / 16.0;
}

fn paint(at: vec2f) -> vec4f {
    let c = content(at);
    let size = max(value(1u), 1.0);
    let k = clamp(value(2u), 0.0, 1.0);
    let dark = vec3f(value(4u), value(5u), value(6u));
    let light = vec3f(value(7u), value(8u), value(9u));
    var out = c;
    switch i32(value(0u)) {
        case 0: {
            let m = near((floor(at / size) + 0.5) * size);
            out = m;
        }
        case 1: {
            let q = turned(at, 0.6);
            let cell = (floor(q / size) + 0.5) * size;
            let tone = grey(near(turned(cell, -0.6)).rgb);
            let radius = size * 0.72 * sqrt(1.0 - tone);
            out = vec4f(mix(light, dark, (1.0 - smoothstep(-0.7, 0.7, distance(q, cell) - radius))), c.a);
        }
        case 2: {
            let cell = floor(at / size);
            let tone = grey(near((cell + 0.5) * size).rgb);
            out = vec4f(mix(dark, light, step(bayer(cell), tone)), c.a);
        }
        case 3: {
            let d = (at / frame.size - 0.5) * size;
            out = vec4f(near(at - d).r, c.g, near(at + d).b, c.a);
        }
        case 4: {
            let q = at / frame.size - 0.5;
            let bent = (q * (1.0 + dot(q, q) * 0.12) + 0.5) * frame.size;
            let b = content(bent);
            let line_ = 0.82 + 0.18 * sin(at.y * 6.2832 / size + frame.time * 6.0);
            let mask = 0.9 + 0.1 * sin(at.x * 6.2832 / size * 1.5);
            out = vec4f(b.rgb * line_ * mask * (1.0 - 0.7 * dot(q, q)) * 1.12, b.a);
        }
        case 5: {
            out = vec4f(mix(dark, light, grey(c.rgb)), c.a);
        }
        case 6: {
            let n = max(floor(24.0 / size), 2.0);
            out = vec4f(floor(c.rgb * n + 0.5) / n, c.a);
        }
        case 7: {
            let g = vec2f(
                grey(near(at + vec2f(1.0, 0.0)).rgb) - grey(near(at - vec2f(1.0, 0.0)).rgb),
                grey(near(at + vec2f(0.0, 1.0)).rgb) - grey(near(at - vec2f(0.0, 1.0)).rgb),
            );
            out = vec4f(mix(light, dark, clamp(length(g) * 4.0, 0.0, 1.0)), c.a);
        }
        case 8: {
            let i = floor(at.x / size);
            let x = fract(at.x / size) - 0.5;
            let b = near(vec2f((i + 0.5) * size + x * size * 2.6, at.y));
            out = vec4f(b.rgb * (0.88 + 0.22 * (0.5 - abs(x)) * 2.0), b.a);
        }
        default: {
            let w = vec2f(noise(at / 38.0 + frame.time * 0.4), noise(at / 38.0 - frame.time * 0.35 + 9.0));
            out = near(at + (w - 0.5) * size * 2.0);
        }
    }
    return mix(c, out, k);
}
