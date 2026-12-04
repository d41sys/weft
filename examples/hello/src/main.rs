//! Minimal Weft app (< 50 lines): spring-animated switch with `--snap`/`--tree` support.

#![forbid(unsafe_code)]

use weft::prelude::*;

#[derive(Default)]
struct State {
    on: bool,
}

fn view(s: &State, cx: &Cx) -> El<State> {
    let t = cx.theme();
    let c = &t.colors;
    let label = text(if s.on { "Lights on" } else { "Lights off" })
        .font_size(t.text.lg.size)
        .weight(t.text.weight.semibold)
        .color(c.text_strong);
    let knob = el()
        .key("knob")
        .w(18.0)
        .h(18.0)
        .radius(9.0)
        .fill(c.on_accent)
        .absolute()
        .left(if s.on { 18.0 } else { 2.0 })
        .top(2.0)
        .animate(t.motion.spring_snappy);
    let switch = el()
        .key("switch")
        .role(Role::Switch)
        .label("Lights")
        .checked(s.on)
        .focusable()
        .w(38.0)
        .h(22.0)
        .radius(11.0)
        .fill(if s.on { c.accent } else { c.line_strong })
        .animate(motion::Motion::ease(t.motion.fast))
        .on_press(|s: &mut State| s.on = !s.on)
        .child(knob);
    col()
        .fill(c.page)
        .align(Align::Center)
        .justify(Justify::Center)
        .gap(16.0)
        .child(label)
        .child(switch)
}

fn main() -> Result<(), String> {
    Args::parse(std::env::args().skip(1))?.launch("Hello", (320.0, 200.0), State::default(), view)
}
