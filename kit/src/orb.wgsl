// A soft ball of colour that says what a voice is doing. value 0: the state (0 idle,
// 1 listening, 2 thinking, 3 speaking), 1: how loud, 0 to 1, 2..5: the accent (straight alpha
// sRGB), 6..9: the light it is mixed towards.
fn paint(at: vec2f) -> vec4f {
    let state = value(0);
    let level = clamp(value(1), 0.0, 1.0);
    let accent = vec3f(value(2), value(3), value(4));
    let light = vec3f(value(6), value(7), value(8));

    let side = min(frame.size.x, frame.size.y);
    let p = (at - frame.size * 0.5) / (side * 0.5);
    let r = length(p);
    let angle = atan2(p.y, p.x);
    let t = frame.time;

    var pace = 0.6;
    var wobble = 0.015;
    var size = 0.66 + 0.012 * sin(t * 1.4);
    if state > 0.5 && state < 1.5 {
        // Listening: the edge answers the voice.
        pace = 2.2;
        wobble = 0.02 + 0.09 * level;
        size = 0.66 + 0.1 * level;
    } else if state > 1.5 && state < 2.5 {
        // Thinking: it turns in on itself.
        pace = 3.0;
        wobble = 0.025;
        size = 0.6 + 0.02 * sin(t * 3.0);
    } else if state > 2.5 {
        pace = 3.4;
        wobble = 0.015 + 0.05 * level;
        size = 0.66 + 0.16 * level;
    }

    let wave = sin(angle * 3.0 + t * pace) + 0.6 * sin(angle * 5.0 - t * pace * 1.3)
        + 0.4 * sin(angle * 2.0 + t * pace * 0.7);
    let edge = size + wobble * wave * 0.5;
    let aa = max(fwidth(r), 0.001) * 1.5;
    let body = 1.0 - smoothstep(edge - aa, edge + aa, r);

    var turn = t * 0.25 * pace;
    if state > 1.5 && state < 2.5 {
        turn = t * 2.4;
    }
    let c = cos(turn);
    let s = sin(turn);
    let q = vec2f(c * p.x - s * p.y, s * p.x + c * p.y) / max(edge, 0.01);
    let swirl = 0.5 + 0.5 * sin(q.x * 2.6 + sin(q.y * 2.2 + t * pace * 0.6) * 1.6);
    var color = mix(accent * 0.82, mix(accent, light, 0.72), swirl * 0.85);
    // A light from above and a darker rim give it the look of a ball.
    let lit = 1.0 - smoothstep(0.0, 1.1, length(p / max(edge, 0.01) - vec2f(-0.35, -0.4)));
    color = mix(color, light, lit * 0.45);
    color = mix(color, accent * 0.72, smoothstep(0.55, 1.0, r / max(edge, 0.01)) * 0.55);

    // A glow that swells with the voice.
    var glow = 0.14;
    if state > 0.5 {
        glow = 0.2 + 0.35 * level;
    }
    let halo = glow * pow(clamp((1.0 - r) / max(1.0 - edge, 0.05), 0.0, 1.0), 2.0) * (1.0 - body);
    let alpha = body + halo;
    let out_color = mix(accent, color, body);
    return vec4f(out_color, alpha * value(5));
}
