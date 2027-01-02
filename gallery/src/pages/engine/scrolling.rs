//! Scroll views: one inside another, a log that stays at its end as lines come, and a strip that
//! scrolls sideways.

use weft::{Align, Cx, Theme, col, row, text, wrap_row};

use super::parts::{Kind, View, button, caption, section, tag, tile};
use crate::App;

const WORDS: [&str; 8] = [
    "A scroll view clips what is in it and moves it by an offset that the view keeps.",
    "The wheel moves the innermost view that can still move; at its limit the next one out takes over.",
    "Bars float over the content: they show while it scrolls or the pointer is over the view, and fade after.",
    "The thumb can be dragged, and a press on the track pages toward it.",
    "The arrow keys, Page Up and Down, Home, End and Space scroll the view the focus is in.",
    "Focus moved by the keyboard brings its element into view with a little margin.",
    "What is being read stays where it is while something above it changes height.",
    "A log that sticks to its end follows what is added, and lets go when you scroll away.",
];

fn paragraph(t: &Theme, i: usize) -> View {
    caption(t, WORDS[i % WORDS.len()])
}

/// A scroll view inside a scroll view: the wheel scrolls the inner one until it cannot, and then
/// the outer one.
fn nested(t: &Theme) -> View {
    let c = &t.colors;
    let inner = col()
        .key("inner")
        .h(150.0)
        .shrink(0.0)
        .pad(t.spacing.s2)
        .gap(t.spacing.s1)
        .fill(c.sunken)
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .scroll_y()
        .children((1..=24).map(|i| {
            row()
                .h(28.0)
                .shrink(0.0)
                .pad_xy(t.spacing.s3, 0.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .fill(if i % 2 == 0 { c.raised } else { c.sunken })
                .child(
                    text(format!("Inner {i}"))
                        .font_size(t.text.sm.size)
                        .color(c.text_strong),
                )
        }));
    let outer = col()
        .key("outer")
        .focusable()
        .focus_ring(c.focus_ring)
        .grow(1.0)
        .h(0.0)
        .pad(t.spacing.s3)
        .gap(t.spacing.s3)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .scroll_y()
        .children((0..3).map(|i| paragraph(t, i).shrink(0.0)))
        .child(inner)
        .children((3..8).map(|i| paragraph(t, i).shrink(0.0)))
        .children((0..4).map(|i| {
            tile(
                t,
                &format!("Block {}", i + 1),
                [c.accent, c.success, c.warning, c.danger][i],
            )
            .h(64.0)
            .shrink(0.0)
        }));
    section(
        t,
        "Nested",
        col()
            .grow(1.0)
            .h(0.0)
            .gap(t.spacing.s2)
            .child(outer)
            .child(tag(
                t,
                "Wheel over the inner list: it goes first, then the page.",
            )),
    )
    .grow(1.0)
    .w(0.0)
}

/// A log that follows its end, with a button that adds a line.
fn feed(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    // What the view reads of the log: the button is off while it is already at the end.
    let at_end = cx.scroll("feed").is_some_and(|v| v.at_end);
    let log = col()
        .key("feed")
        .focusable()
        .focus_ring(c.focus_ring)
        .grow(1.0)
        .h(0.0)
        .pad(t.spacing.s2)
        .fill(c.sunken)
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .scroll_y()
        .stick_to_end()
        .children((1..=s.engine.lines).map(|i| {
            row()
                .key(format!("line-{i}"))
                .h(26.0)
                .shrink(0.0)
                .pad_xy(t.spacing.s2, 0.0)
                .align(Align::Center)
                .child(
                    text(format!("Line {i}"))
                        .font_size(t.text.sm.size)
                        .color(c.text_strong),
                )
        }));
    section(
        t,
        "Stick to the end",
        col().grow(1.0).h(0.0).gap(t.spacing.s3).child(log).child(
            wrap_row()
                .gap(t.spacing.s3)
                .align(Align::Center)
                .child(button(
                    cx,
                    "add-line",
                    "Add a line",
                    Kind::Primary,
                    false,
                    |s, _| s.engine.lines += 1,
                ))
                .child(button(
                    cx,
                    "to-end",
                    "To the end",
                    Kind::Secondary,
                    at_end,
                    |_, a| a.scroll_to_end("feed"),
                ))
                .child(
                    text(format!("{} lines", s.engine.lines))
                        .key("line-count")
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                ),
        ),
    )
    .grow(1.0)
    .h(0.0)
}

/// A row of tiles that scrolls sideways.
fn strip(s: &App, t: &Theme) -> View {
    let c = &t.colors;
    let tiles = [
        c.accent,
        c.success,
        c.warning,
        c.danger,
        c.accent_hover,
        c.text_muted,
    ];
    let strip = row()
        .key("strip")
        .h(96.0)
        .shrink(0.0)
        .pad(t.spacing.s2)
        .gap(t.spacing.s2)
        .fill(c.sunken)
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .scroll_x()
        .on_scroll(|s: &mut App, v| s.engine.strip = Some(v))
        .children((0..12).map(|i| {
            tile(t, &format!("Tile {}", i + 1), tiles[i % tiles.len()])
                .w(120.0)
                .shrink(0.0)
        }));
    section(
        t,
        "Sideways",
        col().gap(t.spacing.s2).child(strip).child(
            tag(
                t,
                match &s.engine.strip {
                    Some(v) => format!(
                        "on_scroll: {:.0} of {:.0} px, {:.0} showing{}",
                        v.offset.x,
                        v.content.w,
                        v.viewport.w,
                        if v.at_end { ", at the end" } else { "" }
                    ),
                    None => "on_scroll: not told yet".to_string(),
                },
            )
            .key("strip-info"),
        ),
    )
    .shrink(0.0)
}

pub fn scrolling(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    row()
        .grow(1.0)
        .h(0.0)
        .gap(t.spacing.s4)
        .child(nested(t))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(t.spacing.s4)
                .child(feed(s, cx))
                .child(strip(s, t)),
        )
}
