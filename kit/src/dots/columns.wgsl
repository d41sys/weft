// Columns of dots, each lit as high as its value over the faint dots of the whole board.
// 0 how many columns, 1 the one being read (below 0: none), 2 right to left, 3..7 the colour,
// 7..11 the faint colour, 11.. the heights, 0 to 1.

fn paint(at: vec2f) -> vec4f {
    let count = value(0u);
    let p = vec2f(mix(at.x, frame.size.x - at.x, value(2u)), frame.size.y - at.y);
    // A wide column is several dots across, with one left out between it and the next.
    var across = max(round(frame.size.x / count / 9.0), 1.0);
    if across == 2.0 {
        across = 3.0;
    }
    // Nothing is left out after the last column, so the board ends where its box does.
    let gap = frame.size.x / (count * across - select(0.0, 1.0, across > 1.5));
    let rows = max(floor(frame.size.y / gap), 1.0);
    let spot = floor(p / gap);
    let column = floor((spot.x + 0.5) / across);
    if column >= count || spot.y >= rows || (across > 1.5 && spot.x - column * across > across - 1.5) {
        return vec4f(0.0);
    }
    let high = value(11u + u32(column));
    let lit = round(high * rows);
    let radius = gap * 0.34;
    let soft = 0.5 / frame.scale;
    let ink = 1.0 - smoothstep(radius - soft, radius + soft, distance(p, (spot + 0.5) * gap));
    if spot.y + 0.5 > max(lit, step(0.0001, high)) {
        return vec4f(value(7u), value(8u), value(9u), value(10u) * ink);
    }
    // The top of a column is its value; it is fainter towards its foot.
    var strength = mix(0.45, 1.0, (spot.y + 1.0) / max(lit, 1.0));
    if value(1u) >= 0.0 && abs(value(1u) - column) > 0.5 {
        strength *= 0.4;
    }
    return vec4f(value(3u), value(4u), value(5u), value(6u) * ink * strength);
}
