//! A reply that arrives a piece at a time: each press adds the next piece, and what is not
//! finished is drawn as if it were.

use weft::{Align, Cx, Theme, row, text};

use super::parts::{Kind, View, button, caption, section};
use crate::App;

/// The reply, cut where a stream might cut it: inside a mark, a link, a fence and a table.
pub const CHUNKS: &[&str] = &[
    "Here is **a short",
    " answer** with a list",
    ":\n\n- first *item",
    "*\n- second item with `co",
    "de`\n- third, with a [link to the",
    " docs](https://example.org/do",
    "cs)\n\nA fence follows:\n\n```rus",
    "t\nfn main() {\n    let name = \"wef",
    "t\";\n    println!(\"hello, {name}\");\n",
    "}\n```\n\nAnd a table:\n\n| Part | Cost |\n|---|--",
    "-:|\n| parse | once |\n| shape | one",
    " text |\n| draw | ~~all~~ the tail |\n\n",
    "That is ~~everything~~ all there is to it.",
];

fn stats(s: &App) -> String {
    format!(
        "Pieces {}/{} · blocks parsed {} · lines coloured {}",
        s.engine.sent,
        CHUNKS.len(),
        s.engine.stream.blocks_parsed(),
        s.engine.stream.lines_highlighted(),
    )
}

pub fn streaming(s: &App, cx: &Cx) -> View {
    let t: &Theme = cx.theme();
    let done = s.engine.sent >= CHUNKS.len();
    let bar = row()
        .gap(t.spacing.s2)
        .align(Align::Center)
        .child(button(
            cx,
            "stream-send",
            if done { "Sent" } else { "Send next piece" },
            Kind::Primary,
            done,
            |s: &mut App, _| {
                if let Some(piece) = CHUNKS.get(s.engine.sent) {
                    s.engine.stream.push_str(piece);
                    s.engine.sent += 1;
                }
            },
        ))
        .child(button(
            cx,
            "stream-reset",
            "Start again",
            Kind::Quiet,
            s.engine.sent == 0,
            |s: &mut App, _| {
                s.engine.stream.clear();
                s.engine.sent = 0;
            },
        ))
        .child(
            text(stats(s))
                .key("stream-stats")
                .font_size(t.text.sm.size)
                .color(t.colors.text_muted),
        );
    section(
        t,
        "A reply",
        weft::col()
            .gap(t.spacing.s3)
            .child(bar)
            .child(s.engine.stream.view(cx))
            .child(caption(
                t,
                "Only the last block is parsed again for each piece, and only its text is shaped again.",
            )),
    )
}
