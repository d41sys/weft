//! Easing against springs, a motion that repeats, a list item that comes and goes, and reduced
//! motion.

use weft::motion::Motion;
use weft::{Act, Align, Cx, Justify, Repeat, Role, Theme, Transition, col, el, row, text};

use super::parts::{Kind, View, button, caption, section, switch, tag};
use super::paths;
use crate::App;

const ROW_H: f32 = 44.0;
const BUTTON_H: f32 = 32.0;
const MAX_ROWS: usize = 5;

/// A ball in a track. It sits at one end or the other as `far` says and, unless motion is
/// reduced, takes `motion` to get there.
fn track(t: &Theme, id: &str, name: &str, far: bool, motion: Option<Motion>) -> View {
    let c = &t.colors;
    let ball = el()
        .key(format!("ball-{id}"))
        .size(32.0, 32.0)
        .radius(16.0)
        .fill(c.accent)
        .shadow(t.shadows.low);
    let ball = match motion {
        Some(m) => ball.animate(m),
        None => ball,
    };
    row()
        .gap(t.spacing.s3)
        .align(Align::Center)
        .child(tag(t, name).w(104.0).shrink(0.0))
        .child(
            row()
                .grow(1.0)
                .h(44.0)
                .pad(6.0)
                .align(Align::Center)
                .justify(if far { Justify::End } else { Justify::Start })
                .fill(c.sunken)
                .border(1.0, c.line)
                .radius(t.radii.pill)
                .child(ball),
        )
}

fn curves(s: &App, cx: &Cx, reduced: bool) -> View {
    let t = cx.theme();
    let m = &t.motion;
    let go = |m: Motion| (!reduced).then_some(m);
    section(
        t,
        "Easing and springs",
        col()
            .gap(t.spacing.s3)
            .child(track(
                t,
                "ease",
                "ease 0.35 s",
                s.engine.far,
                go(Motion::ease(m.slow)),
            ))
            .child(track(
                t,
                "gentle",
                "spring gentle",
                s.engine.far,
                go(m.spring_gentle.into()),
            ))
            .child(track(
                t,
                "bouncy",
                "spring bouncy",
                s.engine.far,
                go(m.spring_bouncy.into()),
            ))
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(button(
                        cx,
                        "move",
                        if s.engine.far { "Move back" } else { "Move" },
                        Kind::Primary,
                        false,
                        |s: &mut App, _: &mut Act| s.engine.far = !s.engine.far,
                    ))
                    .child(caption(
                        t,
                        "An ease takes a time and stops; a spring has no time, only a pull.",
                    )),
            ),
    )
}

/// A dot that breathes while it waits: it grows and dims, and goes back, until told to stop.
/// With less motion wanted it holds the middle of the two, and is still.
fn breathing(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let (scale, opacity, motion) = match (s.engine.busy, s.engine.reduce) {
        (false, _) => (1.0, 1.0, Motion::ease(t.motion.normal)),
        (true, false) => (1.5, 0.35, Motion::ease(0.9).repeat(Repeat::Forever, true)),
        (true, true) => (1.25, 0.675, Motion::ease(t.motion.fast)),
    };
    section(
        t,
        "A motion that repeats",
        row()
            .gap(t.spacing.s4)
            .align(Align::Center)
            .child(
                el().size(48.0, 48.0)
                    .shrink(0.0)
                    .center()
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.pill)
                    .child(
                        el().key("dot")
                            .size(14.0, 14.0)
                            .radius(7.0)
                            .fill(c.accent)
                            .scale(scale)
                            .opacity(opacity)
                            .animate(motion),
                    ),
            )
            .child(button(cx,
                "think",
                if s.engine.busy { "Stop" } else { "Think" },
                Kind::Primary,
                false,
                |s: &mut App, _: &mut Act| s.engine.busy = !s.engine.busy,
            ))
            .child(
                col().w(0.0).grow(1.0).child(caption(
                    t,
                    "Out and back for as long as the page waits; the system's wish for less motion stops it where it is.",
                )),
            ),
    )
}

fn reduced_motion(s: &App, cx: &Cx, reduced: bool) -> View {
    let t = cx.theme();
    section(
        t,
        "Reduced motion",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(switch(
                        cx,
                        "reduce",
                        "Reduce motion",
                        s.engine.reduce,
                        |s: &mut App, _: &mut Act| s.engine.reduce = !s.engine.reduce,
                    ))
                    .child(
                        text("Reduce motion")
                            .font_size(t.text.md.size)
                            .color(t.colors.text_body),
                    ),
            )
            .child(
                text(if reduced {
                    "Reduced: things move at once and only fade, briefly."
                } else {
                    "Full: things ease and spring to where they are going."
                })
                .key("motion-state")
                .font_size(t.text.sm.size)
                .color(t.colors.text_strong),
            )
            .child(caption(
                t,
                if cx.reduced_motion() {
                    "The system asks for reduced motion."
                } else {
                    "The system has no wish for less motion."
                },
            )),
    )
}

fn item(cx: &Cx, id: u32, reduced: bool) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let m = &t.motion;
    let (enter, exit) = if reduced {
        (
            Transition::fade(Motion::ease(m.fast)),
            Transition::fade(Motion::ease(m.fast)),
        )
    } else {
        (
            Transition::fade(m.spring_gentle).offset(0.0, -14.0),
            Transition::fade(Motion::ease(m.normal)).offset(36.0, 0.0),
        )
    };
    let it = row()
        .key(format!("item-{id}"))
        .role(Role::ListItem)
        .label(format!("Item {id}"))
        .h(ROW_H)
        .pad_xy(t.spacing.s3, 0.0)
        // The room above and below the button, without the row's line.
        .pad_end((ROW_H - BUTTON_H) * 0.5 - 1.0)
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .fill(c.sunken)
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .enter(enter)
        .exit(exit)
        .child(
            text(format!("Item {id}"))
                .font_size(t.text.md.size)
                .color(c.text_strong),
        )
        .child(
            button(
                cx,
                &format!("remove-{id}"),
                "Remove",
                Kind::Quiet,
                false,
                move |s: &mut App, _: &mut Act| s.engine.rows.retain(|r| *r != id),
            )
            .h(BUTTON_H),
        );
    if reduced {
        it
    } else {
        it.animate(m.spring_gentle)
    }
}

fn list(s: &App, cx: &Cx, reduced: bool) -> View {
    let t = cx.theme();
    let full = s.engine.rows.len() >= MAX_ROWS;
    section(
        t,
        "A list item that comes and goes",
        col()
            .gap(t.spacing.s3)
            .child(
                col()
                    .key("list")
                    .role(Role::List)
                    .label("Items")
                    .h(MAX_ROWS as f32 * ROW_H + (MAX_ROWS - 1) as f32 * t.spacing.s2)
                    .gap(t.spacing.s2)
                    .children(s.engine.rows.iter().map(|&id| item(cx, id, reduced))),
            )
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(button(
                        cx,
                        "add",
                        "Add an item",
                        Kind::Primary,
                        full,
                        |s: &mut App, _: &mut Act| {
                            s.engine.rows.push(s.engine.next_row);
                            s.engine.next_row += 1;
                        },
                    ))
                    .child(tag(t, format!("{} of {MAX_ROWS}", s.engine.rows.len()))),
            ),
    )
}

pub fn motion(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let reduced = s.engine.reduce || cx.reduced_motion();
    row()
        .gap(t.spacing.s4)
        .align(Align::Start)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(t.spacing.s4)
                .child(curves(s, cx, reduced))
                .child(breathing(s, cx))
                .child(reduced_motion(s, cx, reduced))
                .child(paths::trims(s, cx)),
        )
        .child(col().w(340.0).shrink(0.0).child(list(s, cx, reduced)))
}
