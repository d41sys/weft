//! One function for each page of the gallery; each returns the body under the page's title.

mod actions;
mod blocks;
mod chat;
mod controls;
mod data;
mod display;
mod feedback;
mod inputs;
mod media;
mod shell;
mod studio;

pub use actions::{actions, files};
pub use blocks::{blocks, blocks_overlays};
pub use chat::{Msg, chat, conversation, open_find};
pub use controls::controls;
pub use data::{DataState, data};
pub use display::display;
pub use feedback::{feedback, toasts};
pub use inputs::inputs;
pub use media::{full_window, media};
pub use shell::{shell, shell_overlays};
pub use studio::studio;

use weft::{Color, Cx, El, Role, Shadow, Theme, col, text};
use weft_kit::{Button, ButtonVariant};

use crate::Kit;

/// The fill of a quiet thing under the pointer.
pub fn hover(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.overlay
    } else {
        t.colors.sunken
    }
}

/// How wide a specimen card is.
pub const SPECIMEN_W: f32 = 270.0;

/// A card with a title over `body`: one specimen of a group (shadcn `Card` spacing & two-layer shadow).
pub fn specimen(t: &Theme, title: &str, body: El<Kit>) -> El<Kit> {
    let shadows = if t.scheme.is_dark() {
        [
            Shadow::new(0.0, 1.0, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.28)),
            Shadow::new(0.0, 2.0, 4.0, -1.0, Color::new(0.0, 0.0, 0.0, 0.22)),
        ]
    } else {
        [
            Shadow::new(0.0, 1.0, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.04)),
            Shadow::new(0.0, 1.0, 3.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.05)),
        ]
    };
    col()
        .w(SPECIMEN_W)
        .shrink(0.0)
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(t.colors.raised)
        .border(1.0, t.colors.line)
        .radius(t.radii.large)
        .shadows(shadows)
        .child(
            text(title)
                .role(Role::Heading)
                .font_size(t.text.md.size)
                .weight(t.text.weight.semibold)
                .color(t.colors.text_strong),
        )
        .child(body)
}

/// A line of what the page last heard from a part, for scripts to read.
pub fn readout(t: &Theme, key: &str, words: String) -> El<Kit> {
    text(words)
        .key(key)
        .font_size(t.text.sm.size)
        .color(t.colors.text_muted)
}

/// A plain button: the kit's outline button, pressed to run `f`.
pub fn button(cx: &Cx, key: &str, label: &str, f: impl Fn(&mut Kit) + 'static) -> El<Kit> {
    Button::new(key, label)
        .variant(ButtonVariant::Outline)
        .on_press(move |s, _| f(s))
        .build(cx)
}

/// A text field in the look of the page's inputs (shadcn `h-9`, `rounded-md`, `shadow-xs`).
pub fn input(t: &Theme, field: El<Kit>) -> El<Kit> {
    let c = &t.colors;
    field
        .h(36.0)
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .fill(c.raised)
        .border(1.0, c.line)
        .hover_border(c.line_strong)
        .radius(t.radii.medium)
        .shadow(t.shadows.low)
        .font_size(t.text.md.size)
        .color(c.text_strong)
}
