//! Effects on text and content: numbers that count, wheels to a moment, cards that turn, glitch,
//! sheen, settling letters, shine, tilt, a typewriter, the border beam and the ripple grid.

use weft::{Align, Builtin, Color, Cx, El, Justify, col, row, wrap_row};
use weft_kit::{
    BorderBeamCard, Button, ButtonSize, ButtonVariant, Card, CardStyle, CountEffect, CountFx,
    CountdownFx, CountdownLabels, CountdownModel, FlipFx, FlipModel, FxClock, FxPointer, GlitchFx,
    Heading, HoloFx, InteractiveGrid, LetterFx, LetterSpeed, LetterTrigger, Segmented, ShineFx,
    Tag, Text, TextInk, TiltCard, TiltCardModel, TiltEffect, TiltFx, Tone, TypeFx, TypeMode,
    TypeSize,
};

use super::{action, play_pause, replay, staged};
use crate::App;
use crate::doc::{DocPage, Example, readout, stage_w};

/// Two days, three hours, four minutes and five seconds.
const COUNTDOWN_START: f64 = 183_845.0;

/// The models of the text and content effects.
pub struct Effects {
    pub count: FxClock,
    pub count_money: FxClock,
    pub wheel: f64,
    pub countdown: CountdownModel,
    pub countdown_running: bool,
    pub countdown_note: String,
    pub short: CountdownModel,
    pub short_running: bool,
    pub flip: FlipModel,
    pub flip_auto: FlipModel,
    pub flip_auto_on: bool,
    pub glitch_playing: bool,
    pub glitch_intensity: usize,
    pub holo: FxPointer,
    pub letter: FxClock,
    pub letter_hover: FxClock,
    pub letter_custom: FxClock,
    pub letter_speed: usize,
    pub shine_playing: bool,
    pub tilt: FxPointer,
    pub tilt_strength: usize,
    pub tilt_presses: u32,
    pub tilt_card: TiltCardModel,
    pub tilt_card_effect: usize,
    pub tilt_card_spotlight: usize,
    pub tilt_card_clicks: u32,
    pub typing: FxClock,
    pub fading: FxClock,
    pub beam_note: String,
    pub grid_hover: Option<usize>,
    pub grid_click: Option<usize>,
}

impl Default for Effects {
    fn default() -> Effects {
        Effects {
            count: FxClock::new(),
            count_money: FxClock::new(),
            wheel: 1_280.0,
            countdown: CountdownModel::new(COUNTDOWN_START),
            countdown_running: false,
            countdown_note: "Paused".into(),
            short: CountdownModel::new(10.0),
            short_running: false,
            flip: FlipModel::new(),
            flip_auto: FlipModel::new(),
            flip_auto_on: true,
            glitch_playing: true,
            glitch_intensity: 1,
            holo: FxPointer::new(),
            letter: FxClock::new(),
            letter_hover: FxClock::new(),
            letter_custom: FxClock::new(),
            letter_speed: 1,
            shine_playing: true,
            tilt: FxPointer::new(),
            tilt_strength: 1,
            tilt_presses: 0,
            tilt_card: TiltCardModel::new(),
            tilt_card_effect: 0,
            tilt_card_spotlight: 1,
            tilt_card_clicks: 0,
            typing: FxClock::new(),
            fading: FxClock::new(),
            beam_note: "No card pressed".into(),
            grid_hover: None,
            grid_click: None,
        }
    }
}

/// A sunken card with a title and a line, for the content an effect is laid on.
fn face(cx: &Cx, title: &str, words: &str, style: CardStyle) -> El<App> {
    let t = cx.theme();
    Card::new()
        .style(style)
        .pad(t.spacing.s4)
        .child(
            col()
                .gap(t.spacing.s2)
                .child(Heading::new(title).size(TypeSize::Lg).build(cx))
                .child(Text::new(words).ink(TextInk::Muted).wrap(true).build(cx)),
        )
        .build(cx)
        .w(260.0)
        .h(150.0)
}

pub fn count_fx(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.effects;
    let smooth = row()
        .w_full()
        .align(Align::End)
        .gap(t.spacing.s6)
        .child(
            CountFx::new("count-fx-users", 48_210.0)
                .suffix(" users")
                .bind(&st.count, |s: &mut App| {
                    &mut s.motion_effects_theming.effects.count
                })
                .build(cx),
        )
        .child(
            CountFx::new("count-fx-money", 1_284.5)
                .prefix("$")
                .decimals(2)
                .duration(2.0)
                .font_size(32.0)
                .tone(Tone::Success)
                .bind(&st.count_money, |s: &mut App| {
                    &mut s.motion_effects_theming.effects.count_money
                })
                .build(cx),
        );
    let bump = |key: &str, label: &str, by: f64| {
        action(key, label)
            .on_press(move |s: &mut App, _| s.motion_effects_theming.effects.wheel += by)
            .build(cx)
    };
    DocPage::of("count-fx")
        .example(
            Example::new(
                "count-fx-smooth",
                "Smooth",
                staged(
                    cx,
                    smooth,
                    [replay("count-fx-replay")
                        .on_press(|s: &mut App, _| {
                            let e = &mut s.motion_effects_theming.effects;
                            e.count.start();
                            e.count_money.start();
                        })
                        .build(cx)],
                ),
            )
            .description("Runs from zero to the value on its clock, slowing into the end.")
            .code(
                r#"CountFx::new("money", 1_284.5)
    .prefix("$")
    .decimals(2)
    .duration(2.0)
    .tone(Tone::Success)
    .bind(&s.clock, |s: &mut App| &mut s.clock)
    .build(cx)

// Replay:
s.clock.start();"#,
            )
            .note("It starts by itself on its first frame; unbound it shows the value."),
        )
        .example(
            Example::new(
                "count-fx-wheel",
                "Wheel",
                staged(
                    cx,
                    CountFx::new("count-fx-wheel-demo", st.wheel)
                        .effect(CountEffect::Wheel)
                        .font_size(36.0)
                        .build(cx),
                    [
                        bump("count-fx-plus-1", "+1", 1.0),
                        bump("count-fx-plus-111", "+111", 111.0),
                        bump("count-fx-minus-50", "-50", -50.0),
                    ],
                ),
            )
            .description("Each digit rolls to its new figure when the value changes.")
            .code(
                r#"CountFx::new("score", s.score)
    .effect(CountEffect::Wheel)
    .font_size(36.0)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn countdown_fx(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.effects;
    let mut big = CountdownFx::new(
        "countdown-fx-launch",
        "Time to launch",
        st.countdown.remaining(),
    )
    .labels(CountdownLabels {
        days: "days".into(),
        hours: "hours".into(),
        minutes: "minutes".into(),
        seconds: "seconds".into(),
    })
    .on_complete(|s: &mut App, _| {
        s.motion_effects_theming.effects.countdown_note = "Launched".into()
    });
    if st.countdown_running {
        big = big.bind(&st.countdown, |s: &mut App| {
            &mut s.motion_effects_theming.effects.countdown
        });
    }
    let mut short = CountdownFx::new("countdown-fx-short", "Ten seconds", st.short.remaining())
        .days(false)
        .wheel(false)
        .font_size(24.0)
        .tone(Tone::Warning)
        .on_complete(|s: &mut App, _| {
            let e = &mut s.motion_effects_theming.effects;
            e.short_running = false;
            e.countdown_note = "Time is up".into();
        });
    if st.short_running {
        short = short.bind(&st.short, |s: &mut App| {
            &mut s.motion_effects_theming.effects.short
        });
    }
    DocPage::of("countdown-fx")
        .example(
            Example::new(
                "countdown-fx-wheels",
                "Wheels with labels",
                staged(
                    cx,
                    big.build(cx),
                    [
                        play_pause("countdown-fx-play", st.countdown_running)
                            .on_press(|s: &mut App, _| {
                                let e = &mut s.motion_effects_theming.effects;
                                e.countdown_running = !e.countdown_running;
                                e.countdown_note =
                                    if e.countdown_running { "Running" } else { "Paused" }.into();
                            })
                            .build(cx),
                        replay("countdown-fx-reset")
                            .on_press(|s: &mut App, _| {
                                let e = &mut s.motion_effects_theming.effects;
                                e.countdown.set(COUNTDOWN_START);
                            })
                            .build(cx),
                        readout(cx, "countdown-fx-note", st.countdown_note.clone()),
                    ],
                ),
            )
            .description("Each pair of figures rolls on a wheel to the next.")
            .code(
                r#"// In the state: CountdownModel::until(launch) or CountdownModel::new(seconds)
CountdownFx::new("launch", "Time to launch", s.left.remaining())
    .bind(&s.left, |s: &mut App| &mut s.left)
    .labels(CountdownLabels { days: "days".into(), hours: "hours".into(),
        minutes: "minutes".into(), seconds: "seconds".into() })
    .on_complete(|s: &mut App, _| s.launched = true)
    .build(cx)"#,
            )
            .note("Bound, it ticks once a second until the time is up, then stops; unbound it holds still.")
            .note("The days show while a day or more is left."),
        )
        .example(
            Example::new(
                "countdown-fx-plain",
                "Swapped figures, no days",
                staged(
                    cx,
                    short.build(cx),
                    [action("countdown-fx-short-start", "Start ten seconds")
                        .on_press(|s: &mut App, _| {
                            let e = &mut s.motion_effects_theming.effects;
                            e.short.set(10.0);
                            e.short_running = true;
                        })
                        .build(cx)],
                ),
            )
            .code(
                r#"CountdownFx::new("timer", "Ten seconds", 10.0)
    .days(false)
    .wheel(false)
    .tone(Tone::Warning)
    .bind(&s.timer, |s: &mut App| &mut s.timer)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn flip_fx(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.effects;
    let card = FlipFx::new(
        "flip-fx-card",
        "Release card",
        face(cx, "weft 1.0", "Press to turn it over.", CardStyle::Raised),
        face(
            cx,
            "What's new",
            "Tags, sheets and a docs gallery.",
            CardStyle::Tone(Tone::Accent),
        ),
    )
    .sides("Front", "Back")
    .bind(&st.flip, |s: &mut App| {
        &mut s.motion_effects_theming.effects.flip
    })
    .build(cx);
    let mut auto = FlipFx::new(
        "flip-fx-auto",
        "Turning card",
        face(cx, "Front", "Turns every two seconds.", CardStyle::Sunken),
        face(
            cx,
            "Back",
            "And back again.",
            CardStyle::Tone(Tone::Success),
        ),
    )
    .duration(0.8)
    .bind(&st.flip_auto, |s: &mut App| {
        &mut s.motion_effects_theming.effects.flip_auto
    });
    if st.flip_auto_on {
        auto = auto.auto_flip(2.0);
    }
    DocPage::of("flip-fx")
        .example(
            Example::new(
                "flip-fx-press",
                "Turn on a press",
                staged(
                    cx,
                    card,
                    [
                        action("flip-fx-turn", "Turn it")
                            .on_press(|s: &mut App, _| s.motion_effects_theming.effects.flip.flip())
                            .build(cx),
                        readout(
                            cx,
                            "flip-fx-note",
                            if st.flip.is_flipped() {
                                "Back"
                            } else {
                                "Front"
                            },
                        ),
                    ],
                ),
            )
            .description("The front swings away to an edge and the back comes round from it.")
            .code(
                r#"FlipFx::new("card", "Release card", front, back)
    .sides("Front", "Back")
    .bind(&s.flip, |s: &mut App| &mut s.flip)
    .build(cx)

// From elsewhere:
s.flip.flip();"#,
            )
            .note(
                "Enter and Space turn it as a press does; pressable(false) leaves it to the app.",
            ),
        )
        .example(
            Example::new(
                "flip-fx-auto-turn",
                "Turns by itself",
                staged(
                    cx,
                    row().gap(t.spacing.s3).child(auto.build(cx)),
                    [play_pause("flip-fx-auto-play", st.flip_auto_on)
                        .on_press(|s: &mut App, _| {
                            let e = &mut s.motion_effects_theming.effects;
                            e.flip_auto_on = !e.flip_auto_on;
                        })
                        .build(cx)],
                ),
            )
            .code(
                r#"FlipFx::new("tips", "Tips", front, back)
    .duration(0.8)
    .auto_flip(2.0)
    .bind(&s.tips, |s: &mut App| &mut s.tips)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn glitch_fx(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.effects;
    let intensity = [0.5, 1.0, 2.0][st.glitch_intensity];
    let demo = col()
        .w_full()
        .gap(t.spacing.s4)
        .child(
            GlitchFx::text("glitch-fx-line", "SIGNAL LOST")
                .font_size(40.0)
                .intensity(intensity)
                .playing(st.glitch_playing)
                .build(cx),
        )
        .child(
            GlitchFx::new(
                "glitch-fx-card",
                face(
                    cx,
                    "Breaking news",
                    "Any content can break up.",
                    CardStyle::Raised,
                ),
            )
            .interval(1.6)
            .intensity(intensity)
            .playing(st.glitch_playing)
            .build(cx),
        );
    DocPage::of("glitch-fx")
        .example(
            Example::new(
                "glitch-fx-basic",
                "Text and content",
                staged(
                    cx,
                    demo,
                    [
                        play_pause("glitch-fx-play", st.glitch_playing)
                            .on_press(|s: &mut App, _| {
                                let e = &mut s.motion_effects_theming.effects;
                                e.glitch_playing = !e.glitch_playing;
                            })
                            .build(cx),
                        Segmented::new(
                            "glitch-fx-intensity",
                            "Intensity",
                            ["Soft", "Normal", "Hard"],
                        )
                        .size(ButtonSize::Small)
                        .selected(Some(st.glitch_intensity))
                        .on_select(|s: &mut App, _, i| {
                            s.motion_effects_theming.effects.glitch_intensity = i
                        })
                        .build(cx),
                    ],
                ),
            )
            .description(
                "Now and again it jumps, bands tear, and a line splits into red and cyan ghosts.",
            )
            .code(
                r#"GlitchFx::text("headline", "SIGNAL LOST")
    .font_size(40.0)
    .intensity(2.0)
    .build(cx)

GlitchFx::new("card", content).interval(1.6).playing(s.in_view).build(cx)"#,
            )
            .note("Between bursts it is still. Set playing(false) when it is out of view."),
        )
        .build(s, cx)
}

pub fn holo_fx(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.effects;
    let at = match st.holo.at() {
        Some((x, y)) => format!("Pointer at {:.0}%, {:.0}%", x * 100.0, y * 100.0),
        None => "Pointer away".to_string(),
    };
    DocPage::of("holo-fx")
        .example(
            Example::new(
                "holo-fx-basic",
                "A foil card",
                staged(
                    cx,
                    wrap_row()
                        .gap(t.spacing.s5)
                        .child(
                            HoloFx::new(
                                "holo-fx-card",
                                face(cx, "Founder pass", "No. 0001 · weft", CardStyle::Raised),
                            )
                            .bind(&st.holo, |s: &mut App| {
                                &mut s.motion_effects_theming.effects.holo
                            })
                            .build(cx),
                        )
                        .child(
                            HoloFx::new(
                                "holo-fx-still",
                                face(
                                    cx,
                                    "At rest",
                                    "Unbound, the sheen holds still.",
                                    CardStyle::Raised,
                                ),
                            )
                            .intensity(1.6)
                            .build(cx),
                        ),
                    [readout(cx, "holo-fx-note", at)],
                ),
            )
            .description("A rainbow and a fine grain over the card, turning with the pointer.")
            .code(
                r#"HoloFx::new("pass", content)
    .bind(&s.pointer, |s: &mut App| &mut s.pointer)
    .intensity(1.0)
    .build(cx)"#,
            )
            .note("The view runs again only when the pointer crosses into another zone."),
        )
        .build(s, cx)
}

pub fn letter_fx(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.effects;
    let speed = [LetterSpeed::Fast, LetterSpeed::Medium, LetterSpeed::Slow][st.letter_speed];
    DocPage::of("letter-fx")
        .example(
            Example::new(
                "letter-fx-instant",
                "On its first frame",
                staged(
                    cx,
                    LetterFx::new("letter-fx-demo", "SIGNAL VERIFIED")
                        .speed(speed)
                        .font_size(28.0)
                        .tone(Tone::Accent)
                        .bind(&st.letter, |s: &mut App| {
                            &mut s.motion_effects_theming.effects.letter
                        })
                        .build(cx),
                    [
                        replay("letter-fx-replay")
                            .on_press(|s: &mut App, _| {
                                s.motion_effects_theming.effects.letter.start()
                            })
                            .build(cx),
                        Segmented::new("letter-fx-speed", "Speed", ["Fast", "Medium", "Slow"])
                            .size(ButtonSize::Small)
                            .selected(Some(st.letter_speed))
                            .on_select(|s: &mut App, _, i| {
                                let e = &mut s.motion_effects_theming.effects;
                                e.letter_speed = i;
                                e.letter.start();
                            })
                            .build(cx),
                    ],
                ),
            )
            .description("Random characters settle into each letter, left to right.")
            .code(
                r#"LetterFx::new("status", "SIGNAL VERIFIED")
    .speed(LetterSpeed::Fast)
    .tone(Tone::Accent)
    .bind(&s.clock, |s: &mut App| &mut s.clock)
    .build(cx)

// Replay:
s.clock.start();"#,
            )
            .note("The monospace face keeps the line's width while it cycles."),
        )
        .example(
            Example::new(
                "letter-fx-triggers",
                "On hover, or when the app says",
                staged(
                    cx,
                    col()
                        .gap(t.spacing.s3)
                        .child(
                            LetterFx::new("letter-fx-hover", "Hover over this line")
                                .trigger(LetterTrigger::Hover)
                                .mono(false)
                                .bind(&st.letter_hover, |s: &mut App| {
                                    &mut s.motion_effects_theming.effects.letter_hover
                                })
                                .build(cx),
                        )
                        .child(
                            LetterFx::new("letter-fx-custom", "Decrypting the payload")
                                .trigger(LetterTrigger::Custom)
                                .charset("01")
                                .bind(&st.letter_custom, |s: &mut App| {
                                    &mut s.motion_effects_theming.effects.letter_custom
                                })
                                .build(cx),
                        ),
                    [action("letter-fx-decrypt", "Decrypt")
                        .on_press(|s: &mut App, _| {
                            s.motion_effects_theming.effects.letter_custom.start()
                        })
                        .build(cx)],
                ),
            )
            .code(
                r#"LetterFx::new("payload", "Decrypting the payload")
    .trigger(LetterTrigger::Custom)
    .charset("01")
    .bind(&s.clock, |s: &mut App| &mut s.clock)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn shine_fx(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let playing = s.motion_effects_theming.effects.shine_playing;
    let demo = col()
        .gap(t.spacing.s3)
        .child(
            ShineFx::new("shine-fx-headline", "Built for the speed of thought")
                .font_size(32.0)
                .playing(playing)
                .build(cx),
        )
        .child(
            ShineFx::new("shine-fx-accent", "New: the docs gallery")
                .speed(2.0)
                .band(6.0)
                .tone(Tone::Accent)
                .playing(playing)
                .build(cx),
        );
    DocPage::of("shine-fx")
        .example(
            Example::new(
                "shine-fx-basic",
                "A sweep of light",
                staged(
                    cx,
                    demo,
                    [play_pause("shine-fx-play", playing)
                        .on_press(|s: &mut App, _| {
                            let e = &mut s.motion_effects_theming.effects;
                            e.shine_playing = !e.shine_playing;
                        })
                        .build(cx)],
                ),
            )
            .description("The letters rest muted and light up as the band passes.")
            .code(
                r#"ShineFx::new("tagline", "New: the docs gallery")
    .speed(2.0)
    .band(6.0)
    .tone(Tone::Accent)
    .playing(s.in_view)
    .build(cx)"#,
            )
            .note("speed is the seconds from one pass to the next, the rest included."),
        )
        .build(s, cx)
}

pub fn tilt_fx(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.effects;
    let strength = [0.5, 1.0, 2.0][st.tilt_strength];
    DocPage::of("tilt-fx")
        .example(
            Example::new(
                "tilt-fx-basic",
                "Lean to the pointer",
                staged(
                    cx,
                    row().gap(t.spacing.s5).child(
                        TiltFx::new(
                            "tilt-fx-card",
                            face(
                                cx,
                                "Move over me",
                                "It leans, and a glare follows.",
                                CardStyle::Raised,
                            ),
                        )
                        .strength(strength)
                        .bind(&st.tilt, |s: &mut App| {
                            &mut s.motion_effects_theming.effects.tilt
                        })
                        .on_press(|s: &mut App, _| {
                            s.motion_effects_theming.effects.tilt_presses += 1
                        })
                        .build(cx),
                    ),
                    [
                        Segmented::new(
                            "tilt-fx-strength",
                            "Strength",
                            ["Gentle", "Normal", "Strong"],
                        )
                        .size(ButtonSize::Small)
                        .selected(Some(st.tilt_strength))
                        .on_select(|s: &mut App, _, i| {
                            s.motion_effects_theming.effects.tilt_strength = i
                        })
                        .build(cx),
                        readout(
                            cx,
                            "tilt-fx-note",
                            format!("Pressed {} times", st.tilt_presses),
                        ),
                    ],
                ),
            )
            .description("It tilts in 3D perspective toward the pointer on the gentle spring.")
            .code(
                r#"TiltFx::new("card", content)
    .strength(2.0)
    .bind(&s.pointer, |s: &mut App| &mut s.pointer)
    .on_press(|s: &mut App, a| open(s, a))
    .build(cx)"#,
            )
            .note("glare(false) leaves the lean alone. Unbound it stays at rest."),
        )
        .example(
            Example::new(
                "tilt-card-example",
                "TiltCard with spotlight",
                staged(
                    cx,
                    row().gap(t.spacing.s5).child(
                        TiltCard::new(
                            "tilt-card-demo",
                            col()
                                .w(stage_w(cx, 320.0))
                                .h(196.0)
                                .pad(t.spacing.s5)
                                .radius(t.radii.large)
                                .linear_gradient(
                                    135.0,
                                    [
                                        (0.0, Color::rgba8(24, 24, 34, 255)),
                                        (1.0, Color::rgba8(48, 44, 72, 255)),
                                    ],
                                )
                                .border(1.0, Color::WHITE.with_alpha(0.14))
                                .justify(Justify::SpaceBetween)
                                .child(
                                    row()
                                        .w_full()
                                        .justify(Justify::SpaceBetween)
                                        .align(Align::Center)
                                        .child(
                                            Heading::new("Tilt Card")
                                                .size(TypeSize::Lg)
                                                .build(cx)
                                                .color(Color::WHITE),
                                        )
                                        .child(
                                            Button::new("tilt-card-action", "Action")
                                                .variant(ButtonVariant::Secondary)
                                                .size(ButtonSize::Small)
                                                .on_press(|s: &mut App, _| {
                                                    s.motion_effects_theming
                                                        .effects
                                                        .tilt_card_clicks += 1;
                                                })
                                                .build(cx),
                                        ),
                                )
                                .child(
                                    col()
                                        .gap(t.spacing.s1)
                                        .child(
                                            Text::new("5367 4567 8901 2345")
                                                .build(cx)
                                                .color(Color::WHITE.with_alpha(0.92)),
                                        )
                                        .child(
                                            row()
                                                .w_full()
                                                .justify(Justify::SpaceBetween)
                                                .child(
                                                    Text::new("John Doe")
                                                        .build(cx)
                                                        .color(Color::WHITE.with_alpha(0.65)),
                                                )
                                                .child(
                                                    Text::new("Exp. 12/25")
                                                        .build(cx)
                                                        .color(Color::WHITE.with_alpha(0.65)),
                                                ),
                                        ),
                                ),
                        )
                        .tilt_limit(15.0)
                        .scale(1.05)
                        .perspective(1200.0)
                        .effect(if st.tilt_card_effect == 0 {
                            TiltEffect::Evade
                        } else {
                            TiltEffect::Gravitate
                        })
                        .spotlight(st.tilt_card_spotlight == 1)
                        .bind(&st.tilt_card, |s: &mut App| {
                            &mut s.motion_effects_theming.effects.tilt_card
                        })
                        .build(cx),
                    ),
                    [
                        Segmented::new("tilt-card-effect", "Effect", ["Evade", "Gravitate"])
                            .size(ButtonSize::Small)
                            .selected(Some(st.tilt_card_effect))
                            .on_select(|s: &mut App, _, i| {
                                s.motion_effects_theming.effects.tilt_card_effect = i
                            })
                            .build(cx),
                        Segmented::new("tilt-card-spotlight", "Spotlight", ["Off", "On"])
                            .size(ButtonSize::Small)
                            .selected(Some(st.tilt_card_spotlight))
                            .on_select(|s: &mut App, _, i| {
                                s.motion_effects_theming.effects.tilt_card_spotlight = i
                            })
                            .build(cx),
                        readout(
                            cx,
                            "tilt-card-note",
                            format!("Action {} times", st.tilt_card_clicks),
                        ),
                    ],
                ),
            )
            .description(
                "Interactive 3D perspective tilt card with hover scale, evade/gravitate direction, \
                 click-through circular spotlight, and clickable children.",
            )
            .code(
                r#"TiltCard::new("card", content)
    .tilt_limit(15.0)
    .scale(1.05)
    .perspective(1200.0)
    .effect(TiltEffect::Evade)
    .spotlight(true)
    .bind(&s.tilt_card, |s: &mut App| &mut s.tilt_card)
    .build(cx)"#,
            )
            .note(
                "The spotlight ignores pointer events so buttons inside the card stay clickable.",
            ),
        )
        .build(s, cx)
}

pub fn type_fx(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.effects;
    DocPage::of("type-fx")
        .example(
            Example::new(
                "type-fx-type",
                "Typewriter",
                staged(
                    cx,
                    row()
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .child(Heading::new("Build").size(TypeSize::Xl).build(cx))
                        .child(
                            TypeFx::new("type-fx-demo", ["dashboards", "editors", "games"])
                                .font_size(24.0)
                                .tone(Tone::Accent)
                                .looping(false)
                                .bind(&st.typing, |s: &mut App| &mut s.motion_effects_theming.effects.typing)
                                .build(cx),
                        ),
                    [replay("type-fx-replay")
                        .on_press(|s: &mut App, _| s.motion_effects_theming.effects.typing.start())
                        .build(cx)],
                ),
            )
            .description("Types each word, holds it, deletes it and types the next.")
            .code(
                r#"TypeFx::new("hero", ["dashboards", "editors", "games"])
    .looping(false)
    .tone(Tone::Accent)
    .bind(&s.clock, |s: &mut App| &mut s.clock)
    .build(cx)"#,
            )
            .note("looping(false) types the words once and leaves the last; by default it goes round."),
        )
        .example(
            Example::new(
                "type-fx-fade",
                "Fading letters",
                staged(
                    cx,
                    TypeFx::new("type-fx-fade-demo", ["cargo test -p weft-kit --locked"])
                        .mode(TypeMode::Fade)
                        .mono()
                        .speed(30.0)
                        .looping(false)
                        .bind(&st.fading, |s: &mut App| &mut s.motion_effects_theming.effects.fading)
                        .build(cx),
                    [replay("type-fx-fade-replay")
                        .on_press(|s: &mut App, _| s.motion_effects_theming.effects.fading.start())
                        .build(cx)],
                ),
            )
            .code(
                r#"TypeFx::new("cmd", ["cargo test -p weft-kit --locked"])
    .mode(TypeMode::Fade)
    .mono()
    .speed(30.0)
    .looping(false)
    .bind(&s.clock, |s: &mut App| &mut s.clock)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn border_beam_card(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.effects;
    let card = |i: usize, eyebrow: &str, title: &str, body: &str, metric: &str, glyph, tone| {
        let name = title.to_string();
        BorderBeamCard::new(
            format!("border-beam-card-{i}"),
            eyebrow,
            title,
            body,
            metric,
            glyph,
            tone,
        )
        .on_press(move |s: &mut App, _| {
            s.motion_effects_theming.effects.beam_note = format!("Pressed {name}")
        })
        .build(cx)
    };
    DocPage::of("border-beam-card")
        .example(
            Example::new(
                "border-beam-card-tones",
                "Tones",
                staged(
                    cx,
                    wrap_row()
                        .w_full()
                        .gap(t.spacing.s3)
                        .child(card(
                            0,
                            "Speed",
                            "Frame time",
                            "Median over the last hour.",
                            "4.2 ms",
                            Builtin::Zap,
                            Tone::Accent,
                        ))
                        .child(card(
                            1,
                            "Trust",
                            "Checks",
                            "Every script passed.",
                            "340/340",
                            Builtin::Shield,
                            Tone::Success,
                        ))
                        .child(card(
                            2,
                            "Launch",
                            "Rollout",
                            "Two regions to go.",
                            "72%",
                            Builtin::Rocket,
                            Tone::Warning,
                        )),
                    [readout(cx, "border-beam-card-note", st.beam_note.clone())],
                ),
            )
            .description("A light that runs round the border, an icon tile and a figure.")
            .code(
                r#"BorderBeamCard::new("speed", "Speed", "Frame time", "Median over the last hour.",
    "4.2 ms", Builtin::Zap, Tone::Accent)
    .on_press(|s: &mut App, a| open_speed(s, a))
    .build(cx)"#,
            )
            .note("The light runs on the renderer's clock, so the app does no work while it moves; under reduced motion the whole border is lit and stands still."),
        )
        .build(s, cx)
}

pub fn interactive_grid(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.effects;
    let active = st.grid_click.or(st.grid_hover);
    let note = match (st.grid_hover, st.grid_click) {
        (_, Some(c)) => format!("Clicked cell {c}"),
        (Some(h), None) => format!("Over cell {h}"),
        (None, None) => "Move over the grid".into(),
    };
    DocPage::of("interactive-grid")
        .example(
            Example::new(
                "interactive-grid-basic",
                "A ripple",
                staged(
                    cx,
                    InteractiveGrid::new("interactive-grid-demo", 4, 10, active)
                        .on_hover(|s: &mut App, _, cell| {
                            s.motion_effects_theming.effects.grid_hover = cell
                        })
                        .on_click(|s: &mut App, _, cell| {
                            let e = &mut s.motion_effects_theming.effects;
                            e.grid_click = if e.grid_click == Some(cell) {
                                None
                            } else {
                                Some(cell)
                            };
                        })
                        .build(cx),
                    [
                        readout(cx, "interactive-grid-note", note),
                        Tag::new("4 × 10").build(cx),
                    ],
                ),
            )
            .description("The glow spreads from the active cell, fading with distance.")
            .code(
                r#"InteractiveGrid::new("grid", 4, 10, s.clicked.or(s.hovered))
    .on_hover(|s: &mut App, _, cell| s.hovered = cell)
    .on_click(|s: &mut App, _, cell| s.clicked = Some(cell))
    .build(cx)"#,
            )
            .note("Cells are keyed <key>:g:<index>, row by row."),
        )
        .build(s, cx)
}
