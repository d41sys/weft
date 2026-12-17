//! Motion: content that plays in, and the parts that move between their states.

use weft::{Align, Builtin, Cross, Cx, El, Side, col, el, row, wrap_row};
use weft_kit::foundations::{Travel, selection_mark, stagger_enter, switch_in};
use weft_kit::{
    Animation, AnimationModel, AnimationPreset, AnimationTrigger, Button, ButtonSize,
    ButtonVariant, Card, CardFolder, CardStack, CardStyle, DrilldownAction, DrilldownPanel,
    DrilldownView, DynamicIsland, ExpandableToolbar, Heading, IslandState, OrbitDiagram, OrbitNode,
    Popover, RevealFx, RevealModel, RevealScroll, RevealStyle, RollStyle, RollingText, Scrubber,
    ScrubberBlock, ScrubberModel, ScrubberTrack, SlideFrom, StackCardItem, Text, TextInk, Tone,
    ToolbarSection, TypeSize,
};

use super::{action, replay, staged};
use crate::App;
use crate::doc::{DocPage, Example, readout};

/// The models of the Motion pages.
pub struct Motion {
    pub presets: [AnimationModel; 4],
    pub preset_run: u64,
    pub hover: AnimationModel,
    pub stagger: [AnimationModel; 3],
    pub stagger_run: u64,
    pub reveal_run: u64,
    pub reveal_scroll: RevealModel,
    pub playhead: f64,
    pub scrub: ScrubberModel,
    pub zoom: f32,
    pub playing: bool,
    pub block: Option<String>,
    pub stack: usize,
    pub folders: [bool; 2],
    pub island: IslandState,
    pub island_note: String,
    pub orbit: usize,
    pub drill: String,
    pub drill_note: String,
    /// Whether the panel has just moved between levels: set by Back and by opening a level,
    /// cleared once the slide has played, so until the next move it comes from nowhere.
    pub drilled: bool,
    pub toolbar: Option<usize>,
    pub toolbar_note: String,
    pub rolling: u64,
    /// The chosen item of the switch demo, and the one chosen before it.
    pub switch_at: usize,
    pub switch_from: Option<usize>,
    /// Generation counter for the `stagger_enter` cascade demo.
    pub cascade_run: u64,
    /// Which origin-aware popover trigger is open (`0` = Top, `1` = Bottom).
    pub origin_pop: Option<usize>,
}

impl Default for Motion {
    fn default() -> Motion {
        Motion {
            presets: Default::default(),
            preset_run: 0,
            hover: AnimationModel::new(),
            stagger: Default::default(),
            stagger_run: 0,
            reveal_run: 0,
            reveal_scroll: RevealModel::new(),
            playhead: 3_200.0,
            scrub: ScrubberModel::new(),
            zoom: 1.0,
            playing: false,
            block: None,
            stack: 0,
            folders: [false; 2],
            island: IslandState::Compact,
            island_note: "Compact".into(),
            orbit: 0,
            drill: "root".into(),
            drill_note: "Workspace settings".into(),
            drilled: false,
            toolbar: None,
            toolbar_note: "Collapsed".into(),
            rolling: 12_480,
            switch_at: 0,
            switch_from: None,
            cascade_run: 0,
            origin_pop: None,
        }
    }
}

/// A small card for the content of a motion demo.
fn chip(cx: &Cx, title: &str, words: &str) -> El<App> {
    let t = cx.theme();
    Card::new()
        .style(CardStyle::Sunken)
        .pad(t.spacing.s3)
        .child(
            col()
                .gap(t.spacing.s1)
                .child(Heading::new(title).size(TypeSize::Md).build(cx))
                .child(
                    Text::new(words)
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .build(cx),
                ),
        )
        .build(cx)
        .w(150.0)
}

pub fn animation(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.motion;
    let presets = [
        ("Fade", AnimationPreset::Fade),
        ("Scale", AnimationPreset::Scale),
        ("Slide", AnimationPreset::Slide(SlideFrom::Bottom)),
        ("Blur", AnimationPreset::Blur),
    ];
    let preset_gets: [fn(&mut App) -> &mut AnimationModel; 4] = [
        |s| &mut s.motion_effects_theming.motion.presets[0],
        |s| &mut s.motion_effects_theming.motion.presets[1],
        |s| &mut s.motion_effects_theming.motion.presets[2],
        |s| &mut s.motion_effects_theming.motion.presets[3],
    ];
    let preset_row =
        wrap_row()
            .w_full()
            .gap(t.spacing.s3)
            .children(presets.iter().enumerate().map(|(i, (name, preset))| {
                Animation::new(
                    format!("animation-preset-{i}"),
                    chip(cx, name, "Plays in on replay"),
                    &st.presets[i],
                    preset_gets[i],
                )
                .preset(*preset)
                .trigger(AnimationTrigger::Key(st.preset_run))
                .build(cx)
            }));
    let stagger_gets: [fn(&mut App) -> &mut AnimationModel; 3] = [
        |s| &mut s.motion_effects_theming.motion.stagger[0],
        |s| &mut s.motion_effects_theming.motion.stagger[1],
        |s| &mut s.motion_effects_theming.motion.stagger[2],
    ];
    let stagger_row = wrap_row()
        .w_full()
        .gap(t.spacing.s3)
        .children((0..3).map(|i| {
            Animation::new(
                format!("animation-stagger-{i}"),
                chip(
                    cx,
                    ["First", "Second", "Third"][i],
                    "0.12 s after the one before",
                ),
                &st.stagger[i],
                stagger_gets[i],
            )
            .preset(AnimationPreset::Slide(SlideFrom::Start))
            .spring(0.5, 0.25)
            .delay(i as f32 * 0.12)
            .distance(24.0)
            .trigger(AnimationTrigger::Key(st.stagger_run))
            .build(cx)
        }));
    DocPage::of("animation")
        .example(
            Example::new(
                "animation-presets",
                "Presets",
                staged(
                    cx,
                    preset_row,
                    [replay("animation-replay")
                        .on_press(|s: &mut App, _| s.motion_effects_theming.motion.preset_run += 1)
                        .build(cx)],
                ),
            )
            .description("A fade, a scale, a slide and a blur, played each time the key changes.")
            .code(
                r#"Animation::new("card", content, &s.anim, |s: &mut App| &mut s.anim)
    .preset(AnimationPreset::Slide(SlideFrom::Bottom))
    .trigger(AnimationTrigger::Key(s.run))
    .build(cx)

// Replay:
s.run += 1;"#,
            )
            .note("Under reduced motion it rests where it ends."),
        )
        .example(
            Example::new(
                "animation-stagger",
                "Spring, delay and distance",
                staged(
                    cx,
                    stagger_row,
                    [replay("animation-stagger-replay")
                        .on_press(|s: &mut App, _| s.motion_effects_theming.motion.stagger_run += 1)
                        .build(cx)],
                ),
            )
            .description("A spring with a little bounce, each card a beat after the one before.")
            .code(
                r#"Animation::new(key, content, &s.anim[i], get)
    .preset(AnimationPreset::Slide(SlideFrom::Start))
    .spring(0.5, 0.25)
    .delay(i as f32 * 0.12)
    .distance(24.0)
    .trigger(AnimationTrigger::Key(s.run))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "animation-hover",
                "On hover",
                Card::new()
                    .style(CardStyle::Ghost)
                    .pad(t.spacing.s3)
                    .child(
                        col()
                            .gap(t.spacing.s2)
                            .child(
                                Text::new("Point at the space below")
                                    .size(TypeSize::Xs)
                                    .ink(TextInk::Muted)
                                    .build(cx),
                            )
                            .child(
                                Animation::new(
                                    "animation-hover-demo",
                                    chip(cx, "Hello", "Scales in while the pointer is over it"),
                                    &st.hover,
                                    |s: &mut App| &mut s.motion_effects_theming.motion.hover,
                                )
                                .preset(AnimationPreset::Scale)
                                .duration(0.25)
                                .trigger(AnimationTrigger::Hover)
                                .build(cx),
                            ),
                    )
                    .build(cx),
            )
            .description("Plays in while the pointer is over it, and back out as it leaves.")
            .code(
                r#"Animation::new("hover", content, &s.anim, |s: &mut App| &mut s.anim)
    .preset(AnimationPreset::Scale)
    .duration(0.25)
    .trigger(AnimationTrigger::Hover)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new("animation-switch", "Selection change", switch_demo(s, cx))
                .description(
                    "The mark slides and stretches to the chosen item, and the content comes in \
                     from the side the choice went.",
                )
                .code(
                    r#"// In the chosen item only: one mark on the screen, whatever the widths.
selection_mark("strip:mark", el().key(format!("strip:{i}:mark")).h(2.0).w_full().fill(c.accent))

// The content, keyed per choice:
switch_in(format!("panel:{i}"), Travel::between(s.from, i), t, content)"#,
                )
                .note("Under reduced motion both land at once."),
        )
        .example(
            Example::new(
                "animation-cascade-origin",
                "Cascade & origin-aware overlays",
                cascade_and_origin_demo(s, cx),
            )
            .description(
                "stagger_enter cascades elevated cards in under 300 ms, and anchored popovers \
                 scale outward from their trigger edge via transform_origin.",
            )
            .code(
                r#"Card::new().style(CardStyle::Elevated).build(cx)
    .key(format!("tile-{run}-{i}"))
    .enter(stagger_enter(t, i))"#,
            ),
        )
        .build(s, cx)
}

fn cascade_and_origin_demo(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.motion;
    let run = st.cascade_run;
    let items = [
        ("01", "Zero-alloc paint", "Scratch index stack"),
        ("02", "Rubber-band scroll", "Spring bounce-back"),
        ("03", "Origin overlays", "Scales from anchor"),
        ("04", "Reactive shadows", "Fades on overflow"),
    ];
    let cards = wrap_row()
        .w_full()
        .gap(t.spacing.s3)
        .children(items.iter().enumerate().map(|(i, (num, title, sub))| {
            Card::new()
                .style(CardStyle::Elevated)
                .pad(t.spacing.s3)
                .child(
                    col()
                        .gap(t.spacing.s1)
                        .child(Heading::new(*num).size(TypeSize::Sm).build(cx))
                        .child(Heading::new(*title).size(TypeSize::Md).build(cx))
                        .child(
                            Text::new(*sub)
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .build(cx),
                        ),
                )
                .build(cx)
                .key(format!("animation-cascade-{run}-{i}"))
                .w(150.0)
                .enter(stagger_enter(t, i))
        }));
    let origin_btn = |idx: usize, key: &str, label: &str, side: Side| {
        let open = st.origin_pop == Some(idx);
        let mut out = row().child(
            Button::new(key, label)
                .size(ButtonSize::Small)
                .variant(if open {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                })
                .on_press(move |s: &mut App, _| {
                    let m = &mut s.motion_effects_theming.motion;
                    m.origin_pop = if m.origin_pop == Some(idx) {
                        None
                    } else {
                        Some(idx)
                    };
                })
                .build(cx),
        );
        if open {
            out = out.child(
                Popover::new(format!("{key}-pop"), key, "Origin-aware popover")
                    .placement(side, Cross::Center)
                    .description("Scales outward from the trigger edge with transform_origin.")
                    .on_dismiss(|s: &mut App, _| s.motion_effects_theming.motion.origin_pop = None)
                    .build(cx),
            );
        }
        out
    };
    staged(
        cx,
        cards,
        [
            replay("animation-cascade-replay")
                .on_press(|s: &mut App, _| s.motion_effects_theming.motion.cascade_run += 1)
                .build(cx),
            origin_btn(0, "animation-origin-top", "Open above", Side::Top),
            origin_btn(1, "animation-origin-bottom", "Open below", Side::Bottom),
        ],
    )
}

pub fn reveal_fx(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.motion;
    let run = st.reveal_run;
    let words = col()
        .w_full()
        .gap(t.spacing.s3)
        .child(
            RevealFx::text("reveal-fx-slide", "Retained vector craft at 120 Hz")
                .replay(run)
                .font_size(20.0)
                .build(cx),
        )
        .child(
            RevealFx::text("reveal-fx-focus", "Zero idle work between frames")
                .style(RevealStyle::Focus)
                .replay(run)
                .font_size(20.0)
                .tone(Tone::Accent)
                .build(cx),
        )
        .child(
            RevealFx::text("reveal-fx-letters", "Out of the blur, letter by letter")
                .style(RevealStyle::Blur)
                .letters()
                .replay(run)
                .font_size(20.0)
                .build(cx),
        )
        .child(
            RevealFx::new(
                "reveal-fx-card",
                chip(cx, "A card", "Content comes in as one piece"),
            )
            .offset(24.0)
            .duration(0.5)
            .delay(0.3)
            .replay(run)
            .build(cx),
        );
    let scroll = RevealScroll::new(
        "reveal-fx-scroll",
        24,
        |_: &App, cx: &Cx, i| {
            let t = cx.theme();
            Card::new()
                .style(CardStyle::Sunken)
                .pad(t.spacing.s3)
                .child(Text::new(format!("Item {} comes in as it is scrolled to", i + 1)).build(cx))
                .build(cx)
                .w_full()
        },
        |s: &App| &s.motion_effects_theming.motion.reveal_scroll,
        |s: &mut App| &mut s.motion_effects_theming.motion.reveal_scroll,
    )
    .height(240.0)
    .gap(t.spacing.s2)
    .item_height(52.0)
    .stagger(0.04)
    .build(cx);
    DocPage::of("reveal-fx")
        .example(
            Example::new(
                "reveal-fx-styles",
                "Slide, focus and blur",
                staged(
                    cx,
                    words,
                    [replay("reveal-fx-replay")
                        .on_press(|s: &mut App, _| s.motion_effects_theming.motion.reveal_run += 1)
                        .build(cx)],
                ),
            )
            .description(
                "A line comes in word by word or letter by letter, each piece a beat after the one \
                 before; any content comes in as one.",
            )
            .code(
                r#"RevealFx::text("hero", "Retained vector craft at 120 Hz")
    .style(RevealStyle::Focus)
    .replay(s.run)
    .font_size(20.0)
    .build(cx)

RevealFx::text("tag", "Out of the blur, letter by letter")
    .style(RevealStyle::Blur)
    .letters()
    .build(cx)

RevealFx::new("card", content).offset(24.0).duration(0.5).delay(0.3).build(cx)"#,
            )
            .note("It plays when it enters the tree; a new replay number plays it again.")
            .note("stagger sets the beat between pieces; delay holds the whole reveal back."),
        )
        .example(
            Example::new(
                "reveal-fx-scrolled",
                "RevealScroll",
                staged(
                    cx,
                    scroll,
                    [action("reveal-fx-reset", "Forget the seen items")
                        .on_press(|s: &mut App, _| {
                            s.motion_effects_theming.motion.reveal_scroll.reset()
                        })
                        .build(cx)],
                ),
            )
            .description(
                "Each item plays its reveal the first time it is scrolled into view; items that \
                 come in together cascade.",
            )
            .code(
                r#"RevealScroll::new(
    "feed",
    24,
    |s: &App, cx: &Cx, i| item(cx, i),
    |s: &App| &s.seen,
    |s: &mut App| &mut s.seen,
)
.height(240.0)
.item_height(52.0)
.stagger(0.04)
.build(cx)"#,
            )
            .note("Items are keyed <key>:<i>; replay(true) plays one each time it comes back."),
        )
        .build(s, cx)
}

fn tracks() -> Vec<ScrubberTrack> {
    vec![
        ScrubberTrack::new(
            "video",
            "Video",
            [
                ScrubberBlock::new("intro", "Intro", 0.0, 2_800.0),
                ScrubberBlock::new("demo", "Demo", 2_800.0, 8_400.0).tone(Tone::Accent),
                ScrubberBlock::new("outro", "Outro", 8_400.0, 12_000.0),
            ],
        )
        .icon(Builtin::Camera),
        ScrubberTrack::new(
            "audio",
            "Audio",
            [ScrubberBlock::new("music", "Music bed", 0.0, 12_000.0).tone(Tone::Success)],
        )
        .icon(Builtin::Music),
        ScrubberTrack::new(
            "captions",
            "Captions",
            [
                ScrubberBlock::new("c1", "Hello", 600.0, 2_400.0).tone(Tone::Warning),
                ScrubberBlock::new("c2", "Meet weft", 3_000.0, 6_200.0).tone(Tone::Warning),
            ],
        )
        .icon(Builtin::Pencil)
        .muted(true),
    ]
}

pub fn scrubber(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.motion;
    let mut demo = Scrubber::new(
        "scrubber-demo",
        "Edit timeline",
        12_000.0,
        st.playhead,
        tracks(),
    )
    .zoom(st.zoom)
    .playing(st.playing)
    .selected_block(st.block.clone())
    .bind(&st.scrub, |s: &mut App| {
        &mut s.motion_effects_theming.motion.scrub
    })
    .on_seek(|s: &mut App, _, ms| s.motion_effects_theming.motion.playhead = ms)
    .on_select_block(|s: &mut App, _, id| s.motion_effects_theming.motion.block = Some(id))
    .on_zoom(|s: &mut App, _, z| s.motion_effects_theming.motion.zoom = z)
    .on_toggle_play(|s: &mut App, _| {
        let m = &mut s.motion_effects_theming.motion;
        m.playing = !m.playing;
    })
    .build(cx);
    if st.playing {
        demo = demo.on_interval_with(1.0 / 30.0, |s: &mut App, a| {
            let m = &mut s.motion_effects_theming.motion;
            m.playhead = (m.playhead + f64::from(a.elapsed()) * 1000.0) % 12_000.0;
        });
    }
    let readback = format!(
        "{:.1} s, zoom {}x, clip {}",
        st.playhead / 1000.0,
        st.zoom,
        st.block.as_deref().unwrap_or("none")
    );
    DocPage::of("scrubber")
        .example(
            Example::new(
                "scrubber-tracks",
                "Tracks and clips",
                staged(cx, demo, [readout(cx, "scrubber-note", readback)]),
            )
            .description(
                "Click or drag the ruler to seek: a throw carries on, and a seek near a tick or a \
                 clip edge lands on it. Hover the ruler for the time under the pointer.",
            )
            .code(
                r#"Scrubber::new("timeline", "Edit timeline", 12_000.0, s.playhead, tracks)
    .zoom(s.zoom)
    .playing(s.playing)
    .selected_block(s.clip.clone())
    .bind(&s.scrub, |s: &mut App| &mut s.scrub)
    .on_seek(|s: &mut App, _, ms| s.playhead = ms)
    .on_select_block(|s: &mut App, _, id| s.clip = Some(id))
    .on_zoom(|s: &mut App, _, z| s.zoom = z)
    .on_toggle_play(|s: &mut App, _| s.playing = !s.playing)
    .build(cx)"#,
            )
            .note("The app moves the playhead while it plays; here a timer on the scrubber does.")
            .note(
                "On the ruler: arrows step 100 ms, Shift to the next tick, Alt to the next clip \
                 edge; Page Up and Down a tenth; Home and End.",
            )
            .note("A muted track dims its clips."),
        )
        .build(s, cx)
}

pub fn card_stack(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.motion;
    let cards = [
        StackCardItem::new(
            "Rendering",
            "GPU-native vector paths",
            "Every icon, ring and curve goes straight through the GPU pipeline.",
            "120 fps",
        ),
        StackCardItem::new(
            "Motion",
            "Interruptible springs",
            "Springs retarget as you press and settle to a still window.",
            "No polling timers",
        ),
        StackCardItem::new(
            "Safety",
            "No unsafe code",
            "Every kit module builds under forbid(unsafe_code) and -D warnings.",
            "Checked by CI",
        ),
    ];
    DocPage::of("card-stack")
        .example(
            Example::new(
                "card-stack-deck",
                "A deck",
                staged(
                    cx,
                    CardStack::new("card-stack-demo", cards, st.stack)
                        .on_change(|s: &mut App, _, i| s.motion_effects_theming.motion.stack = i)
                        .build(cx),
                    [readout(
                        cx,
                        "card-stack-note",
                        format!("Card {} of 3 in front", st.stack + 1),
                    )],
                ),
            )
            .description("The cards behind peek out above the front one; the buttons cycle them.")
            .code(
                r#"CardStack::new("deck", cards, s.front)
    .on_change(|s: &mut App, _, i| s.front = i)
    .build(cx)"#,
            )
            .note("The dots under the deck jump straight to a card."),
        )
        .build(s, cx)
}

pub fn card_folder(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let open = s.motion_effects_theming.motion.folders;
    let folder = |i: usize, title: &str, count: &str, tone: Tone| {
        CardFolder::new(format!("card-folder-{i}"), title, count, open[i])
            .tone(tone)
            .on_toggle(move |s: &mut App, _| {
                let f = &mut s.motion_effects_theming.motion.folders[i];
                *f = !*f;
            })
            .build(cx)
    };
    DocPage::of("card-folder")
        .example(
            Example::new(
                "card-folder-basic",
                "Open and close",
                staged(
                    cx,
                    row()
                        .w_full()
                        .gap(t.spacing.s6)
                        .align(Align::End)
                        .child(folder(0, "Design files", "12 files", Tone::Accent))
                        .child(folder(1, "Releases", "4 files", Tone::Success)),
                    [readout(
                        cx,
                        "card-folder-note",
                        format!(
                            "Design files {}, Releases {}",
                            if open[0] { "open" } else { "closed" },
                            if open[1] { "open" } else { "closed" }
                        ),
                    )],
                ),
            )
            .description("A press opens the pocket and fans three cards up out of it.")
            .code(
                r#"CardFolder::new("designs", "Design files", "12 files", s.open)
    .tone(Tone::Accent)
    .on_toggle(|s: &mut App, _| s.open = !s.open)
    .build(cx)"#,
            )
            .note("The tone colours the pocket."),
        )
        .build(s, cx)
}

pub fn dynamic_island(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.motion;
    DocPage::of("dynamic-island")
        .example(
            Example::new(
                "dynamic-island-states",
                "Compact, activity and expanded",
                staged(
                    cx,
                    DynamicIsland::new(
                        "dynamic-island-demo",
                        st.island,
                        "Deploying weft-kit",
                        "Production · eu-west",
                        "64%",
                    )
                    .progress(0.64)
                    .tone(Tone::Accent)
                    .on_state(|s: &mut App, _, state| {
                        let m = &mut s.motion_effects_theming.motion;
                        m.island = state;
                        m.island_note = format!("{state:?}");
                    })
                    .on_action(|s: &mut App, _| {
                        s.motion_effects_theming.motion.island_note = "Opened the deploy".into()
                    })
                    .build(cx),
                    [
                        action("dynamic-island-next", "Next state")
                            .on_press(|s: &mut App, _| {
                                let m = &mut s.motion_effects_theming.motion;
                                m.island = m.island.next();
                                m.island_note = format!("{:?}", m.island);
                            })
                            .build(cx),
                        readout(cx, "dynamic-island-note", st.island_note.clone()),
                    ],
                ),
            )
            .description("The pill morphs between its three states on a spring.")
            .code(
                r#"DynamicIsland::new("deploy", s.island, "Deploying weft-kit", "Production · eu-west", "64%")
    .progress(0.64)
    .tone(Tone::Accent)
    .on_state(|s: &mut App, _, state| s.island = state)
    .on_action(|s: &mut App, a| open_deploy(s, a))
    .build(cx)"#,
            )
            .note("IslandState::next cycles Compact, Activity, Expanded."),
        )
        .example(
            Example::new(
                "dynamic-island-tones",
                "A live activity",
                DynamicIsland::new(
                    "dynamic-island-warning",
                    IslandState::Activity,
                    "Recording",
                    "Microphone on",
                    "02:14",
                )
                .progress(0.3)
                .tone(Tone::Danger)
                .build(cx),
            )
            .description("The tone colours the status and the progress of the activity.")
            .code(
                r#"DynamicIsland::new("rec", IslandState::Activity, "Recording", "Microphone on", "02:14")
    .progress(0.3)
    .tone(Tone::Danger)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn orbit_diagram(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.motion;
    let nodes = [
        OrbitNode::new("GPU", "Direct command buffers", Builtin::Zap, 0, 270.0),
        OrbitNode::new("Layout", "One-pass flex solver", Builtin::Compass, 0, 30.0),
        OrbitNode::new("Themes", "Live tokens", Builtin::Sun, 0, 150.0),
        OrbitNode::new(
            "Scripts",
            "Headless snapshots",
            Builtin::FlaskConical,
            1,
            330.0,
        ),
        OrbitNode::new("Agents", "Streaming tool calls", Builtin::Bot, 1, 90.0),
        OrbitNode::new(
            "Syntax",
            "Pure-Rust highlighting",
            Builtin::CodeXml,
            1,
            210.0,
        ),
    ];
    DocPage::of("orbit-diagram")
        .example(
            Example::new(
                "orbit-diagram-basic",
                "Services around a hub",
                OrbitDiagram::new("orbit-diagram-demo", "weft", nodes, st.orbit)
                    .on_select(|s: &mut App, _, i| s.motion_effects_theming.motion.orbit = i)
                    .build(cx),
            )
            .description("Two rings of nodes; a press picks one and shows its detail.")
            .code(
                r#"OrbitDiagram::new("services", "weft", [
    OrbitNode::new("GPU", "Direct command buffers", Builtin::Zap, 0, 270.0),
    OrbitNode::new("Scripts", "Headless snapshots", Builtin::FlaskConical, 1, 330.0),
], s.picked)
.on_select(|s: &mut App, _, i| s.picked = i)
.build(cx)"#,
            )
            .note("A node sits on ring 0 or 1 at an angle in degrees, 0 at the right."),
        )
        .build(s, cx)
}

fn drill_view(id: &str) -> (DrilldownView, usize) {
    match id {
        "security" => (
            DrilldownView::new(
                "security",
                "Security keys",
                "Passkeys and signing rules.",
                [
                    DrilldownAction::new(
                        "passkey",
                        "Touch ID",
                        "On this Mac",
                        Builtin::KeyRound,
                        false,
                    ),
                    DrilldownAction::new(
                        "audit",
                        "Audit policy",
                        "Confirm remote pushes",
                        Builtin::Shield,
                        false,
                    ),
                ],
            ),
            1,
        ),
        "sync" => (
            DrilldownView::new(
                "sync",
                "Device sync",
                "Encrypted preferences across machines.",
                [
                    DrilldownAction::new(
                        "sync-now",
                        "Sync now",
                        "Last synced 4 min ago",
                        Builtin::RotateCcw,
                        false,
                    ),
                    DrilldownAction::new(
                        "conflicts",
                        "Conflicts",
                        "Newest wins",
                        Builtin::GitFork,
                        false,
                    ),
                ],
            ),
            1,
        ),
        _ => (
            DrilldownView::new(
                "root",
                "Workspace settings",
                "Open a panel to go deeper.",
                [
                    DrilldownAction::new(
                        "security",
                        "Security keys",
                        "Passkeys and signing",
                        Builtin::Shield,
                        true,
                    ),
                    DrilldownAction::new(
                        "sync",
                        "Device sync",
                        "Tokens and layouts",
                        Builtin::Globe,
                        true,
                    ),
                    DrilldownAction::new(
                        "export",
                        "Export snapshot",
                        "Light and dark",
                        Builtin::Folder,
                        false,
                    ),
                ],
            ),
            0,
        ),
    }
}

pub fn drilldown_panel(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.motion;
    let (view, depth) = drill_view(&st.drill);
    let mut panel = DrilldownPanel::new("drilldown-panel-demo", view, depth)
        // Two levels: a view at depth 1 came from 0, the root from 1 once it has been left.
        .travel(weft_kit::foundations::Travel::between(
            st.drilled.then_some(1 - depth),
            depth,
        ));
    if depth > 0 {
        panel = panel.behind(drill_view("root").0);
    }
    let mut demo = panel
        .on_back(|s: &mut App, _| {
            let m = &mut s.motion_effects_theming.motion;
            m.drill = "root".into();
            m.drilled = true;
            m.drill_note = "Workspace settings".into();
        })
        .on_select(|s: &mut App, _, id| {
            let m = &mut s.motion_effects_theming.motion;
            if id == "security" || id == "sync" {
                m.drill_note = format!("Opened {id}");
                m.drill = id;
                m.drilled = true;
            } else {
                m.drill_note = format!("Chose {id}");
            }
        })
        .build(cx);
    if st.drilled {
        // Once the slide has played the move is old news: a panel shown again later (the page
        // left and come back to) fades in rather than sliding in from a level it never left.
        demo = demo.on_interval(0.6, |s: &mut App| {
            s.motion_effects_theming.motion.drilled = false;
        });
    }
    DocPage::of("drilldown-panel")
        .example(
            Example::new(
                "drilldown-panel-basic",
                "Nested views",
                staged(
                    cx,
                    demo,
                    [readout(cx, "drilldown-panel-note", st.drill_note.clone())],
                ),
            )
            .description(
                "A row with a chevron opens the next view, its label rising into the heading; \
                 Back returns the other way.",
            )
            .code(
                r#"let (view, depth) = view_for(&s.view);
DrilldownPanel::new("settings", view, depth)
    .travel(Travel::between(Some(s.previous_depth), depth))
    .behind(view_for(&s.parent).0)
    .on_back(|s: &mut App, _| s.view = "root".into())
    .on_select(|s: &mut App, _, id| s.open(id))
    .build(cx)"#,
            )
            .note(
                "The app keeps which view shows, how deep it is and the view behind it; Back \
                 shows from depth 1.",
            ),
        )
        .build(s, cx)
}

pub fn expandable_toolbar(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.motion;
    let sections = [
        ToolbarSection::new(
            "Search",
            Builtin::Search,
            "Jump to tokens, symbols or pages.",
            ["Find symbol", "Go to line", "Recent files"],
        ),
        ToolbarSection::new(
            "Layout",
            Builtin::Blocks,
            "Split the panels and set the density.",
            ["Split right", "Compact", "Reset grid"],
        ),
        ToolbarSection::new(
            "Share",
            Builtin::Send,
            "Export a link or a snapshot.",
            ["Copy link", "Export PNG", "Open PR"],
        ),
    ];
    DocPage::of("expandable-toolbar")
        .example(
            Example::new(
                "expandable-toolbar-basic",
                "Sections that open",
                staged(
                    cx,
                    ExpandableToolbar::new("expandable-toolbar-demo", sections, st.toolbar)
                        .on_toggle(|s: &mut App, _, open| {
                            let m = &mut s.motion_effects_theming.motion;
                            m.toolbar = open;
                            m.toolbar_note = match open {
                                Some(i) => format!("Section {} open", i + 1),
                                None => "Collapsed".into(),
                            };
                        })
                        .on_action(|s: &mut App, _, label| {
                            s.motion_effects_theming.motion.toolbar_note = format!("Ran {label}")
                        })
                        .build(cx),
                    [readout(
                        cx,
                        "expandable-toolbar-note",
                        st.toolbar_note.clone(),
                    )],
                ),
            )
            .description("A tool opens its panel of quick actions; pressing it again closes it.")
            .code(
                r#"ExpandableToolbar::new("tools", [
    ToolbarSection::new("Search", Builtin::Search, "Jump to tokens, symbols or pages.",
        ["Find symbol", "Go to line", "Recent files"]),
], s.open)
.on_toggle(|s: &mut App, _, open| s.open = open)
.on_action(|s: &mut App, _, label| run(s, &label))
.build(cx)"#,
            )
            .note("The tools are keyed <key>-tool-<i> and the actions <key>-act-<i>."),
        )
        .build(s, cx)
}

pub fn rolling_text(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let n = s.motion_effects_theming.motion.rolling;
    let money = format!("${},{:03}", n / 1000, n % 1000);
    let bump = |key: &str, label: &str, by: u64| {
        action(key, label)
            .on_press(move |s: &mut App, _| {
                let m = &mut s.motion_effects_theming.motion;
                m.rolling = (m.rolling + by) % 100_000;
            })
            .build(cx)
    };
    DocPage::of("rolling-text")
        .example(
            Example::new(
                "rolling-text-counter",
                "A counter",
                staged(
                    cx,
                    RollingText::new("rolling-text-demo", money.clone())
                        .font_size(36.0)
                        .bold()
                        .build(cx),
                    [
                        bump("rolling-text-1", "+1", 1),
                        bump("rolling-text-25", "+25", 25),
                        bump("rolling-text-999", "+999", 999),
                        readout(cx, "rolling-text-note", money.clone()),
                    ],
                ),
            )
            .description("Each digit rolls to its new figure on the snappy spring.")
            .code(
                r#"RollingText::new("revenue", format!("${},{:03}", n / 1000, n % 1000))
    .font_size(36.0)
    .bold()
    .build(cx)"#,
            )
            .note("Only the digits that change roll; the rest stay still."),
        )
        .example(
            Example::new(
                "rolling-text-tones",
                "Sizes and tones",
                row()
                    .w_full()
                    .align(Align::End)
                    .gap(t.spacing.s5)
                    .child(RollingText::new("rolling-text-sm", money.clone()).build(cx))
                    .child(
                        RollingText::new("rolling-text-ok", format!("+{}%", n % 97))
                            .font_size(24.0)
                            .tone(Tone::Success)
                            .build(cx),
                    )
                    .child(
                        RollingText::new("rolling-text-bad", format!("-{}%", n % 13))
                            .font_size(24.0)
                            .bold()
                            .tone(Tone::Danger)
                            .build(cx),
                    ),
            )
            .code(
                r#"RollingText::new("delta", "+42%")
    .font_size(24.0)
    .tone(Tone::Success)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "rolling-text-styles",
                "Spring, split-flap, word swap & per-char",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s4)
                            .child(
                                RollingText::new("rolling-spring", money.clone())
                                    .style(RollStyle::Spring)
                                    .font_size(24.0)
                                    .bold()
                                    .build(cx),
                            )
                            .child(
                                RollingText::new("rolling-flap", format!("{:05}", n))
                                    .style(RollStyle::SplitFlap)
                                    .font_size(20.0)
                                    .bold()
                                    .build(cx),
                            ),
                    )
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s4)
                            .child(
                                RollingText::new(
                                    "rolling-word",
                                    ["Drafting", "Building", "Shipping"][(n as usize) % 3],
                                )
                                .style(RollStyle::WordSwap)
                                .tone(Tone::Accent)
                                .font_size(20.0)
                                .bold()
                                .build(cx),
                            )
                            .child(
                                RollingText::new(
                                    "rolling-perchar",
                                    ["READY", "LIVE!", "DONE!"][(n as usize) % 3],
                                )
                                .style(RollStyle::PerChar)
                                .tone(Tone::Success)
                                .font_size(20.0)
                                .bold()
                                .build(cx),
                            ),
                    ),
            )
            .description("RollStyle supports spring wheels, mechanical split-flap departure tiles, whole-word roll swaps, and staggered per-character rolls.")
            .code(r#"RollingText::new("board", "04210").style(RollStyle::SplitFlap).build(cx)"#),
        )
        .build(s, cx)
}

/// Items of different widths with a sliding mark, and content that switches with the choice.
fn switch_demo(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.motion;
    let items = ["Overview", "Activity", "Settings and billing"];
    let strip = row()
        .gap(t.spacing.s1)
        .children(items.iter().enumerate().map(|(i, name)| {
            let on = st.switch_at == i;
            let mut item = col().gap(2.0).child(
                Button::new(format!("animation-switch:{i}"), *name)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Small)
                    .selected(on)
                    .on_press(move |s: &mut App, _| {
                        let m = &mut s.motion_effects_theming.motion;
                        if m.switch_at != i {
                            m.switch_from = Some(m.switch_at);
                            m.switch_at = i;
                        }
                    })
                    .build(cx),
            );
            item = item.child(if on {
                selection_mark(
                    "animation-switch:mark",
                    el().key(format!("animation-switch:{i}:mark"))
                        .h(2.0)
                        .w_full()
                        .radius(t.radii.pill)
                        .fill(t.colors.accent),
                )
            } else {
                el().h(2.0)
            });
            item
        }));
    let i = st.switch_at;
    let content = chip(
        cx,
        items[i],
        [
            "The week at a glance",
            "What changed today",
            "Plan, seats and invoices",
        ][i],
    );
    col()
        .gap(t.spacing.s3)
        .child(strip)
        .child(col().child(switch_in(
            format!("animation-switch:panel:{i}"),
            Travel::between(st.switch_from, i),
            t,
            content,
        )))
}
