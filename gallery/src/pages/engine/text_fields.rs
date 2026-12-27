//! What a field tells and takes: the caret and the selection read back and set by the app, a
//! field that cannot be changed, a limit in graphemes, and marks in the text.

use weft::{Align, Cx, Theme, col, row, text_area, text_field};

use super::parts::{Kind, View, button, caption, input, section, tag};
use crate::App;

/// A field with the label it goes by under it.
fn labelled(t: &Theme, name: &str, field: View) -> View {
    col().gap(t.spacing.s1).child(field).child(tag(t, name))
}

fn caret(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let hello = match &s.engine.greeting {
        Some(name) if !name.is_empty() => format!("Hello, {name}."),
        Some(_) => "Nobody to greet yet.".to_string(),
        None => "Press Enter to say hello.".to_string(),
    };
    let readout = match s.engine.caret {
        Some(sel) if sel.is_empty() => format!("Caret at byte {}", sel.caret()),
        Some(sel) => format!("Selected bytes {} to {}", sel.start(), sel.end()),
        None => "Focus the field to see its caret.".to_string(),
    };
    section(
        t,
        "Caret and selection",
        col()
            .gap(t.spacing.s3)
            .child(labelled(
                t,
                "on_select tells the caret; Enter submits",
                input(
                    t,
                    text_field("name")
                        .placeholder("Your name")
                        .value(&s.engine.name)
                        .on_change(|s: &mut App, _, v| s.engine.name = v.to_string())
                        .on_select(|s: &mut App, _, sel| s.engine.caret = Some(sel))
                        .on_submit(|s: &mut App, _| {
                            s.engine.greeting = Some(s.engine.name.trim().to_string())
                        }),
                ),
            ))
            .child(caption(t, readout).key("caret-readout"))
            .child(caption(t, hello).key("greeting"))
            .child(
                row()
                    .gap(t.spacing.s2)
                    .child(button(
                        cx,
                        "fill-end",
                        "Fill, caret at the end",
                        Kind::Secondary,
                        false,
                        |s, a| {
                            s.engine.name = "Ada Lovelace".to_string();
                            a.set_caret("name", s.engine.name.len());
                        },
                    ))
                    .child(button(
                        cx,
                        "fill-surname",
                        "Fill, select the surname",
                        Kind::Secondary,
                        false,
                        |s, a| {
                            s.engine.name = "Ada Lovelace".to_string();
                            a.set_selection("name", 4, s.engine.name.len());
                            a.focus("name");
                        },
                    )),
            )
            .child(caption(
                t,
                "Act::set_caret and set_selection place the caret after the text is set, and \
                 leave the focus where it is unless the handler asks for it.",
            ))
            .child(labelled(
                t,
                "read_only: selects and copies",
                input(
                    t,
                    text_field("read-only")
                        .read_only(true)
                        .value("tiếng Việt, 日本語 and 👍🏽"),
                ),
            ))
            .child(labelled(
                t,
                "max_len(12), counted in graphemes",
                input(
                    t,
                    text_field("short")
                        .max_len(12)
                        .placeholder("At most twelve")
                        .value(&s.engine.short)
                        .on_change(|s: &mut App, _, v| s.engine.short = v.to_string()),
                ),
            )),
    )
}

/// A mention that is a name on the screen and an id in the text, and a link: each one unit.
fn marks(s: &App, t: &Theme) -> View {
    section(
        t,
        "Marks",
        col()
            .gap(t.spacing.s2)
            .child(labelled(
                t,
                "marks: a mention (shown as a name) and a link; the caret goes over each",
                input(
                    t,
                    text_area("marked")
                        .min_rows(2)
                        .value(&s.engine.marked)
                        .marks(&s.engine.note_marks)
                        .on_change(|s: &mut App, _, v| s.engine.marked = v.to_string())
                        .on_marks(|s: &mut App, _, m| s.engine.note_marks = m.to_vec())
                        .on_mark_press(|s: &mut App, _, m, _| {
                            s.engine.note_log = format!("Pressed the {} {}.", m.kind, m.payload);
                        }),
                ),
            ))
            .child(caption(t, s.engine.note_log.clone()).key("marks-readout"))
            .child(caption(
                t,
                "Backspace takes a mark whole, and Copy gives what the text says.",
            )),
    )
}

pub fn text_fields(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    // Two columns, each taking half of what the page has.
    let half = || col().w(0.0).grow(1.0);
    row()
        .gap(t.spacing.s4)
        .align(Align::Start)
        .child(half().child(caret(s, cx)))
        .child(half().child(marks(s, t)))
}
