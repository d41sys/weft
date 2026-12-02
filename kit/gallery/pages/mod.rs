//! One function for each page of the gallery; each returns the body under the page's title.

mod chat;
mod controls;
mod feedback;
mod media;
mod shell;

pub use chat::{Msg, chat, conversation, open_find};
pub use controls::controls;
pub use feedback::{feedback, toasts};
pub use media::{full_window, media};
pub use shell::{shell, shell_overlays};

use weft::{Align, Color, Cursor, El, Role, Theme, col, row, text};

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

/// A card with a title over `body`: one specimen of a group.
pub fn specimen(t: &Theme, title: &str, body: El<Kit>) -> El<Kit> {
    col()
        .w(SPECIMEN_W)
        .shrink(0.0)
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(t.colors.raised)
        .border(1.0, t.colors.line)
        .radius(t.radii.large)
        .shadow(t.shadows.low)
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

/// A plain button, as an app would draw its own: words on a raised box.
pub fn button(t: &Theme, key: &str, label: &str, f: impl Fn(&mut Kit) + 'static) -> El<Kit> {
    let c = &t.colors;
    row()
        .key(key)
        .role(Role::Button)
        .label(label)
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .radius(t.radii.medium)
        .fill(c.raised)
        .border(1.0, c.line_strong)
        .hover_fill(hover(t))
        .pressed_fill(c.line)
        .align(Align::Center)
        .cursor(Cursor::Pointer)
        .focusable()
        .focus_ring(c.focus_ring)
        .on_press(f)
        .child(
            text(label)
                .font_size(t.text.md.size)
                .weight(t.text.weight.medium)
                .color(c.text_strong),
        )
}

/// A text field in the look of the page's inputs.
pub fn input(t: &Theme, field: El<Kit>) -> El<Kit> {
    let c = &t.colors;
    field
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .fill(c.raised)
        .border(1.0, c.line_strong)
        .radius(t.radii.medium)
        .font_size(t.text.md.size)
        .color(c.text_strong)
}
