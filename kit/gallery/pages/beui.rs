//! Tactile & beUI gallery page: micro-interactions inspired by beui.dev — BloomMenu,
//! WheelPicker, WaveSlider, CardFolder, DownloadButton, HoldToConfirm, RankingChart, and
//! MicroActionBar.

use weft::{Align, Builtin, Cx, El, Role, col, row, text};
use weft_kit::{
    BloomMenu, BloomPetal, CardFolder, DownloadButton, DownloadState, HoldToConfirm,
    MicroActionBar, RankingChart, RankingEntry, Tone, WaveSlider, WheelPicker,
};

use super::readout;
use crate::Kit;

/// Builds the Tactile & beUI gallery page.
pub fn beui(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, blurb: &str, body: El<Kit>| {
        col()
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
                        text(title)
                            .role(Role::Heading)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(text(blurb).font_size(t.text.xs.size).color(c.text_muted)),
            )
            .child(body)
    };

    let bloom_panel = panel(
        "BloomMenu (beui.dev Radial Fan-Out)",
        "Press the central circular trigger to bloom orbital icon petals along a semicircular spring arc.",
        row().w_full().center().child(
            BloomMenu::new(
                "be-bloom",
                s.be_bloom_open,
                [
                    BloomPetal::new("doc", "New file", Builtin::File),
                    BloomPetal::new("cam", "Capture", Builtin::Camera),
                    BloomPetal::new("code", "Snippet", Builtin::CodeXml),
                    BloomPetal::new("ship", "Deploy", Builtin::Rocket),
                ],
            )
            .on_toggle(|k: &mut Kit, _| {
                k.be_bloom_open = !k.be_bloom_open;
                k.be_note = if k.be_bloom_open {
                    "Bloom menu opened".into()
                } else {
                    "Bloom menu closed".into()
                };
            })
            .on_select(|k: &mut Kit, _, id| {
                k.be_note = format!("Bloom petal: {id}");
            })
            .build(cx),
        ),
    );

    let folder_panel = panel(
        "CardFolder (beui.dev Fanned Folder)",
        "Click the folder sleeve to pop open and fan three layered code cards upward.",
        row().w_full().center().gap(16.0).child(
            CardFolder::new("be-folder", "Weft Core", "3 Rust crates", s.be_folder_open)
                .tone(Tone::Accent)
                .on_toggle(|k: &mut Kit, _| {
                    k.be_folder_open = !k.be_folder_open;
                    k.be_note = if k.be_folder_open {
                        "Folder fanned open".into()
                    } else {
                        "Folder closed".into()
                    };
                })
                .build(cx),
        ),
    );

    let wheel_panel = panel(
        "WheelPicker (Cylindrical 3-Slot Drum)",
        "Click upper/lower faded drum neighbors to roll smoothly through choices.",
        WheelPicker::new(
            "be-wheel",
            "Refresh rate",
            ["60 Hz", "90 Hz", "120 Hz ProMotion", "144 Hz", "240 Hz"],
            s.be_wheel_idx,
        )
        .on_select(|k: &mut Kit, _, idx| {
            k.be_wheel_idx = idx;
            k.be_note = format!("Wheel index: {idx}");
        })
        .build(cx),
    );

    let wave_panel = panel(
        "WaveSlider (GPU Sine-Wave Track)",
        "Active segment bends into a smooth GPU vector sine curve while the tail stays flat.",
        WaveSlider::new("be-wave", "Spatial reverb", s.be_wave_val)
            .on_change(|k: &mut Kit, _, v| {
                k.be_wave_val = v;
                k.be_note = format!("Wave slider: {}%", (v * 100.0).round() as u32);
            })
            .build(cx),
    );

    let buttons_panel = panel(
        "DownloadButton, HoldToConfirm & MicroActionBar",
        "Morphing 3-state download CTA, progressive destructive confirmation sweep, and tactile Like/Bookmark/Share pill.",
        row()
            .w_full()
            .align(Align::Center)
            .gap(12.0)
            .child(
                DownloadButton::new("be-dl", "Download SDK", "14.2 MB", s.be_dl_state)
                    .on_press(|k: &mut Kit, _| {
                        k.be_dl_state = match k.be_dl_state {
                            DownloadState::Idle => DownloadState::Downloading(0.65),
                            DownloadState::Downloading(_) => DownloadState::Complete,
                            DownloadState::Complete => DownloadState::Idle,
                        };
                        k.be_note = format!("Download state: {:?}", k.be_dl_state);
                    })
                    .build(cx),
            )
            .child(
                HoldToConfirm::new("be-hold", "Press to purge", "Purged!", s.be_hold_prog)
                    .on_step(|k: &mut Kit, _| {
                        if k.be_hold_prog >= 0.99 {
                            k.be_hold_prog = 0.0;
                            k.be_note = "Confirm reset".into();
                        } else {
                            k.be_hold_prog = (k.be_hold_prog + 0.34).min(1.0);
                            k.be_note = format!(
                                "Hold progress: {}%",
                                (k.be_hold_prog * 100.0).round() as u32
                            );
                        }
                    })
                    .build(cx),
            )
            .child(weft::el().grow(1.0))
            .child(
                MicroActionBar::new("be-micro", s.be_likes, s.be_liked, s.be_saved, s.be_shared)
                    .on_like(|k: &mut Kit, _| {
                        k.be_liked = !k.be_liked;
                        if k.be_liked {
                            k.be_likes += 1;
                        } else {
                            k.be_likes = k.be_likes.saturating_sub(1);
                        }
                        k.be_note = format!("Likes: {}", k.be_likes);
                    })
                    .on_bookmark(|k: &mut Kit, _| {
                        k.be_saved = !k.be_saved;
                        k.be_note = if k.be_saved {
                            "Bookmarked".into()
                        } else {
                            "Unbookmarked".into()
                        };
                    })
                    .on_share(|k: &mut Kit, _| {
                        k.be_shared = !k.be_shared;
                        k.be_note = "Share link copied".into();
                    })
                    .build(cx),
            ),
    );

    let ranking_panel = panel(
        "RankingChart (Medal Leaderboard)",
        "Rank-ordered horizontal bars with #1/#2/#3 badges, avatars, and fixed-width right-aligned readouts.",
        RankingChart::new(
            "be-rank",
            [
                RankingEntry::new("Weft Metal", 120.0, "120 FPS", Tone::Success),
                RankingEntry::new("Weft wgpu", 108.0, "108 FPS", Tone::Accent),
                RankingEntry::new("WebGL Canvas", 74.0, "74 FPS", Tone::Warning),
                RankingEntry::new("Electron DOM", 48.0, "48 FPS", Tone::Neutral),
            ],
        )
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
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(bloom_panel))
                .child(col().w(0.0).grow(1.0).child(folder_panel)),
        )
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(wheel_panel))
                .child(col().w(0.0).grow(1.15).child(wave_panel)),
        )
        .child(buttons_panel)
        .child(ranking_panel)
        .child(readout(
            t,
            "be-note",
            if s.be_note.is_empty() {
                "Interact with BloomMenu, CardFolder, WheelPicker, WaveSlider, or DownloadButton"
                    .into()
            } else {
                s.be_note.clone()
            },
        ))
        .child(weft::el().h(16.0).shrink(0.0))
}
