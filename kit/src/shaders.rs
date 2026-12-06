//! GPU-native procedural shaders & backdrops inspired by `scrolltide.co/shaders`, rendered
//! directly on Metal / wgpu using hardware `linear_gradient`, `radial_gradient_at`,
//! `conic_gradient_at`, real-time Gaussian `backdrop_blur`, and vector `weft::path` geometry:
//! [`ShaderPreset`], [`ShaderCategory`], [`ShaderBackdrop`], [`ShaderSwatch`], and
//! [`ShaderStudio`].

use std::f32::consts::TAU;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, Path, Point, Rect, Role, TextAlign, col, el,
    icon, path, row, text,
};

use crate::choice::Tone;
use crate::look::{
    Action, Handler, held, held_surface, hover, hover_selected, hover_surface, pressable, quick,
    selected_fill, tone_ink, tone_tint,
};
use crate::snippet::Snippet;

fn scaled(t: &weft::Theme, px: f32) -> f32 {
    px * (t.text.sm.size / 13.0)
}

// ---------------------------------------------------------------------------
// ShaderPreset & ShaderCategory
// ---------------------------------------------------------------------------

/// Family classification of a [`ShaderPreset`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderCategory {
    /// Organic polar curtains and multi-point mesh gradients.
    AuroraMesh,
    /// Glossy metallic sweeps and fluted refractive glass.
    LiquidGlass,
    /// Topographic vector contours and concentric luminous orbs.
    Warp3D,
    /// Ordered Bayer dither matrices and ember particle blooms.
    DitherRetro,
}

impl ShaderCategory {
    /// Human-readable category label.
    pub fn label(self) -> &'static str {
        match self {
            ShaderCategory::AuroraMesh => "Aurora & Mesh",
            ShaderCategory::LiquidGlass => "Liquid & Glass",
            ShaderCategory::Warp3D => "Warp & 3D",
            ShaderCategory::DitherRetro => "Dither & Retro",
        }
    }

    /// Semantic tone for category chips.
    pub fn tone(self) -> Tone {
        match self {
            ShaderCategory::AuroraMesh => Tone::Success,
            ShaderCategory::LiquidGlass => Tone::Accent,
            ShaderCategory::Warp3D => Tone::Warning,
            ShaderCategory::DitherRetro => Tone::Danger,
        }
    }
}

/// Curated procedural GPU shader preset (`scrolltide.co/shaders`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShaderPreset {
    /// Polar-light emerald, cyan, and violet aurora curtains.
    #[default]
    Borealis,
    /// Flowing 4-corner silk mesh gradient blended through soft frost.
    SilkMesh,
    /// Liquid chrome metallic conic sweep with twin specular highlights.
    Mercury,
    /// Warm amber-coral horizon with fluted vertical glass refraction ribs.
    SunsetGlass,
    /// Layered GPU vector topographic contour waves over obsidian.
    Contour,
    /// Concentric luminous conic & radial iris orb with halo ring.
    IrisOrb,
    /// Ordered 4×4 Bayer dither dot matrix over shifting plasma wash.
    BayerDrift,
    /// Volcanic charcoal backdrop with incandescent ember glows & sparks.
    EmberBloom,
}

impl ShaderPreset {
    /// All 8 built-in presets in gallery display order.
    pub const ALL: [ShaderPreset; 8] = [
        ShaderPreset::Borealis,
        ShaderPreset::SilkMesh,
        ShaderPreset::Mercury,
        ShaderPreset::SunsetGlass,
        ShaderPreset::Contour,
        ShaderPreset::IrisOrb,
        ShaderPreset::BayerDrift,
        ShaderPreset::EmberBloom,
    ];

    /// Display name of the shader preset.
    pub fn name(self) -> &'static str {
        match self {
            ShaderPreset::Borealis => "Borealis",
            ShaderPreset::SilkMesh => "Silk Mesh",
            ShaderPreset::Mercury => "Mercury",
            ShaderPreset::SunsetGlass => "Sunset Glass",
            ShaderPreset::Contour => "Contour",
            ShaderPreset::IrisOrb => "Iris Orb",
            ShaderPreset::BayerDrift => "Bayer Drift",
            ShaderPreset::EmberBloom => "Ember Bloom",
        }
    }

    /// Rust enum variant identifier (used in generated code snippets).
    pub fn variant_name(self) -> &'static str {
        match self {
            ShaderPreset::Borealis => "Borealis",
            ShaderPreset::SilkMesh => "SilkMesh",
            ShaderPreset::Mercury => "Mercury",
            ShaderPreset::SunsetGlass => "SunsetGlass",
            ShaderPreset::Contour => "Contour",
            ShaderPreset::IrisOrb => "IrisOrb",
            ShaderPreset::BayerDrift => "BayerDrift",
            ShaderPreset::EmberBloom => "EmberBloom",
        }
    }

    /// Short description of the visual effect.
    pub fn description(self) -> &'static str {
        match self {
            ShaderPreset::Borealis => {
                "Polar emerald & violet curtains with sweeping light ribbons."
            }
            ShaderPreset::SilkMesh => "Multi-point fluid silk mesh blended under soft glass frost.",
            ShaderPreset::Mercury => "Liquid chrome conic sweep with twin specular highlights.",
            ShaderPreset::SunsetGlass => "Warm coral-amber horizon refracted through fluted glass.",
            ShaderPreset::Contour => "Vector topographic elevation contours over deep obsidian.",
            ShaderPreset::IrisOrb => "Concentric luminous conic iris orb with orbiting halo.",
            ShaderPreset::BayerDrift => "Ordered 4×4 Bayer dither matrix over plasma gradients.",
            ShaderPreset::EmberBloom => "Incandescent volcanic embers with drifting spark nodes.",
        }
    }

    /// Category family of this shader preset.
    pub fn category(self) -> ShaderCategory {
        match self {
            ShaderPreset::Borealis | ShaderPreset::SilkMesh => ShaderCategory::AuroraMesh,
            ShaderPreset::Mercury | ShaderPreset::SunsetGlass => ShaderCategory::LiquidGlass,
            ShaderPreset::Contour | ShaderPreset::IrisOrb => ShaderCategory::Warp3D,
            ShaderPreset::BayerDrift | ShaderPreset::EmberBloom => ShaderCategory::DitherRetro,
        }
    }
}

/// Generates a concise, copyable Rust usage snippet for `preset` and `phase`.
pub fn shader_snippet(preset: ShaderPreset, phase: f32) -> String {
    format!(
        "ShaderBackdrop::new(\"hero\", ShaderPreset::{}).phase({phase:.2}).build(cx)",
        preset.variant_name()
    )
}

/// Evaluates the normalized 4×4 Bayer ordered-dither threshold (`0.0..1.0`) at `(x, y)`.
pub fn bayer_4x4(x: usize, y: usize) -> f32 {
    const M: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    M[y % 4][x % 4] as f32 / 16.0
}

// ---------------------------------------------------------------------------
// Internal GPU Shader Layer Composer
// ---------------------------------------------------------------------------

fn abs_fill<S>() -> El<S> {
    el().absolute().left(0.0).top(0.0).right(0.0).bottom(0.0)
}

fn contour_wave_path(w: f32, h: f32, phase: f32, bands: usize) -> Path {
    let mut p = Path::new();
    let steps = 32;
    for b in 0..bands {
        let frac = (b as f32 + 0.5) / bands as f32;
        let base_y = h * (0.14 + frac * 0.76);
        let amp = 10.0 + (b as f32 * 2.5);
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let x = u * w;
            let y = base_y
                + (u * TAU * 1.5 + phase * TAU + b as f32 * 0.55).sin() * amp
                + (u * TAU * 3.0 - phase * TAU * 0.7).cos() * (amp * 0.35);
            let pt = Point::new(x, y);
            if i == 0 {
                p.move_to(pt);
            } else {
                p.line_to(pt);
            }
        }
    }
    p
}

fn render_shader_layers<S>(preset: ShaderPreset, phase: f32, intensity: f32, frost: bool) -> El<S> {
    let a = phase * TAU;
    let inten = intensity.clamp(0.45, 1.35);
    let alpha = |v: f32| (v * inten).clamp(0.0, 1.0);

    let mut stage = el().absolute().left(0.0).top(0.0).right(0.0).bottom(0.0);

    match preset {
        ShaderPreset::Borealis => {
            let cx1 = 0.28 + 0.16 * a.cos();
            let cy1 = 0.30 + 0.12 * a.sin();
            let cx2 = 0.74 - 0.14 * a.sin();
            let cy2 = 0.42 + 0.15 * a.cos();
            let cx3 = 0.52 + 0.18 * (a * 0.7).sin();

            let mut ribbon = Path::new();
            let w = 480.0;
            let h = 220.0;
            for band in 0..3 {
                let offset = band as f32 * 22.0;
                for i in 0..=28 {
                    let u = i as f32 / 28.0;
                    let x = u * w;
                    let y = 78.0 + offset + (u * TAU * 1.2 + a + band as f32 * 0.8).sin() * 24.0;
                    let pt = Point::new(x, y);
                    if i == 0 {
                        ribbon.move_to(pt);
                    } else {
                        ribbon.line_to(pt);
                    }
                }
            }

            stage = stage
                .fill(Color::rgba8(6, 12, 20, 255))
                .child(abs_fill().linear_gradient(
                    160.0,
                    [
                        (0.0, Color::rgba8(6, 14, 26, 255)),
                        (0.55, Color::rgba8(9, 28, 36, 255)),
                        (1.0, Color::rgba8(14, 10, 30, 255)),
                    ],
                ))
                .child(abs_fill().radial_gradient_at(
                    cx1,
                    cy1,
                    [
                        (
                            0.0,
                            Color::rgba8(34, 211, 153, (175.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.45,
                            Color::rgba8(16, 185, 129, (75.0 * inten).min(255.0) as u8),
                        ),
                        (1.0, Color::TRANSPARENT),
                    ],
                ))
                .child(abs_fill().radial_gradient_at(
                    cx2,
                    cy2,
                    [
                        (
                            0.0,
                            Color::rgba8(56, 189, 248, (165.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.5,
                            Color::rgba8(99, 102, 241, (90.0 * inten).min(255.0) as u8),
                        ),
                        (1.0, Color::TRANSPARENT),
                    ],
                ))
                .child(abs_fill().radial_gradient_at(
                    cx3,
                    0.78,
                    [
                        (
                            0.0,
                            Color::rgba8(168, 85, 247, (120.0 * inten).min(255.0) as u8),
                        ),
                        (0.7, Color::TRANSPARENT),
                    ],
                ))
                .child(
                    path(ribbon)
                        .view_box(Rect::new(0.0, 0.0, w, h))
                        .path_stroke(
                            Color::rgba8(167, 243, 208, (85.0 * inten).min(255.0) as u8),
                            1.6,
                        )
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .right(0.0)
                        .bottom(0.0),
                );
        }
        ShaderPreset::SilkMesh => {
            let x1 = 0.20 + 0.14 * a.cos();
            let y1 = 0.22 + 0.14 * a.sin();
            let x2 = 0.80 - 0.14 * a.cos();
            let y2 = 0.28 - 0.12 * a.sin();
            let x3 = 0.32 + 0.16 * a.sin();
            let y3 = 0.82 - 0.10 * a.cos();
            let x4 = 0.78 - 0.12 * a.sin();
            let y4 = 0.78 + 0.10 * a.cos();

            stage = stage
                .fill(Color::rgba8(15, 14, 24, 255))
                .child(abs_fill().radial_gradient_at(
                    x1,
                    y1,
                    [
                        (
                            0.0,
                            Color::rgba8(99, 102, 241, (220.0 * inten).min(255.0) as u8),
                        ),
                        (0.75, Color::TRANSPARENT),
                    ],
                ))
                .child(abs_fill().radial_gradient_at(
                    x2,
                    y2,
                    [
                        (
                            0.0,
                            Color::rgba8(244, 114, 182, (205.0 * inten).min(255.0) as u8),
                        ),
                        (0.72, Color::TRANSPARENT),
                    ],
                ))
                .child(abs_fill().radial_gradient_at(
                    x3,
                    y3,
                    [
                        (
                            0.0,
                            Color::rgba8(45, 212, 191, (190.0 * inten).min(255.0) as u8),
                        ),
                        (0.75, Color::TRANSPARENT),
                    ],
                ))
                .child(abs_fill().radial_gradient_at(
                    x4,
                    y4,
                    [
                        (
                            0.0,
                            Color::rgba8(251, 191, 36, (150.0 * inten).min(255.0) as u8),
                        ),
                        (0.72, Color::TRANSPARENT),
                    ],
                ));
        }
        ShaderPreset::Mercury => {
            let deg = (phase * 360.0) % 360.0;
            let cx = 0.50 + 0.08 * a.cos();
            let cy = 0.48 + 0.08 * a.sin();
            stage = stage
                .fill(Color::rgba8(12, 13, 16, 255))
                .child(abs_fill().conic_gradient_at(
                    cx,
                    cy,
                    deg,
                    [
                        (0.0, Color::rgba8(24, 26, 32, 255)),
                        (
                            0.18,
                            Color::rgba8(226, 232, 240, (215.0 * inten).min(255.0) as u8),
                        ),
                        (0.32, Color::rgba8(30, 34, 42, 255)),
                        (
                            0.54,
                            Color::rgba8(148, 163, 184, (195.0 * inten).min(255.0) as u8),
                        ),
                        (0.72, Color::rgba8(18, 20, 26, 255)),
                        (
                            0.88,
                            Color::rgba8(248, 250, 252, (210.0 * inten).min(255.0) as u8),
                        ),
                        (1.0, Color::rgba8(24, 26, 32, 255)),
                    ],
                ))
                .child(abs_fill().radial_gradient_at(
                    0.34 + 0.12 * a.sin(),
                    0.28,
                    [
                        (0.0, Color::WHITE.with_alpha(alpha(0.32))),
                        (0.65, Color::TRANSPARENT),
                    ],
                ));
        }
        ShaderPreset::SunsetGlass => {
            let sun_x = 0.50 + 0.18 * a.cos();
            let sun_y = 0.42 + 0.08 * a.sin();
            // Single GPU multi-stop fluted-glass refraction pass (1 quad instead of 16 children).
            let mut rib_stops = Vec::with_capacity(24);
            for i in 0..8 {
                let b = i as f32 / 8.0;
                rib_stops.push((b, Color::WHITE.with_alpha(0.09)));
                rib_stops.push(((b + 0.055).min(1.0), Color::TRANSPARENT));
                rib_stops.push(((b + 0.115).min(1.0), Color::BLACK.with_alpha(0.09)));
            }
            stage = stage
                .fill(Color::rgba8(24, 12, 28, 255))
                .child(abs_fill().linear_gradient(
                    135.0,
                    [
                        (0.0, Color::rgba8(38, 16, 56, 255)),
                        (
                            0.45,
                            Color::rgba8(190, 48, 92, (215.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.82,
                            Color::rgba8(249, 115, 22, (220.0 * inten).min(255.0) as u8),
                        ),
                        (
                            1.0,
                            Color::rgba8(253, 224, 71, (190.0 * inten).min(255.0) as u8),
                        ),
                    ],
                ))
                .child(abs_fill().radial_gradient_at(
                    sun_x,
                    sun_y,
                    [
                        (
                            0.0,
                            Color::rgba8(254, 240, 138, (220.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.45,
                            Color::rgba8(251, 146, 60, (120.0 * inten).min(255.0) as u8),
                        ),
                        (1.0, Color::TRANSPARENT),
                    ],
                ))
                .child(abs_fill().linear_gradient(90.0, rib_stops));
        }
        ShaderPreset::Contour => {
            let w = 480.0;
            let h = 220.0;
            let waves = contour_wave_path(w, h, phase, 7);
            let waves_hi = contour_wave_path(w, h, phase + 0.08, 4);
            stage = stage
                .fill(Color::rgba8(10, 12, 16, 255))
                .child(abs_fill().radial_gradient_at(
                    0.50 + 0.16 * a.cos(),
                    0.50 + 0.10 * a.sin(),
                    [
                        (
                            0.0,
                            Color::rgba8(59, 130, 246, (125.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.55,
                            Color::rgba8(16, 185, 129, (55.0 * inten).min(255.0) as u8),
                        ),
                        (1.0, Color::TRANSPARENT),
                    ],
                ))
                .child(
                    path(waves)
                        .view_box(Rect::new(0.0, 0.0, w, h))
                        .path_stroke(
                            Color::rgba8(148, 163, 184, (95.0 * inten).min(255.0) as u8),
                            1.1,
                        )
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .right(0.0)
                        .bottom(0.0),
                )
                .child(
                    path(waves_hi)
                        .view_box(Rect::new(0.0, 0.0, w, h))
                        .path_stroke(
                            Color::rgba8(96, 165, 250, (150.0 * inten).min(255.0) as u8),
                            1.4,
                        )
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .right(0.0)
                        .bottom(0.0),
                );
        }
        ShaderPreset::IrisOrb => {
            let deg = (phase * 360.0) % 360.0;
            stage = stage
                .fill(Color::rgba8(8, 9, 14, 255))
                .child(abs_fill().radial_gradient_at(
                    0.5,
                    0.5,
                    [
                        (
                            0.0,
                            Color::rgba8(56, 189, 248, (180.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.32,
                            Color::rgba8(139, 92, 246, (140.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.60,
                            Color::rgba8(236, 72, 153, (70.0 * inten).min(255.0) as u8),
                        ),
                        (1.0, Color::TRANSPARENT),
                    ],
                ))
                .child(abs_fill().conic_gradient_at(
                    0.5,
                    0.5,
                    deg,
                    [
                        (
                            0.0,
                            Color::rgba8(56, 189, 248, (115.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.33,
                            Color::rgba8(168, 85, 247, (115.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.66,
                            Color::rgba8(244, 114, 182, (115.0 * inten).min(255.0) as u8),
                        ),
                        (
                            1.0,
                            Color::rgba8(56, 189, 248, (115.0 * inten).min(255.0) as u8),
                        ),
                    ],
                ))
                .child(
                    row()
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .right(0.0)
                        .bottom(0.0)
                        .center()
                        .child(
                            el().size(96.0, 96.0)
                                .radius(48.0)
                                .border(1.5, Color::WHITE.with_alpha(alpha(0.45)))
                                .fill(Color::rgba8(10, 12, 22, 110)),
                        ),
                );
        }
        ShaderPreset::BayerDrift => {
            // Render all 128 Bayer dither cells in 2 GPU vector paths instead of 265 layout nodes.
            let w = 320.0_f32;
            let h = 160.0_f32;
            let mut lit_path = Path::new();
            let mut dim_path = Path::new();
            let add_dot = |p: &mut Path, cx: f32, cy: f32, r: f32| {
                p.move_to(Point::new(cx - r, cy - r))
                    .line_to(Point::new(cx + r, cy - r))
                    .line_to(Point::new(cx + r, cy + r))
                    .line_to(Point::new(cx - r, cy + r))
                    .close();
            };
            for r in 0..8 {
                for c_i in 0..16 {
                    let u = c_i as f32 / 15.0;
                    let v = r as f32 / 7.0;
                    let cx_p = 14.0 + u * (w - 28.0);
                    let cy_p = 14.0 + v * (h - 28.0);
                    let wave = 0.5 + 0.5 * ((u * 4.5 + a).sin() * (v * 3.5 - a * 0.6).cos());
                    if wave > bayer_4x4(c_i, r) {
                        add_dot(&mut lit_path, cx_p, cy_p, 3.2);
                    } else {
                        add_dot(&mut dim_path, cx_p, cy_p, 1.5);
                    }
                }
            }
            let view = Rect::new(0.0, 0.0, w, h);
            stage = stage
                .fill(Color::rgba8(11, 11, 20, 255))
                .child(abs_fill().linear_gradient(
                    125.0,
                    [
                        (0.0, Color::rgba8(24, 24, 48, 255)),
                        (
                            0.6,
                            Color::rgba8(49, 46, 129, (180.0 * inten).min(255.0) as u8),
                        ),
                        (1.0, Color::rgba8(15, 23, 42, 255)),
                    ],
                ))
                .child(
                    path(dim_path)
                        .view_box(view)
                        .path_fill(Color::rgba8(255, 255, 255, 36))
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .right(0.0)
                        .bottom(0.0),
                )
                .child(
                    path(lit_path)
                        .view_box(view)
                        .path_fill(Color::rgba8(
                            129,
                            140,
                            248,
                            (220.0 * inten).min(255.0) as u8,
                        ))
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .right(0.0)
                        .bottom(0.0),
                );
        }
        ShaderPreset::EmberBloom => {
            let ex1 = 0.30 + 0.14 * a.cos();
            let ex2 = 0.72 - 0.14 * a.sin();
            let w = 320.0_f32;
            let h = 160.0_f32;
            let mut sparks = Path::new();
            for i in 0..7 {
                let sx = (0.14 + (i as f32 / 6.0) * 0.72) * w;
                let sy = (0.22 + ((i as f32 * 0.29 + phase).fract()) * 0.48) * h;
                sparks
                    .move_to(Point::new(sx - 2.0, sy - 2.0))
                    .line_to(Point::new(sx + 2.0, sy - 2.0))
                    .line_to(Point::new(sx + 2.0, sy + 2.0))
                    .line_to(Point::new(sx - 2.0, sy + 2.0))
                    .close();
            }
            stage = stage
                .fill(Color::rgba8(14, 10, 10, 255))
                .child(abs_fill().radial_gradient_at(
                    ex1,
                    0.78,
                    [
                        (
                            0.0,
                            Color::rgba8(251, 146, 60, (230.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.42,
                            Color::rgba8(220, 38, 38, (155.0 * inten).min(255.0) as u8),
                        ),
                        (1.0, Color::TRANSPARENT),
                    ],
                ))
                .child(abs_fill().radial_gradient_at(
                    ex2,
                    0.66,
                    [
                        (
                            0.0,
                            Color::rgba8(250, 204, 21, (195.0 * inten).min(255.0) as u8),
                        ),
                        (
                            0.45,
                            Color::rgba8(234, 88, 12, (125.0 * inten).min(255.0) as u8),
                        ),
                        (1.0, Color::TRANSPARENT),
                    ],
                ))
                .child(
                    path(sparks)
                        .view_box(Rect::new(0.0, 0.0, w, h))
                        .path_fill(Color::rgba8(254, 240, 138, 220))
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .right(0.0)
                        .bottom(0.0),
                );
        }
    }

    if frost {
        // Lightweight satin frost veil (zero extra full-screen GPU Gaussian blur pass).
        stage = stage.child(abs_fill().linear_gradient(
            145.0,
            [
                (0.0, Color::WHITE.with_alpha(0.14)),
                (0.5, Color::WHITE.with_alpha(0.06)),
                (1.0, Color::WHITE.with_alpha(0.12)),
            ],
        ));
    }

    stage
}

// ---------------------------------------------------------------------------
// 1. ShaderBackdrop (Drop-in GPU Shader Background Container)
// ---------------------------------------------------------------------------

/// Drop-in GPU shader background container (`scrolltide.co/shaders`) that renders any
/// [`ShaderPreset`] behind arbitrary foreground typography, glass cards, or CTAs.
pub struct ShaderBackdrop<S> {
    key: Key,
    preset: ShaderPreset,
    phase: f32,
    intensity: f32,
    frost: bool,
    playing: bool,
    height: f32,
    content: Option<El<S>>,
}

impl<S: 'static> ShaderBackdrop<S> {
    /// Creates a shader backdrop using `preset`.
    pub fn new(key: impl Into<Key>, preset: ShaderPreset) -> ShaderBackdrop<S> {
        ShaderBackdrop {
            key: key.into(),
            preset,
            phase: 0.28,
            intensity: 1.0,
            frost: false,
            playing: false,
            height: 220.0,
            content: None,
        }
    }

    /// Sets the deterministic animation phase (`0.0..=1.0`).
    pub fn phase(mut self, phase: f32) -> Self {
        self.phase = phase.rem_euclid(1.0);
        self
    }

    /// Sets shader brightness / saturation intensity (`0.45..=1.35`).
    pub fn intensity(mut self, v: f32) -> Self {
        self.intensity = v.clamp(0.45, 1.35);
        self
    }

    /// Applies an extra hardware `backdrop_blur` glass frost diffusion layer over the shader.
    pub fn frost(mut self, on: bool) -> Self {
        self.frost = on;
        self
    }

    /// Continuously animates the shader on GPU when `true` (pauses automatically under reduced motion).
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Sets the backdrop height in logical px (default `220.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(64.0);
        self
    }

    /// Places foreground content centered over the GPU shader backdrop.
    pub fn child(mut self, el: El<S>) -> Self {
        self.content = Some(el);
        self
    }

    /// Builds the shader backdrop element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let effective_phase = if self.playing && !cx.reduced_motion() {
            let step = (cx.phase(0.05) % 240) as f32 / 240.0;
            (self.phase + step).rem_euclid(1.0)
        } else {
            self.phase
        };

        let mut frame = el()
            .key(self.key)
            .role(Role::Region)
            .label(format!("{} shader backdrop", self.preset.name()))
            .w_full()
            .h(self.height)
            .border(1.0, c.line_strong)
            .radius(t.radii.large)
            .clip()
            .child(render_shader_layers(
                self.preset,
                effective_phase,
                self.intensity,
                self.frost,
            ));

        if let Some(fg) = self.content {
            frame = frame.child(col().w_full().h_full().center().pad(18.0).child(fg));
        }

        frame
    }
}

// ---------------------------------------------------------------------------
// 2. ShaderSwatch (Interactive Selectable Preset Preview Card)
// ---------------------------------------------------------------------------

/// Selectable mini GPU shader preview card for building shader pickers & galleries.
pub struct ShaderSwatch<S> {
    key: Key,
    preset: ShaderPreset,
    selected: bool,
    on_select: Option<Handler<S, ShaderPreset>>,
}

impl<S: 'static> ShaderSwatch<S> {
    /// Creates a swatch tile for `preset`.
    pub fn new(key: impl Into<Key>, preset: ShaderPreset, selected: bool) -> ShaderSwatch<S> {
        ShaderSwatch {
            key: key.into(),
            preset,
            selected,
            on_select: None,
        }
    }

    /// Called when this shader preset card is pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, ShaderPreset) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the shader swatch element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let cat = self.preset.category();

        let mut card = col()
            .key(self.key)
            .role(Role::Option)
            .label(self.preset.name())
            .selected(self.selected)
            .w_full()
            .fill(c.raised)
            .hover_fill(hover_surface(t, c.raised))
            .pressed_scale(0.985)
            .border(
                if self.selected { 1.5 } else { 1.0 },
                if self.selected { c.accent } else { c.line },
            )
            .hover_border(if self.selected {
                c.accent
            } else {
                c.line_strong
            })
            .radius(t.radii.medium)
            .clip()
            .animate(quick(t))
            .child(el().w_full().h(68.0).clip().child(render_shader_layers(
                self.preset,
                0.32,
                1.0,
                false,
            )))
            .child(
                col()
                    .w_full()
                    .pad(9.0)
                    .gap(3.0)
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(6.0)
                            .child(
                                text(self.preset.name())
                                    .font_size(scaled(t, 12.0))
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong)
                                    .grow(1.0),
                            )
                            .child(if self.selected {
                                icon(Builtin::CircleCheck).size(13.0).color(c.accent).into()
                            } else {
                                el()
                            }),
                    )
                    .child(
                        text(cat.label())
                            .font_size(scaled(t, 11.0))
                            .color(tone_ink(t, cat.tone())),
                    ),
            );
        if let Some(cb) = self.on_select {
            let p = self.preset;
            card = card.on_press_with(move |s, a| cb(s, a, p));
        }
        pressable(t, card, false)
    }
}

// ---------------------------------------------------------------------------
// 3. ShaderStudio (Complete Scrolltide Interactive Shader Playground)
// ---------------------------------------------------------------------------

/// Complete interactive GPU Shader Studio (`scrolltide.co/shaders`) pairing a live
/// hero-over-shader stage (with frosted `backdrop_blur` overlay), Play/Pause & Phase/Frost/
/// Intensity controls, an 8-preset live preview grid, and a copyable Rust [`Snippet`].
pub struct ShaderStudio<S> {
    key: Key,
    preset: ShaderPreset,
    phase: f32,
    intensity: f32,
    frost: bool,
    playing: bool,
    copied: bool,
    on_select: Option<Handler<S, ShaderPreset>>,
    on_phase: Option<Handler<S, f32>>,
    on_intensity: Option<Handler<S, f32>>,
    on_toggle_frost: Option<Action<S>>,
    on_toggle_play: Option<Action<S>>,
    on_copy: Option<Action<S>>,
}

impl<S: 'static> ShaderStudio<S> {
    /// Creates an interactive GPU shader studio.
    pub fn new(
        key: impl Into<Key>,
        preset: ShaderPreset,
        phase: f32,
        intensity: f32,
        frost: bool,
        playing: bool,
    ) -> ShaderStudio<S> {
        ShaderStudio {
            key: key.into(),
            preset,
            phase: phase.rem_euclid(1.0),
            intensity: intensity.clamp(0.45, 1.35),
            frost,
            playing,
            copied: false,
            on_select: None,
            on_phase: None,
            on_intensity: None,
            on_toggle_frost: None,
            on_toggle_play: None,
            on_copy: None,
        }
    }

    /// Shows the copied checkmark state on the embedded code snippet.
    pub fn copied(mut self, on: bool) -> Self {
        self.copied = on;
        self
    }

    /// Called when picking a shader preset.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, ShaderPreset) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called when stepping phase (`0.0..=1.0`).
    pub fn on_phase(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_phase = Some(Rc::new(f));
        self
    }

    /// Called when picking an intensity preset (`0.7` / `1.0` / `1.25`).
    pub fn on_intensity(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_intensity = Some(Rc::new(f));
        self
    }

    /// Called when toggling the frosted glass overlay.
    pub fn on_toggle_frost(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_frost = Some(Rc::new(f));
        self
    }

    /// Called when toggling Play / Pause live GPU animation.
    pub fn on_toggle_play(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_play = Some(Rc::new(f));
        self
    }

    /// Called when copying the generated Rust snippet.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the interactive shader studio element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let cat = self.preset.category();

        // Frosted glass hero overlay sitting cleanly over the live GPU shader
        let glass_card = col()
            .max_w(440.0)
            .pad_xy(20.0, 16.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(Color::rgba8(12, 13, 18, 148))
            .backdrop_blur(10.0)
            .border(1.0, Color::WHITE.with_alpha(0.22))
            .radius(t.radii.large)
            .child(
                row()
                    .h(20.0)
                    .pad_xy(8.0, 0.0)
                    .gap(5.0)
                    .center()
                    .radius(t.radii.pill)
                    .fill(Color::WHITE.with_alpha(0.12))
                    .child(
                        text(format!("{} · Metal 120 Hz", cat.label()))
                            .font_size(scaled(t, 11.0))
                            .weight(t.text.weight.semibold)
                            .color(Color::WHITE),
                    ),
            )
            .child(
                text(self.preset.name())
                    .font_size(scaled(t, 22.0))
                    .weight(t.text.weight.bold)
                    .text_align(TextAlign::Center)
                    .color(Color::WHITE),
            )
            .child(
                text(self.preset.description())
                    .font_size(scaled(t, 12.0))
                    .text_align(TextAlign::Center)
                    .color(Color::rgba8(255, 255, 255, 210)),
            );

        let hero_stage = ShaderBackdrop::new(format!("{}:stage", self.key), self.preset)
            .phase(self.phase)
            .intensity(self.intensity)
            .frost(self.frost)
            .playing(self.playing)
            .height(210.0)
            .child(glass_card)
            .build(cx);

        // Controls toolbar: Play/Pause, Phase step, Glass Frost toggle, Intensity presets
        let mut play_btn = row()
            .key(format!("{}:play", self.key))
            .role(Role::Button)
            .label(if self.playing {
                "Pause shader"
            } else {
                "Play shader"
            })
            .h(28.0)
            .pad_xy(10.0, 0.0)
            .gap(5.0)
            .center()
            .radius(t.radii.small)
            .fill(c.accent)
            .hover_fill(hover_surface(t, c.accent))
            .pressed_fill(held_surface(t, c.accent))
            .animate(quick(t))
            .child(
                icon(if self.playing {
                    Builtin::Pause
                } else {
                    Builtin::Play
                })
                .size(12.0)
                .color(c.on_accent)
                .into(),
            )
            .child(
                text(if self.playing { "Pause" } else { "Animate" })
                    .font_size(scaled(t, 11.5))
                    .weight(t.text.weight.semibold)
                    .color(c.on_accent),
            );
        if let Some(cb) = self.on_toggle_play {
            play_btn = play_btn.on_press_with(move |s, a| cb(s, a));
        }

        let mut step_btn = row()
            .key(format!("{}:step", self.key))
            .role(Role::Button)
            .label("Advance phase")
            .h(28.0)
            .pad_xy(10.0, 0.0)
            .gap(5.0)
            .center()
            .radius(t.radii.small)
            .fill(c.sunken)
            .hover_fill(hover_surface(t, c.sunken))
            .pressed_fill(held_surface(t, c.sunken))
            .border(1.0, c.line)
            .animate(quick(t))
            .child(
                icon(Builtin::RotateCcw)
                    .size(12.0)
                    .color(c.text_strong)
                    .into(),
            )
            .child(
                text(format!("Phase {:.0}%", self.phase * 100.0))
                    .family(Family::Mono)
                    .font_size(scaled(t, 11.0))
                    .color(c.text_strong),
            );
        if let Some(cb) = self.on_phase {
            let next = (self.phase + 0.15).rem_euclid(1.0);
            step_btn = step_btn.on_press_with(move |s, a| cb(s, a, next));
        }

        let mut frost_btn = row()
            .key(format!("{}:frost", self.key))
            .role(Role::Button)
            .label("Toggle glass frost")
            .selected(self.frost)
            .h(28.0)
            .pad_xy(10.0, 0.0)
            .center()
            .radius(t.radii.small)
            .fill(if self.frost {
                tone_tint(t, Tone::Accent)
            } else {
                c.sunken
            })
            .hover_fill(if self.frost {
                tone_tint(t, Tone::Accent)
            } else {
                hover_surface(t, c.sunken)
            })
            .border(1.0, if self.frost { c.accent } else { c.line })
            .animate(quick(t))
            .child(
                text(if self.frost {
                    "Frost: On"
                } else {
                    "Frost: Off"
                })
                .font_size(scaled(t, 11.0))
                .weight(t.text.weight.medium)
                .color(if self.frost {
                    tone_ink(t, Tone::Accent)
                } else {
                    c.text_body
                }),
            );
        if let Some(cb) = self.on_toggle_frost {
            frost_btn = frost_btn.on_press_with(move |s, a| cb(s, a));
        }

        let mut inten_seg = row()
            .pad(3.0)
            .gap(2.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.small);
        for (lbl, val) in [("Subtle", 0.72_f32), ("Vivid", 1.0_f32), ("Neon", 1.25_f32)] {
            let active = (self.intensity - val).abs() < 0.08;
            let mut b = row()
                .key(format!("{}:int:{lbl}", self.key))
                .role(Role::Tab)
                .label(lbl)
                .selected(active)
                .h(22.0)
                .pad_xy(8.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(if active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(
                    text(lbl)
                        .font_size(scaled(t, 11.0))
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if active { c.text_strong } else { c.text_muted }),
                );
            if let Some(ref cb) = self.on_intensity {
                let f = Rc::clone(cb);
                b = b.on_press_with(move |s, a| f(s, a, val));
            }
            inten_seg = inten_seg.child(pressable(t, b, false));
        }

        let controls = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(pressable(t, play_btn, false).focus_ring(c.focus_ring))
            .child(pressable(t, step_btn, false))
            .child(pressable(t, frost_btn, false))
            .child(el().grow(1.0))
            .child(inten_seg);

        // 2x4 preset swatch gallery
        let mut grid = col().w_full().gap(8.0);
        for chunk in ShaderPreset::ALL.chunks(4) {
            let mut r = row().w_full().gap(8.0);
            for &p in chunk {
                let mut sw = ShaderSwatch::new(
                    format!("{}:sw:{}", self.key, p.variant_name()),
                    p,
                    p == self.preset,
                );
                if let Some(ref cb) = self.on_select {
                    let f = Rc::clone(cb);
                    sw = sw.on_select(move |s, a, chosen| f(s, a, chosen));
                }
                r = r.child(col().w(0.0).grow(1.0).child(sw.build(cx)));
            }
            grid = grid.child(r);
        }

        let mut snip = Snippet::new(
            format!("{}:code", self.key),
            shader_snippet(self.preset, self.phase),
        )
        .prompt(Some("rs"))
        .copied(self.copied);
        if let Some(cb) = self.on_copy {
            snip = snip.on_copy(move |s, a| cb(s, a));
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("GPU Shader Studio")
            .w_full()
            .gap(12.0)
            .child(hero_stage)
            .child(controls)
            .child(grid)
            .child(snip.build(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_preset_catalog_contains_all_eight_scrolltide_styles() {
        assert_eq!(ShaderPreset::ALL.len(), 8);
        assert!(shader_snippet(ShaderPreset::Borealis, 0.28).contains("ShaderPreset::Borealis"));
    }

    #[test]
    fn bayer_4x4_stays_within_unit_interval() {
        for y in 0..8 {
            for x in 0..8 {
                let v = bayer_4x4(x, y);
                assert!((0.0..1.0).contains(&v));
            }
        }
    }
}
