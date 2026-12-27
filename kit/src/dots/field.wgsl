// A field of dots on a grid from the bottom of the box and its start edge. With no curve they
// fade towards the top; with one they are the dots under it, brightest along it.
// 0 how many heights the curve has, 1 the spacing in px, 2 how far across the point being read
// is (below 0: none), 3 right to left, 4..8 the colour, 8.. the heights, px from the top.

fn paint(at: vec2f) -> vec4f {
    let step = value(1u);
    let p = vec2f(mix(at.x, frame.size.x - at.x, value(3u)), frame.size.y - at.y);
    let middle = (floor(p / step) + 0.5) * step;
    let count = value(0u);
    var strength = 1.0;
    var radius = 0.8;
    if count < 1.5 {
        strength = 1.0 - smoothstep(0.35, 1.0, middle.y / frame.size.y);
    } else {
        let across = clamp(middle.x / frame.size.x, 0.0, 1.0);
        let x = across * (count - 1.0);
        let i = u32(min(floor(x), count - 2.0));
        let line = frame.size.y - mix(value(8u + i), value(9u + i), x - f32(i));
        let below = line - middle.y;
        if below < 3.0 || middle.x > frame.size.x {
            return vec4f(0.0);
        }
        let near = 1.0 - clamp(below / max(line, 1.0), 0.0, 1.0);
        strength = 0.12 + 0.88 * near * near;
        radius = 0.8 + 0.45 * near;
        let read = value(2u);
        if read >= 0.0 && across > read {
            strength *= 0.3;
        }
    }
    let soft = 0.5 / frame.scale;
    let ink = 1.0 - smoothstep(radius - soft, radius + soft, distance(p, middle));
    return vec4f(value(4u), value(5u), value(6u), value(7u) * ink * strength);
}
