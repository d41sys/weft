//! Small pieces the pages are made of. Each reads tokens from the theme it is given and has no
//! colour of its own; the core knows nothing about buttons or sections.

use weft::{Act, Align, Color, ColorExt, Cx, El, Role, Theme, col, el, row, text, wrap_row};
use weft_kit::{Button, ButtonVariant, Switch};

use crate::App;

/// What every page function returns.
pub type View = El<App>;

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
}

/// Two columns of sections beside each other, or under each other in a narrow window.
pub fn columns(cx: &Cx, start: View, end: View) -> View {
    let gap = cx.theme().spacing.s4;
    if crate::narrow(cx) {
        col().gap(gap).child(start.w_full()).child(end.w_full())
    } else {
        row().gap(gap).align(Align::Start).child(start).child(end)
    }
}

/// A row of samples, which takes more than one line in a narrow window.
pub fn samples(cx: &Cx) -> View {
    if crate::narrow(cx) { wrap_row() } else { row() }
}

/// The width of a thing in a section: `preferred`, or what a narrow window leaves there.
pub fn section_w(cx: &Cx, preferred: f32) -> f32 {
    // The padding and the border of the card, at both sides.
    let around = 2.0 * (cx.theme().spacing.s4 + 1.0);
    crate::doc::stage_w(cx, preferred + around) - around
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

/// A button: the kit's, in the loudness `kind` says.
pub fn button(
    cx: &Cx,
    key: &str,
    label: &str,
    kind: Kind,
    disabled: bool,
    on_press: impl Fn(&mut App, &mut Act) + 'static,
) -> View {
    Button::new(key, label)
        .variant(match kind {
            Kind::Primary => ButtonVariant::Primary,
            Kind::Secondary => ButtonVariant::Secondary,
            Kind::Quiet => ButtonVariant::Ghost,
        })
        .disabled(disabled)
        .on_press(on_press)
        .build(cx)
}

/// An on/off switch: the kit's.
pub fn switch(
    cx: &Cx,
    key: &str,
    label: &str,
    on: bool,
    on_press: impl Fn(&mut App, &mut Act) + 'static,
) -> View {
    Switch::new(key, label)
        .on(on)
        .hide_label()
        .on_change(move |s, a, _| on_press(s, a))
        .build(cx)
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
