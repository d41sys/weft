//! A list of ten thousand rows of wrapped text. Only the rows in and around the view are built;
//! the buttons jump about it and add rows at either end.

use weft::{Align, Cx, col, el, list, row, text, wrap_row};

use super::parts::{Kind, View, button, caption, section};
use crate::App;

const WORDS: [&str; 16] = [
    "orchard", "lantern", "river", "paper", "bridge", "evening", "stone", "harbour", "window",
    "copper", "garden", "morning", "signal", "meadow", "ladder", "winter",
];

/// A number that is the same for the same input and looks unrelated to its neighbours.
fn hash(i: i64) -> u64 {
    let mut x = (i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// What row `id` says: from a few words to a few lines.
fn say(id: i64) -> String {
    let n = 3 + hash(id) % 34;
    (0..n)
        .map(|k| WORDS[(hash(id * 97 + k as i64) % WORDS.len() as u64) as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn long_list(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let origin = s.engine.list_origin;
    let rows = list(
        "rows",
        s.engine.list_count,
        move |i| format!("row-{}", i as i64 + origin),
        move |s: &App, cx: &Cx, i| {
            let t = cx.theme();
            let c = &t.colors;
            let id = i as i64 + s.engine.list_origin;
            row()
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .gap(t.spacing.s3)
                .fill(if i % 2 == 0 { c.raised } else { c.sunken })
                .child(
                    text(format!("{id}"))
                        .w(64.0)
                        .shrink(0.0)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.accent),
                )
                .child(
                    text(say(id))
                        .w(0.0)
                        .grow(1.0)
                        .font_size(t.text.sm.size)
                        .color(c.text_strong),
                )
        },
    );
    let log = col()
        .key("log")
        .grow(1.0)
        .h(0.0)
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .clip()
        .fill(c.raised)
        .scroll_y()
        .child(rows);
    let jump = |key: &'static str, label: &'static str, kind| {
        button(cx, key, label, kind, false, move |s, a| match key {
            "jump-top" => a.scroll_to_row("rows", 0, Align::Stretch),
            "jump-middle" => a.scroll_to_row("rows", s.engine.list_count / 2, Align::Stretch),
            "jump-7000" => {
                a.scroll_to_row("rows", 7000.min(s.engine.list_count - 1), Align::Stretch)
            }
            _ => a.scroll_to_row("rows", s.engine.list_count - 1, Align::Stretch),
        })
    };
    // Row 5000 put at the start, the middle or the end of the view.
    let place = |key: &'static str, label: &'static str, align: Align| {
        button(cx, key, label, Kind::Secondary, false, move |s, a| {
            a.scroll_to_row("rows", 5000.min(s.engine.list_count - 1), align)
        })
    };
    el().grow(1.0).h(0.0).child(
        section(
            t,
            "Ten thousand rows",
            col()
                .grow(1.0)
                .h(0.0)
                .gap(t.spacing.s3)
                .child(caption(
                    t,
                    "The rows are measured as they are built; the ones not built yet count for the average of those that are.",
                ))
                .child(
                    wrap_row()
                        .gap(t.spacing.s2)
                        .align(Align::Center)
                        .child(jump("jump-top", "Top", Kind::Secondary))
                        .child(jump("jump-middle", "Middle", Kind::Secondary))
                        .child(jump("jump-7000", "Row 7000", Kind::Secondary))
                        .child(jump("jump-end", "End", Kind::Secondary))
                        .child(button(cx, "add-above", "Add 50 above", Kind::Quiet, false, |s, _| {
                            s.engine.list_count += 50;
                            s.engine.list_origin -= 50;
                        }))
                        .child(button(cx, "add-below", "Add at the end", Kind::Quiet, false, |s, _| {
                            s.engine.list_count += 1
                        }))
                        .child(
                            text(format!("{} rows", s.engine.list_count))
                                .key("row-count")
                                .font_size(t.text.sm.size)
                                .color(c.text_muted),
                        ),
                )
                .child(log)
                .child(
                    row()
                        .gap(t.spacing.s2)
                        .align(Align::Center)
                        .child(
                            text("Row 5000 at the")
                                .font_size(t.text.sm.size)
                                .color(c.text_muted),
                        )
                        .child(place("place-start", "Start", Align::Start))
                        .child(place("place-center", "Middle", Align::Center))
                        .child(place("place-end", "End", Align::End)),
                ),
        )
        .grow(1.0)
        .h(0.0),
    )
}
