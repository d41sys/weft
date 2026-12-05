//! Creative Studio showcase (inspired by Blender, After Effects, Figma, DiceUI & ReUI):
//! [`CurveEditor`], [`GradientEditor`], [`AngleSlider`], and [`SignaturePad`].

use weft::{Align, Cx, El, Role, col, row, text};
use weft_kit::{AngleSlider, CurveEditor, GradientEditor, SignaturePad};

use super::readout;
use crate::Kit;

pub fn creative(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, sub: &str, body: El<Kit>| -> El<Kit> {
        col()
            .w(0.0)
            .grow(1.0)
            .min_w(320.0)
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(
                col()
                    .gap(2.0)
                    .child(
                        text(title.to_string())
                            .role(Role::Heading)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(sub.to_string())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(body)
    };

    let curve_panel = panel(
        "CurveEditor (Cubic-Bézier)",
        "Drag handles on the 2D easing graph or pick a motion preset (Blender / After Effects).",
        CurveEditor::new("cre-curve", s.cre_curve)
            .size(340.0, 184.0)
            .on_change(|k: &mut Kit, _, next| {
                k.cre_curve = next;
                k.cre_note = next.to_css();
            })
            .build(cx),
    );

    let gradient_panel = panel(
        "GradientEditor (Color Ramp)",
        "Blender-style multi-stop Color Ramp with movable stop pins and palette presets.",
        GradientEditor::new("cre-grad", s.cre_grad.clone())
            .selected(s.cre_grad_sel)
            .width(356.0)
            .on_select(|k: &mut Kit, _, i| {
                k.cre_grad_sel = i;
                k.cre_note = format!("Selected gradient stop {}", i + 1);
            })
            .on_change(|k: &mut Kit, _, next| {
                k.cre_grad = next;
                k.cre_note = "Updated gradient ramp".into();
            })
            .build(cx),
    );

    let angle_panel = panel(
        "AngleSlider (Directional Dial)",
        "Circular 0°–359° compass dial with pointer drag and Shift 15° snapping.",
        col()
            .w_full()
            .gap(t.spacing.s4)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s5)
                    .child(
                        AngleSlider::new("cre-angle", "Gradient", s.cre_angle)
                            .size(92.0)
                            .on_change(|k: &mut Kit, _, deg| {
                                k.cre_angle = deg;
                                k.cre_note = format!("Gradient angle {:.0}°", deg);
                            })
                            .build(cx),
                    )
                    .child(
                        AngleSlider::new("cre-light", "Key light", s.cre_light_angle)
                            .size(92.0)
                            .on_change(|k: &mut Kit, _, deg| {
                                k.cre_light_angle = deg;
                                k.cre_note = format!("Key light {:.0}°", deg);
                            })
                            .build(cx),
                    ),
            )
            .child(readout(
                t,
                "cre-note",
                if s.cre_note.is_empty() {
                    "Drag curve handles, gradient stops, angle dials, or draw in the pad".into()
                } else {
                    s.cre_note.clone()
                },
            )),
    );

    let sig_panel = panel(
        "SignaturePad (Freehand Vector Ink)",
        "Sketch smooth multi-stroke GPU vector paths with undo and clear controls.",
        SignaturePad::new("cre-sig", "Author signature", &s.cre_sig, |k: &mut Kit| {
            &mut k.cre_sig
        })
        .size(356.0, 152.0)
        .on_change(|k: &mut Kit, _| {
            k.cre_note = format!("Signature: {} strokes", k.cre_sig.strokes().len());
        })
        .build(cx),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(
            row()
                .w_full()
                .align(Align::Stretch)
                .gap(t.spacing.s4)
                .child(curve_panel)
                .child(gradient_panel),
        )
        .child(
            row()
                .w_full()
                .align(Align::Stretch)
                .gap(t.spacing.s4)
                .child(sig_panel)
                .child(angle_panel),
        )
}
