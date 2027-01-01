//! An item of the app's own in the menu of selected text (`El::selection_action`).

use weft::{Act, Cx, col, text};
use weft_kit::{ContextMenu, MenuOption};

use super::parts::{View, caption, section};
use super::selection::said;
use crate::App;

/// The reply that can be quoted: a bold word, a list and code.
pub const REPLY: &str = r#"Quote the **exact** words you mean:

- an item of a list
- or a line of code

```rust
let quote = "as it was written";
```"#;

/// Messages that add an item to the menu of what is selected in them, in a pane that has a menu
/// of its own.
pub fn quoting(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let quoted = s.engine.quoted.as_deref();
    let quote = |s: &mut App, _: &mut Act, words: &str| s.engine.quoted = Some(words.to_string());
    let messages = col()
        .key("quote-pane")
        .w_full()
        .gap(t.spacing.s4)
        .selectable()
        .child(
            said(t, "quote-q", "How do I say which part I mean?")
                .key("quote-asked")
                .selection_action("Quote", quote),
        )
        .child(
            col()
                .key("quote-reply")
                .selection_action("Quote", quote)
                .child(s.engine.quotable.view(cx)),
        )
        .child(caption(t, "Ada joined the conversation.").key("quote-notice"));
    let pane = ContextMenu::new("quote", messages)
        .items(vec![
            MenuOption::new("Clear the quote")
                .disabled(quoted.is_none())
                .on_press(|s: &mut App, _| s.engine.quoted = None),
        ])
        .bind(&s.engine.quote_menu, |s: &mut App| &mut s.engine.quote_menu)
        .build(cx);
    section(
        t,
        "Quote a message",
        col()
            .gap(t.spacing.s3)
            .child(pane)
            .child(
                col()
                    .w_full()
                    .pad_xy(t.spacing.s3, t.spacing.s2)
                    .fill(t.colors.sunken)
                    .radius(t.radii.large)
                    .child(
                        text(quoted.unwrap_or("Nothing quoted yet."))
                            .key("quoted")
                            .color(if quoted.is_some() {
                                t.colors.text_body
                            } else {
                                t.colors.text_muted
                            }),
                    ),
            )
            .child(caption(
                t,
                "Select words in one message and right-click them: Quote hands them to the app \
                 as they read. Across two messages, on the notice, or beside the selection, the pane \
                 opens its own menu.",
            )),
    )
}
