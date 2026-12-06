//! Shaders gallery page: Scrolltide-inspired GPU procedural shaders built on weft's Metal/wgpu
//! linear, radial, and conic gradients, hardware Gaussian backdrop_blur, and vector paths.

use weft::{Align, Color, Cx, El, Role, col, row, text};
use weft_kit::{ShaderBackdrop, ShaderPreset, ShaderStudio};

use super::readout;
use crate::Kit;

/// Builds the Shaders studio gallery page.
pub fn shaders(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let studio_panel = col()
        .w_full()
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            col()
                .gap(3.0)
                .child(
                    text("ShaderStudio (scrolltide.co/shaders)")
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text("8 GPU-native procedural presets with live Metal animation, glass frost, intensity control, and copyable Rust snippets.")
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
        )
        .child(
            ShaderStudio::new(
                "sh-studio",
                s.sh_preset,
                s.sh_phase,
                s.sh_intensity,
                s.sh_frost,
                s.sh_playing,
            )
            .copied(s.sh_copied)
            .on_select(|k: &mut Kit, _, p| {
                k.sh_preset = p;
                k.sh_copied = false;
                k.sh_note = format!("Shader: {}", p.name());
            })
            .on_phase(|k: &mut Kit, _, ph| {
                k.sh_phase = ph;
                k.sh_note = format!("Phase: {:.0}%", ph * 100.0);
            })
            .on_intensity(|k: &mut Kit, _, v| {
                k.sh_intensity = v;
                k.sh_note = format!("Intensity: {v:.2}");
            })
            .on_toggle_frost(|k: &mut Kit, _| {
                k.sh_frost = !k.sh_frost;
                k.sh_note = if k.sh_frost {
                    "Frost enabled".into()
                } else {
                    "Frost disabled".into()
                };
            })
            .on_toggle_play(|k: &mut Kit, _| {
                k.sh_playing = !k.sh_playing;
                k.sh_note = if k.sh_playing {
                    "Shader animating at GPU frame rate".into()
                } else {
                    "Shader paused".into()
                };
            })
            .on_copy(|k: &mut Kit, _| {
                k.sh_copied = true;
                k.sh_note = format!("Copied {} snippet", k.sh_preset.name());
            })
            .build(cx),
        );

    let glass_overlay = |tag: &str, headline: &str, sub: &str| {
        col()
            .pad_xy(16.0, 12.0)
            .gap(4.0)
            .align(Align::Center)
            .fill(Color::rgba8(12, 13, 18, 136))
            .backdrop_blur(16.0)
            .border(1.0, Color::WHITE.with_alpha(0.20))
            .radius(t.radii.medium)
            .child(
                text(tag)
                    .font_size(9.5)
                    .weight(t.text.weight.semibold)
                    .color(Color::rgba8(255, 255, 255, 195)),
            )
            .child(
                text(headline)
                    .font_size(15.0)
                    .weight(t.text.weight.bold)
                    .color(Color::WHITE),
            )
            .child(
                text(sub)
                    .font_size(11.0)
                    .color(Color::rgba8(255, 255, 255, 200)),
            )
    };

    let duo_row = row()
        .w_full()
        .gap(t.spacing.s4)
        .child(
            col().w(0.0).grow(1.0).child(
                ShaderBackdrop::new("sh-card-sunset", ShaderPreset::SunsetGlass)
                    .phase(0.35)
                    .height(152.0)
                    .child(glass_overlay(
                        "FLUTED GLASS",
                        "Sunset Glass",
                        "Refractive ribs + backdrop_blur",
                    ))
                    .build(cx),
            ),
        )
        .child(
            col().w(0.0).grow(1.0).child(
                ShaderBackdrop::new("sh-card-iris", ShaderPreset::IrisOrb)
                    .phase(0.18)
                    .height(152.0)
                    .child(glass_overlay(
                        "CONIC + RADIAL",
                        "Iris Orb",
                        "Luminous glass core at 120 Hz",
                    ))
                    .build(cx),
            ),
        );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(studio_panel)
        .child(duo_row)
        .child(readout(
            t,
            "sh-note",
            if s.sh_note.is_empty() {
                "Pick any of the 8 shaders or press Animate for live GPU motion".into()
            } else {
                s.sh_note.clone()
            },
        ))
        .child(weft::el().h(16.0).shrink(0.0))
}
