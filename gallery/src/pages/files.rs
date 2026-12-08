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

fn panels(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    section(
        t,
        "Open and save panels",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(button(
                        cx,
                        "open-panel",
                        "Choose an image…",
                        Kind::Primary,
                        false,
                        |_, a| a.open_panel("image", OpenOptions::new().extensions(["png", "jpg"])),
                    ))
                    .child(button(
                        cx,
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

fn links(cx: &Cx) -> View {
    let t = cx.theme();
    section(
        t,
        "Links",
        row()
            .gap(t.spacing.s3)
            .align(Align::Center)
            .child(button(
                cx,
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
fn windows(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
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
                        cx,
                        "open-notes",
                        "Open notes",
                        Kind::Secondary,
                        false,
                        |s, a| a.open_window(&s.notes),
                    ))
                    .child(button(
                        cx,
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

/// A zone that takes pictures and text and refuses the rest, and what it is given.
fn typed_drop(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let rejected = cx.drop_rejected("typed-zone");
    let c = &t.colors;
    let zone = col()
        .key("typed-zone")
        .role(Role::Group)
        .label("Pictures and text go here")
        .h(80.0)
        .align(Align::Center)
        .justify(Justify::Center)
        .radius(t.radii.large)
        .border(2.0, if rejected { c.danger } else { c.line_strong })
        .fill(c.sunken)
        .accepts_drop(|p| match p {
            weft::DropPayload::Text(_) => Some(weft::DropAction::Copy),
            weft::DropPayload::Picture(_) => Some(weft::DropAction::Link),
            weft::DropPayload::Files(f)
                if f.iter().all(|f| f.extension().is_some_and(|e| e == "png")) =>
            {
                Some(weft::DropAction::Copy)
            }
            _ => None,
        })
        .on_drop(|s: &mut Gallery, ev| {
            if ev.phase == weft::DropPhase::Drop {
                s.typed = match &ev.payload {
                    weft::DropPayload::Text(t) => format!("Text ({:?}): {t}", ev.action),
                    weft::DropPayload::Picture(_) => format!("Picture ({:?})", ev.action),
                    weft::DropPayload::Files(f) => {
                        format!("{} png file(s) ({:?})", f.len(), ev.action)
                    }
                    weft::DropPayload::Url(u) => format!("Address: {u}"),
                };
            }
        })
        .child(text("Pictures and text go here").color(c.text_strong))
        .child(if rejected {
            tag(t, "This drop is not accepted").key("typed-drop-hint")
        } else {
            tag(t, "an address or another kind of file is refused")
        });
    section(
        t,
        "Typed drops",
        col()
            .gap(t.spacing.s3)
            .child(zone)
            .child(
                text(if s.typed.is_empty() {
                    "Nothing given yet".to_string()
                } else {
                    s.typed.clone()
                })
                .key("typed")
                .font_size(t.text.sm.size)
                .color(c.text_body),
            )
            .child(caption(
                t,
                "on_drop says what the payload is and the action the element gives it; \
                 accepts_drop refuses what it does not take, and the zone can show it.",
            )),
    )
}

/// Taking a picture out of the window, showing a file in the file manager, and the file icon.
fn taking_out(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let chip = |key: &str, label: &str| {
        row()
            .key(key.to_string())
            .role(Role::Group)
            .label(label.to_string())
            .pad(t.spacing.s2)
            .radius(t.radii.medium)
            .border(1.0, t.colors.line)
            .child(text(label.to_string()).font_size(t.text.sm.size))
    };
    section(
        t,
        "Out of the window",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(chip("drag-file", "Drag this file out").draggable_file("/tmp/notes.txt"))
                    .child(chip("drag-picture", "Drag this picture out").draggable_image(&s.swatch)),
            )
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(button(cx, "reveal", "Show in the file manager", Kind::Secondary, false, |_, a| {
                        a.reveal_in_file_manager("/tmp/notes.txt")
                    }))
                    .child(button(cx, "open-folder", "Open the folder", Kind::Secondary, false, |_, a| {
                        a.open_folder("/tmp")
                    }))
                    .child(button(cx, "preview", "Preview", Kind::Secondary, false, |_, a| {
                        a.preview_file("/tmp/notes.txt")
                    })),
            )
            .child(caption(
                t,
                "A press that moves on an element with draggable_file or draggable_image starts the \
                 system's drag.",
            )),
    )
}

/// A picture that pinch, smart zoom, a double click, the wheel, the arrow keys and these buttons zoom.
fn zooming(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    section(
        t,
        "Picture view",
        col()
            .gap(t.spacing.s3)
            .child(
                weft::picture_view::<Gallery>(&s.swatch)
                    .key("zoom-view")
                    .size(240.0, 160.0)
                    .label("A colour swatch, zoomable")
                    .radius(t.radii.medium)
                    .border(1.0, t.colors.line)
                    .on_zoom(|s, z| s.zoomed = format!("Zoom {}%", (z.scale * 100.0).round())),
            )
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(button(
                        cx,
                        "zoom-in",
                        "Zoom in",
                        Kind::Secondary,
                        false,
                        |_, a| a.set_zoom("zoom-view", 2.0),
                    ))
                    .child(button(
                        cx,
                        "zoom-reset",
                        "Fit",
                        Kind::Secondary,
                        false,
                        |_, a| a.reset_zoom("zoom-view"),
                    ))
                    .child(button(
                        cx,
                        "copy-picture",
                        "Copy picture",
                        Kind::Secondary,
                        false,
                        |s, a| a.copy_picture(&s.swatch),
                    )),
            )
            .child(caption(t, s.zoomed.clone()).key("zoom-state")),
    )
}

pub fn files(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    col()
        .gap(t.spacing.s4)
        .child(drop_zone(s, t))
        .child(panels(s, cx))
        .child(preview(s, cx))
        .child(typed_drop(s, cx))
        .child(taking_out(s, cx))
        .child(zooming(s, cx))
        .child(
            row()
                .gap(t.spacing.s4)
                .child(
                    col()
                        .grow(1.0)
                        .w(0.0)
                        .gap(t.spacing.s4)
                        .child(links(cx))
                        .child(windows(s, cx)),
                )
                .child(col().grow(1.0).w(0.0).child(shortcuts(s, cx))),
        )
        .child(super::notifications(s, cx))
        .child(super::secrets(s, cx))
        .child(super::lifecycle(s, cx))
        .child(super::chrome(s, cx))
}
