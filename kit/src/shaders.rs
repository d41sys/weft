//! Procedural backdrops the GPU draws in one pass on its own clock (`shaders/backdrop.wgsl`):
//! [`ShaderPreset`], [`ShaderCategory`], [`ShaderBackdrop`], [`ShaderSwatch`], and
//! [`ShaderStudio`].

use std::rc::Rc;
use std::sync::LazyLock;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Key, Role, Shader, TextAlign, col, el, icon, row, shader,
    text,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::choice::Tone;
use crate::code_block::CodeBlock;
use crate::look::{Action, Handler, Press, Pressing, hover_surface, pressable, quick, tone_ink};
use crate::segment_track::{Segment, SegmentTrack};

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

/// Curated procedural GPU shader preset.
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

/// The backdrop of `preset`, filling its frame. It plays on the renderer's own clock, so the
/// view does not run for it.
fn backdrop<S>(
    preset: ShaderPreset,
    phase: f32,
    intensity: f32,
    frost: bool,
    plays: bool,
) -> El<S> {
    static SHADER: LazyLock<Shader> = LazyLock::new(|| {
        Shader::picture(include_str!("shaders/backdrop.wgsl")).expect("the kit's own shader")
    });
    let which = ShaderPreset::ALL
        .iter()
        .position(|p| *p == preset)
        .unwrap_or(0);
    shader(&SHADER)
        .shader_values([
            which as f32,
            phase,
            intensity.clamp(0.45, 1.35),
            f32::from(u8::from(frost)),
        ])
        .shader_plays(plays)
        .absolute()
        .left(0.0)
        .top(0.0)
        .right(0.0)
        .bottom(0.0)
}

// ---------------------------------------------------------------------------
// 1. ShaderBackdrop (Drop-in GPU Shader Background Container)
// ---------------------------------------------------------------------------

/// Drop-in GPU shader background container that renders any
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
        let mut frame = el()
            .key(self.key)
            .role(Role::Region)
            .label(format!("{} shader backdrop", self.preset.name()))
            .w_full()
            .h(self.height)
            .border(1.0, c.line_strong)
            .radius(t.radii.large)
            .clip()
            .child(backdrop(
                self.preset,
                self.phase,
                self.intensity,
                self.frost,
                self.playing && !cx.reduced_motion(),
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
            .press(t, Press::Standard)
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
            .child(el().w_full().h(68.0).clip().child(backdrop(
                self.preset,
                0.32,
                1.0,
                false,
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
                                    .font_size(t.text.sm.size)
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
                            .font_size(t.text.xs.size)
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
// 3. ShaderStudio (Complete Interactive Shader Playground)
// ---------------------------------------------------------------------------

/// Complete interactive GPU Shader Studio pairing a live
/// hero-over-shader stage (with frosted `backdrop_blur` overlay), Play/Pause & Phase/Frost/
/// Intensity controls, an 8-preset live preview grid, and a copyable Rust [`CodeBlock`].
pub struct ShaderStudio<S> {
    key: Key,
    preset: ShaderPreset,
    phase: f32,
    intensity: f32,
    frost: bool,
    playing: bool,
    copied: bool,
    copy_label: String,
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
            copy_label: String::new(),
            on_select: None,
            on_phase: None,
            on_intensity: None,
            on_toggle_frost: None,
            on_toggle_play: None,
            on_copy: None,
        }
    }

    /// Names the copy button of the embedded code snippet (`label`) and shows its check while
    /// `copied`.
    pub fn copy(mut self, label: impl Into<String>, copied: bool) -> Self {
        self.copy_label = label.into();
        self.copied = copied;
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
        let _c = &t.colors;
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
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(Color::WHITE),
                    ),
            )
            .child(
                text(self.preset.name())
                    .font_size(t.text.xl.size)
                    .weight(t.text.weight.bold)
                    .text_align(TextAlign::Center)
                    .color(Color::WHITE),
            )
            .child(
                text(self.preset.description())
                    .font_size(t.text.sm.size)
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
        let mut play_btn = Button::new(
            format!("{}:play", self.key),
            if self.playing { "Pause" } else { "Animate" },
        )
        .variant(ButtonVariant::Primary)
        .size(ButtonSize::Compact)
        .icon(if self.playing {
            Builtin::Pause
        } else {
            Builtin::Play
        });
        if let Some(cb) = self.on_toggle_play {
            play_btn = play_btn.on_press(move |s, a| cb(s, a));
        }

        let mut step_btn = Button::new(
            format!("{}:step", self.key),
            format!("Phase {:.0}%", self.phase * 100.0),
        )
        .variant(ButtonVariant::Secondary)
        .size(ButtonSize::Compact)
        .icon(Builtin::RotateCcw);
        if let Some(cb) = self.on_phase {
            let next = (self.phase + 0.15).rem_euclid(1.0);
            step_btn = step_btn.on_press(move |s, a| cb(s, a, next));
        }

        let mut frost_btn = Button::new(
            format!("{}:frost", self.key),
            if self.frost {
                "Frost: On"
            } else {
                "Frost: Off"
            },
        )
        .variant(ButtonVariant::Secondary)
        .size(ButtonSize::Compact)
        .selected(self.frost);
        if let Some(cb) = self.on_toggle_frost {
            frost_btn = frost_btn.on_press(move |s, a| cb(s, a));
        }

        let levels = [("Subtle", 0.72_f32), ("Vivid", 1.0_f32), ("Neon", 1.25_f32)];
        let mut inten_track = SegmentTrack::new(format!("{}:int", self.key), "Intensity")
            .role(Role::TabList)
            .size(ButtonSize::Compact)
            .selected(
                levels
                    .iter()
                    .position(|(_, val)| (self.intensity - val).abs() < 0.08),
            );
        for (lbl, _) in levels {
            inten_track = inten_track.segment(Segment::new(lbl));
        }
        let inten_seg = inten_track.build_with(cx, |i, cell| {
            let (lbl, val) = levels[i];
            let mut cell = cell
                .key(format!("{}:int:{lbl}", self.key))
                .role(Role::Tab)
                .label(lbl)
                .selected((self.intensity - val).abs() < 0.08)
                .focusable();
            if let Some(cb) = &self.on_intensity {
                let f = Rc::clone(cb);
                cell = cell.on_press_with(move |s, a| f(s, a, val));
            }
            cell
        });

        let controls = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(play_btn.build(cx).label(if self.playing {
                "Pause shader"
            } else {
                "Play shader"
            }))
            .child(step_btn.build(cx).label("Advance phase"))
            .child(frost_btn.build(cx).label("Toggle glass frost"))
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

        let mut snip = CodeBlock::new(
            format!("{}:code", self.key),
            "rust",
            shader_snippet(self.preset, self.phase),
        )
        .command("rs")
        .copy(self.copy_label, self.copied);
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
    fn shader_preset_catalog_contains_all_eight_styles() {
        assert_eq!(ShaderPreset::ALL.len(), 8);
        assert!(shader_snippet(ShaderPreset::Borealis, 0.28).contains("ShaderPreset::Borealis"));
    }
}
