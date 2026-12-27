//! The second window of the gallery: a notes pad with its own state and view, opened from the
//! Files page (or by the hot key) and closed on its own.

use weft::{Align, Cx, El, Window, col, row, text, text_area};

/// What the notes window keeps: it is not part of the gallery's state.
pub struct Notes {
    pub text: String,
}

fn view(s: &Notes, cx: &Cx) -> El<Notes> {
    let t = cx.theme();
    let c = &t.colors;
    col()
        .fill(c.page)
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .child(
            text("Notes")
                .font_size(t.text.lg.size)
                .weight(t.text.weight.bold)
                .color(c.text_strong),
        )
        .child(
            text_area("notes-text")
                .grow(1.0)
                .h(0.0)
                .min_rows(4)
                .placeholder("Its own state: nothing here is in the gallery's")
                .value(&s.text)
                .on_change(|s: &mut Notes, _, v| s.text = v.to_string())
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .fill(c.raised)
                .border(1.0, c.line_strong)
                .radius(t.radii.medium)
                .font_size(t.text.md.size)
                .color(c.text_strong),
        )
        .child(
            row()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(
                    text(format!("{} characters", s.text.chars().count()))
                        .key("notes-count")
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                )
                .child(row().grow(1.0))
                .child(
                    row()
                        .key("notes-close")
                        .role(weft::Role::Button)
                        .label("Close")
                        .h(32.0)
                        .pad_xy(t.spacing.s4, 0.0)
                        .align(Align::Center)
                        .radius(t.radii.medium)
                        .fill(c.accent)
                        .hover_fill(c.accent_hover)
                        .cursor(weft::Cursor::Pointer)
                        .focusable()
                        .focus_ring(c.focus_ring)
                        .on_press_with(|_: &mut Notes, a| a.close())
                        .child(
                            text("Close")
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.semibold)
                                .color(c.on_accent),
                        ),
                ),
        )
}

/// The window, not open yet.
pub fn window() -> Window<Notes> {
    Window::new(
        "Notes",
        (360.0, 260.0),
        Notes {
            text: String::new(),
        },
        view,
    )
}
