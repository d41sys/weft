// A ring that drains clockwise from the top: what is left of a wait, on the renderer's clock.
// value 0: seconds gone when the view was built, 1: seconds of the whole wait, 2: line width
// in px, 3..6: the ring's colour, 7..10: its track's (straight alpha sRGB).
fn paint(at: vec2f) -> vec4f {
    let gone = value(0);
    let total = max(value(1), 0.001);
    // The element's clock began when it was first shown. One shown part way through a wait
    // starts from what the view knows; otherwise the clock runs between the view's seconds.
    var past = clamp(frame.time, gone, gone + 1.0);
    if frame.time + 0.1 < gone {
        past = gone + fract(frame.time);
    }
    let share = clamp(1.0 - past / total, 0.0, 1.0);

    let p = at - frame.size * 0.5;
    let radius = (min(frame.size.x, frame.size.y) - value(2)) * 0.5;
    let from_line = abs(length(p) - radius) - value(2) * 0.5;
    let aa = max(fwidth(length(p)), 0.001);
    let cover = clamp(0.5 - from_line / aa, 0.0, 1.0);

    let turn = fract(atan2(p.x, -p.y) / 6.28318530718);
    var lit = clamp((turn - (1.0 - share)) * 6.28318530718 * radius / aa + 0.5, 0.0, 1.0);
    if share >= 0.999 {
        lit = 1.0;
    }

    let ink = vec4f(value(3), value(4), value(5), value(6));
    let track = vec4f(value(7), value(8), value(9), value(10));
    let color = mix(track, ink, lit);
    return vec4f(color.rgb, color.a * cover);
}
