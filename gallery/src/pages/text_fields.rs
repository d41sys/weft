//! Fields of one line and of many: placeholder, a field that cannot be changed and one that is
//! off, an area that grows with its text, and a message box that sends on Enter.

use weft::{Align, Cx, Theme, col, row, text, text_area, text_field};

use crate::kit::{Kind, View, button, caption, input, section, tag};
use crate::{Gallery, Page};

/// A field with the label it goes by under it.
fn labelled(t: &Theme, name: &str, field: View) -> View {
    col().gap(t.spacing.s1).child(field).child(tag(t, name))
}

fn lines(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let hello = match &s.greeting {
        Some(name) if !name.is_empty() => format!("Hello, {name}."),
        Some(_) => "Nobody to greet yet.".to_string(),
        None => "Press Enter to say hello.".to_string(),
    };
    section(
        t,
        "One line",
        col()
            .gap(t.spacing.s3)
            .child(labelled(
                t,
                "text_field with a placeholder; Enter submits",
                input(
                    t,
                    text_field("name")
                        .placeholder("Your name")
                        .value(&s.name)
                        .on_change(|s: &mut Gallery, _, v| s.name = v.to_string())
                        .on_submit(|s: &mut Gallery, _| {
                            s.greeting = Some(s.name.trim().to_string())
                        }),
                ),
            ))
            .child(caption(t, hello).key("greeting"))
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
                "disabled",
                input(t, text_field("off").disabled(true).value("Not for editing")),
            ))
            .child(labelled(
                t,
                "max_len(12), counted in graphemes",
                input(
                    t,
                    text_field("short")
                        .max_len(12)
                        .placeholder("At most twelve")
                        .value(&s.short)
                        .on_change(|s: &mut Gallery, _, v| s.short = v.to_string()),
                ),
            ))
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
                            s.name = "Ada Lovelace".to_string();
                            a.set_caret("name", s.name.len());
                        },
                    ))
                    .child(button(
                        cx,
                        "fill-surname",
                        "Fill, select the surname",
                        Kind::Secondary,
                        false,
                        |s, a| {
                            s.name = "Ada Lovelace".to_string();
                            a.set_selection("name", 4, s.name.len());
                            a.focus("name");
                        },
                    )),
            )
            .child(caption(
                t,
                "Act::set_caret and set_selection place the caret after the text is set, and \
                 leave the focus where it is unless the handler asks for it.",
            )),
    )
}

fn password(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let shown = s.show_password;
    section(
        t,
        "A secret",
        col()
            .gap(t.spacing.s2)
            .child(
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(input(
                        t,
                        text_field("password")
                            .w(0.0)
                            .grow(1.0)
                            .masked(!shown)
                            .placeholder("Password")
                            .value(&s.password)
                            .on_change(|s: &mut Gallery, _, v| s.password = v.to_string()),
                    ))
                    .child(button(
                        cx,
                        "show-password",
                        if shown { "Hide" } else { "Show" },
                        Kind::Secondary,
                        false,
                        |s, _| s.show_password = !s.show_password,
                    )),
            )
            .child(caption(
                t,
                "masked: dots, no copy or cut, no input method. The app drives the toggle.",
            )),
    )
}

fn grows(s: &Gallery, t: &Theme) -> View {
    section(
        t,
        "Many lines",
        col()
            .gap(t.spacing.s2)
            .child(labelled(
                t,
                "text_area: two rows to five, then it scrolls",
                input(
                    t,
                    text_area("bio")
                        .min_rows(2)
                        .max_rows(5)
                        .placeholder("A few words about you")
                        .value(&s.bio)
                        .on_change(|s: &mut Gallery, _, v| s.bio = v.to_string()),
                ),
            ))
            .child(caption(
                t,
                "Enter starts a line; Cmd+Enter submits. Undo is Cmd+Z.",
            )),
    )
}

fn message(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let sent = if s.messages.is_empty() {
        caption(t, "Nothing sent yet.").key("sent-log")
    } else {
        col()
            .key("sent-log")
            .gap(t.spacing.s1)
            .children(s.messages.iter().enumerate().map(|(i, m)| {
                text(m.clone())
                    .key(format!("sent-{i}"))
                    .font_size(t.text.sm.size)
                    .color(c.text_body)
            }))
    };
    section(
        t,
        "A message box",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s2)
                    .align(Align::End)
                    .child(input(
                        t,
                        text_area("message")
                            .w(0.0)
                            .grow(1.0)
                            .min_rows(1)
                            .max_rows(4)
                            .submit_on_enter(true)
                            .placeholder("Write a message")
                            .value(&s.draft)
                            .on_change(|s: &mut Gallery, _, v| s.draft = v.to_string())
                            .on_submit(|s: &mut Gallery, a| s.send(a)),
                    ))
                    .child(button(
                        cx,
                        "send",
                        "Send",
                        Kind::Primary,
                        s.draft.trim().is_empty(),
                        |s, a| s.send(a),
                    )),
            )
            .child(caption(t, "Enter sends; Shift+Enter starts a new line."))
            .child(sent),
    )
}

/// The caret and selection read back from a field, and an area the user drags taller.
fn inspected(s: &Gallery, t: &Theme) -> View {
    let readout = match s.caret {
        Some(sel) if sel.is_empty() => format!("Caret at byte {}", sel.caret()),
        Some(sel) => format!("Selected bytes {} to {}", sel.start(), sel.end()),
        None => "Focus the field to see its caret.".to_string(),
    };
    section(
        t,
        "Caret read-back and a resizable area",
        col()
            .gap(t.spacing.s2)
            .child(labelled(
                t,
                "on_select: the caret and the selection",
                input(
                    t,
                    text_field("probe")
                        .value(&s.probe)
                        .on_change(|s: &mut Gallery, _, v| s.probe = v.to_string())
                        .on_select(|s: &mut Gallery, _, sel| s.caret = Some(sel)),
                ),
            ))
            .child(caption(t, readout).key("caret-readout"))
            .child(labelled(
                t,
                "resizable: drag the corner, between 70 and 160 px",
                input(
                    t,
                    text_area("resizable")
                        .value(&s.area)
                        .placeholder("Drag the corner handle")
                        .resizable(70.0, 160.0)
                        .on_change(|s: &mut Gallery, _, v| s.area = v.to_string()),
                ),
            )),
    )
}

/// A mention that is a name on the screen and an id in the text, and a link: each one unit.
fn marks(s: &Gallery, t: &Theme) -> View {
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
                        .value(&s.marked)
                        .marks(&s.note_marks)
                        .on_change(|s: &mut Gallery, _, v| s.marked = v.to_string())
                        .on_marks(|s: &mut Gallery, _, m| s.note_marks = m.to_vec())
                        .on_mark_press(|s: &mut Gallery, _, m, _| {
                            s.note_log = format!("Pressed the {} {}.", m.kind, m.payload);
                        }),
                ),
            ))
            .child(caption(t, s.note_log.clone()).key("marks-readout"))
            .child(caption(
                t,
                "Backspace takes a mark whole, and Copy gives what the text says.",
            )),
    )
}

pub fn text_fields(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    debug_assert_eq!(s.page, Page::TextFields);
    // Two columns, each taking half of what the page has.
    let half = || col().w(0.0).grow(1.0).gap(t.spacing.s4);
    row()
        .gap(t.spacing.s4)
        .align(Align::Start)
        .child(
            half()
                .child(lines(s, cx))
                .child(password(s, cx))
                .child(marks(s, t)),
        )
        .child(
            half()
                .child(grows(s, t))
                .child(message(s, cx))
                .child(inspected(s, t)),
        )
}
