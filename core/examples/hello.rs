//! A centred card: a title, a paragraph that wraps, and a switch. The switch takes the pointer
//! (hover and pressed fills, a hand cursor) and the keyboard (Tab to it, Space or Enter flips it).
//! The knob slides to its side with a spring and the track fades to its colour.
//!
//! ```text
//! cargo run -p weft --example hello                       # a window
//! cargo run -p weft --example hello -- --snap out.png --size 640x420 [--dark]
//! cargo run -p weft --example hello -- --tree
//! ```

use weft::motion::Motion;
use weft::{
    Align, Args, Color, Cursor, El, Justify, Role, Scheme, Shadow, Theme, col, el, row, text,
};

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
    track_off_hover: Color,
    track_on_hover: Color,
    track_off_pressed: Color,
    track_on_pressed: Color,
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
            track_off_hover: Color::rgba8(119, 119, 122, 255),
            track_on_hover: Color::rgba8(80, 221, 112, 255),
            track_off_pressed: Color::rgba8(139, 139, 142, 255),
            track_on_pressed: Color::rgba8(110, 230, 138, 255),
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
            track_off_hover: Color::rgba8(179, 179, 184, 255),
            track_on_hover: Color::rgba8(40, 180, 76, 255),
            track_off_pressed: Color::rgba8(159, 159, 164, 255),
            track_on_pressed: Color::rgba8(30, 160, 64, 255),
        }
    }
}

fn switch(on: bool, p: &Palette, m: &weft::Motion) -> El<Hello> {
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
        .hover_fill(if on {
            p.track_on_hover
        } else {
            p.track_off_hover
        })
        .pressed_fill(if on {
            p.track_on_pressed
        } else {
            p.track_off_pressed
        })
        .animate(Motion::ease(m.normal))
        .cursor(Cursor::Pointer)
        .focusable()
        .align(Align::Center)
        .justify(if on { Justify::End } else { Justify::Start })
        .on_press(|s: &mut Hello| s.on = !s.on)
        .child(
            el().key("knob")
                .size(24.0, 24.0)
                .radius(12.0)
                .fill(Color::WHITE)
                .animate(m.spring_snappy)
                .shadow(Shadow::new(0.0, 1.0, 3.0, 0.0, Color::rgba8(0, 0, 0, 70))),
        )
}

fn view(s: &Hello) -> El<Hello> {
    let p = palette(s.dark);
    let m = Theme::for_scheme(Scheme::from_dark(s.dark)).motion;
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
                    .child(switch(s.on, &p, &m)),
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
