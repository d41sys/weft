//! Studio modules: HotkeySheet, ZoomPan, Waveform, PeerCursor, PlanAnnotator,
//! PrototypePinStage and GenUiRenderer.

use weft::{Cx, El, row};
use weft_kit::{
    Card, CardStyle, GenUiRenderer, HotkeyBinding, HotkeyGroup, HotkeySheet, PeerCursor,
    PeerCursorData, PeerCursorStage, PlanAnnotator, PlanLine, PlanMark, PrototypePinStage,
    ReviewPin, Tag, Text, TextInk, Tone, TypeSize, TypeWeight, Waveform, ZoomPan, ZoomPanModel,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, demos, readout, stack};

/// What the studio pages keep.
pub struct StudioState {
    pub hotkey_query: String,
    pub zoom: ZoomPanModel,
    pub wave_pos: f32,
    pub wave_playing: bool,
    pub wave_note: String,
    pub peers: Vec<PeerCursorData>,
    pub peer_sel: Option<String>,
    pub peer_note: String,
    pub cursor_sel: bool,
    pub plan: Vec<PlanLine>,
    pub plan_note: String,
    pub proto_mobile: bool,
    pub proto_pin: u8,
    pub proto_note: String,
    pub genui_preset: usize,
    pub genui_note: String,
}

impl Default for StudioState {
    fn default() -> StudioState {
        StudioState {
            hotkey_query: String::new(),
            zoom: ZoomPanModel::new(),
            wave_pos: 0.42,
            wave_playing: false,
            wave_note: "Paused at 42%".into(),
            peers: sample_peers(),
            peer_sel: Some("ada".into()),
            peer_note: "Following Ada".into(),
            cursor_sel: false,
            plan: vec![
                PlanLine::new(
                    "p1",
                    "Batch rounded-rect and gradient instances into one GPU pass",
                    PlanMark::Approved,
                ),
                PlanLine::new(
                    "p2",
                    "Expose the backdrop blur radius cap as a theme token",
                    PlanMark::Comment,
                )
                .note("Clamp the radius to 32 px to hold 120 Hz on integrated GPUs."),
                PlanLine::new("p3", "Add dark and light snapshot scripts", PlanMark::None),
                PlanLine::new(
                    "p4",
                    "Drop the legacy software raster path",
                    PlanMark::Delete,
                ),
            ],
            plan_note: "4 steps to review".into(),
            proto_mobile: false,
            proto_pin: 1,
            proto_note: "Pin #1, desktop".into(),
            genui_preset: 0,
            genui_note: "Stream 1".into(),
        }
    }
}

fn sd(s: &mut App) -> &mut StudioState {
    &mut st(s).studio
}

fn sample_peers() -> Vec<PeerCursorData> {
    vec![
        PeerCursorData::new("ada", "Ada", 0.14, 0.16)
            .tone(Tone::Accent)
            .status("Editing hero"),
        PeerCursorData::new("lin", "Lin", 0.56, 0.52)
            .tone(Tone::Success)
            .status("Checking grid"),
        PeerCursorData::new("mina", "Mina", 0.24, 0.72)
            .tone(Tone::Warning)
            .status("Reviewing copy"),
    ]
}

/// The loudness of the voice memo over its length, which [`peaks`] fills in.
const SHAPE: [f32; 42] = [
    0.18, 0.34, 0.56, 0.42, 0.78, 0.92, 0.65, 0.48, 0.30, 0.62, 0.86, 0.98, 0.74, 0.52, 0.38, 0.45,
    0.72, 0.88, 0.64, 0.40, 0.25, 0.50, 0.82, 0.95, 0.76, 0.60, 0.44, 0.68, 0.90, 0.78, 0.54, 0.36,
    0.48, 0.70, 0.84, 0.62, 0.42, 0.32, 0.55, 0.40, 0.26, 0.16,
];

/// The peaks of the voice memo the waveform draws: eight to each step of [`SHAPE`], between it
/// and the next, with a little grain, as many as a real clip has.
fn peaks() -> Vec<f32> {
    (0..SHAPE.len() * 8)
        .map(|i| {
            let (a, b) = (SHAPE[i / 8], SHAPE[(i / 8 + 1).min(SHAPE.len() - 1)]);
            let base = a + (b - a) * (i % 8) as f32 / 8.0;
            let grain = ((i * 37 + 11) % 13) as f32 / 13.0 * 0.3 - 0.15;
            (base + grain).clamp(0.06, 1.0)
        })
        .collect()
}

pub fn hotkey_sheet(s: &App, cx: &Cx) -> El<App> {
    let so = &s.modules_blocks.modules_b.studio;
    DocPage::of("hotkey-sheet")
        .example(
            Example::new(
                "hotkey-sheet-basic",
                "Searchable",
                HotkeySheet::new(
                    "hotkeys",
                    &so.hotkey_query,
                    [
                        HotkeyGroup::new(
                            "Navigation",
                            [
                                HotkeyBinding::new("Command palette", ["⌘", "K"]),
                                HotkeyBinding::new("Quick file switcher", ["⌘", "P"]),
                                HotkeyBinding::new("Toggle sidebar", ["⌘", "B"]),
                            ],
                        ),
                        HotkeyGroup::new(
                            "Canvas",
                            [
                                HotkeyBinding::new("Zoom to fit", ["⇧", "1"]),
                                HotkeyBinding::new("Inspect frame", ["⌘", "⌥", "I"]),
                            ],
                        ),
                    ],
                )
                .max_height(260.0)
                .on_filter(|s: &mut App, _, q| sd(s).hotkey_query = q)
                .build(cx)
                .w(440.0),
            )
            .description("Shortcuts by category, filtered as you type; the keys are drawn as Kbd.")
            .code(
                r#"HotkeySheet::new(
    "hotkeys",
    &s.query,
    [
        HotkeyGroup::new("Navigation", [
            HotkeyBinding::new("Command palette", ["⌘", "K"]),
            HotkeyBinding::new("Quick file switcher", ["⌘", "P"]),
            HotkeyBinding::new("Toggle sidebar", ["⌘", "B"]),
        ]),
        HotkeyGroup::new("Canvas", [
            HotkeyBinding::new("Zoom to fit", ["⇧", "1"]),
            HotkeyBinding::new("Inspect frame", ["⌘", "⌥", "I"]),
        ]),
    ],
)
.max_height(260.0)
.on_filter(|s: &mut App, _, q| s.query = q)
.build(cx)"#,
            )
            .note("A group with no match is hidden; max_height scrolls a long sheet."),
        )
        .build(s, cx)
}

/// A node of the zoom-pan diagram: a raised card with a title and a tag.
fn node(cx: &Cx, title: &str, tag: &str, tone: Tone) -> El<App> {
    let t = cx.theme();
    Card::new()
        .style(CardStyle::Raised)
        .pad(t.spacing.s3)
        .child(
            weft::col()
                .gap(t.spacing.s1)
                .child(
                    Text::new(title)
                        .size(TypeSize::Sm)
                        .weight(TypeWeight::Semibold)
                        .ink(TextInk::Strong)
                        .build(cx),
                )
                .child(Tag::new(tag).tone(tone).build(cx)),
        )
        .build(cx)
}

pub fn zoom_pan(s: &App, cx: &Cx) -> El<App> {
    let so = &s.modules_blocks.modules_b.studio;
    let t = cx.theme();
    let diagram = row()
        .gap(t.spacing.s6)
        .pad(t.spacing.s6)
        .child(node(cx, "Layout", "core", Tone::Neutral))
        .child(node(cx, "Paint", "renderer", Tone::Accent))
        .child(node(cx, "GPU", "metal", Tone::Success));
    DocPage::of("zoom-pan")
        .example(
            Example::new(
                "zoom-pan-basic",
                "A diagram",
                stack(
                    cx,
                    [
                        ZoomPan::new(
                            "zoom",
                            "Render pipeline",
                            &so.zoom,
                            |s: &mut App| &mut s.modules_blocks.modules_b.studio.zoom,
                            diagram,
                        )
                        .height(240.0)
                        .build(cx),
                        readout(cx, "zoom-note", format!("Zoom {:.0}%", so.zoom.zoom * 100.0)),
                    ],
                ),
            )
            .description("Drag to pan, scroll or use the buttons to zoom; the HUD shows the level and resets it.")
            .code(
                r#"ZoomPan::new(
    "zoom",
    "Render pipeline",
    &s.zoom,
    |s: &mut App| &mut s.zoom,
    diagram,
)
.height(240.0)
.build(cx)"#,
            )
            .note("The model is a ZoomPanModel the component updates through the lens."),
        )
        .build(s, cx)
}

pub fn waveform(s: &App, cx: &Cx) -> El<App> {
    let so = &s.modules_blocks.modules_b.studio;
    let mut player = stack(
        cx,
        [
            Waveform::new("wave", "Voice memo", peaks(), so.wave_pos)
                .duration_secs(142.0)
                .playing(so.wave_playing)
                .on_toggle_play(|s: &mut App, _| {
                    let so = sd(s);
                    so.wave_playing = !so.wave_playing;
                    so.wave_note = if so.wave_playing {
                        "Playing".into()
                    } else {
                        format!("Paused at {:.0}%", so.wave_pos * 100.0)
                    };
                })
                .on_seek(|s: &mut App, _, p| {
                    let so = sd(s);
                    so.wave_pos = p;
                    so.wave_note = format!("Seek to {:.0}%", p * 100.0);
                })
                .build(cx),
            readout(cx, "wave-note", so.wave_note.as_str()),
        ],
    );
    if so.wave_playing {
        // Playback: the clip moves on a quarter second at a time, and stops at its end. The
        // timer is in the view only while it plays.
        player = player.child(
            weft::el()
                .key("wave-clock")
                .on_interval(0.25, |s: &mut App| {
                    let so = sd(s);
                    so.wave_pos = (so.wave_pos + 0.25 / 142.0).min(1.0);
                    if so.wave_pos >= 1.0 {
                        so.wave_playing = false;
                        so.wave_note = "Ended".into();
                    }
                }),
        );
    }
    DocPage::of("waveform")
        .example(
            Example::new("waveform-basic", "Voice memo", player)
                .description(
                    "Thin rounded bars, the played part in the accent; while it plays the bars move with the sound. Press or drag to seek.",
                )
                .code(
                    r#"Waveform::new("wave", "Voice memo", peaks, s.pos)
    .duration_secs(142.0)
    .playing(s.playing)
    .on_toggle_play(|s: &mut App, _| s.playing = !s.playing)
    .on_seek(|s: &mut App, _, p| s.pos = p)
    .build(cx)"#,
                )
                .note("Peaks are 0 to 1; values under 0.05 are raised so every bar shows.")
                .note("One bar every 6 px of the width (bars(n) sets another count, width_hint(px) the width of a narrower pane); the peaks are pooled to it, keeping each stretch's loudest."),
        )
        .example(
            Example::new(
                "waveform-tall",
                "Taller, fewer bars, without a duration",
                Waveform::<App>::new("wave-tall", "Clip", peaks().into_iter().rev(), 0.8)
                    .height(72.0)
                    .bars(96)
                    .build(cx),
            )
            .description("Without duration_secs the time labels are left out.")
            .code(r#"Waveform::new("wave-tall", "Clip", peaks, 0.8).height(72.0).bars(96).build(cx)"#),
        )
        .build(s, cx)
}

pub fn peer_cursor(s: &App, cx: &Cx) -> El<App> {
    let so = &s.modules_blocks.modules_b.studio;
    DocPage::of("peer-cursor")
        .once_ui("components/peerCursor")
        .example(
            Example::new(
                "peer-cursor-stage",
                "On a stage",
                stack(
                    cx,
                    [
                        PeerCursorStage::new("peers", "Design canvas", so.peers.clone())
                            .height(220.0)
                            .selected(so.peer_sel.clone())
                            .on_select(|s: &mut App, _, id| {
                                let so = sd(s);
                                so.peer_note = format!("Following {id}");
                                so.peer_sel = Some(id);
                            })
                            .on_toggle(|s: &mut App, _, id| {
                                let so = sd(s);
                                if let Some(p) = so.peers.iter_mut().find(|p| p.id == id) {
                                    p.active = !p.active;
                                    so.peer_note = format!(
                                        "{id} {}",
                                        if p.active { "shown" } else { "hidden" }
                                    );
                                }
                            })
                            .build(cx),
                        readout(cx, "peers-note", so.peer_note.as_str()),
                    ],
                ),
            )
            .description("Each collaborator's pointer at its place on the canvas, with presence chips to show or hide them.")
            .code(
                r#"PeerCursorStage::new(
    "peers",
    "Design canvas",
    vec![
        PeerCursorData::new("ada", "Ada", 0.14, 0.16).tone(Tone::Accent).status("Editing hero"),
        PeerCursorData::new("lin", "Lin", 0.56, 0.52).tone(Tone::Success).status("Checking grid"),
        PeerCursorData::new("mina", "Mina", 0.24, 0.72).tone(Tone::Warning).status("Reviewing copy"),
    ],
)
.height(220.0)
.selected(s.following.clone())
.on_select(|s: &mut App, _, id| s.following = Some(id))
.on_toggle(|s: &mut App, _, id| { /* flip that peer's active */ })
.build(cx)"#,
            )
            .note("Positions are fractions of the stage, so they hold at any size."),
        )
        .example(
            Example::new(
                "peer-cursor-single",
                "One cursor",
                demos(cx).children([
                    PeerCursor::new(
                        "peer-one",
                        PeerCursorData::new("kai", "Kai", 0.0, 0.0)
                            .tone(Tone::Danger)
                            .status("Presenting"),
                    )
                    .selected(so.cursor_sel)
                    .on_press(|s: &mut App, _| {
                        let so = sd(s);
                        so.cursor_sel = !so.cursor_sel;
                    })
                    .build(cx),
                    PeerCursor::<App>::new(
                        "peer-two",
                        PeerCursorData::new("ivy", "Ivy", 0.0, 0.0).tone(Tone::Neutral),
                    )
                    .build(cx),
                ]),
            )
            .description("PeerCursor alone is the arrow and the name pill, for an app that places pointers itself.")
            .code(
                r#"PeerCursor::new("peer-one", PeerCursorData::new("kai", "Kai", 0.0, 0.0).tone(Tone::Danger).status("Presenting"))
    .selected(s.selected)
    .on_press(|s: &mut App, _| s.selected = !s.selected)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn plan_annotator(s: &App, cx: &Cx) -> El<App> {
    let so = &s.modules_blocks.modules_b.studio;
    DocPage::of("plan-annotator")
        .example(
            Example::new(
                "plan-annotator-basic",
                "Reviewing a plan",
                stack(
                    cx,
                    [
                        PlanAnnotator::new(
                            "plan",
                            "Refactor the shader pipeline",
                            "rev 2 · +2 -1",
                            so.plan.clone(),
                        )
                        .on_cycle_mark(|s: &mut App, _, id| {
                            let so = sd(s);
                            if let Some(l) = so.plan.iter_mut().find(|l| l.id == id) {
                                l.mark = l.mark.next();
                                so.plan_note = format!("{}: {:?}", l.id, l.mark);
                            }
                        })
                        .on_decision(|s: &mut App, _, dec| {
                            sd(s).plan_note = format!("Decision: {dec}");
                        })
                        .build(cx),
                        readout(cx, "plan-note", so.plan_note.as_str()),
                    ],
                ),
            )
            .description("Line-numbered steps an agent proposes; mark each one, then approve or ask for changes.")
            .code(
                r#"PlanAnnotator::new("plan", "Refactor the shader pipeline", "rev 2 · +2 -1", s.lines.clone())
    .on_cycle_mark(|s: &mut App, _, id| {
        if let Some(l) = s.lines.iter_mut().find(|l| l.id == id) {
            l.mark = l.mark.next();
        }
    })
    .on_decision(|s: &mut App, _, decision| s.decision = decision.into())
    .build(cx)"#,
            )
            .note("A mark cycles None, Approved, Comment, Delete; a line can carry a note."),
        )
        .build(s, cx)
}

pub fn prototype_pin_stage(s: &App, cx: &Cx) -> El<App> {
    let so = &s.modules_blocks.modules_b.studio;
    DocPage::of("prototype-pin-stage")
        .example(
            Example::new(
                "prototype-pin-stage-basic",
                "Review pins",
                stack(
                    cx,
                    [
                        PrototypePinStage::new(
                            "proto",
                            so.proto_mobile,
                            [
                                ReviewPin::new(1, 0.22, 0.24, "Linh", "Tighten the logo spacing to 8 px."),
                                ReviewPin::new(2, 0.54, 0.50, "Kai", "The headline contrast passes AAA."),
                                ReviewPin::new(3, 0.78, 0.78, "Ada", "The card radius matches the large token."),
                            ],
                            so.proto_pin,
                        )
                        .on_toggle_viewport(|s: &mut App, _| {
                            let so = sd(s);
                            so.proto_mobile = !so.proto_mobile;
                            so.proto_note = format!(
                                "Pin #{}, {}",
                                so.proto_pin,
                                if so.proto_mobile { "mobile" } else { "desktop" }
                            );
                        })
                        .on_select_pin(|s: &mut App, _, n| {
                            let so = sd(s);
                            so.proto_pin = n;
                            so.proto_note = format!(
                                "Pin #{n}, {}",
                                if so.proto_mobile { "mobile" } else { "desktop" }
                            );
                        })
                        .build(cx),
                        readout(cx, "proto-note", so.proto_note.as_str()),
                    ],
                ),
            )
            .description("A prototype frame with numbered pins; the selected pin's comment shows beside it, and the frame switches between desktop and mobile.")
            .code(
                r#"PrototypePinStage::new(
    "proto",
    s.mobile,
    [
        ReviewPin::new(1, 0.22, 0.24, "Linh", "Tighten the logo spacing to 8 px."),
        ReviewPin::new(2, 0.54, 0.50, "Kai", "The headline contrast passes AAA."),
        ReviewPin::new(3, 0.78, 0.78, "Ada", "The card radius matches the large token."),
    ],
    s.pin,
)
.on_toggle_viewport(|s: &mut App, _| s.mobile = !s.mobile)
.on_select_pin(|s: &mut App, _, n| s.pin = n)
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// The compact UI streams the generative renderer shows, one per preset.
fn genui_dsl(idx: usize) -> &'static str {
    match idx {
        1 => {
            "metric|Active incidents|0|SLO 99.99%\ncallout|success|All snapshot scripts are green.\nkv|Region|us-west-2\nactions|Acknowledge|View logs"
        }
        2 => {
            "metric|Scroll p99|2.39 ms|-18% vs web\ncallout|accent|100k virtual rows at 120 FPS.\nkv|Unsafe blocks|0\nactions|Run bench|Copy CSV"
        }
        _ => {
            "metric|Release v0.2|Ready|190+ parts\ncallout|success|No clippy or rustdoc warnings.\nkv|Target|macOS · Linux\nactions|Ship release|Export notes"
        }
    }
}

pub fn gen_ui_renderer(s: &App, cx: &Cx) -> El<App> {
    let so = &s.modules_blocks.modules_b.studio;
    DocPage::of("gen-ui-renderer")
        .example(
            Example::new(
                "gen-ui-renderer-basic",
                "Stream and render",
                stack(
                    cx,
                    [
                        GenUiRenderer::new("genui", genui_dsl(so.genui_preset), so.genui_preset)
                            .on_preset(|s: &mut App, _, idx| {
                                let so = sd(s);
                                so.genui_preset = idx;
                                so.genui_note = format!("Stream {}", idx + 1);
                            })
                            .on_action(|s: &mut App, _, label| {
                                sd(s).genui_note = format!("Action: {label}");
                            })
                            .build(cx),
                        readout(cx, "genui-note", so.genui_note.as_str()),
                    ],
                ),
            )
            .description("The compact UI language on the left, the kit components it becomes on the right.")
            .code(
                r#"GenUiRenderer::new(
    "genui",
    "metric|Release v0.2|Ready|190+ parts\ncallout|success|No warnings.\nkv|Target|macOS · Linux\nactions|Ship release|Export notes",
    s.preset,
)
.on_preset(|s: &mut App, _, idx| s.preset = idx)
.on_action(|s: &mut App, _, label| s.last = label)
.build(cx)"#,
            )
            .note("One block per line: metric, callout, kv and actions, fields split by |.")
            .note("An action button in the rendered UI reports its label through on_action."),
        )
        .build(s, cx)
}
