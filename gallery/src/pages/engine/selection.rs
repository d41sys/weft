//! Text that is not in a field, selected and copied: a short conversation whose messages are
//! selectable all the way through, a reply in Markdown among them.

use weft::{Align, Cx, Justify, Theme, col, el, row, text};

use super::parts::{Kind, View, button, caption, samples, section, switch, tag};
use crate::App;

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
pub(super) fn said(t: &Theme, key: &str, words: &str) -> View {
    let c = &t.colors;
    row().justify(Justify::End).child(
        col()
            .w_full()
            .max_w(400.0)
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .fill(c.sunken)
            .radius(t.radii.large)
            .child(text(words).key(key).color(c.text_body)),
    )
}

pub fn selection(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let bar = samples(cx)
        .gap(t.spacing.s2)
        .align(Align::Center)
        .unselectable()
        .child(button(
            cx,
            "sel-copy",
            "Copy",
            Kind::Secondary,
            false,
            |_: &mut App, a| a.copy_selection(),
        ))
        .child(button(
            cx,
            "sel-copy-md",
            "Copy as Markdown",
            Kind::Secondary,
            false,
            |_: &mut App, a| a.copy_selection_markdown(),
        ))
        // Where the bar wraps, the switch starts a line as the buttons do.
        .children((!crate::narrow(cx)).then(|| el().grow(1.0)))
        .child(
            row()
                .gap(t.spacing.s2)
                .align(Align::Center)
                .child(switch(
                    cx,
                    "sel-caret",
                    "Caret browsing",
                    s.engine.caret_browsing,
                    |s: &mut App, a| {
                        s.engine.caret_browsing = !s.engine.caret_browsing;
                        a.set_caret_browsing(s.engine.caret_browsing);
                    },
                ))
                .child(
                    text("Caret browsing")
                        .font_size(t.text.sm.size)
                        .color(t.colors.text_body),
                )
                .child(
                    tag(t, if s.engine.caret_browsing { "On" } else { "Off" })
                        .key("sel-caret-state"),
                ),
        );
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
        .child(s.engine.chat.view(cx))
        .child(said(t, "talk-q2", "Thanks, that is what I needed to know."));
    section(
        t,
        "A conversation",
        col().gap(t.spacing.s3).child(bar).child(talk).child(
            caption(
                t,
                "Drag across messages, double-click a word, triple-click a paragraph, \
                     Shift+click to extend, Cmd+A for all of it, Cmd+C to copy. Turn on Caret \
                     browsing to move and select with the arrow keys.",
            )
            .unselectable(),
        ),
    )
}

#[cfg(test)]
mod tests {
    use weft::{KeyEvent, Mods, Runtime};

    use crate::{App, catalog, view};

    #[test]
    fn caret_browsing_switch_toggles_mode_and_selects_with_keyboard() {
        let state = App::new(catalog::find("engine-selection").expect("the page"));
        let mut rt = Runtime::new(state, view, (1100.0, 800.0), 1.0, false);
        rt.frame();
        assert!(!rt.caret_browsing());

        assert!(rt.press_key("sel-caret"));
        rt.frame();
        assert!(rt.caret_browsing());

        let shift = Mods {
            shift: true,
            ctrl: false,
            alt: false,
            cmd: false,
        };
        for _ in 0..4 {
            assert!(rt.key_down(&KeyEvent {
                key: "ArrowRight".to_string(),
                mods: shift,
                repeat: false,
            }));
        }
        assert!(
            rt.selected_text().is_some_and(|s| !s.is_empty()),
            "Shift+ArrowRight selects text when caret browsing is enabled"
        );

        assert!(rt.press_key("sel-caret"));
        rt.frame();
        assert!(!rt.caret_browsing());
    }
}
