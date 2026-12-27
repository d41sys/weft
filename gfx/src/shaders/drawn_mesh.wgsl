// A point of the mesh a pixel shows.
struct Surface {
    at: vec3f,
    normal: vec3f,
    color: vec4f,
}

// Where a corner of the mesh goes and the way it faces there.
struct Placed {
    at: vec3f,
    normal: vec3f,
}

struct WeftVertex {
    @builtin(position) position: vec4f,
    @location(0) at: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec4f,
}

@vertex
fn weft_vertex(
    @location(0) at: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec4f,
) -> WeftVertex {
    let to = place(at, normal);
    return WeftVertex(frame.camera * vec4f(to.at, 1.0), to.at, to.normal, color);
}

@fragment
fn weft_fragment(v: WeftVertex) -> @location(0) vec4f {
    return weft_finish(shade(Surface(v.at, normalize(v.normal), v.color)));
}
