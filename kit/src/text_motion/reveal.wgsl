// Values: 0 which way it comes, 1..3 the colour of the text. progress() is 1 while the piece is
// away and 0 once it has come.

fn faded(c: vec4f, a: f32) -> vec4f {
    return vec4f(c.rgb, c.a * clamp(a, 0.0, 1.0));
}

// Turns down from its middle, the far edge narrower.
fn flip(at: vec2f, p: f32) -> vec4f {
    let angle = p * 1.5707963;
    let c = max(cos(angle), 0.001);
    let mid = frame.size * 0.5;
    let y = (at.y - mid.y) / c;
    let taper = 1.0 + sin(angle) * clamp(y / max(frame.size.y, 1.0), -0.5, 0.5);
    let x = (at.x - mid.x) / max(taper, 0.2);
    return faded(content(mid + vec2f(x, y)), 1.0 - p * p * p);
}

// A bar of the text's colour covers the words from the start, then lifts off them.
fn redact(at: vec2f, p: f32) -> vec4f {
    let top = frame.size.y * 0.16;
    let tall = frame.size.y * 0.68;
    let grown = clamp((1.0 - p) * 2.0, 0.0, 1.0);
    let left = clamp(p * 2.0, 0.0, 1.0);
    let inside = at.y >= top && at.y <= top + tall * left && at.x <= frame.size.x * grown;
    if inside {
        return vec4f(value(1), value(2), value(3), 1.0);
    }
    return faded(content(at), select(1.0, 0.0, p > 0.5));
}

// Opens from the middle to both sides.
fn curtain(at: vec2f, p: f32) -> vec4f {
    let half = (1.0 - p) * (frame.size.x * 0.5 + 1.0);
    let open = 1.0 - smoothstep(half - 1.0, half + 1.0, abs(at.x - frame.size.x * 0.5));
    return faded(content(at), open);
}

fn wave(at: vec2f, p: f32) -> vec4f {
    let shift = sin(at.x * 0.16 + p * 9.0) * p * frame.size.y * 0.4;
    return faded(content(at + vec2f(0.0, shift)), 1.0 - p);
}

// Soaks in: patches darken until the letters are whole.
fn ink(at: vec2f, p: f32) -> vec4f {
    let n = noise(at / 4.0) * 0.8 + 0.1;
    let r = p * 2.0;
    var c = content(at);
    c += content(at + vec2f(r, 0.0));
    c += content(at - vec2f(r, 0.0));
    c += content(at + vec2f(0.0, r));
    c += content(at - vec2f(0.0, r));
    return faded(c / 5.0, smoothstep(-0.1, 0.1, n - p));
}

fn paint(at: vec2f) -> vec4f {
    let p = progress();
    if p <= 0.0 {
        return content(at);
    }
    let way = i32(value(0));
    if way == 0 {
        return flip(at, p);
    }
    if way == 1 {
        return redact(at, p);
    }
    if way == 2 {
        return curtain(at, p);
    }
    if way == 3 {
        return wave(at, p);
    }
    return ink(at, p);
}
