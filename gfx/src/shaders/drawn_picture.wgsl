@fragment
fn weft_fragment(@builtin(position) p: vec4f) -> @location(0) vec4f {
    return weft_finish(paint(p.xy / frame.scale + frame.eye.xy));
}
