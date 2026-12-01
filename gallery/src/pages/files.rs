//! Files and links: a place to drop files from the system, its open and save panels, a link
//! handed to the default handler, and the app's shortcuts.

use weft::{
    Align, Cx, ImageFit, Justify, OpenOptions, PictureState, Role, SaveOptions, Theme, col, image,
    row, text,
};

use crate::Gallery;
use crate::kit::{Kind, View, button, caption, section, tag};

fn drop_zone(s: &Gallery, t: &Theme) -> View {
    let c = &t.colors;
    let over = s.dropping;
    let mut zone = col()
        .key("drop-zone")
        .role(Role::Group)
        .label("Drop files here")
        .h(120.0)
        .align(Align::Center)
        .justify(Justify::Center)
        .gap(t.spacing.s1)
        .radius(t.radii.large)
        .border(2.0, if over { c.accent } else { c.line_strong })
        .fill(if over { c.selection } else { c.sunken })
        .on_drop_with(|s: &mut Gallery, _, ev| match ev.phase {
            weft::DropPhase::Enter => s.dropping = true,
            weft::DropPhase::Leave => s.dropping = false,
            weft::DropPhase::Drop => {
                s.dropped = ev
                    .paths
                    .iter()
                    .filter_map(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .collect();
            }
        });
    zone = zone.child(
        text(if over {
            "Let go to drop"
        } else {
            "Drop files here"
        })
        .font_size(t.text.md.size)
        .weight(t.text.weight.medium)
        .color(c.text_strong),
    );
    zone = zone.child(tag(t, "from Finder, onto the window"));
    section(
        t,
        "Dropped files",
        col().gap(t.spacing.s3).child(zone).child(
            text(if s.dropped.is_empty() {
                "Nothing dropped yet".to_string()
            } else {
                format!("Dropped: {}", s.dropped.join(", "))
            })
            .key("dropped")
            .font_size(t.text.sm.size)
            .color(c.text_body),
        ),
    )
}

fn panels(s: &Gallery, t: &Theme) -> View {
    section(
        t,
        "Open and save panels",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(button(
                        t,
                        "open-panel",
                        "Choose an image…",
                        Kind::Primary,
                        false,
                        |_, a| a.open_panel("image", OpenOptions::new().extensions(["png", "jpg"])),
                    ))
                    .child(button(
                        t,
                        "save-panel",
                        "Save as…",
                        Kind::Secondary,
                        false,
                        |_, a| a.save_panel("export", SaveOptions::new().name("notes.txt")),
                    )),
            )
            .child(
                text(if s.chosen.is_empty() {
                    "No choice yet"
                } else {
                    &s.chosen
                })
                .key("chosen")
                .font_size(t.text.sm.size)
                .color(t.colors.text_body),
            )
            .child(caption(
                t,
                "The panel is the system's and the call returns at once; the answer comes back \
                 to the app later, or says the person cancelled.",
            )),
    )
}

fn links(t: &Theme) -> View {
    section(
        t,
        "Links",
        row()
            .gap(t.spacing.s3)
            .align(Align::Center)
            .child(button(
                t,
                "open-link",
                "Open the website",
                Kind::Secondary,
                false,
                |_, a| a.open_url("https://example.com"),
            ))
            .child(caption(t, "Handed to the default handler for the address.")),
    )
}

/// A second window with its own state, and a chord that works in any program.
fn windows(s: &Gallery, t: &Theme) -> View {
    let open = s.notes.is_open();
    let hotkey = match &s.hotkey {
        Some(chord) => format!(
            "{chord} opens it from any program ({} times so far).",
            s.hotkey_presses
        ),
        None => "No hot key here: it needs the app in a window, and a chord nothing else holds."
            .to_string(),
    };
    section(
        t,
        "Windows",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(button(
                        t,
                        "open-notes",
                        "Open notes",
                        Kind::Secondary,
                        false,
                        |s, a| a.open_window(&s.notes),
                    ))
                    .child(button(
                        t,
                        "close-notes",
                        "Close it",
                        Kind::Quiet,
                        !open,
                        |s, a| a.close_window(s.notes.id()),
                    ))
                    .child(
                        text(if open { "Notes: open" } else { "Notes: closed" })
                            .key("notes-state")
                            .font_size(t.text.sm.size)
                            .color(t.colors.text_body),
                    ),
            )
            .child(caption(t, hotkey).key("hotkey-state")),
    )
}

fn shortcuts(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let line = |id: &str, what: &str| {
        row()
            .gap(t.spacing.s3)
            .child(
                text(cx.shortcut(id).unwrap_or("-").to_string())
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
    };
    section(
        t,
        "Shortcuts",
        col()
            .gap(t.spacing.s2)
            .child(line("new", "New"))
            .child(line("open", "Open"))
            .child(line("grid", "Toggle the grid"))
            .child(line("settings", "Settings"))
            .child(line("notes", "Notes window"))
            .child(
                caption(
                    t,
                    format!(
                        "All of them are in the menu bar. View, Grid is {}.",
                        if s.grid { "checked" } else { "not checked" }
                    ),
                )
                .key("menu-note"),
            )
            .child(
                text(format!(
                    "Last: {}",
                    if s.last.is_empty() {
                        "nothing"
                    } else {
                        &s.last
                    }
                ))
                .key("shortcut-last")
                .font_size(t.text.sm.size)
                .color(t.colors.text_muted),
            ),
    )
}

/// A picture decoded off the main thread, placed three ways in a square box.
fn preview(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let said = match cx.picture(&s.swatch) {
        PictureState::Loading => "Decoding…".to_string(),
        PictureState::Ready { width, height } => format!("Decoded: {width} x {height} px"),
        PictureState::Failed(why) => format!("Could not be shown: {why}"),
    };
    let boxed = |key: &str, name: &str, fit: ImageFit| {
        col()
            .gap(t.spacing.s1)
            .align(Align::Start)
            .child(
                image(&s.swatch)
                    .key(key)
                    .label("A colour swatch")
                    .size(96.0, 96.0)
                    .fit(fit)
                    .radius(t.radii.medium)
                    .border(1.0, c.line),
            )
            .child(tag(t, name))
    };
    section(
        t,
        "Images",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s4)
                    .child(boxed("image-contain", "contain", ImageFit::Contain))
                    .child(boxed("image-cover", "cover", ImageFit::Cover))
                    .child(boxed("image-fill", "fill", ImageFit::Fill)),
            )
            .child(caption(t, said).key("image-state")),
    )
}

pub fn files(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    col()
        .gap(t.spacing.s4)
        .child(drop_zone(s, t))
        .child(panels(s, t))
        .child(preview(s, cx))
        .child(
            row()
                .gap(t.spacing.s4)
                .child(
                    col()
                        .grow(1.0)
                        .w(0.0)
                        .gap(t.spacing.s4)
                        .child(links(t))
                        .child(windows(s, t)),
                )
                .child(col().grow(1.0).w(0.0).child(shortcuts(s, cx))),
        )
        .child(super::notifications(s, t))
        .child(super::secrets(s, t))
        .child(super::lifecycle(s, t))
        .child(super::chrome(s, cx))
}
