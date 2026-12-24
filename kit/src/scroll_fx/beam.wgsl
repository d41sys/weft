// A lit border. Values 0..2 the colour, 3 the corner radius, 4..6 the second colour, 7 the
// width of the line, 8 the seconds of one round, 9 whether the whole border glows, 10 whether it
// stands still.

fn paint(at: vec2f) -> vec4f {
    let half = frame.size * 0.5;
    let radius = min(value(3u), min(half.x, half.y));
    let q = abs(at - half) - half + vec2f(radius);
    let outside = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    let width = value(7u);
    // Inside the box, as far from its edge as the line is wide.
    let inset = -outside;
    let line = smoothstep(-0.5, 0.5, inset) * (1.0 - smoothstep(width - 0.5, width + 0.5, inset));
    let halo = smoothstep(-0.5, 0.5, inset) * exp(-max(inset - width, 0.0) / (width * 3.0)) * 0.35;

    // Where along the way round the point is, from the top left corner clockwise.
    let w = frame.size.x;
    let h = frame.size.y;
    let around = 2.0 * (w + h);
    let edges = vec4f(at.y, w - at.x, h - at.y, at.x);
    let near = min(min(edges.x, edges.y), min(edges.z, edges.w));
    var s = 2.0 * w + h + (h - at.y);
    if (near == edges.x) {
        s = at.x;
    } else if (near == edges.y) {
        s = w + at.y;
    } else if (near == edges.z) {
        s = w + h + (w - at.x);
    }
    let turn = s / around - frame.time / value(8u);
    let first = vec3f(value(0u), value(1u), value(2u));
    let second = vec3f(value(4u), value(5u), value(6u));

    if (value(9u) > 0.5) {
        let k = 0.5 + 0.5 * cos(turn * 6.2831853);
        return vec4f(mix(first, second, k), clamp(line + halo, 0.0, 1.0));
    }
    if (value(10u) > 0.5) {
        return vec4f(first, line * 0.75);
    }
    // A head, and a tail that dies away behind it.
    let behind = fract(-turn);
    let tail = max(1.0 - behind / 0.28, 0.0);
    let lit = tail * tail;
    return vec4f(mix(first, second, 1.0 - tail), clamp(line + halo, 0.0, 1.0) * lit);
}
