//! A reply that arrives a piece at a time: each press adds the next piece, and what is not
//! finished is drawn as if it were.

use weft::{Align, Cx, Theme, row, text};

use crate::Gallery;
use crate::kit::{Kind, View, button, caption, section};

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

fn stats(s: &Gallery) -> String {
    format!(
        "Pieces {}/{} · blocks parsed {} · lines coloured {}",
        s.sent,
        CHUNKS.len(),
        s.stream.blocks_parsed(),
        s.stream.lines_highlighted(),
    )
}

pub fn streaming(s: &Gallery, cx: &Cx) -> View {
    let t: &Theme = cx.theme();
    let done = s.sent >= CHUNKS.len();
    let bar = row()
        .gap(t.spacing.s2)
        .align(Align::Center)
        .child(button(
            cx,
            "stream-send",
            if done { "Sent" } else { "Send next piece" },
            Kind::Primary,
            done,
            |s: &mut Gallery, _| {
                if let Some(piece) = CHUNKS.get(s.sent) {
                    s.stream.push_str(piece);
                    s.sent += 1;
                }
            },
        ))
        .child(button(
            cx,
            "stream-reset",
            "Start again",
            Kind::Quiet,
            s.sent == 0,
            |s: &mut Gallery, _| {
                s.stream.clear();
                s.sent = 0;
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
            .child(s.stream.view(cx))
            .child(caption(
                t,
                "Only the last block is parsed again for each piece, and only its text is shaped again.",
            )),
    )
}
