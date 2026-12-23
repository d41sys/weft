// Values: 0..2 the ground, 3 how strong, 4..6, 8..10 and 12..14 the three colours, 7 how large,
// 11 the seed, 15 whether the ground is dark.

fn ground() -> vec3f {
    return vec3f(value(0u), value(1u), value(2u));
}

fn ink_a() -> vec3f {
    return vec3f(value(4u), value(5u), value(6u));
}

fn ink_b() -> vec3f {
    return vec3f(value(8u), value(9u), value(10u));
}

fn ink_c() -> vec3f {
    return vec3f(value(12u), value(13u), value(14u));
}

fn now() -> f32 {
    return frame.time + 3.0 + value(11u) * 17.0;
}

// The place in heights of a 360 px box from the middle, so a pattern keeps its size as the box
// grows, `value(7)` times as large.
fn place(at: vec2f) -> vec2f {
    return (at - frame.size * 0.5) / (360.0 * max(value(7u), 0.05));
}

fn over(tint: vec3f, share: f32) -> vec4f {
    return vec4f(mix(ground(), tint, clamp(share * value(3u), 0.0, 1.0)), 1.0);
}

// Three colours along 0..1.
fn along(x: f32) -> vec3f {
    let k = clamp(x, 0.0, 1.0) * 2.0;
    return mix(mix(ink_a(), ink_b(), min(k, 1.0)), ink_c(), max(k - 1.0, 0.0));
}
