//! The helpers of the pages before the catalog (frames, a styled field, a plain button), kept
//! only so the old page files keep compiling. New pages use `crate::doc` and kit components.

#![allow(dead_code)]

use weft::{Color, Cx, El, Role, Theme, col, text};
use weft_kit::{Button, ButtonVariant};

use crate::Kit;

/// Translucent hover veil matching `weft_kit`'s canonical hover treatment across all surfaces.
pub fn hover(t: &Theme) -> Color {
    weft_kit::hover_veil(t)
}

/// The English words of the calendars on these pages.
pub fn en_calendar() -> weft_kit::CalendarLabels {
    weft_kit::CalendarLabels::new(
        [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
    )
    .navigation("Previous month", "Next month")
    .today("Today")
    .calendar("Calendar")
    .views(["Month", "Week", "Day", "Agenda"])
    .no_events("Nothing planned")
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
        .child(
            text(title)
                .role(Role::Heading)
                .font_size(t.text.md.size)
                .weight(t.text.weight.semibold)
                .color(t.colors.text_strong),
        )
        .child(body)
}

/// Canonical full-width raised card panel with title, subtitle, and body used across gallery pages.
pub fn panel(t: &Theme, title: &str, subtitle: &str, body: El<Kit>) -> El<Kit> {
    let c = &t.colors;
    col()
        .w_full()
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            col()
                .gap(2.0)
                .child(
                    text(title)
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(text(subtitle).font_size(t.text.xs.size).color(c.text_muted)),
        )
        .child(body)
}

/// Single-layer section header for self-carded modules (avoids card-in-card nesting).
pub fn section(t: &Theme, title: &str, subtitle: &str, body: El<Kit>) -> El<Kit> {
    let c = &t.colors;
    col()
        .w_full()
        .gap(t.spacing.s2)
        .child(
            col()
                .gap(2.0)
                .child(
                    text(title)
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(text(subtitle).font_size(t.text.xs.size).color(c.text_muted)),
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

/// A text field in the look of the page's inputs (36 px height, medium radius, single-line focus border).
pub fn input(cx: &Cx, key: &str, field: El<Kit>) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let focused = cx.is_focused(key);
    let rest_border = if t.scheme.is_dark() {
        c.text_faint
    } else {
        c.line_strong
    };
    field
        .h(36.0)
        .pad_xy(t.spacing.s3, 0.0)
        .fill(c.raised)
        .border(1.0, if focused { c.accent } else { rest_border })
        .hover_border(if focused { c.accent } else { c.text_muted })
        .focus_ring(Color::TRANSPARENT)
        .radius(t.radii.medium)
        .font_size((t.text.sm.size - 1.0).max(11.0))
        .color(c.text_strong)
}
