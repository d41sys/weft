//! Systems & Studio showcase (inspired by Tremor, Figma Desktop, Microsoft Fluent UI, Palantir
//! Blueprint, GitHub Primer, Adobe React Spectrum & PrimeReact): [`Tracker`], [`DeltaBar`],
//! [`CategoryBar`], [`AlignmentMatrix`], [`ColorWheel`], [`Persona`], [`StateLabel`],
//! [`HotkeySheet`], [`TeachingBubble`], and [`Terminal`].

use weft::{Align, Builtin, Cx, El, Family, Role, col, row, text, wrap_row};
use weft_kit::{
    AlignmentMatrix, CategoryBar, CategorySlice, ColorWheel, DeltaBar, HotkeyBinding, HotkeyGroup,
    HotkeySheet, Persona, PersonaSize, Presence, StateLabel, TeachingBubble, Terminal,
    TerminalLine, Tone, Tracker, TrackerSlice, WorkflowState,
};

use super::readout;
use crate::Kit;

const TOUR_STEPS: [(&str, &str); 3] = [
    (
        "Spatial layout controls",
        "Click any cell in the 9-dot Figma matrix or use arrow keys to snap anchor alignment.",
    ),
    (
        "Interactive console",
        "Run help, status, version, or clear in the terminal prompt and recall history with ↑ / ↓.",
    ),
    (
        "Zero-unsafe Metal UI",
        "Every control follows Zinc, Penta, and Classic themes with zero drop shadows.",
    ),
];

pub fn systems(s: &Kit, cx: &Cx) -> El<Kit> {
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

    // 1. Telemetry: Tracker, DeltaBar & CategoryBar (Tremor + macOS Storage)
    let uptime_slices: Vec<TrackerSlice> = (0..30)
        .map(|d| {
            let tone = match d {
                11 => Tone::Danger,
                12 | 21 => Tone::Warning,
                _ => Tone::Success,
            };
            TrackerSlice::new(tone, format!("Day {}", d + 1))
        })
        .collect();
    let telemetry_panel = panel(
        "Tracker, DeltaBar & CategoryBar",
        "30-day uptime strip, bidirectional delta bars, and macOS-style proportional storage bar.",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                Tracker::new("sys-tracker", "API Gateway · 30 days", uptime_slices)
                    .summary("99.94% uptime")
                    .height(22.0)
                    .build(cx),
            )
            .child(
                col()
                    .w_full()
                    .gap(8.0)
                    .child(
                        DeltaBar::new("sys-delta-fps", "Throughput vs baseline", 42.5)
                            .max_abs(100.0)
                            .build(cx),
                    )
                    .child(
                        DeltaBar::new("sys-delta-lat", "Frame p99 latency change", -28.0)
                            .max_abs(100.0)
                            .increase_is_positive(false)
                            .build(cx),
                    ),
            )
            .child(
                CategoryBar::new(
                    "sys-catbar",
                    "Bundle footprint",
                    [
                        CategorySlice::new("Renderer", 46.0).detail("46%"),
                        CategorySlice::new("Text", 24.0).detail("24%"),
                        CategorySlice::new("Kit", 19.0).detail("19%"),
                        CategorySlice::new("Media", 11.0).detail("11%"),
                    ],
                )
                .build(cx),
            ),
    );

    // 2. Spatial & Color Studio: AlignmentMatrix (Figma) + ColorWheel (React Spectrum)
    let studio_panel = panel(
        "ColorWheel & AlignmentMatrix",
        "Adobe Spectrum circular GPU hue wheel and Figma 9-dot spatial alignment matrix.",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s4)
                    .child(
                        ColorWheel::new("sys-wheel", "Accent hue", s.sys_hue)
                            .size(134.0)
                            .on_change(|k: &mut Kit, _, deg| {
                                k.sys_hue = deg;
                                k.sys_note = format!("Hue {:.0}°", deg);
                            })
                            .build(cx),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .gap(10.0)
                            .align(Align::Start)
                            .child(
                                AlignmentMatrix::new("sys-align", "Frame anchor", s.sys_align)
                                    .size(90.0)
                                    .on_change(|k: &mut Kit, _, pos| {
                                        k.sys_align = pos;
                                        k.sys_note = format!("Anchor: {}", pos.label());
                                    })
                                    .build(cx),
                            )
                            .child(
                                text(format!("Anchor · {}", s.sys_align.label()))
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted),
                            ),
                    ),
            )
            .child(readout(
                t,
                "sys-note",
                if s.sys_note.is_empty() {
                    "Drag the hue wheel, pick an anchor, or run a terminal command".into()
                } else {
                    s.sys_note.clone()
                },
            )),
    );

    // 3. Persona (Fluent UI) + StateLabel (GitHub Primer)
    let identity_panel = panel(
        "Persona & StateLabel",
        "Fluent UI presence-ring identity rows paired with GitHub Primer workflow state pills.",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        Persona::new("Ada Lovelace")
                            .key("sys-p-ada")
                            .secondary("Graphics Lead · Metal")
                            .presence(Presence::Available)
                            .tone(Tone::Accent)
                            .trailing(StateLabel::new(WorkflowState::Open).compact(true).build(cx))
                            .build(cx),
                    )
                    .child(
                        Persona::new("Ken Thompson")
                            .key("sys-p-ken")
                            .secondary("Systems · CoreText")
                            .presence(Presence::Busy)
                            .tone(Tone::Success)
                            .trailing(
                                StateLabel::new(WorkflowState::InProgress)
                                    .compact(true)
                                    .build(cx),
                            )
                            .build(cx),
                    )
                    .child(
                        Persona::new("Margaret Hamilton")
                            .key("sys-p-mh")
                            .secondary("Reliability · CI")
                            .presence(Presence::Away)
                            .size(PersonaSize::Medium)
                            .trailing(
                                StateLabel::new(WorkflowState::Merged)
                                    .compact(true)
                                    .build(cx),
                            )
                            .build(cx),
                    ),
            )
            .child(
                wrap_row()
                    .w_full()
                    .gap(6.0)
                    .child(StateLabel::new(WorkflowState::Open).build(cx))
                    .child(StateLabel::new(WorkflowState::InProgress).build(cx))
                    .child(StateLabel::new(WorkflowState::Merged).build(cx))
                    .child(StateLabel::new(WorkflowState::Closed).build(cx))
                    .child(StateLabel::new(WorkflowState::Draft).build(cx))
                    .child(StateLabel::new(WorkflowState::Blocked).build(cx)),
            ),
    );

    // 4. TeachingBubble (Fluent UI / AntD Tour)
    let (tour_title, tour_body) = TOUR_STEPS[s.sys_tour_step.min(TOUR_STEPS.len() - 1)];
    let tour_panel = panel(
        "TeachingBubble (Guided Tour)",
        "Contextual step-by-step onboarding coachmark with Back / Next / Done navigation.",
        col().w_full().gap(t.spacing.s3).child(
            TeachingBubble::new("sys-tour", tour_title, tour_body)
                .step(s.sys_tour_step, TOUR_STEPS.len())
                .icon(Builtin::Compass)
                .on_back(|k: &mut Kit, _| {
                    k.sys_tour_step = k.sys_tour_step.saturating_sub(1);
                })
                .on_next(|k: &mut Kit, _| {
                    if k.sys_tour_step + 1 < TOUR_STEPS.len() {
                        k.sys_tour_step += 1;
                        k.sys_note = format!("Tour step {}", k.sys_tour_step + 1);
                    } else {
                        k.sys_tour_step = 0;
                        k.sys_note = "Tour completed".into();
                    }
                })
                .on_dismiss(|k: &mut Kit, _| {
                    k.sys_tour_step = 0;
                    k.sys_note = "Tour dismissed".into();
                })
                .build(cx),
        ),
    );

    // 5. HotkeySheet (Palantir Blueprint)
    let hotkey_panel = panel(
        "HotkeySheet",
        "Searchable categorized keyboard-shortcut reference sheet (Blueprint / Linear).",
        HotkeySheet::new(
            "sys-hotkeys",
            &s.sys_hotkey_query,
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
                    "Studio & Canvas",
                    [
                        HotkeyBinding::new("Zoom to fit", ["⇧", "1"]),
                        HotkeyBinding::new("Inspect frame", ["⌘", "⌥", "I"]),
                    ],
                ),
            ],
        )
        .max_height(216.0)
        .on_filter(|k: &mut Kit, _, q| k.sys_hotkey_query = q)
        .build(cx),
    );

    // 6. Terminal (PrimeReact / Warp)
    let terminal_panel = panel(
        "Terminal (Interactive Console)",
        "Command console with tonal output, Enter submission, and ↑ / ↓ command history.",
        Terminal::new(
            "sys-term",
            "weft-cli · local",
            &s.sys_term,
            |k: &mut Kit| &mut k.sys_term,
        )
        .height(180.0)
        .on_command(|k: &mut Kit, _, cmd| match cmd.as_str() {
            "clear" => {
                k.sys_term.clear();
                k.sys_note = "Cleared terminal".into();
            }
            "status" => {
                k.sys_term.push(TerminalLine::toned(
                    Tone::Success,
                    "Metal 120 Hz · 0 unsafe · 151 native crates",
                ));
                k.sys_note = "Ran status".into();
            }
            "version" => {
                k.sys_term.push(TerminalLine::output(
                    "weft-kit 0.1.0 (Zinc / Penta / Classic)",
                ));
                k.sys_note = "Ran version".into();
            }
            "help" => {
                k.sys_term.push(TerminalLine::output(
                    "Commands: help, status, version, clear",
                ));
                k.sys_note = "Ran help".into();
            }
            other => {
                k.sys_term.push(TerminalLine::toned(
                    Tone::Warning,
                    format!("Unknown command `{other}` (try `help`)"),
                ));
                k.sys_note = format!("Ran {other}");
            }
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
                .child(telemetry_panel)
                .child(studio_panel),
        )
        .child(
            row()
                .w_full()
                .align(Align::Stretch)
                .gap(t.spacing.s4)
                .child(identity_panel)
                .child(tour_panel),
        )
        .child(
            row()
                .w_full()
                .align(Align::Stretch)
                .gap(t.spacing.s4)
                .child(hotkey_panel)
                .child(terminal_panel),
        )
}
