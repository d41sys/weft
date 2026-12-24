// What every shader of an app can read. It is put after the app's own source, so the lines of an
// error are the lines of that source.

struct Frame {
    camera: mat4x4f,
    // The size of the box in logical px.
    size: vec2f,
    // Physical px to a logical one.
    scale: f32,
    // Seconds the element has played.
    time: f32,
    eye: vec4f,
    // The direction to the light, and the light there is without it.
    light: vec4f,
    values: array<vec4f, 16>,
}

@group(0) @binding(0) var<uniform> frame: Frame;

// The value the app gave at place `i`, 0 past the last one.
fn value(i: u32) -> f32 {
    if i >= 64u {
        return 0.0;
    }
    return frame.values[i / 4u][i % 4u];
}

fn weft_finish(straight: vec4f) -> vec4f {
    let c = clamp(straight, vec4f(0.0), vec4f(1.0));
    return vec4f(c.rgb * c.a, c.a);
}
