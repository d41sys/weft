fn shade(s: Surface) -> vec4f {
    let lit = max(dot(s.normal, frame.light.xyz), 0.0);
    let color = vec4f(value(0), value(1), value(2), value(3));
    return vec4f(color.rgb * mix(frame.light.w, 1.0, lit), color.a);
}
