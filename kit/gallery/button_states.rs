//! A compact sheet of fixed button appearances alongside live buttons.

use weft::{Cx, El, Role, col, row, text, wrap_row};
use weft_kit::{Button, ButtonPreview, ButtonSize, ButtonVariant};

use crate::Kit;

pub fn view(s: &Kit, cx: &Cx) -> El<Kit> {
    use ButtonPreview as P;
    use ButtonVariant as V;
    let t = cx.theme();
    let variants = [
        ("Neutral", V::Secondary, false, false),
        ("Danger", V::Secondary, true, false),
        ("Warning", V::Warning, false, false),
        ("Contrast", V::Contrast, false, false),
        ("Submit", V::Submit, false, false),
        ("Ghost", V::Ghost, false, false),
        ("Ghost muted", V::GhostMuted, false, false),
        ("Ghost faint", V::GhostFaint, false, false),
        ("Loading", V::Secondary, false, true),
    ];
    let mut sheet = col()
        .key("button-sheet")
        .pad(t.spacing.s5)
        .gap(t.spacing.s2)
        .scroll_y()
        .child(
            text("Button states")
                .role(Role::Heading)
                .font_size(t.text.xl.size)
                .weight(t.text.weight.bold)
                .color(t.colors.text_strong),
        )
        .child(
            text("Use the Default buttons to try pointer and keyboard input. Other states are fixed.")
                .font_size(t.text.sm.size)
                .color(t.colors.text_body),
        )
        .child(
            text(s.button_last.map_or_else(|| "No button pressed".into(), |name| format!("Pressed: {name}")))
                .key("button-last")
                .font_size(t.text.sm.size)
                .color(t.colors.text_muted),
        );
    for (name, variant, danger, loading) in variants {
        let mut samples = wrap_row().gap(t.spacing.s2).line_gap(t.spacing.s1);
        for (label, preview, width) in [
            ("Default", None, 82.0),
            ("Hover", Some(P::Hover), 74.0),
            ("Pressed", Some(P::Pressed), 87.0),
            ("Focus", Some(P::Focus), 80.0),
            ("Disabled", Some(P::Disabled), 89.0),
        ] {
            let key = format!("{name}-{label}")
                .to_ascii_lowercase()
                .replace(' ', "-");
            let button = Button::new(key, label)
                .variant(variant)
                .size(ButtonSize::Small)
                .danger(danger)
                .loading(loading);
            let sample = match preview {
                Some(P::Focus) => button.preview(cx, P::Focus),
                Some(state) => row().pad(4.0).child(button.preview(cx, state)),
                None => row().pad(4.0).child(
                    button
                        .on_press(move |s: &mut Kit, _| s.button_last = Some(name))
                        .build(cx)
                        .label(format!("{name}, {label}")),
                ),
            };
            let width = if loading { width + 22.0 } else { width };
            samples = samples.child(row().w(width).shrink(0.0).child(sample));
        }
        sheet = sheet.child(
            col()
                .child(
                    text(name)
                        .role(Role::Heading)
                        .font_size(t.text.sm.size)
                        .color(t.colors.text_muted),
                )
                .child(samples),
        );
    }
    col().fill(t.colors.page).child(sheet.grow(1.0).h(0.0))
}
