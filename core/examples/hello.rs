//! A centred card: a title, a paragraph that wraps, and a switch. The switch takes the pointer
//! (hover and pressed fills, a hand cursor) and the keyboard (Tab to it, Space or Enter flips it).
//! Colours come from the theme the view reads through `cx`, so the card follows the system
//! appearance (`dark on` in a script, `--dark` on the command line).
//! The knob slides to its side with a spring and the track fades to its colour.
//!
//! ```text
//! cargo run -p weft --example hello                       # a window
//! cargo run -p weft --example hello -- --snap out.png --size 640x420 [--dark]
//! cargo run -p weft --example hello -- --tree
//! ```

use weft_core::motion::Motion;
use weft_core::{
    Align, Args, Color, ColorExt, Cursor, Cx, El, Justify, Role, Theme, col, el, row, text,
};

struct Hello {
    on: bool,
}

fn switch(on: bool, t: &Theme) -> El<Hello> {
    let c = &t.colors;
    let (track, hover) = if on {
        (c.accent, c.accent_hover)
    } else {
        (c.line_strong, c.line_strong.mix(c.text_faint, 0.4))
    };
    row()
        .key("switch")
        .role(Role::Switch)
        .label(if on {
            "Notifications on"
        } else {
            "Notifications off"
        })
        .checked(on)
        .size(50.0, 30.0)
        .pad(3.0)
        .radius(15.0)
        .fill(track)
        .hover_fill(hover)
        .pressed_fill(hover.mix(Color::BLACK, 0.12))
        .animate(Motion::ease(t.motion.normal))
        .cursor(Cursor::Pointer)
        .focusable()
        .focus_ring(c.focus_ring)
        .align(Align::Center)
        .justify(if on { Justify::End } else { Justify::Start })
        .on_press(|s: &mut Hello| s.on = !s.on)
        .child(
            el().key("knob")
                .size(24.0, 24.0)
                .radius(12.0)
                .fill(Color::WHITE)
                .animate(t.motion.spring_snappy)
                .shadow(t.shadows.low),
        )
}

fn view(s: &Hello, cx: &Cx) -> El<Hello> {
    let t = cx.theme();
    let c = &t.colors;
    el().fill(c.page).center().child(
        col()
            .key("card")
            .role(Role::Group)
            .w(380.0)
            .pad(t.spacing.s5)
            .gap(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .shadow(t.shadows.mid)
            .child(
                text("Hello, weft")
                    .role(Role::Heading)
                    .font_size(24.0)
                    .weight(t.text.weight.bold)
                    .color(c.text_strong),
            )
            .child(
                text(
                    "A screen is a function from the app's state to a tree of elements. \
                     Change the state and the tree is built again, laid out, and drawn.",
                )
                .font_size(t.text.sm.size)
                .color(c.text_muted),
            )
            .child(
                row()
                    .align(Align::Center)
                    .justify(Justify::SpaceBetween)
                    .child(
                        text("Notifications")
                            .font_size(t.text.md.size)
                            .color(c.text_strong),
                    )
                    .child(switch(s.on, t)),
            ),
    )
}

fn main() -> Result<(), String> {
    let args = Args::from_env()?;
    args.launch("weft hello", (640.0, 420.0), Hello { on: false }, view)
}
