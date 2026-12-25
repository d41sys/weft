//! Ambient effects: areas that move behind content (gradients, blobs, dots, particles, weather,
//! shaders), a celebration, the beam diagram and the shader studio.

use weft::{Align, Builtin, Color, Cx, El, Point, Shader, col, shader, wrap_row};
use weft_kit::{
    AnimatedBeam, BlobFx, ButtonSize, Card, CardStyle, CelebrationFx, CelebrationKind, Effect,
    EffectKind, FxClock, FxPointer, GradientFx, Heading, MatrixFx, MatrixTrigger, ParticleFx,
    RevealFrom, Segmented, ShaderBackdrop, ShaderPreset, ShaderStudio, ShaderSwatch, Switch, Tag,
    Text, TextInk, TypeSize, WeatherFx, WeatherKind,
};

use super::{action, play_pause, replay, staged};
use crate::App;
use crate::doc::{DocPage, Example, readout};

/// Rings of light from two places, crossing: the example of a shader of the app's own.
const RIPPLES: &str = "
fn ring(at: vec2f, source: vec2f, every: f32) -> f32 {
    let d = distance(at, source);
    return (0.5 + 0.5 * cos(d / every - frame.time * 2.0)) * exp(-d / frame.size.y);
}

fn paint(at: vec2f) -> vec4f {
    let light = vec3f(value(0), value(1), value(2));
    let base = vec3f(value(3), value(4), value(5));
    let a = ring(at, frame.size * vec2f(0.28, 0.5), 9.0);
    let b = ring(at, frame.size * vec2f(0.72, 0.5), 6.0);
    return vec4f(mix(base, light, clamp(a + b, 0.0, 1.0)), 1.0);
}
";

/// The models of the ambient effects.
pub struct Ambient {
    pub effect_kind: usize,
    pub effect_playing: bool,
    pub blob_playing: bool,
    pub blob_seed: u64,
    pub blob_count: usize,
    pub confetti: FxClock,
    pub fireworks: FxClock,
    pub gradient_playing: bool,
    pub gradient_seed: u64,
    pub grain: usize,
    pub matrix: FxClock,
    pub matrix_from: usize,
    pub matrix_hover: FxClock,
    pub particles: FxPointer,
    pub gathered: bool,
    pub particles_playing: bool,
    pub weather_kind: usize,
    pub weather_playing: bool,
    pub weather_intensity: usize,
    pub shader: usize,
    pub shader_playing: bool,
    pub shader_frost: bool,
    pub ripples: Shader,
    pub beam_phase: f32,
    pub beam_playing: bool,
    pub studio_preset: ShaderPreset,
    pub studio_phase: f32,
    pub studio_intensity: f32,
    pub studio_frost: bool,
    pub studio_playing: bool,
    pub studio_copied: bool,
    pub swatch: ShaderPreset,
}

impl Default for Ambient {
    fn default() -> Ambient {
        Ambient {
            effect_kind: 1,
            effect_playing: true,
            blob_playing: true,
            blob_seed: 1,
            blob_count: 0,
            confetti: FxClock::new(),
            fireworks: FxClock::new(),
            gradient_playing: true,
            gradient_seed: 1,
            grain: 1,
            matrix: FxClock::new(),
            matrix_from: 0,
            matrix_hover: FxClock::new(),
            particles: FxPointer::new(),
            gathered: false,
            particles_playing: true,
            weather_kind: 0,
            weather_playing: true,
            weather_intensity: 1,
            shader: 0,
            shader_playing: true,
            shader_frost: false,
            ripples: Shader::picture(RIPPLES).expect("the shader of the page"),
            beam_phase: 0.0,
            beam_playing: true,
            studio_preset: ShaderPreset::Borealis,
            studio_phase: 0.35,
            studio_intensity: 1.0,
            studio_frost: true,
            studio_playing: true,
            studio_copied: false,
            swatch: ShaderPreset::Mercury,
        }
    }
}

const PRESETS: [ShaderPreset; 8] = [
    ShaderPreset::Borealis,
    ShaderPreset::SilkMesh,
    ShaderPreset::Mercury,
    ShaderPreset::SunsetGlass,
    ShaderPreset::Contour,
    ShaderPreset::IrisOrb,
    ShaderPreset::BayerDrift,
    ShaderPreset::EmberBloom,
];

/// A heading and a line laid over an ambient effect.
fn hero(cx: &Cx, title: &str, words: &str) -> El<App> {
    let t = cx.theme();
    col()
        .align(Align::Center)
        .gap(t.spacing.s1)
        .child(Heading::new(title).size(TypeSize::Xl).build(cx))
        .child(Text::new(words).ink(TextInk::Body).build(cx))
}

fn small_pick<const N: usize>(
    cx: &Cx,
    key: &str,
    label: &str,
    words: [&str; N],
    at: usize,
    set: fn(&mut Ambient, usize),
) -> El<App> {
    Segmented::new(key.to_string(), label, words)
        .size(ButtonSize::Small)
        .selected(Some(at))
        .on_select(move |s: &mut App, _, i| set(&mut s.motion_effects_theming.ambient, i))
        .build(cx)
}

/// One selectable tag per choice, keyed `<key>-<i>`: a picker for more choices than a
/// segmented control holds.
fn tag_pick(
    cx: &Cx,
    key: &str,
    names: &[&str],
    at: usize,
    set: fn(&mut Ambient, usize),
) -> El<App> {
    wrap_row()
        .w_full()
        .gap(cx.theme().spacing.s1)
        .children(names.iter().enumerate().map(|(i, name)| {
            Tag::new(*name)
                .key(format!("{key}-{i}"))
                .selected(i == at)
                .on_press(move |s: &mut App, _| set(&mut s.motion_effects_theming.ambient, i))
                .build(cx)
        }))
}

fn toggle(key: &str, playing: bool, flip: fn(&mut Ambient)) -> weft_kit::Button<App> {
    play_pause(key, playing)
        .on_press(move |s: &mut App, _| flip(&mut s.motion_effects_theming.ambient))
}

pub fn effect(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.ambient;
    let kinds = EffectKind::all();
    let kind = kinds[st.effect_kind.min(kinds.len() - 1)];
    let names: Vec<&str> = kinds.iter().map(|k| k.name()).collect();
    DocPage::of("effect")
        .example(
            Example::new(
                "effect-kinds",
                "One slot, any effect",
                staged(
                    cx,
                    Effect::new("effect-demo", kind)
                        .height(220.0)
                        .playing(st.effect_playing)
                        .child(hero(cx, "Same content", kind.name()))
                        .build(cx),
                    [
                        toggle("effect-play", st.effect_playing, |a| {
                            a.effect_playing = !a.effect_playing
                        })
                        .build(cx),
                        tag_pick(cx, "effect-kind", &names, st.effect_kind, |a, i| {
                            a.effect_kind = i
                        }),
                    ],
                ),
            )
            .description(
                "The template keeps its area, colours and content; the effect is one setting.",
            )
            .code(
                r#"Effect::new("hero", EffectKind::Weather(WeatherKind::Snow))
    .height(220.0)
    .playing(s.in_view)
    .child(hero)
    .build(cx)"#,
            )
            .note("EffectKind::all() lists every kind for a picker, with name() for its words.")
            .note("For the settings a kind has of its own, use that effect directly."),
        )
        .build(s, cx)
}

pub fn blob_fx(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.ambient;
    let count = [3, 5, 8][st.blob_count];
    DocPage::of("blob-fx")
        .example(
            Example::new(
                "blob-fx-basic",
                "Wandering blobs",
                staged(
                    cx,
                    BlobFx::new("blob-fx-demo")
                        .count(count)
                        .seed(st.blob_seed)
                        .playing(st.blob_playing)
                        .child(hero(cx, "Lively", "Three round parts melt into each blob."))
                        .build(cx),
                    [
                        toggle("blob-fx-play", st.blob_playing, |a| a.blob_playing = !a.blob_playing)
                            .build(cx),
                        action("blob-fx-shuffle", "New blobs")
                            .icon(Builtin::Refresh)
                            .on_press(|s: &mut App, _| s.motion_effects_theming.ambient.blob_seed += 1)
                            .build(cx),
                        small_pick(cx, "blob-fx-count", "Blobs", ["3", "5", "8"], st.blob_count, |a, i| {
                            a.blob_count = i
                        }),
                    ],
                ),
            )
            .description("Each blob wanders and swells on the renderer's clock: the view does not run while it plays.")
            .code(
                r#"BlobFx::new("hero")
    .count(5)
    .blur(28.0)
    .seed(s.seed)
    .playing(s.in_view)
    .child(hero)
    .build(cx)"#,
            )
            .note("Set playing(false) when it is out of view and the window sleeps."),
        )
        .example(
            Example::new(
                "blob-fx-palette",
                "Your palette",
                BlobFx::new("blob-fx-warm")
                    .colors([
                        Color::rgba8(0xF9, 0x73, 0x16, 255),
                        Color::rgba8(0xEC, 0x48, 0x99, 255),
                        Color::rgba8(0xEA, 0xB3, 0x08, 255),
                    ])
                    .height(160.0)
                    .blur(40.0)
                    .speed(0.6)
                    .playing(st.blob_playing)
                    .build(cx),
            )
            .code(
                r#"BlobFx::new("warm")
    .colors([orange, pink, yellow])
    .height(160.0)
    .blur(40.0)
    .speed(0.6)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn celebration_fx(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.ambient;
    DocPage::of("celebration-fx")
        .example(
            Example::new(
                "celebration-fx-confetti",
                "Confetti",
                staged(
                    cx,
                    CelebrationFx::new("celebration-fx-demo", CelebrationKind::Confetti)
                        .height(240.0)
                        .bind(&st.confetti, |s: &mut App| {
                            &mut s.motion_effects_theming.ambient.confetti
                        })
                        .child(hero(cx, "You shipped it", "Press Replay for a burst."))
                        .build(cx),
                    [replay("celebration-fx-replay")
                        .on_press(|s: &mut App, _| {
                            s.motion_effects_theming.ambient.confetti.start()
                        })
                        .build(cx)],
                ),
            )
            .description("A burst plays once each time the app starts its clock.")
            .code(
                r#"CelebrationFx::new("party", CelebrationKind::Confetti)
    .bind(&s.party, |s: &mut App| &mut s.party)
    .child(content)
    .build(cx)

// On the press that earns it:
s.party.start();"#,
            )
            .note("The pieces fly over the content laid in with child."),
        )
        .example(
            Example::new(
                "celebration-fx-fireworks",
                "Fireworks",
                staged(
                    cx,
                    CelebrationFx::new("celebration-fx-show", CelebrationKind::Fireworks)
                        .height(240.0)
                        .seed(7)
                        .bind(&st.fireworks, |s: &mut App| {
                            &mut s.motion_effects_theming.ambient.fireworks
                        })
                        .child(hero(cx, "Launch night", "Press Replay for a show."))
                        .build(cx),
                    [replay("celebration-fx-fireworks-replay")
                        .on_press(|s: &mut App, _| {
                            s.motion_effects_theming.ambient.fireworks.start()
                        })
                        .build(cx)],
                ),
            )
            .code(
                r#"CelebrationFx::new("show", CelebrationKind::Fireworks)
    .seed(7)
    .bind(&s.show, |s: &mut App| &mut s.show)
    .build(cx)"#,
            )
            .note("looping(true) plays round and round once started."),
        )
        .build(s, cx)
}

pub fn gradient_fx(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.ambient;
    let grain = [0.0, 0.5, 1.0][st.grain];
    DocPage::of("gradient-fx")
        .example(
            Example::new(
                "gradient-fx-basic",
                "A drifting mesh",
                staged(
                    cx,
                    GradientFx::new("gradient-fx-demo")
                        .grain(grain)
                        .seed(st.gradient_seed)
                        .playing(st.gradient_playing)
                        .child(hero(cx, "Soft bands", "Colours drift through each other."))
                        .build(cx),
                    [
                        toggle("gradient-fx-play", st.gradient_playing, |a| {
                            a.gradient_playing = !a.gradient_playing
                        })
                        .build(cx),
                        action("gradient-fx-shuffle", "New arrangement")
                            .icon(Builtin::Refresh)
                            .on_press(|s: &mut App, _| {
                                s.motion_effects_theming.ambient.gradient_seed += 1
                            })
                            .build(cx),
                        small_pick(
                            cx,
                            "gradient-fx-grain",
                            "Grain",
                            ["None", "Some", "Full"],
                            st.grain,
                            |a, i| a.grain = i,
                        ),
                    ],
                ),
            )
            .description(
                "Wide glows of the theme's colours under film grain, on the renderer's clock.",
            )
            .code(
                r#"GradientFx::new("hero")
    .grain(0.5)
    .speed(1.0)
    .playing(s.in_view)
    .child(hero)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "gradient-fx-palette",
                "Your palette and base",
                GradientFx::new("gradient-fx-ember")
                    .colors([
                        Color::rgba8(0xF5, 0x9E, 0x0B, 255),
                        Color::rgba8(0xEA, 0x58, 0x0C, 255),
                        Color::rgba8(0xB9, 0x1C, 0x1C, 255),
                    ])
                    .base(Color::rgba8(0x1C, 0x10, 0x0A, 255))
                    .height(160.0)
                    .playing(st.gradient_playing)
                    .build(cx),
            )
            .code(
                r#"GradientFx::new("ember")
    .colors([amber, orange, brick])
    .base(umber)
    .height(160.0)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn matrix_fx(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.ambient;
    let from = [
        RevealFrom::Center,
        RevealFrom::Top,
        RevealFrom::Left,
        RevealFrom::Random,
    ][st.matrix_from];
    DocPage::of("matrix-fx")
        .example(
            Example::new(
                "matrix-fx-wave",
                "A wave of light",
                staged(
                    cx,
                    MatrixFx::new("matrix-fx-demo")
                        .from(from)
                        .bind(&st.matrix, |s: &mut App| {
                            &mut s.motion_effects_theming.ambient.matrix
                        })
                        .child(hero(cx, "Lit", "Each dot flashes as the front passes."))
                        .build(cx),
                    [
                        replay("matrix-fx-replay")
                            .on_press(|s: &mut App, _| {
                                s.motion_effects_theming.ambient.matrix.start()
                            })
                            .build(cx),
                        Segmented::new(
                            "matrix-fx-from",
                            "From",
                            ["Center", "Top", "Left", "Random"],
                        )
                        .size(ButtonSize::Small)
                        .selected(Some(st.matrix_from))
                        .on_select(|s: &mut App, _, i| {
                            let a = &mut s.motion_effects_theming.ambient;
                            a.matrix_from = i;
                            a.matrix.start();
                        })
                        .build(cx),
                    ],
                ),
            )
            .description("From the middle out, from an edge or at random, then a steady glow.")
            .code(
                r#"MatrixFx::new("grid")
    .from(RevealFrom::Top)
    .bind(&s.clock, |s: &mut App| &mut s.clock)
    .child(content)
    .build(cx)

// Replay:
s.clock.start();"#,
            ),
        )
        .example(
            Example::new(
                "matrix-fx-hover",
                "On hover, with flicker",
                MatrixFx::new("matrix-fx-hover-demo")
                    .trigger(MatrixTrigger::Hover)
                    .spacing(16.0)
                    .dot_size(4.0)
                    .height(160.0)
                    .flicker(true)
                    .bind(&st.matrix_hover, |s: &mut App| {
                        &mut s.motion_effects_theming.ambient.matrix_hover
                    })
                    .build(cx),
            )
            .description("The wave starts when the pointer comes onto it; lit dots twinkle after.")
            .code(
                r#"MatrixFx::new("grid")
    .trigger(MatrixTrigger::Hover)
    .spacing(16.0)
    .dot_size(4.0)
    .flicker(true)
    .bind(&s.clock, |s: &mut App| &mut s.clock)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// A ring of points, the mark the particles gather into.
fn ring(n: usize) -> Vec<Point> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            Point::new(0.5 + 0.45 * a.cos(), 0.5 + 0.45 * a.sin())
        })
        .collect()
}

pub fn particle_fx(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.ambient;
    DocPage::of("particle-fx")
        .example(
            Example::new(
                "particle-fx-basic",
                "Drift, gather, make way",
                staged(
                    cx,
                    ParticleFx::new("particle-fx-demo")
                        .count(120)
                        .mark(ring(120))
                        .gathered(st.gathered)
                        .playing(st.particles_playing)
                        .bind(&st.particles, |s: &mut App| {
                            &mut s.motion_effects_theming.ambient.particles
                        })
                        .build(cx),
                    [
                        toggle("particle-fx-play", st.particles_playing, |a| {
                            a.particles_playing = !a.particles_playing
                        })
                        .build(cx),
                        Switch::new("particle-fx-gather", "Gather into a ring")
                            .on(st.gathered)
                            .on_change(|s: &mut App, _, on| {
                                s.motion_effects_theming.ambient.gathered = on
                            })
                            .build(cx),
                    ],
                ),
            )
            .description("They drift and twinkle, fly into the mark and back, and move out of the pointer's way.")
            .code(
                r#"ParticleFx::new("field")
    .count(120)
    .mark(mark_points(&logo_path, 120))
    .gathered(s.gathered)
    .bind(&s.pointer, |s: &mut App| &mut s.pointer)
    .playing(s.in_view)
    .build(cx)"#,
            )
            .note("mark_points turns any path into points for the mark."),
        )
        .build(s, cx)
}

pub fn weather_fx(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.ambient;
    let kind = [
        WeatherKind::Rain,
        WeatherKind::Snow,
        WeatherKind::Leaves,
        WeatherKind::Storm,
    ][st.weather_kind];
    let intensity = [0.5, 1.0, 2.5][st.weather_intensity];
    DocPage::of("weather-fx")
        .example(
            Example::new(
                "weather-fx-kinds",
                "Rain, snow, leaves and a storm",
                staged(
                    cx,
                    WeatherFx::new("weather-fx-demo", kind)
                        .intensity(intensity)
                        .playing(st.weather_playing)
                        .child(hero(
                            cx,
                            "Forecast",
                            "Every piece falls on the renderer's clock.",
                        ))
                        .build(cx),
                    [
                        toggle("weather-fx-play", st.weather_playing, |a| {
                            a.weather_playing = !a.weather_playing
                        })
                        .build(cx),
                        small_pick(
                            cx,
                            "weather-fx-kind",
                            "Weather",
                            ["Rain", "Snow", "Leaves", "Storm"],
                            st.weather_kind,
                            |a, i| a.weather_kind = i,
                        ),
                        small_pick(
                            cx,
                            "weather-fx-intensity",
                            "Intensity",
                            ["Light", "Normal", "Heavy"],
                            st.weather_intensity,
                            |a, i| a.weather_intensity = i,
                        ),
                    ],
                ),
            )
            .description(
                "A storm adds lightning, which asks for a view about twelve times a second.",
            )
            .code(
                r#"WeatherFx::new("sky", WeatherKind::Snow)
    .intensity(2.5)
    .wind(10.0)
    .playing(s.in_view)
    .child(content)
    .build(cx)"#,
            )
            .note("wind slants the fall in degrees from straight down, positive to the right."),
        )
        .build(s, cx)
}

pub fn shader_backdrop(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.ambient;
    let preset = PRESETS[st.shader];
    let names: Vec<&str> = PRESETS.iter().map(|p| p.name()).collect();
    DocPage::of("shader-backdrop")
        .example(
            Example::new(
                "shader-backdrop-basic",
                "Behind any content",
                staged(
                    cx,
                    ShaderBackdrop::new("shader-backdrop-demo", preset)
                        .playing(st.shader_playing)
                        .frost(st.shader_frost)
                        .phase(0.35)
                        // On a pane of glass: the words read on every preset, light and dark.
                        .child(
                            Card::new()
                                .style(CardStyle::Frosted)
                                .child(hero(cx, preset.name(), preset.description()))
                                .build(cx),
                        )
                        .build(cx),
                    [
                        toggle("shader-backdrop-play", st.shader_playing, |a| {
                            a.shader_playing = !a.shader_playing
                        })
                        .build(cx),
                        Switch::new("shader-backdrop-frost", "Frost")
                            .on(st.shader_frost)
                            .on_change(|s: &mut App, _, on| {
                                s.motion_effects_theming.ambient.shader_frost = on
                            })
                            .build(cx),
                    ],
                ),
            )
            .description("A GPU shader behind type, glass cards or calls to action.")
            .code(
                r#"ShaderBackdrop::new("hero", ShaderPreset::Borealis)
    .playing(s.in_view)
    .frost(true)
    .phase(0.35)
    .child(content)
    .build(cx)"#,
            )
            .note(
                "Paused, it holds the phase it was given; under reduced motion it pauses itself.",
            ),
        )
        .example(
            Example::new(
                "shader-backdrop-presets",
                "Presets",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(tag_pick(
                        cx,
                        "shader-backdrop-preset",
                        &names,
                        st.shader,
                        |a, i| a.shader = i,
                    ))
                    .child(readout(
                        cx,
                        "shader-backdrop-note",
                        format!("{} · {}", preset.name(), preset.category().label()),
                    )),
            )
            .description("Eight presets in four families; the one picked shows above.")
            .code(r#"ShaderPreset::SunsetGlass.category().label() // "Liquid glass""#),
        )
        .example(
            Example::new(
                "shader-own",
                "A shader of your own",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        shader(&st.ripples)
                            .key("shader-own-demo")
                            .label("Ripples of light")
                            .shader_values([t.colors.accent, t.colors.sunken].into_iter().flat_map(
                                |c| [c.r, c.g, c.b],
                            ))
                            .shader_plays(st.shader_playing)
                            .w_full()
                            .h(200.0)
                            .radius(t.radii.large),
                    ),
            )
            .description("weft::shader fills a box with a WGSL function that gives each pixel its colour.")
            .code(
                r#"let ripples = Shader::picture("fn paint(at: vec2f) -> vec4f { .. }")?; // keep it

shader(&ripples)
    .shader_values([accent.r, accent.g, accent.b]) // value(0), value(1), value(2)
    .shader_plays(s.playing)                       // frame.time runs
    .size(660.0, 200.0)
    .radius(12.0)"#,
            )
            .note(
                "A mistake in the source is an error with its line when the shader is made, not a failure while drawing.",
            ),
        )
        .build(s, cx)
}

pub fn animated_beam(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.ambient;
    let mut beam = AnimatedBeam::new(
        "animated-beam-demo",
        "weft",
        [
            (Builtin::GitFork, "Repo"),
            (Builtin::Database, "Postgres"),
            (Builtin::Brain, "Model"),
        ],
        [(Builtin::Zap, "Metal"), (Builtin::Globe, "WebGPU")],
    )
    .pulse_phase(st.beam_phase)
    .build(cx);
    if st.beam_playing && !cx.reduced_motion() {
        beam = beam.on_visible_interval_with(1.0 / 60.0, |s: &mut App, a| {
            let b = &mut s.motion_effects_theming.ambient;
            b.beam_phase = (b.beam_phase + a.elapsed() / 2.4).fract();
        });
    }
    DocPage::of("animated-beam")
        .example(
            Example::new(
                "animated-beam-basic",
                "Sources, hub and targets",
                staged(
                    cx,
                    beam,
                    [
                        toggle("animated-beam-play", st.beam_playing, |a| {
                            a.beam_playing = !a.beam_playing
                        })
                        .build(cx),
                        replay("animated-beam-replay")
                            .on_press(|s: &mut App, _| {
                                s.motion_effects_theming.ambient.beam_phase = 0.0
                            })
                            .build(cx),
                        readout(
                            cx,
                            "animated-beam-note",
                            format!("Pulse at {:.0}%", st.beam_phase * 100.0),
                        ),
                    ],
                ),
            )
            .description("Pulses run along curved tracks from the sources into the hub and out.")
            .code(
                r#"AnimatedBeam::new("flow", "weft",
    [(Builtin::GitFork, "Repo"), (Builtin::Database, "Postgres")],
    [(Builtin::Zap, "Metal"), (Builtin::Globe, "WebGPU")])
    .pulse_phase(s.phase)
    .build(cx)
    // The app moves the pulse: here 1/2.4 of the way each second, while it can be seen.
    .on_visible_interval_with(1.0 / 60.0, |s: &mut App, a| {
        s.phase = (s.phase + a.elapsed() / 2.4).fract();
    })"#,
            )
            .note(
                "The pulse is the app's to move; a visible interval stops while it is out of view.",
            ),
        )
        .build(s, cx)
}

pub fn shader_studio(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.ambient;
    let studio = ShaderStudio::new(
        "shader-studio-demo",
        st.studio_preset,
        st.studio_phase,
        st.studio_intensity,
        st.studio_frost,
        st.studio_playing,
    )
    .copy("Copy snippet", st.studio_copied)
    .on_select(|s: &mut App, _, p| s.motion_effects_theming.ambient.studio_preset = p)
    .on_phase(|s: &mut App, _, v| s.motion_effects_theming.ambient.studio_phase = v)
    .on_intensity(|s: &mut App, _, v| s.motion_effects_theming.ambient.studio_intensity = v)
    .on_toggle_frost(|s: &mut App, _| {
        let a = &mut s.motion_effects_theming.ambient;
        a.studio_frost = !a.studio_frost;
    })
    .on_toggle_play(|s: &mut App, _| {
        let a = &mut s.motion_effects_theming.ambient;
        a.studio_playing = !a.studio_playing;
    })
    .on_copy(|s: &mut App, a| {
        let m = &mut s.motion_effects_theming.ambient;
        a.copy(weft_kit::shader_snippet(m.studio_preset, m.studio_phase));
        m.studio_copied = true;
    })
    .build(cx);
    let studio = col()
        .w_full()
        .gap(t.spacing.s3)
        .child(studio)
        .child(readout(
            cx,
            "shader-studio-readout",
            format!(
                "Phase {:.0}%, frost {}",
                st.studio_phase * 100.0,
                if st.studio_frost { "on" } else { "off" }
            ),
        ));
    let swatches = wrap_row()
        .w_full()
        .gap(t.spacing.s2)
        .children(PRESETS.iter().map(|p| {
            ShaderSwatch::new(
                format!("shader-swatch-{}", p.variant_name()),
                *p,
                *p == st.swatch,
            )
            .on_select(|s: &mut App, _, p| s.motion_effects_theming.ambient.swatch = p)
            .build(cx)
        }));
    DocPage::of("shader-studio")
        .example(
            Example::new("shader-studio-full", "The studio", studio)
                .description("A live stage, play and pause, phase, frost, intensity, the presets and the code.")
                .code(
                    r#"ShaderStudio::new("studio", s.preset, s.phase, s.intensity, s.frost, s.playing)
    .copy("Copy snippet", s.copied)
    .on_select(|s: &mut App, _, p| s.preset = p)
    .on_phase(|s: &mut App, _, v| s.phase = v)
    .on_intensity(|s: &mut App, _, v| s.intensity = v)
    .on_toggle_frost(|s: &mut App, _| s.frost = !s.frost)
    .on_toggle_play(|s: &mut App, _| s.playing = !s.playing)
    .on_copy(|s: &mut App, a| a.copy(shader_snippet(s.preset, s.phase)))
    .build(cx)"#,
                )
                .note("Every control reports to the app; the studio keeps nothing itself."),
        )
        .example(
            Example::new(
                "shader-studio-swatches",
                "ShaderSwatch",
                staged(
                    cx,
                    swatches,
                    [readout(cx, "shader-swatch-note", format!("Picked {}", st.swatch.name()))],
                ),
            )
            .description("A small live preview of a preset, for your own pickers.")
            .code(
                r#"ShaderSwatch::new("borealis", ShaderPreset::Borealis, s.pick == ShaderPreset::Borealis)
    .on_select(|s: &mut App, _, p| s.pick = p)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
