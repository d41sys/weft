// A die or a coin that tumbles to rest on the renderer's clock. The mesh says in the red of its
// colour whether a point is body (0) or mark (1).
//
// 0..4 the turn that brings the result to the front, 4..7 the axis it tumbles about, 7 how far it
// is turned at the start (radians), 8 the seconds it takes (0: at rest), 9 how high it goes,
// 10 how far aside it starts, 11 how often it lands, 12..16 the tilt it is seen at,
// 16..19 the colour of the body, 19..22 the colour of the marks.

fn four(i: u32) -> vec4f {
    return vec4f(value(i), value(i + 1u), value(i + 2u), value(i + 3u));
}

fn turned(q: vec4f, v: vec3f) -> vec3f {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

fn gone() -> f32 {
    if value(8u) <= 0.0 {
        return 1.0;
    }
    return clamp(frame.time / value(8u), 0.0, 1.0);
}

fn spun(v: vec3f) -> vec3f {
    let axis = vec3f(value(4u), value(5u), value(6u));
    let left = 1.0 - gone();
    let half = 0.5 * value(7u) * left * left * left;
    let spin = vec4f(axis * sin(half), cos(half));
    return turned(four(12u), turned(spin, turned(four(0u), v)));
}

fn place(at: vec3f, normal: vec3f) -> Placed {
    let t = gone();
    let left = 1.0 - t;
    let hop = abs(sin(3.14159265 * value(11u) * t)) * left * value(9u);
    let aside = value(10u) * left * left * left;
    return Placed(spun(at) + vec3f(aside, hop, 0.0), spun(normal));
}

fn shade(s: Surface) -> vec4f {
    let body = vec3f(value(16u), value(17u), value(18u));
    let mark = vec3f(value(19u), value(20u), value(21u));
    let color = mix(body, mark, s.color.r);
    let lit = max(dot(s.normal, frame.light.xyz), 0.0);
    return vec4f(color * mix(frame.light.w, 1.0, lit), 1.0);
}
