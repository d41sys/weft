fn shade(s: Surface) -> vec4f {
    let lit = max(dot(s.normal, frame.light.xyz), 0.0);
    return vec4f(s.color.rgb * mix(frame.light.w, 1.0, lit), s.color.a);
}
