// What a shader of an effect can read besides `frame`: the element as it was drawn. `frame.eye.xy`
// is where the first texel of its picture is from the top left of the element, in logical px, and
// `frame.light.xy` the size of the picture in texels. `frame.light.z` is 1 when the picture is in
// Display P3: a shader reads and gives sRGB all the same.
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
    let straight = c.rgb / c.a;
    if frame.light.z == 0.0 {
        return vec4f(straight, c.a);
    }
    let lin = weft_linear_of(straight);
    return vec4f(weft_curve_of(vec3f(
        dot(lin, vec3f(1.22494, -0.22494, 0.0)),
        dot(lin, vec3f(-0.042057, 1.042057, 0.0)),
        dot(lin, vec3f(-0.019638, -0.078636, 1.098274)),
    )), c.a);
}

// The sRGB curve taken off and put on. A colour sRGB has not is below 0 or above 1 in it.
fn weft_linear_of(c: vec3f) -> vec3f {
    let a = abs(c);
    let hi = pow((a + vec3f(0.055)) / 1.055, vec3f(2.4));
    return sign(c) * select(hi, a / 12.92, a <= vec3f(0.04045));
}

fn weft_curve_of(c: vec3f) -> vec3f {
    let a = abs(c);
    let hi = 1.055 * pow(a, vec3f(1.0 / 2.4)) - vec3f(0.055);
    return sign(c) * select(hi, a * 12.92, a <= vec3f(0.0031308));
}

@fragment
fn weft_fragment(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let c = paint(p.xy / frame.scale + frame.eye.xy);
    if frame.light.z == 0.0 {
        return weft_finish(c);
    }
    let lin = weft_linear_of(c.rgb);
    return weft_finish(vec4f(weft_curve_of(vec3f(
        dot(lin, vec3f(0.822462, 0.177538, 0.0)),
        dot(lin, vec3f(0.033194, 0.966806, 0.0)),
        dot(lin, vec3f(0.017083, 0.072397, 0.91052)),
    )), c.a));
}

// How far the element is from the screen: 0 on it, 1 away from it.
fn progress() -> f32 {
    return frame.eye.z;
}
