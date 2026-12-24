// Balls that bounce and a row of balls on strings that knock each other.
// 0 which (0 bounce, 1 cradle), 1 how many balls, 2..5 their colour, 5..8 the line colour.

fn ball(at: vec2f, middle: vec2f, radius: vec2f) -> f32 {
    let p = (at - middle) / radius;
    return clamp((1.0 - length(p)) * min(radius.x, radius.y) + 0.5, 0.0, 1.0);
}

fn over(under: vec4f, color: vec3f, alpha: f32) -> vec4f {
    let a = alpha + under.a * (1.0 - alpha);
    if a <= 0.0 {
        return under;
    }
    return vec4f((color * alpha + under.rgb * under.a * (1.0 - alpha)) / a, a);
}

fn shaded(at: vec2f, middle: vec2f, radius: f32, color: vec3f) -> vec3f {
    let light = clamp(length(at - middle + vec2f(radius * 0.35, radius * 0.4)) / (radius * 1.6), 0.0, 1.0);
    return mix(mix(color, vec3f(1.0), 0.45), color * 0.82, light);
}

fn paint(at: vec2f) -> vec4f {
    let count = value(1u);
    let color = vec3f(value(2u), value(3u), value(4u));
    let line = vec3f(value(5u), value(6u), value(7u));
    let size = frame.size;
    var out = vec4f(0.0);
    if value(0u) < 0.5 {
        let r = min(size.x / (count * 3.0), size.y * 0.14);
        let floor_y = size.y - r * 0.6;
        for (var i = 0.0; i < count; i += 1.0) {
            let p = fract(frame.time / 0.9 + 0.5 - i * 0.14);
            let high = 4.0 * p * (1.0 - p);
            let flat = max(0.0, 0.25 - high) * 1.4;
            let radius = vec2f(r * (1.0 + flat), r * (1.0 - flat));
            let x = size.x * (i + 0.5) / count;
            let middle = vec2f(x, floor_y - radius.y - high * (floor_y - 2.0 * r - 2.0));
            let shadow = vec2f(r * (1.1 - 0.5 * high), r * 0.22);
            out = over(out, line, ball(at, vec2f(x, floor_y), shadow) * (0.8 - 0.5 * high));
            out = over(out, shaded(at, middle, r, color), ball(at, middle, radius));
        }
    } else {
        let r = min(size.x / (count * 2.0 + 9.0), size.y * 0.11);
        // No longer than lets an end ball swing out to its full 0.62 inside the box.
        let long = min(size.y - r - 6.0, (size.x * 0.5 - r * count - 1.0) / sin(0.62));
        let top = (size.y - long - r) * 0.5;
        let first = size.x * 0.5 - r * (count - 1.0);
        let bar = step(abs(at.y - top), 1.5) * step(first - r * 2.0, at.x) * step(at.x, size.x - first + r * 2.0);
        out = over(out, line, bar);
        // It starts with the first ball held out, which is how it stands still.
        let wave = cos(frame.time * 6.28318530718 / 1.3);
        for (var i = 0.0; i < count; i += 1.0) {
            var angle = 0.0;
            if i == 0.0 {
                angle = -0.62 * max(wave, 0.0);
            }
            if i == count - 1.0 {
                angle = 0.62 * max(-wave, 0.0);
            }
            let pivot = vec2f(first + 2.0 * r * i, top);
            let middle = pivot + long * vec2f(sin(angle), cos(angle));
            let along = clamp(dot(at - pivot, middle - pivot) / (long * long), 0.0, 1.0);
            let string = clamp(1.1 - length(at - mix(pivot, middle, along)), 0.0, 1.0);
            out = over(out, line, string);
            out = over(out, shaded(at, middle, r, color), ball(at, middle, vec2f(r - 0.3)));
        }
    }
    return out;
}
