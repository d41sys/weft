//! Status and feedback: what is loading, how far it has got, what state a thing is in, and what
//! a place says when it has nothing, or when something is done.

use weft::{Align, Builtin, Color, ColorExt, Cx, El, Path, Point, col, el, icon, row};
use weft_kit::{
    Button, ButtonSize, ButtonVariant, ContextualSaveBar, EmptyState, LogoLoader,
    NotificationStack, ProgressBar, ProgressCircle, ResultKind, ResultView, Segmented, Skeleton,
    Spinner, SpinnerVariant, StackAlert, StatusIndicator, StatusSize, StatusState, Switch, Tag,
    TagSize, Text, TextInk, TextInput, Tone, User, WorkflowState,
};

use super::{TONES, st, st_mut};
use crate::App;
use crate::doc::{DocPage, Example, captioned, demos, note, readout, say, stage_w};

/// The −10 % and +10 % buttons of the live progress examples.
fn steppers(cx: &Cx, key: &str) -> El<App> {
    row()
        .gap(cx.theme().spacing.s2)
        .child(
            Button::new(format!("{key}-less"), "−10%")
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Small)
                .on_press(|s: &mut App, _| {
                    let d = st_mut(s);
                    d.progress = ((d.progress - 0.1) * 10.0).round() / 10.0;
                    d.progress = d.progress.max(0.0);
                })
                .build(cx),
        )
        .child(
            Button::new(format!("{key}-more"), "+10%")
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Small)
                .on_press(|s: &mut App, _| {
                    let d = st_mut(s);
                    d.progress = ((d.progress + 0.1) * 10.0).round() / 10.0;
                    d.progress = d.progress.min(1.0);
                })
                .build(cx),
        )
}

// ---------------------------------------------------------------------------------------------
// Spinner

/// Every style of the Spinner, with the name its caption shows and its size: a dot's diameter
/// for Dots, the side of its square for the others.
const SPINNER_STYLES: [(SpinnerVariant, &str, f32); 31] = [
    (SpinnerVariant::Ring, "Ring", 32.0),
    (SpinnerVariant::Dots, "Dots", 6.0),
    (SpinnerVariant::Arc, "Arc", 32.0),
    (SpinnerVariant::Bars, "Bars", 32.0),
    (SpinnerVariant::Grid, "Grid", 32.0),
    (SpinnerVariant::Orbit, "Orbit", 32.0),
    (SpinnerVariant::Thinking, "Thinking", 32.0),
    (SpinnerVariant::Shimmer, "Shimmer", 32.0),
    (SpinnerVariant::Segments, "Segments", 32.0),
    (SpinnerVariant::Morph, "Morph", 32.0),
    (SpinnerVariant::Helix, "Helix", 32.0),
    (SpinnerVariant::Ripple, "Ripple", 32.0),
    (SpinnerVariant::Comet, "Comet", 32.0),
    (SpinnerVariant::Duo, "Duo", 32.0),
    (SpinnerVariant::Clock, "Clock", 32.0),
    (SpinnerVariant::Infinity, "Infinity", 32.0),
    (SpinnerVariant::Flip, "Flip", 32.0),
    (SpinnerVariant::Track, "Track", 32.0),
    (SpinnerVariant::Gyro, "Gyro", 32.0),
    (SpinnerVariant::Globe, "Globe", 32.0),
    (SpinnerVariant::Cube, "Cube", 32.0),
    (SpinnerVariant::Coin, "Coin", 32.0),
    (SpinnerVariant::Layers, "Layers", 32.0),
    (SpinnerVariant::Planet, "Planet", 32.0),
    (SpinnerVariant::PixelTwinkle, "Twinkle", 32.0),
    (SpinnerVariant::PixelScan, "Scan", 32.0),
    (SpinnerVariant::PixelChase, "Chase", 32.0),
    (SpinnerVariant::PixelRise, "Rise", 32.0),
    (SpinnerVariant::PixelRipple, "Pixel ripple", 32.0),
    (SpinnerVariant::Swarm, "Swarm", 32.0),
    (SpinnerVariant::Vortex, "Vortex", 32.0),
];

/// The app's own brand colour, which the model-at-work spinners take with `ink`.
const BRAND: u32 = 0x7C5CFF;

pub fn spinner(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    DocPage::of("spinner")
        .example(
            Example::new(
                "spinner-ring",
                "Ring",
                demos(cx).children([16.0, 24.0, 32.0, 48.0].into_iter().map(|px| {
                    // A common box as tall as the largest, so every caption sits on one line.
                    captioned(
                        cx,
                        &format!("{px} px"),
                        el().size(48.0, 48.0).center().child(
                            Spinner::new(format!("spinner-ring-{px}"), "Loading")
                                .size(px)
                                .build(cx),
                        ),
                    )
                })),
            )
            .description("Eight dots round a ring, lit in turn. size is the diameter.")
            .code(r#"Spinner::new("loading", "Loading").size(24.0).build(cx)"#)
            .note("Tools hear it as busy, named by its label. Reduced motion draws it still."),
        )
        .example(
            Example::new(
                "spinner-styles",
                "Styles",
                demos(cx).children(SPINNER_STYLES.into_iter().map(|(variant, name, px)| {
                    let slug = name.to_lowercase().replace(' ', "-");
                    // A common 32 px box, so every caption sits on one line.
                    captioned(
                        cx,
                        name,
                        el().size(32.0, 32.0).center().child(
                            Spinner::new(format!("spinner-style-{slug}"), "Loading")
                                .variant(variant)
                                .size(px)
                                .build(cx),
                        ),
                    )
                })),
            )
            .description("One Spinner in thirty-one styles: pick the one that suits the wait.")
            .code(
                r#"Spinner::new("loading", "Loading")
    .variant(SpinnerVariant::Orbit)
    .size(32.0)
    .build(cx)"#,
            )
            .note("Arc, Bars and Grid are quiet, modern defaults for a panel or a page.")
            .note("Orbit swings three dots round tilted orbits, nearer and brighter in front.")
            .note("Duo turns two arcs against each other; Clock sweeps a long hand round a face; Infinity runs a dot and its tail round a figure of eight.")
            .note("Flip turns a square over, one axis and then the other; Track glides a pill along a slot, for a line or a button.")
            .note("Gyro, Globe, Cube, Coin, Layers and Planet are bodies in three dimensions, lit and turned in space; they show best from 32 px.")
            .note("PixelTwinkle, PixelScan, PixelChase, PixelRise and PixelRipple are boards of dots that say what is being done; Swarm and Vortex are balls of points. The view never runs for them.")
            .note("Thinking and Shimmer are for a model at work: the tone and its neighbouring hues, or the theme's chart hues for a grey tone.")
            .note("The others are a few shapes moved by transform, opacity, corner radius or trim. Reduced motion holds every one still and asks for no frames."),
        )
        .example(
            Example::new(
                "spinner-solid",
                "In three dimensions",
                demos(cx).children(SPINNER_STYLES[18..24].iter().map(|&(variant, name, _)| {
                    captioned(
                        cx,
                        name,
                        el().size(64.0, 64.0).center().child(
                            Spinner::new(format!("spinner-solid-{}", name.to_lowercase()), "Loading")
                                .variant(variant)
                                .size(56.0)
                                .build(cx),
                        ),
                    )
                })),
            )
            .description("The six solid ones, larger, for a page or a panel that waits.")
            .code(
                r#"Spinner::new("loading", "Loading")
    .variant(SpinnerVariant::Cube)
    .size(56.0)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "spinner-pixels",
                "Made of dots",
                demos(cx).children(SPINNER_STYLES[24..].iter().map(|&(variant, name, _)| {
                    let slug = name.to_lowercase().replace(' ', "-");
                    captioned(
                        cx,
                        name,
                        el().size(64.0, 64.0).center().child(
                            Spinner::new(format!("spinner-pixels-{slug}"), "Loading")
                                .variant(variant)
                                .size(56.0)
                                .build(cx),
                        ),
                    )
                })),
            )
            .description("Larger. In a line of status they are read best at 16 px: see WorkingIndicator.")
            .code(
                r#"Spinner::new("uploading", "Uploading")
    .variant(SpinnerVariant::PixelRise)
    .size(16.0)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "spinner-model",
                "A model at work",
                demos(cx)
                    .children([24.0, 40.0, 56.0].into_iter().map(|px| {
                        // A common box as tall as the largest, so the captions line up.
                        captioned(
                            cx,
                            &format!("Thinking · {px} px"),
                            el().size(56.0, 56.0).center().child(
                                Spinner::new(format!("spinner-thinking-{px}"), "Thinking")
                                    .variant(SpinnerVariant::Thinking)
                                    .size(px)
                                    .ink(Color::hex(BRAND))
                                    .build(cx),
                            ),
                        )
                    }))
                    .child(captioned(
                        cx,
                        "Shimmer · 32 px",
                        el().size(56.0, 56.0).center().child(
                            Spinner::new("spinner-shimmer-brand", "Thinking")
                                .variant(SpinnerVariant::Shimmer)
                                .size(32.0)
                                .ink(Color::hex(BRAND))
                                .build(cx),
                        ),
                    )),
            )
            .description("Given the app's own colour, the orb and the dots take it and its neighbouring hues.")
            .code(
                r#"Spinner::new("thinking", "Thinking")
    .variant(SpinnerVariant::Thinking)
    .size(40.0)
    .ink(brand)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "spinner-dots",
                "Dots",
                demos(cx)
                    .child(
                        Spinner::dots("spinner-dots-small", "Typing")
                            .size(4.0)
                            .build(cx),
                    )
                    .child(
                        Spinner::dots("spinner-dots-medium", "Typing")
                            .size(6.0)
                            .build(cx),
                    )
                    .child(
                        Spinner::dots("spinner-dots-large", "Typing")
                            .size(8.0)
                            .build(cx),
                    ),
            )
            .description("Three pulsing dots, for a line of text or a compact control.")
            .code(r#"Spinner::dots("typing", "Typing").size(6.0).build(cx)"#),
        )
        .example(
            Example::new(
                "spinner-tones",
                "Tones",
                demos(cx).children(TONES.into_iter().map(|(tone, name)| {
                    captioned(
                        cx,
                        name,
                        Spinner::new(format!("spinner-{}", name.to_lowercase()), name)
                            .size(24.0)
                            .tone(tone)
                            .build(cx),
                    )
                })),
            )
            .code(r#"Spinner::new("saving", "Saving").tone(Tone::Success).build(cx)"#),
        )
        .example(
            Example::new(
                "spinner-button",
                "In a button",
                row()
                    .gap(t.spacing.s2)
                    .child(
                        Button::new("spinner-button-save", "Saving")
                            .loading(true)
                            .build(cx),
                    )
                    .child(
                        Button::new("spinner-button-sync", "Syncing")
                            .variant(ButtonVariant::Secondary)
                            .loading(true)
                            .build(cx),
                    ),
            )
            .description("A button that is busy draws its own spinner and ignores presses.")
            .code(r#"Button::new("save", "Saving").loading(true).build(cx)"#),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// Skeleton

pub fn skeleton(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let profile = if d.skeleton_loaded {
        col()
            .w(stage_w(cx, 320.0))
            .gap(t.spacing.s3)
            .child(
                User::new("Grace Hopper")
                    .secondary("Rear admiral · COBOL")
                    .build(cx),
            )
            .child(
                Text::new("Made the first compiler, and found the first bug in a relay.")
                    .ink(TextInk::Muted)
                    .wrap(true)
                    .build(cx),
            )
    } else {
        col()
            .w(stage_w(cx, 320.0))
            .gap(t.spacing.s3)
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(Skeleton::circle(36.0).build(cx))
                    .child(
                        col()
                            .gap(t.spacing.s1)
                            .child(Skeleton::rect(12.0).w(140.0).build(cx))
                            .child(Skeleton::rect(10.0).w(100.0).build(cx)),
                    ),
            )
            .child(Skeleton::text(2).label("Loading the profile").build(cx))
    };
    DocPage::of("skeleton")
        .example(
            Example::new(
                "skeleton-profile",
                "The shape of what is coming",
                col()
                    .gap(t.spacing.s4)
                    .child(
                        Switch::new("skeleton-loaded", "Loaded")
                            .on(d.skeleton_loaded)
                            .on_change(|s: &mut App, _, on| st_mut(s).skeleton_loaded = on)
                            .build(cx),
                    )
                    .child(profile.key("skeleton-content")),
            )
            .description("A circle, rectangles and lines in the shape of the content, pulsing calmly.")
            .code(
                r#"row()
    .child(Skeleton::circle(36.0).build(cx))
    .child(col()
        .child(Skeleton::rect(12.0).w(140.0).build(cx))
        .child(Skeleton::rect(10.0).w(100.0).build(cx)));
Skeleton::text(2).label("Loading the profile").build(cx)"#,
            )
            .note("A skeleton is decorative unless it has a label; give one label to the whole block."),
        )
        .example(
            Example::new(
                "skeleton-shapes",
                "Shapes",
                demos(cx)
                    .child(captioned(cx, "circle(48)", Skeleton::circle(48.0).build(cx)))
                    .child(captioned(
                        cx,
                        "rect(48).w(160).radius(12)",
                        Skeleton::rect(48.0).w(160.0).radius(12.0).build(cx),
                    ))
                    .child(captioned(
                        cx,
                        "text(3)",
                        col().w(200.0).child(Skeleton::text(3).build(cx)),
                    )),
            )
            .code(
                r#"Skeleton::circle(48.0).build(cx);
Skeleton::rect(48.0).w(160.0).radius(12.0).build(cx);
Skeleton::text(3).build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// ProgressBar

pub fn progress_bar(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let pct = (d.progress * 100.0).round();
    DocPage::of("progress-bar")
        .example(
            Example::new(
                "progress-bar-value",
                "A value",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        ProgressBar::new("progress-bar-live", "Uploading")
                            .value(Some(d.progress))
                            .value_text(format!("{pct}%"))
                            .build(cx),
                    )
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s3)
                            .child(steppers(cx, "progress-bar"))
                            .child(readout(cx, "progress-bar-readout", format!("{pct}%"))),
                    ),
            )
            .description("From 0 to 1; the fill moves on a spring.")
            .code(
                r#"ProgressBar::new("upload", "Uploading")
    .value(Some(s.progress))
    .value_text(format!("{pct}%"))
    .build(cx)"#,
            )
            .note("Tools hear it as a range named by its label, with value_text as its value."),
        )
        .example(
            Example::new(
                "progress-bar-tones",
                "Tones",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .children(TONES.into_iter().enumerate().map(|(i, (tone, name))| {
                        ProgressBar::new(format!("progress-bar-{}", name.to_lowercase()), name)
                            .value(Some(0.2 + 0.15 * i as f64))
                            .tone(tone)
                            .build(cx)
                    })),
            )
            .code(r#"ProgressBar::new("quota", "Quota").value(Some(0.8)).tone(Tone::Warning).build(cx)"#),
        )
        .example(
            Example::new(
                "progress-bar-indeterminate",
                "With no end in sight",
                ProgressBar::new("progress-bar-busy", "Connecting")
                    .value(None)
                    .build(cx),
            )
            .description("With no value a short part runs back and forth; reduced motion rests it in the middle.")
            .code(r#"ProgressBar::new("connect", "Connecting").value(None).build(cx)"#),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// ProgressCircle

pub fn progress_circle(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    DocPage::of("progress-circle")
        .example(
            Example::new(
                "progress-circle-value",
                "A value",
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s4)
                    .child(
                        ProgressCircle::new("progress-circle-live", "Exporting")
                            .value(Some(d.progress))
                            .size(64.0)
                            .show_value(true)
                            .build(cx),
                    )
                    .child(steppers(cx, "progress-circle")),
            )
            .description("A ring that fills from the top; show_value puts the percentage inside.")
            .code(
                r#"ProgressCircle::new("export", "Exporting")
    .value(Some(s.progress))
    .size(64.0)
    .show_value(true)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "progress-circle-sizes",
                "Sizes, strokes and tones",
                demos(cx)
                    .align(Align::End)
                    .child(captioned(
                        cx,
                        "24 px",
                        ProgressCircle::new("progress-circle-24", "Small")
                            .value(Some(0.3))
                            .size(24.0)
                            .stroke(3.0)
                            .build(cx),
                    ))
                    .child(captioned(
                        cx,
                        "40 px · success",
                        ProgressCircle::new("progress-circle-40", "Done")
                            .value(Some(1.0))
                            .size(40.0)
                            .tone(Tone::Success)
                            .build(cx),
                    ))
                    .child(captioned(
                        cx,
                        "56 px · warning",
                        ProgressCircle::new("progress-circle-56", "Quota")
                            .value(Some(0.85))
                            .size(56.0)
                            .stroke(6.0)
                            .tone(Tone::Warning)
                            .show_value(true)
                            .build(cx),
                    ))
                    .child(captioned(
                        cx,
                        "No value",
                        ProgressCircle::new("progress-circle-busy", "Working")
                            .value(None)
                            .size(40.0)
                            .build(cx),
                    )),
            )
            .code(
                r#"ProgressCircle::new("quota", "Quota")
    .value(Some(0.85))
    .size(56.0)
    .stroke(6.0)
    .tone(Tone::Warning)
    .build(cx)"#,
            )
            .note("With no value it is an arc that spins."),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// StatusIndicator

pub fn status_indicator(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let states = [
        StatusState::Online,
        StatusState::Building,
        StatusState::Degraded,
        StatusState::Error,
        StatusState::Offline,
    ];
    DocPage::of("status-indicator")
        .example(
            Example::new(
                "status-indicator-states",
                "States",
                demos(cx).children(states.into_iter().enumerate().map(|(i, state)| {
                    StatusIndicator::state(state)
                        .key(format!("status-indicator-state-{i}"))
                        .build(cx)
                })),
            )
            .description(
                "A state brings its tone and its words, and pulses while online or building.",
            )
            .code(r#"StatusIndicator::state(StatusState::Online).build(cx)"#),
        )
        .example(
            Example::new(
                "status-indicator-sizes",
                "Sizes and detail",
                col()
                    .gap(t.spacing.s3)
                    .child(
                        StatusIndicator::tone(Tone::Success)
                            .label("API")
                            .detail("99.98%")
                            .size(StatusSize::Small)
                            .build(cx),
                    )
                    .child(
                        StatusIndicator::tone(Tone::Warning)
                            .label("Search")
                            .detail("slow · 2m ago")
                            .size(StatusSize::Medium)
                            .build(cx),
                    )
                    .child(
                        StatusIndicator::tone(Tone::Danger)
                            .label("Webhooks")
                            .detail("down")
                            .pulse(true)
                            .size(StatusSize::Large)
                            .build(cx),
                    ),
            )
            .description("6, 8 and 10 px dots; detail adds quiet words after the label.")
            .code(
                r#"StatusIndicator::tone(Tone::Danger)
    .label("Webhooks")
    .detail("down")
    .pulse(true)
    .size(StatusSize::Large)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "status-indicator-dots",
                "Dot only",
                demos(cx).children(TONES.into_iter().map(|(tone, name)| {
                    StatusIndicator::tone(tone).label(name).dot_only().build(cx)
                })),
            )
            .description("dot_only hides the words but keeps them for tools.")
            .code(r#"StatusIndicator::tone(Tone::Success).label("Online").dot_only().build(cx)"#),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// Tag

const FILTERS: [&str; 4] = ["Open", "Mine", "Bugs", "Stale"];

pub fn tag(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let workflows = [
        WorkflowState::Open,
        WorkflowState::InProgress,
        WorkflowState::Merged,
        WorkflowState::Closed,
        WorkflowState::Draft,
        WorkflowState::Blocked,
    ];
    let sizes = [
        (TagSize::XSmall, "XSmall"),
        (TagSize::Small, "Small"),
        (TagSize::Medium, "Medium"),
        (TagSize::Large, "Large"),
    ];
    DocPage::of("tag")
        .example(
            Example::new(
                "tag-tones",
                "Tones",
                demos(cx).children(
                    TONES
                        .into_iter()
                        .map(|(tone, name)| Tag::new(name).tone(tone).build(cx)),
                ),
            )
            .description("A short word or count in a pill, tinted by its tone.")
            .code(r#"Tag::new("Success").tone(Tone::Success).build(cx)"#),
        )
        .example(
            Example::new(
                "tag-sizes",
                "Sizes",
                demos(cx).children(sizes.into_iter().map(|(size, name)| {
                    Tag::new(name).size(size).tone(Tone::Accent).build(cx)
                })),
            )
            .description("16, 20, 24 and 28 px tall.")
            .code(r#"Tag::new("Medium").size(TagSize::Medium).build(cx)"#),
        )
        .example(
            Example::new(
                "tag-parts",
                "Icon, detail, dot and count",
                demos(cx)
                    .child(Tag::new("Verified").icon(Builtin::CircleCheck).tone(Tone::Success).build(cx))
                    .child(Tag::new("gpt-5").detail("128k").build(cx))
                    .child(Tag::new("v0.4.2").icon(Builtin::GitFork).detail("main").build(cx))
                    .child(Tag::dot("New").build(cx))
                    .child(Tag::new("99+").tone(Tone::Danger).build(cx)),
            )
            .code(
                r#"Tag::new("Verified").icon(Builtin::CircleCheck).tone(Tone::Success).build(cx);
Tag::new("gpt-5").detail("128k").build(cx);
Tag::dot("New").build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "tag-toggle",
                "Toggles",
                col()
                    .gap(t.spacing.s3)
                    .child(demos(cx).children(FILTERS.into_iter().enumerate().map(|(i, name)| {
                        Tag::new(name)
                            .key(format!("tag-filter-{i}"))
                            .size(TagSize::Medium)
                            .selected(d.tag_filters[i])
                            .on_press(move |s: &mut App, _| {
                                let d = st_mut(s);
                                d.tag_filters[i] = !d.tag_filters[i];
                            })
                            .build(cx)
                    })))
                    .child({
                        let on: Vec<_> = FILTERS
                            .iter()
                            .zip(d.tag_filters)
                            .filter(|(_, on)| *on)
                            .map(|(n, _)| *n)
                            .collect();
                        let words = if on.is_empty() {
                            "No filters".to_string()
                        } else {
                            on.join(", ")
                        };
                        readout(cx, "tag-filter-readout", words)
                    }),
            )
            .description("selected with on_press makes a toggle: lit in the accent, and pressed for tools.")
            .code(
                r#"Tag::new("Open")
    .key("filter-open")
    .selected(s.open)
    .on_press(|s: &mut App, _| s.open = !s.open)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "tag-remove",
                "Removable",
                col()
                    .gap(t.spacing.s3)
                    .child(demos(cx).children(d.tag_values.iter().map(|&v| {
                        Tag::new(v)
                            .key(format!("tag-value-{v}"))
                            .size(TagSize::Medium)
                            .on_remove(move |s: &mut App, _| {
                                let d = st_mut(s);
                                d.tag_values.retain(|x| *x != v);
                                say(s, "tag", format!("Removed {v}"));
                            })
                            .build(cx)
                    })))
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s3)
                            .child(
                                Button::new("tag-reset", "Reset")
                                    .variant(ButtonVariant::Ghost)
                                    .size(ButtonSize::Small)
                                    .on_press(|s: &mut App, _| {
                                        let d = st_mut(s);
                                        d.tag_values = vec!["rust", "gpu", "text", "a11y"];
                                        say(s, "tag", "Nothing removed");
                                    })
                                    .build(cx),
                            )
                            .child(note(s, cx, "tag", "Nothing removed")),
                    ),
            )
            .description("on_remove adds a round × named \"Remove <label>\".")
            .code(
                r#"Tag::new("rust")
    .on_remove(|s: &mut App, _| s.tags.retain(|t| t != "rust"))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "tag-announce",
                "Announcement and workflow",
                col()
                    .gap(t.spacing.s3)
                    .child(
                        row().child(
                            Tag::announce("The gallery has a new look")
                                .key("tag-announce-link")
                                .lead("New")
                                .on_press(|s: &mut App, _| {
                                    say(s, "tag", "Opened the announcement")
                                })
                                .build(cx),
                        ),
                    )
                    .child(
                        demos(cx).children(
                            workflows.into_iter().map(|w| Tag::workflow(w).build(cx)),
                        ),
                    ),
            )
            .description("announce is a pill with an arrow and a lead badge; workflow brings a state's words, tone and icon.")
            .code(
                r#"Tag::announce("Gallery rebuilt").lead("New").on_press(...).build(cx);
Tag::workflow(WorkflowState::Merged).build(cx)"#,
            )
            .note("A badge and a chip are both a Tag."),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// EmptyState

pub fn empty_state(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let projects = if d.projects == 0 {
        EmptyState::new("empty-state-projects", "No projects yet")
            .icon(Builtin::Folder)
            .message("A project holds your pages, people and settings.")
            .action("Create project", |s: &mut App, _| st_mut(s).projects += 1)
            .build(cx)
    } else {
        col()
            .w_full()
            .gap(t.spacing.s2)
            .children((1..=d.projects).map(|n| {
                User::new(format!("Project {n}"))
                    .initials(format!("P{n}"))
                    .secondary("Just now")
                    .build(cx)
            }))
            .child(
                row().child(
                    Button::new("empty-state-clear", "Delete all")
                        .variant(ButtonVariant::Ghost)
                        .danger(true)
                        .size(ButtonSize::Small)
                        .on_press(|s: &mut App, _| st_mut(s).projects = 0)
                        .build(cx),
                ),
            )
    };
    DocPage::of("empty-state")
        .example(
            Example::new("empty-state-action", "With an action", projects)
                .description(
                    "A picture, a title, one line on what to do, and the action that does it.",
                )
                .code(
                    r#"EmptyState::new("projects", "No projects yet")
    .icon(Builtin::Folder)
    .message("A project holds your pages, people and settings.")
    .action("Create project", |s: &mut App, _| s.create())
    .build(cx)"#,
                ),
        )
        .example(
            Example::new(
                "empty-state-search",
                "No results",
                EmptyState::new("empty-state-results", "Nothing matches “ferris”")
                    .icon(Builtin::Search)
                    .message("Try fewer words, or search every workspace.")
                    .build(cx),
            )
            .description("Without an action it only explains.")
            .code(
                r#"EmptyState::new("results", "Nothing matches “ferris”")
    .icon(Builtin::Search)
    .message("Try fewer words, or search every workspace.")
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// ResultView

pub fn result_view(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let kinds = [
        (
            ResultKind::Success,
            "Success",
            "Payment received",
            "A receipt went to ada@weft.dev.",
        ),
        (
            ResultKind::Info,
            "Info",
            "Export queued",
            "It is ready in about two minutes.",
        ),
        (
            ResultKind::Warning,
            "Warning",
            "Imported with warnings",
            "3 of 120 rows were skipped.",
        ),
        (
            ResultKind::Error,
            "Error",
            "Deploy failed",
            "The build stopped at step 4 of 6.",
        ),
    ];
    let (kind, _, title, subtitle) = kinds[d.result_kind.min(kinds.len() - 1)];
    let view = ResultView::new("result-view-live", kind, title)
        .subtitle(subtitle)
        .action(
            Button::new("result-view-primary", "Continue")
                .on_press(|s: &mut App, _| say(s, "result-view", "Continued"))
                .build(cx),
        )
        .action(
            Button::new("result-view-secondary", "View details")
                .variant(ButtonVariant::Secondary)
                .build(cx),
        )
        .build(cx);
    DocPage::of("result-view")
        .example(
            Example::new(
                "result-view-kinds",
                "Kinds",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(
                        Segmented::new("result-view-kind", "Result", kinds.iter().map(|k| k.1))
                            .selected(Some(d.result_kind))
                            .size(ButtonSize::Small)
                            .on_select(|s: &mut App, _, i| st_mut(s).result_kind = i)
                            .build(cx),
                    )
                    .child(view)
                    .child(note(s, cx, "result-view", "Nothing done yet")),
            )
            .description("A centred outcome: its icon and tone come from the kind.")
            .code(
                r#"ResultView::new("paid", ResultKind::Success, "Payment received")
    .subtitle("A receipt went to ada@weft.dev.")
    .action(Button::new("continue", "Continue").build(cx))
    .action(Button::new("details", "View details").variant(ButtonVariant::Secondary).build(cx))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "result-view-detail",
                "Detail and icon",
                ResultView::new("result-view-error", ResultKind::Error, "Access denied")
                    .subtitle("Your role cannot open billing.")
                    .icon(Builtin::Lock)
                    .detail(
                        col()
                            .gap(t.spacing.s1)
                            .child(Text::new("Request id: 7f3a-91c2").mono(true).build(cx))
                            .child(
                                Text::new("Ask an owner of the workspace for access.")
                                    .ink(TextInk::Muted)
                                    .build(cx),
                            ),
                    )
                    .build(cx),
            )
            .description("detail adds a recessed block between the subtitle and the actions.")
            .code(
                r#"ResultView::new("denied", ResultKind::Error, "Access denied")
    .subtitle("Your role cannot open billing.")
    .icon(Builtin::Lock)
    .detail(col().child(Text::new("Request id: 7f3a-91c2").mono(true).build(cx)))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// ContextualSaveBar

pub fn contextual_save_bar(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let dirty = d.draft_name != d.saved_name;
    DocPage::of("contextual-save-bar")
        .example(
            Example::new(
                "contextual-save-bar-live",
                "Unsaved changes",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        ContextualSaveBar::new("contextual-save-bar-demo", dirty)
                            .message("Unsaved changes to the workspace")
                            .on_save(|s: &mut App, _| {
                                let d = st_mut(s);
                                d.saved_name = d.draft_name.clone();
                                let note = format!("Saved {}", d.saved_name);
                                say(s, "contextual-save-bar", note);
                            })
                            .on_discard(|s: &mut App, _| {
                                let d = st_mut(s);
                                d.draft_name = d.saved_name.clone();
                                say(s, "contextual-save-bar", "Discarded");
                            })
                            .build(cx),
                    )
                    .child(
                        TextInput::new("contextual-save-bar-name", "Workspace name", d.draft_name.clone())
                            .on_change(|s: &mut App, _, v| st_mut(s).draft_name = v)
                            .build(cx),
                    )
                    .child(note(s, cx, "contextual-save-bar", "Nothing saved yet")),
            )
            .description("Edit the name: the bar comes while there is something to save, and goes when it is saved or discarded.")
            .code(
                r#"ContextualSaveBar::new("save-bar", s.draft != s.saved)
    .message("Unsaved changes to the workspace")
    .on_save(|s: &mut App, _| s.saved = s.draft.clone())
    .on_discard(|s: &mut App, _| s.draft = s.saved.clone())
    .build(cx)"#,
            )
            .note("When there is nothing to save it is an empty element of no height."),
        )
        .example(
            Example::new(
                "contextual-save-bar-saving",
                "Saving",
                ContextualSaveBar::new("contextual-save-bar-busy", true)
                    .message("Saving the theme")
                    .save_label("Publish")
                    .discard_label("Revert")
                    .saving(true)
                    .build(cx),
            )
            .description("saving puts a spinner in the save button and turns Discard off.")
            .code(
                r#"ContextualSaveBar::new("save-bar", true)
    .save_label("Publish")
    .discard_label("Revert")
    .saving(true)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// NotificationStack

pub fn first_alerts() -> Vec<StackAlert> {
    vec![
        StackAlert::new(
            "deploy",
            "Deploy finished",
            "web-7 is live on 3 regions.",
            "Just now",
            Tone::Success,
        ),
        StackAlert::new(
            "latency",
            "Latency up",
            "p95 is 420 ms in eu-west.",
            "3m ago",
            Tone::Warning,
        ),
        StackAlert::new(
            "invoice",
            "Invoice ready",
            "November's invoice is in Billing.",
            "1h ago",
            Tone::Accent,
        ),
    ]
}

pub fn notification_stack(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    DocPage::of("notification-stack")
        .example(
            Example::new(
                "notification-stack-live",
                "A deck of alerts",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        NotificationStack::new("notification-stack-demo", d.alerts.clone(), d.alerts_open)
                            .empty_text("Inbox clear. Press Push to add one.")
                            .on_toggle(|s: &mut App, _| {
                                let d = st_mut(s);
                                d.alerts_open = !d.alerts_open;
                            })
                            .on_dismiss(|s: &mut App, _, id| {
                                let d = st_mut(s);
                                d.alerts.retain(|a| a.id != id);
                                say(s, "notification-stack", format!("Dismissed {id}"));
                            })
                            .header_action("Push", Some(Builtin::Plus), |s: &mut App, _| {
                                let d = st_mut(s);
                                d.alerts_pushed += 1;
                                let n = d.alerts_pushed;
                                d.alerts.insert(
                                    0,
                                    StackAlert::new(
                                        format!("pushed-{n}"),
                                        "Backup done",
                                        format!("Snapshot {n} is stored."),
                                        "Just now",
                                        Tone::Neutral,
                                    ),
                                );
                                say(s, "notification-stack", format!("Pushed pushed-{n}"));
                            })
                            .build(cx)
                            .w(stage_w(cx, 420.0)),
                    )
                    .child(note(s, cx, "notification-stack", "Nothing done yet")),
            )
            .description("Collapsed, the alerts lie on one another in stepped layers; the header spreads them out.")
            .code(
                r#"NotificationStack::new("alerts", s.alerts.clone(), s.open)
    .empty_text("Inbox clear.")
    .on_toggle(|s: &mut App, _| s.open = !s.open)
    .on_dismiss(|s: &mut App, _, id| s.alerts.retain(|a| a.id != id))
    .header_action("Push", Some(Builtin::Plus), |s: &mut App, _| s.push())
    .build(cx)"#,
            )
            .note("Each alert is a StackAlert: an id, a title, a line, a time and a tone."),
        )
        .example(
            Example::new(
                "notification-stack-empty",
                "Empty",
                NotificationStack::new("notification-stack-none", Vec::new(), false)
                    .empty_text("No active alerts.")
                    .build(cx)
                    .w(stage_w(cx, 420.0)),
            )
            .code(r#"NotificationStack::new("alerts", Vec::new(), false).empty_text("No active alerts.").build(cx)"#),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// LogoLoader

/// The app's own drawing for the loader: a four-pointed spark with a small one at its shoulder,
/// drawn here for the gallery, in a 24 px box.
fn spark() -> Path {
    let mut p = Path::new();
    let star = |p: &mut Path, (cx, cy): (f32, f32), r: f32| {
        let k = r * 0.16;
        p.move_to(Point::new(cx, cy - r))
            .quad_to(Point::new(cx + k, cy - k), Point::new(cx + r, cy))
            .quad_to(Point::new(cx + k, cy + k), Point::new(cx, cy + r))
            .quad_to(Point::new(cx - k, cy + k), Point::new(cx - r, cy))
            .quad_to(Point::new(cx - k, cy - k), Point::new(cx, cy - r))
            .close();
    };
    star(&mut p, (10.0, 13.0), 10.0);
    star(&mut p, (19.5, 4.5), 4.0);
    p
}

pub fn logo_loader(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    DocPage::of("logo-loader")
        .example(
            Example::new(
                "logo-loader-tiles",
                "Tiles",
                demos(cx)
                    .align(Align::End)
                    .child(captioned(cx, "24 px", LogoLoader::new("logo-loader-24", "Loading").size(24.0).build(cx)))
                    .child(captioned(cx, "32 px", LogoLoader::new("logo-loader-32", "Loading").build(cx)))
                    .child(captioned(
                        cx,
                        "48 px · success",
                        LogoLoader::new("logo-loader-48", "Loading")
                            .size(48.0)
                            .tone(Tone::Success)
                            .build(cx),
                    )),
            )
            .description("Each run the tiles' outlines draw on round the square, the tiles fill in, a sheen crosses them, and they fade to start again.")
            .code(r#"LogoLoader::new("splash", "Loading").size(48.0).tone(Tone::Success).build(cx)"#)
            .note("A run lasts 2.4 s: draw 0.5 s a tile, fill 0.4 s, sheen 0.5 s, fade 0.4 s.")
            .note("While loading, tools hear a busy progress bar named by its label."),
        )
        .example(
            Example::new(
                "logo-loader-drawing",
                "Your own drawing",
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s4)
                    .child(
                        LogoLoader::new("logo-loader-own", "Loading Weft")
                            .drawing(spark())
                            .size(48.0)
                            .loading(d.logo_loading)
                            .build(cx),
                    )
                    .child(
                        Switch::new("logo-loader-loading", "Loading")
                            .on(d.logo_loading)
                            .on_change(|s: &mut App, _, on| st_mut(s).logo_loading = on)
                            .build(cx),
                    ),
            )
            .description("drawing takes the app's own path: its outline draws on, it fills, the sheen crosses it. loading(false) holds it whole and still, as a picture.")
            .code(
                r#"LogoLoader::new("splash", "Loading Weft")
    .drawing(logo_path())
    .size(48.0)
    .loading(s.loading)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "logo-loader-mark",
                "Your own mark",
                demos(cx).child(
                    LogoLoader::new("logo-loader-breath", "Loading Weft")
                        .mark(icon(Builtin::Sparkle).size(40.0).color(t.colors.accent).el())
                        .size(40.0)
                        .build(cx),
                ),
            )
            .description("mark breathes any element the app gives, a picture or an icon, in and out.")
            .code(
                r#"LogoLoader::new("splash", "Loading Weft")
    .mark(icon(Builtin::Sparkle).size(40.0).el())
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
