// A dot that travels its track as the curve says, again and again, over faint dots at equal
// steps of time (close together where it is slow).
// value 0..3: the curve's x1, y1, x2, y2; 4..7: the dot's colour,
// 8..11: the track's (straight alpha sRGB).
fn bez(t: f32, a: f32, b: f32) -> f32 {
    let u = 1.0 - t;
    return 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t;
}

fn eased(x: f32) -> f32 {
    var lo = 0.0;
    var hi = 1.0;
    for (var i = 0; i < 20; i++) {
        let mid = (lo + hi) * 0.5;
        if bez(mid, value(0), value(2)) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    return bez((lo + hi) * 0.5, value(1), value(3));
}

fn disc(at: vec2f, centre: vec2f, radius: f32) -> f32 {
    return clamp(0.5 - (distance(at, centre) - radius), 0.0, 1.0);
}

fn paint(at: vec2f) -> vec4f {
    let p = at;
    let mid = frame.size.y * 0.5;
    // Room past both ends for a curve that overshoots.
    let start = frame.size.x * 0.2;
    let run = frame.size.x * 0.6;
    let ink = vec4f(value(4), value(5), value(6), value(7));
    let track = vec4f(value(8), value(9), value(10), value(11));

    var color = vec4f(track.rgb, 0.0);
    let line = clamp(0.5 - (abs(p.y - mid) - 0.5), 0.0, 1.0)
        * step(start, p.x) * step(p.x, start + run);
    color = vec4f(track.rgb, track.a * line);
    for (var k = 0; k <= 10; k++) {
        let x = start + run * eased(f32(k) / 10.0);
        color = mix(color, track, disc(p, vec2f(x, mid), 2.5));
    }
    let clock = frame.time % 2.2;
    let x = start + run * eased(clamp((clock - 0.3) / 1.2, 0.0, 1.0));
    return mix(color, ink, disc(p, vec2f(x, mid), 7.0));
}
