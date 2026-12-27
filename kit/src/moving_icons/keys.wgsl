// One moving part of an icon, drawn again from its own picture along its motion. `progress()`
// runs from 1 to 0 on the renderer's clock; the part is where it rests at both ends.
// values: 0 turn (radians), 1 2 move (px), 3 4 growth, 5 fade, 6 curve, 7 8 the span of the
// play it moves in, 9 10 the pivot (px).

const PI: f32 = 3.14159265;

fn curve(id: i32, u: f32) -> f32 {
    switch id {
        // There and back once.
        case 0: { return sin(u * PI); }
        // A swing that dies down.
        case 1: { return sin(u * PI * 5.0) * (1.0 - u) * 1.25; }
        // Two beats, the second one weaker.
        case 2: {
            let a = sin(clamp(u / 0.45, 0.0, 1.0) * PI);
            let b = sin(clamp((u - 0.45) / 0.45, 0.0, 1.0) * PI);
            return max(a, b * 0.65);
        }
        // Once all the way: for turns that end looking as they began.
        case 3: { return u * u * (3.0 - 2.0 * u); }
        // Off one way and back in from the other.
        case 4: {
            if u < 0.5 {
                let k = u * 2.0;
                return k * k;
            }
            let k = 1.0 - (u - 0.5) * 2.0;
            return -k * k;
        }
        // A whole wave: one way, then the other.
        case 5: { return sin(u * PI * 2.0); }
        default: { return 0.0; }
    }
}

fn paint(at: vec2f) -> vec4f {
    let t = 1.0 - progress();
    let u = clamp((t - value(7u)) / max(value(8u) - value(7u), 0.001), 0.0, 1.0);
    let c = curve(i32(value(6u)), u);
    let turn = value(0u) * c;
    let move_ = vec2f(value(1u), value(2u)) * c;
    var grow = vec2f(1.0) + vec2f(value(3u), value(4u)) * c;
    // A part turned edge on has no width to read from.
    grow = select(grow, vec2f(0.001), abs(grow) < vec2f(0.001));
    let pivot = vec2f(value(9u), value(10u));
    let q = at - move_ - pivot;
    let s = sin(turn);
    let k = cos(turn);
    let source = pivot + vec2f(k * q.x + s * q.y, k * q.y - s * q.x) / grow;
    var col = content(source);
    col.a *= 1.0 - value(5u) * min(abs(c), 1.0);
    return col;
}
