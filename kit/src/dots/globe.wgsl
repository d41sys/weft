// A ball of dots: what `content` holds is the flat map of the land, 180 by 90 px, and each dot
// of the ball asks it whether it is on land.
// 0 the longitude and 1 the latitude that face the viewer, in radians, 2 the degrees between two
// rows of dots, 3..7 the land, 7..11 the sea, 11..15 the light, 15 the longitude and 16 the
// latitude of the place that is lit, 17 how far its light reaches, in radians (0: none).

const TURN = 6.28318530718;

fn round_the_ball(lat: f32, lon: f32) -> vec3f {
    return vec3f(cos(lat) * sin(lon), sin(lat), cos(lat) * cos(lon));
}

fn tilted(p: vec3f, by: f32) -> vec3f {
    let s = sin(by);
    let c = cos(by);
    return vec3f(p.x, p.y * c - p.z * s, p.y * s + p.z * c);
}

fn paint(at: vec2f) -> vec4f {
    let radius = min(frame.size.x, frame.size.y) * 0.5;
    let p = vec2f(at.x - frame.size.x * 0.5, frame.size.y * 0.5 - at.y) / radius;
    let out = dot(p, p);
    if out >= 1.0 {
        return vec4f(0.0);
    }
    let here = tilted(vec3f(p, sqrt(1.0 - out)), -value(1u));
    let step = radians(value(2u));
    // The row of dots, and the dot of the row, nearest to this px.
    let row = floor(asin(clamp(here.y, -1.0, 1.0)) / step) + 0.5;
    let lat = row * step;
    let count = max(round(TURN * cos(lat) / step), 1.0);
    let turn = fract((atan2(here.x, here.z) + value(0u)) / TURN + 0.5);
    let lon = (floor(turn * count) + 0.5) / count * TURN - TURN * 0.5;
    let spot = tilted(round_the_ball(lat, lon - value(0u)), value(1u));
    if spot.z <= 0.0 {
        return vec4f(0.0);
    }
    let map = content(vec2f(degrees(lon) + 180.0, 90.0 - degrees(lat)) * 0.5).a;
    let land = smoothstep(0.4, 0.6, map);
    // A dot is a disc lying on the ball: smaller as it turns away.
    let size = radius * step * mix(0.19, 0.36, land) * (0.45 + 0.55 * spot.z);
    let soft = 0.5 / frame.scale;
    let ink = 1.0 - smoothstep(size - soft, size + soft, distance(p, spot.xy) * radius);
    var color = mix(
        vec4f(value(7u), value(8u), value(9u), value(10u)),
        vec4f(value(3u), value(4u), value(5u), value(6u)),
        land,
    );
    let reach = value(17u);
    if reach > 0.0 {
        let away = acos(clamp(dot(round_the_ball(lat, lon), round_the_ball(value(16u), value(15u))), -1.0, 1.0));
        let light = (1.0 - smoothstep(reach * 0.35, reach, away)) * mix(0.35, 1.0, land);
        color = mix(color, vec4f(value(11u), value(12u), value(13u), value(14u)), light);
    }
    return vec4f(color.rgb, color.a * ink * smoothstep(0.0, 0.3, spot.z));
}
