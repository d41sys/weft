//! A centred card: a title, a paragraph that wraps, and a switch.
//!
//! ```text
//! cargo run -p weft --example hello                       # a window
//! cargo run -p weft --example hello -- --snap out.png --size 640x420 [--dark]
//! cargo run -p weft --example hello -- --tree
//! ```

use weft::{Align, Args, Color, El, Justify, Role, Shadow, col, el, row, text};

struct Hello {
    on: bool,
    dark: bool,
}

struct Palette {
    page: Color,
    card: Color,
    line: Color,
    title: Color,
    body: Color,
    track_off: Color,
    track_on: Color,
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            page: Color::rgba8(18, 18, 20, 255),
            card: Color::rgba8(44, 44, 46, 255),
            line: Color::rgba8(72, 72, 74, 255),
            title: Color::rgba8(255, 255, 255, 255),
            body: Color::rgba8(174, 174, 178, 255),
            track_off: Color::rgba8(99, 99, 102, 255),
            track_on: Color::rgba8(48, 209, 88, 255),
        }
    } else {
        Palette {
            page: Color::rgba8(242, 242, 247, 255),
            card: Color::rgba8(255, 255, 255, 255),
            line: Color::rgba8(216, 216, 220, 255),
            title: Color::rgba8(28, 28, 30, 255),
            body: Color::rgba8(99, 99, 102, 255),
            track_off: Color::rgba8(199, 199, 204, 255),
            track_on: Color::rgba8(52, 199, 89, 255),
        }
    }
}

fn switch(on: bool, p: &Palette) -> El<Hello> {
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
        .fill(if on { p.track_on } else { p.track_off })
        .align(Align::Center)
        .justify(if on { Justify::End } else { Justify::Start })
        .on_press(|s: &mut Hello| s.on = !s.on)
        .child(
            el().key("knob")
                .size(24.0, 24.0)
                .radius(12.0)
                .fill(Color::WHITE)
                .shadow(Shadow::new(0.0, 1.0, 3.0, 0.0, Color::rgba8(0, 0, 0, 70))),
        )
}

fn view(s: &Hello) -> El<Hello> {
    let p = palette(s.dark);
    el().fill(p.page).center().child(
        col()
            .key("card")
            .role(Role::Group)
            .w(380.0)
            .pad(24.0)
            .gap(12.0)
            .fill(p.card)
            .border(1.0, p.line)
            .radius(16.0)
            .shadow(Shadow::new(0.0, 8.0, 24.0, 0.0, Color::rgba8(0, 0, 0, 40)))
            .child(
                text("Hello, weft")
                    .role(Role::Heading)
                    .font_size(24.0)
                    .weight(700)
                    .color(p.title),
            )
            .child(
                text(
                    "A screen is a function from the app's state to a tree of elements. \
                     Change the state and the tree is built again, laid out, and drawn.",
                )
                .font_size(14.0)
                .color(p.body),
            )
            .child(
                row()
                    .align(Align::Center)
                    .justify(Justify::SpaceBetween)
                    .child(text("Notifications").font_size(15.0).color(p.title))
                    .child(switch(s.on, &p)),
            ),
    )
}

fn main() -> Result<(), String> {
    let args = Args::from_env()?;
    let state = Hello {
        on: false,
        dark: args.dark,
    };
    args.launch("weft hello", (640.0, 420.0), state, view)
}
