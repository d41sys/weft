// The picture appears from its middle outward as progress() falls from 1 to 0.
fn paint(at: vec2f) -> vec4f {
    let c = content(at);
    let half = frame.size * 0.5;
    let far = length((at - half) / half) / 1.415;
    let shown = smoothstep(far * 0.8, far * 0.8 + 0.2, 1.0 - progress());
    return vec4f(c.rgb, c.a * shown);
}
