//! Small pieces the pages are made of. Each reads tokens from the theme it is given and has no
//! colour of its own; the core knows nothing about buttons or sections.

use weft::motion::Motion;
use weft::{Act, Align, Color, ColorExt, Cursor, El, Justify, Role, Theme, col, el, row, text};

use crate::Gallery;

/// What every page function returns.
pub type View = El<Gallery>;

/// The text colour that reads on `fill`: white when it can, else near-black.
pub fn ink_on(fill: Color) -> Color {
    if Color::WHITE.contrast(fill) >= 4.5 {
        Color::WHITE
    } else {
        Color::hex(0x0B0C0F)
    }
}

/// The fill of a quiet thing under the pointer: a step towards the viewer on either scheme,
/// darker than a raised surface in light and lighter in dark.
pub fn hover(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.overlay
    } else {
        t.colors.sunken
    }
}

/// A raised surface for a group of things.
pub fn card(t: &Theme) -> View {
    col()
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(t.colors.raised)
        .border(1.0, t.colors.line)
        .radius(t.radii.large)
        .shadow(t.shadows.low)
}

/// A card with a title over `body`.
pub fn section(t: &Theme, title: &str, body: View) -> View {
    card(t)
        .child(
            text(title)
                .role(Role::Heading)
                .font_size(t.text.md.size)
                .weight(t.text.weight.semibold)
                .color(t.colors.text_strong),
        )
        .child(body)
}

/// A sunken area demos sit in.
pub fn well(t: &Theme) -> View {
    col()
        .pad(t.spacing.s3)
        .fill(t.colors.sunken)
        .border(1.0, t.colors.line)
        .radius(t.radii.medium)
}

/// A line of explanation.
pub fn caption(t: &Theme, s: impl Into<String>) -> View {
    text(s).font_size(t.text.sm.size).color(t.colors.text_muted)
}

/// The small label under a demo.
pub fn tag(t: &Theme, s: impl Into<String>) -> View {
    text(s).font_size(t.text.xs.size).color(t.colors.text_faint)
}

/// A coloured block with a name in it; the size is the caller's.
pub fn tile(t: &Theme, name: &str, fill: Color) -> View {
    el().radius(t.radii.small).fill(fill).center().child(
        text(name)
            .font_size(t.text.xs.size)
            .weight(t.text.weight.medium)
            .color(ink_on(fill)),
    )
}

/// How loud a button is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Quiet,
}

/// A button: a fill that follows the pointer, a ring that follows the keyboard, and a dimmed
/// look when disabled.
pub fn button(
    t: &Theme,
    key: &str,
    label: &str,
    kind: Kind,
    disabled: bool,
    on_press: impl Fn(&mut Gallery, &mut Act) + 'static,
) -> View {
    let c = &t.colors;
    let (fill, hover, pressed, ink) = match kind {
        Kind::Primary => (
            c.accent,
            c.accent_hover,
            c.accent.mix(Color::BLACK, 0.2),
            c.on_accent,
        ),
        Kind::Secondary => (c.raised, hover(t), c.line, c.text_strong),
        Kind::Quiet => (Color::TRANSPARENT, hover(t), c.line, c.accent),
    };
    let b = row()
        .key(key)
        .role(Role::Button)
        .label(label)
        .h(36.0)
        .shrink(0.0)
        .pad_xy(t.spacing.s4, 0.0)
        .radius(t.radii.medium)
        .fill(fill)
        .hover_fill(hover)
        .pressed_fill(pressed)
        .animate(Motion::ease(t.motion.fast))
        .cursor(Cursor::Pointer)
        .focusable()
        .focus_ring(c.focus_ring)
        .disabled(disabled)
        .opacity(if disabled { 0.45 } else { 1.0 })
        .align(Align::Center)
        .justify(Justify::Center)
        .on_press_with(on_press)
        .child(
            text(label)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(ink),
        );
    if kind == Kind::Secondary {
        b.border(1.0, c.line_strong)
    } else {
        b
    }
}

/// An on/off switch: a track that takes the accent and a knob that slides with a spring.
pub fn switch(
    t: &Theme,
    key: &str,
    label: &str,
    on: bool,
    on_press: impl Fn(&mut Gallery, &mut Act) + 'static,
) -> View {
    let c = &t.colors;
    let (track, hover) = if on {
        (c.accent, c.accent_hover)
    } else {
        (c.line_strong, c.line_strong.mix(c.text_faint, 0.4))
    };
    row()
        .key(key)
        .role(Role::Switch)
        .label(label)
        .checked(on)
        .size(46.0, 28.0)
        .shrink(0.0)
        .pad(3.0)
        .radius(t.radii.pill)
        .fill(track)
        .hover_fill(hover)
        .pressed_fill(hover.mix(Color::BLACK, 0.12))
        .animate(Motion::ease(t.motion.normal))
        .cursor(Cursor::Pointer)
        .focusable()
        .focus_ring(c.focus_ring)
        .align(Align::Center)
        .justify(if on { Justify::End } else { Justify::Start })
        .on_press_with(on_press)
        .child(
            el().key(format!("{key}-knob"))
                .size(22.0, 22.0)
                .radius(11.0)
                .fill(Color::WHITE)
                .shadow(t.shadows.low)
                .animate(t.motion.spring_snappy),
        )
}

/// The look of a text field: a raised box with a border, padded, in the body type. The ring that
/// shows the focus comes from the core.
pub fn input(t: &Theme, field: View) -> View {
    let c = &t.colors;
    field
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .fill(c.raised)
        .border(1.0, c.line_strong)
        .radius(t.radii.medium)
        .font_size(t.text.md.size)
        .color(c.text_strong)
}
