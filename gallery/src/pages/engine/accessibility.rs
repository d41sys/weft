//! What a screen reader gets from the elements that are drawn on this page.

use weft::{Align, Cx, Live, Role, col, list, rich, row, span, text, text_field};
use weft_kit::Switch;

use super::parts::{Kind, View, button, caption, input, section};
use crate::App;

const NAME: &str = "Ada Lovelace";
const REPLY: [&str; 3] = [
    "No reply yet.",
    "The report is ready.",
    "The report is ready. Two files were checked.",
];
const ROW_COUNT: usize = 10_000;
const JUMP_ROW: usize = 7001;

/// The controls and messages on the accessibility page.
pub(crate) struct Accessibility {
    receipts: bool,
    name: String,
    part: usize,
    disconnected: bool,
}

impl Default for Accessibility {
    fn default() -> Self {
        Self {
            receipts: true,
            name: NAME.into(),
            part: 0,
            disconnected: false,
        }
    }
}

/// A switch, a paragraph with styled runs, a field, two live regions and a virtual list.
pub(crate) fn accessibility(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let a = &s.engine.a11y;
    col()
        .grow(1.0)
        .h(0.0)
        .gap(t.spacing.s3)
        .scroll_y()
        .child(section(
            t,
            "Controls and text",
            col()
                .gap(t.spacing.s2)
                .child(
                    Switch::new("a11y-receipts", "Read receipts")
                        .on(a.receipts)
                        .on_change(|s: &mut App, _, on| s.engine.a11y.receipts = on)
                        .build(cx),
                )
                .child(
                    rich([
                        span("A screen reader reads this paragraph as "),
                        span("one node").weight(t.text.weight.bold),
                        span(". The line can wrap and some words can be bold, but the sentence is still read in order."),
                    ])
                    .key("a11y-paragraph")
                    .max_w(520.0)
                    .font_size(t.text.md.size)
                    .color(t.colors.text_body),
                )
                .child(caption(t, "Contact name"))
                .child(
                    row()
                        .max_w(520.0)
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .child(input(
                            t,
                            text_field("a11y-name")
                                .w(0.0)
                                .grow(1.0)
                                .label("Contact name")
                                .value(&a.name)
                                .on_change(|s: &mut App, _, value| s.engine.a11y.name = value.into()),
                        ))
                        .child(button(
                            cx,
                            "a11y-select",
                            "Fill and select surname",
                            Kind::Secondary,
                            false,
                            |s, act| {
                                s.engine.a11y.name = NAME.into();
                                act.set_selection("a11y-name", 4, NAME.len());
                                act.focus("a11y-name");
                            },
                        )),
                ),
        ))
        .child(live_messages(s, cx))
        .child(long_list(cx))
}

fn live_messages(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let a = &s.engine.a11y;
    section(
        t,
        "Live messages",
        col()
            .gap(t.spacing.s2)
            .child(
                row()
                    .gap(t.spacing.s2)
                    .child(button(
                        cx,
                        "a11y-next",
                        "Send next part",
                        Kind::Primary,
                        a.part == REPLY.len() - 1,
                        |s, _| s.engine.a11y.part += 1,
                    ))
                    .child(button(
                        cx,
                        "a11y-reset",
                        "Reset reply",
                        Kind::Secondary,
                        a.part == 0,
                        |s, _| s.engine.a11y.part = 0,
                    ))
                    .child(button(
                        cx,
                        "a11y-connection",
                        if a.disconnected {
                            "Restore connection"
                        } else {
                            "Drop connection"
                        },
                        Kind::Quiet,
                        false,
                        |s, _| s.engine.a11y.disconnected = !s.engine.a11y.disconnected,
                    )),
            )
            .child(
                row()
                    .gap(t.spacing.s2)
                    .child(
                        caption(t, "Polite reply")
                            .w(130.0)
                            .weight(t.text.weight.semibold),
                    )
                    .child(
                        caption(t, REPLY[a.part])
                            .key("a11y-reply")
                            .live(Live::Polite)
                            .color(t.colors.text_body),
                    ),
            )
            .child(
                row()
                    .gap(t.spacing.s2)
                    .child(
                        caption(t, "Assertive status")
                            .w(130.0)
                            .weight(t.text.weight.semibold),
                    )
                    .child(
                        caption(
                            t,
                            if a.disconnected {
                                "Connection lost."
                            } else {
                                "Connection ready."
                            },
                        )
                        .key("a11y-status")
                        .live(Live::Assertive)
                        .color(t.colors.text_body),
                    ),
            ),
    )
}

fn long_list(cx: &Cx) -> View {
    let t = cx.theme();
    section(
        t,
        "Ten thousand rows",
        col()
            .gap(t.spacing.s2)
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        caption(t, "Each row exposes its position in the full list.")
                            .w(0.0)
                            .grow(1.0),
                    )
                    .child(button(
                        cx,
                        "a11y-jump",
                        "Jump to row 7001",
                        Kind::Secondary,
                        false,
                        |_, act| act.scroll_to_row("a11y-rows", JUMP_ROW - 1, Align::Start),
                    )),
            )
            .child(
                col()
                    .h(130.0)
                    .border(1.0, t.colors.line)
                    .radius(t.radii.medium)
                    .clip()
                    .scroll_y()
                    .child(
                        list(
                            "a11y-rows",
                            ROW_COUNT,
                            |i| format!("a11y-row-{}", i + 1),
                            |_: &App, cx: &Cx, i| {
                                let t = cx.theme();
                                let name = format!("Sample row {}", i + 1);
                                text(name.clone())
                                    .role(Role::ListItem)
                                    .label(name)
                                    .font_size(t.text.sm.size)
                                    .color(t.colors.text_body)
                                    .pad_xy(t.spacing.s3, t.spacing.s2)
                                    .fill(if i % 2 == 0 {
                                        t.colors.raised
                                    } else {
                                        t.colors.sunken
                                    })
                            },
                        )
                        .label("Sample rows"),
                    ),
            ),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use weft::{Runtime, announced};

    use super::*;

    fn node<'a>(tree: &'a Value, key: &str) -> Option<&'a Value> {
        if tree["key"] == key {
            return Some(tree);
        }
        tree["children"]
            .as_array()?
            .iter()
            .find_map(|child| node(child, key))
    }

    #[test]
    fn the_page_exposes_one_paragraph_and_the_selected_text_run() {
        let mut rt = Runtime::new(
            App::new(crate::catalog::find("engine-accessibility").expect("the page")),
            crate::view,
            (1100.0, 760.0),
            1.0,
            false,
        );
        rt.set_a11y_active(true);
        assert!(rt.press_key("a11y-select"));
        let tree = rt.a11y_json().expect("the tool has a tree");
        let paragraph = node(&tree, "a11y-paragraph").expect("paragraph");
        assert!(paragraph.get("children").is_none());
        let field = node(&tree, "a11y-name").expect("field");
        let run = &field["children"][0];
        assert_eq!(run["role"], "text-run");
        assert_eq!(run["value"], "Ada Lovelace");
        assert_eq!(
            field["selection"],
            json!({"anchor": [0, 4], "focus": [0, 12]})
        );
    }

    #[test]
    fn the_reply_is_announced_after_it_pauses_and_the_connection_status_is_assertive() {
        let mut rt = Runtime::new(
            App::new(crate::catalog::find("engine-accessibility").expect("the page")),
            crate::view,
            (1100.0, 760.0),
            1.0,
            false,
        );
        rt.a11y_tree_update();
        for _ in 0..2 {
            assert!(rt.press_key("a11y-next"));
            assert!(
                rt.a11y_update()
                    .as_ref()
                    .is_none_or(|u| announced(u).is_empty())
            );
        }
        rt.advance(0.7);
        let update = rt.a11y_update().expect("the reply is announced");
        assert_eq!(
            announced(&update),
            [(
                Live::Polite,
                "The report is ready. Two files were checked.".into()
            )]
        );

        assert!(rt.press_key("a11y-connection"));
        rt.a11y_update();
        rt.advance(0.7);
        let update = rt
            .a11y_update()
            .expect("the connection status is announced");
        assert_eq!(
            announced(&update),
            [(Live::Assertive, "Connection lost.".into())]
        );
    }
}
