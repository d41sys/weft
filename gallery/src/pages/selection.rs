//! Text that is not in a field, selected and copied: a short conversation whose messages are
//! selectable all the way through, a reply in Markdown among them.

use weft::{Align, Cx, Justify, Theme, col, row, text};

use crate::Gallery;
use crate::kit::{Kind, View, button, caption, section};

/// The reply: paragraphs, a list in a list, a table and a fence, so that a copy has something to
/// say for each.
pub const CHAT_REPLY: &str = r#"Sure. A selection is **two positions**, not a pair of nodes, so it keeps its place when rows are dropped:

- the *anchor* is where the press began
- the *focus* is where the pointer is now
  - it moves when you drag
  - or when you press Shift and click

| Part | Kept as |
|------|---------|
| anchor | a path and an offset |
| focus | the same |

Copying gives the words, and the Markdown copy gives the source:

```rust
let words = rt.selected_text();
```

More in [the docs](https://example.org/selection)."#;

/// One message of the person talking.
fn said(t: &Theme, key: &str, words: &str) -> View {
    let c = &t.colors;
    row().justify(Justify::End).child(
        col()
            .w(400.0)
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .fill(c.sunken)
            .radius(t.radii.large)
            .child(text(words).key(key).color(c.text_body)),
    )
}

pub fn selection(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let bar = row()
        .gap(t.spacing.s2)
        .align(Align::Center)
        .child(button(
            cx,
            "sel-copy",
            "Copy",
            Kind::Secondary,
            false,
            |_: &mut Gallery, a| a.copy_selection(),
        ))
        .child(button(
            cx,
            "sel-copy-md",
            "Copy as Markdown",
            Kind::Secondary,
            false,
            |_: &mut Gallery, a| a.copy_selection_markdown(),
        ));
    // Selectable once, around the whole conversation; the buttons are outside it.
    let talk = col()
        .key("talk")
        .gap(t.spacing.s4)
        .selectable()
        .child(said(
            t,
            "talk-q1",
            "How does a selection keep its place while rows come and go?",
        ))
        .child(s.chat.view(cx))
        .child(said(t, "talk-q2", "Thanks, that is what I needed to know."));
    section(
        t,
        "A conversation",
        col()
            .gap(t.spacing.s3)
            .child(bar)
            .child(talk)
            .child(caption(
                t,
                "Drag across messages, double-click a word, triple-click a paragraph, Shift+click to extend, Cmd+A for all of it, Cmd+C to copy.",
            )),
    )
}
