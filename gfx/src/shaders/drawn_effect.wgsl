// What a shader of an effect can read besides `frame`: the element as it was drawn. `frame.eye.xy`
// is where the first texel of its picture is from the top left of the element, in logical px, and
// `frame.light.xy` the size of the picture in texels.
@group(0) @binding(1) var weft_layer: texture_2d<f32>;
@group(0) @binding(2) var weft_linear: sampler;

// The colour of the element at `at`, straight alpha, clear outside of its picture.
fn content(at: vec2f) -> vec4f {
    let region = frame.light.xy;
    let texel = (at - frame.eye.xy) * frame.scale;
    let inside = clamp(texel + vec2f(0.5), vec2f(0.0), vec2f(1.0))
        * clamp(region - texel + vec2f(0.5), vec2f(0.0), vec2f(1.0));
    let uv = clamp(texel, vec2f(0.5), region - vec2f(0.5)) / vec2f(textureDimensions(weft_layer));
    let c = textureSampleLevel(weft_layer, weft_linear, uv, 0.0) * (inside.x * inside.y);
    if c.a <= 0.0 {
        return vec4f(0.0);
    }
    return vec4f(c.rgb / c.a, c.a);
}

// How far the element is from the screen: 0 on it, 1 away from it.
fn progress() -> f32 {
    return frame.eye.z;
}
