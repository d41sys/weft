@vertex
fn weft_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn weft_fragment(@builtin(position) p: vec4f) -> @location(0) vec4f {
    return weft_finish(paint(p.xy / frame.scale + frame.eye.xy));
}
