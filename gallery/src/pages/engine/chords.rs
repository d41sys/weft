//! Shortcuts: the window's chords, which run with the focus anywhere, and a list with chords of
//! its own, which run only while the focus is inside it and come before the window's; and how
//! many clicks a press was.

use weft::{Act, Align, Cx, Justify, Role, Shortcuts, col, row, text};

use super::parts::{Kind, View, button, caption, section};
use crate::App;

/// The list's own chords: `mod+n` is the window's New as well, and inside the list it wins.
fn list_chords() -> Shortcuts<App> {
    let say = |what: &'static str| {
        move |s: &mut App, _: &mut Act| s.engine.scoped_last = what.to_string()
    };
    Shortcuts::new()
        .bind("mod+n", "list-new", say("New row"))
        .bind("mod+k", "list-find", say("Find in the list"))
}

/// A chord and what it does, on one line.
fn line(cx: &Cx, chord: &str, what: &str) -> View {
    let t = cx.theme();
    row()
        .gap(t.spacing.s3)
        .child(
            text(chord.to_string())
                .w(48.0)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(t.colors.text_strong),
        )
        .child(
            text(what.to_string())
                .font_size(t.text.sm.size)
                .color(t.colors.text_body),
        )
}

fn last(cx: &Cx, key: &str, what: &str) -> View {
    let t = cx.theme();
    text(format!(
        "Last: {}",
        if what.is_empty() { "nothing" } else { what }
    ))
    .key(key)
    .font_size(t.text.sm.size)
    .color(t.colors.text_muted)
}

fn window(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let chord = |id: &str| cx.shortcut(id).unwrap_or("-").to_string();
    section(
        t,
        "For the window",
        col()
            .gap(t.spacing.s2)
            .child(line(cx, &chord("new"), "New"))
            .child(line(cx, &chord("open"), "Open"))
            .child(line(cx, &chord("grid"), "Toggle the grid"))
            .child(line(cx, &chord("settings"), "Settings"))
            .child(line(cx, &chord("notes"), "Notes window"))
            .child(row().pad_xy(0.0, t.spacing.s2).child(button(
                cx,
                "outside-button",
                "Outside the list",
                Kind::Secondary,
                false,
                |_, _| {},
            )))
            .child(last(cx, "window-last", &s.engine.last))
            .child(
                caption(
                    t,
                    format!(
                        "All of them are in the menu bar. View, Grid is {}.",
                        if s.engine.grid {
                            "checked"
                        } else {
                            "not checked"
                        }
                    ),
                )
                .key("menu-note"),
            )
            .child(caption(
                t,
                "Runtime::set_shortcuts: they run wherever the focus is, and with none.",
            )),
    )
}

fn list(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let table = list_chords();
    let chord = |id: &str| table.label(id).unwrap_or_default();
    let (new, find) = (chord("list-new"), chord("list-find"));
    section(
        t,
        "For a part of the window",
        col()
            .gap(t.spacing.s2)
            .child(line(cx, &new, "New row"))
            .child(line(cx, &find, "Find in the list"))
            .child(
                col()
                    .key("scoped-list")
                    .gap(t.spacing.s2)
                    .align(Align::Start)
                    .pad(t.spacing.s3)
                    .radius(t.radii.medium)
                    .border(1.0, c.line_strong)
                    .fill(c.sunken)
                    .child(button(
                        cx,
                        "list-row-1",
                        "First row",
                        Kind::Quiet,
                        false,
                        |_, _| {},
                    ))
                    .child(button(
                        cx,
                        "list-row-2",
                        "Second row",
                        Kind::Quiet,
                        false,
                        |_, _| {},
                    ))
                    .shortcuts(table),
            )
            .child(last(cx, "scoped-last", &s.engine.scoped_last))
            .child(caption(
                t,
                "El::shortcuts: they run only while the focus is in the list, before the window's.",
            )),
    )
}

/// A box that tells how many clicks it was given.
fn clicks(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    section(
        t,
        "Clicks",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .key("tap-area")
                    .role(Role::Button)
                    .label("Click area")
                    .focusable()
                    .h(48.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(text("Click or double-click here").color(c.text_body))
                    .on_press_with(|s: &mut App, a: &mut Act| {
                        s.engine.taps = format!("Click {}", a.clicks());
                    })
                    .on_double_click(|s: &mut App| s.engine.taps = "Double-click".into()),
            )
            .child(text(s.engine.taps.clone()).key("taps").color(c.text_muted))
            .child(caption(
                t,
                "Act::clicks counts the presses that come close together in one place.",
            )),
    )
}

pub fn shortcuts(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    row()
        .gap(t.spacing.s4)
        .align(Align::Start)
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(t.spacing.s4)
                .child(window(s, cx))
                .child(clicks(s, cx)),
        )
        .child(col().grow(1.0).w(0.0).child(list(s, cx)))
}
