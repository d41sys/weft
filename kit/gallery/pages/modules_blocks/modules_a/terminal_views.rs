//! Native ANSI terminal and semantic ShellViz gallery pages.

use weft::{Align, Cx, El, col, row};
use weft_kit::{
    AnsiTerminal, AnsiTerminalLabels, AnsiTerminalModel, ButtonSize, Choice, CursorStyle,
    Segmented, ShellViz, ShellVizLabels, ShellVizModel,
};
use weft_tsp::{
    ShellState, ShellVizEffect, ShellVizLayers, ShellVizMode, ShellVizPresentation, ShellVizRow,
    ShellVizSegment, ShellVizWatch,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, readout};

/// Constructs the default demo labels for [`AnsiTerminal`].
pub fn ansi_labels(title: &str) -> AnsiTerminalLabels {
    AnsiTerminalLabels {
        title: title.into(),
        copy: "Copy output".into(),
        copied: "Copied".into(),
        expand: "Show all lines".into(),
        collapse: "Show less".into(),
        jump_to_tail: "Jump to latest".into(),
        output_list: "Terminal output".into(),
    }
}

/// Constructs the default demo labels for [`ShellViz`].
pub fn shell_viz_labels(title: &str) -> ShellVizLabels {
    ShellVizLabels {
        title: title.into(),
        mode_group: "Syntax mode".into(),
        mode_raw: "Raw".into(),
        mode_pseudo: "Pseudo".into(),
        layers_group: "Annotation layers".into(),
        layer_color: "Color".into(),
        layer_inline: "Inline".into(),
        layer_idioms: "Idioms".into(),
        layer_effects: "Effects".into(),
        layer_unwrap: "Unwrap".into(),
        play: "Play".into(),
        pause: "Pause".into(),
        step_back: "Previous step".into(),
        step_forward: "Next step".into(),
        reset: "Reset".into(),
        live: "Live".into(),
        scrubber: "Timeline position".into(),
        speed_group: "Playback speed".into(),
        speeds: vec![(0.5, "0.5×".into()), (1.0, "1×".into()), (2.0, "2×".into())],
        rows_list: "Shell steps".into(),
        inspector_title: "Inspector".into(),
        inspector_command: "Command".into(),
        inspector_status: "Status".into(),
        inspector_watches: "Watches".into(),
        inspector_effects: "Effects".into(),
        inspector_output: "Output".into(),
        state_pending: "Pending".into(),
        state_running: "Running".into(),
        state_ok: "Ok".into(),
        state_fail: "Fail".into(),
        state_skipped: "Skipped".into(),
        expand: "Show all steps".into(),
        collapse: "Show fewer steps".into(),
    }
}

/// Seeds the primary [`AnsiTerminalModel`] with SGR 16/256/RGB attributes and OSC 8 links.
pub fn sample_ansi_model() -> AnsiTerminalModel {
    let mut m = AnsiTerminalModel::new(76, 16);
    m.feed_str(concat!(
        "\x1b[1;36m$\x1b[0m cargo test -p weft-tsp --locked\r\n",
        "\x1b[2m   Compiling weft-tsp v0.1.0\x1b[0m\r\n",
        "\x1b[1;32m PASS \x1b[0m apc_framing_roundtrip \x1b[2m(0.4 ms)\x1b[0m\r\n",
        "\x1b[1;32m PASS \x1b[0m vt500_sgr_rgb_and_osc8 \x1b[2m(0.6 ms)\x1b[0m\r\n",
        "\x1b[33m WARN \x1b[0m \x1b[3mfallback glyph width clamped\x1b[0m \x1b[9mdeprecated\x1b[0m\r\n",
        "\x1b[7m INVERSE \x1b[0m \x1b[38;5;208m256-orange\x1b[0m \x1b[38;2;96;165;250mrgb-sky\x1b[0m \x1b[38;2;245;230;66mrgb-gold\x1b[0m\r\n",
        "Docs: \x1b]8;;https://weft.dev/docs/tsp\x1b\\https://weft.dev/docs/tsp\x1b]8;;\x1b\\  ",
        "\x1b[4munderlined\x1b[0m\r\n",
        "\x1b[1;32m$\x1b[0m ",
    ));
    m
}

/// Seeds the preview [`AnsiTerminalModel`] with multi-line output to exercise `preview(4)`.
pub fn sample_ansi_preview() -> AnsiTerminalModel {
    let mut m = AnsiTerminalModel::new(72, 12);
    m.feed_str(concat!(
        "\x1b[36m[1/8]\x1b[0m Checking workspace manifests\r\n",
        "\x1b[36m[2/8]\x1b[0m Resolving locked dependencies\r\n",
        "\x1b[36m[3/8]\x1b[0m Building weft-base\r\n",
        "\x1b[36m[4/8]\x1b[0m Building weft-tsp\r\n",
        "\x1b[36m[5/8]\x1b[0m Building weft-core\r\n",
        "\x1b[36m[6/8]\x1b[0m Building weft-kit\r\n",
        "\x1b[32m[7/8]\x1b[0m Running 128 unit tests\r\n",
        "\x1b[1;32m[8/8] All checks passed\x1b[0m",
    ));
    m
}

/// Seeds the demo [`ShellVizModel`] with a realistic 5-step pipeline paused mid-execution.
pub fn sample_shell_viz_model() -> ShellVizModel {
    let presentation = ShellVizPresentation {
        title: Some("release-pipeline.sh".into()),
        mode: ShellVizMode::Raw,
        layers: ShellVizLayers::default(),
        rows: vec![
            ShellVizRow {
                id: "fetch".into(),
                index: 0,
                raw: "git fetch origin main".into(),
                pseudo: "Fetch latest main commits from origin".into(),
                segments: vec![
                    ShellVizSegment {
                        text: "git".into(),
                        kind: "cmd".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: " fetch ".into(),
                        kind: "plain".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: "origin main".into(),
                        kind: "path".into(),
                        color: None,
                        tooltip: None,
                    },
                ],
                state: ShellState::Ok,
                exit_code: Some(0),
                started_ms: Some(0),
                completed_ms: Some(250),
                effects: vec![ShellVizEffect {
                    kind: "net".into(),
                    target: "origin/main".into(),
                    detail: Some("Fetches remote git refs over HTTPS".into()),
                }],
                watches: vec![ShellVizWatch {
                    name: "BRANCH".into(),
                    value: "main".into(),
                    changed: false,
                }],
                output: Some("From origin/main -> FETCH_HEAD".into()),
            },
            ShellVizRow {
                id: "test".into(),
                index: 1,
                raw: "cargo test -p weft-kit --locked".into(),
                pseudo: "Run locked weft-kit test suite".into(),
                segments: vec![
                    ShellVizSegment {
                        text: "cargo".into(),
                        kind: "cmd".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: " test ".into(),
                        kind: "plain".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: "-p weft-kit --locked".into(),
                        kind: "flag".into(),
                        color: None,
                        tooltip: Some("Locked dependency resolution".into()),
                    },
                ],
                state: ShellState::Ok,
                exit_code: Some(0),
                started_ms: Some(250),
                completed_ms: Some(700),
                effects: vec![ShellVizEffect {
                    kind: "proc".into(),
                    target: "cargo-test".into(),
                    detail: Some("Spawns workspace test runner".into()),
                }],
                watches: vec![ShellVizWatch {
                    name: "PASSED".into(),
                    value: "64".into(),
                    changed: true,
                }],
                output: Some("test result: ok. 64 passed; 0 failed".into()),
            },
            ShellVizRow {
                id: "filter".into(),
                index: 2,
                raw: "  | grep -E \"test result\"".into(),
                pseudo: "Filter summary line from test output".into(),
                segments: vec![
                    ShellVizSegment {
                        text: "| ".into(),
                        kind: "pipe".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: "grep".into(),
                        kind: "cmd".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: " -E ".into(),
                        kind: "flag".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: "\"test result\"".into(),
                        kind: "idiom".into(),
                        color: None,
                        tooltip: Some("Matches final summary line".into()),
                    },
                ],
                state: ShellState::Ok,
                exit_code: Some(0),
                started_ms: Some(700),
                completed_ms: Some(950),
                effects: vec![],
                watches: vec![],
                output: Some("test result: ok. 64 passed; 0 failed".into()),
            },
            ShellVizRow {
                id: "pack".into(),
                index: 3,
                raw: "tar -czf dist/release.tar.gz target/release/app".into(),
                pseudo: "Archive release binary into dist/release.tar.gz".into(),
                segments: vec![
                    ShellVizSegment {
                        text: "tar".into(),
                        kind: "cmd".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: " -czf ".into(),
                        kind: "flag".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: "dist/release.tar.gz".into(),
                        kind: "path".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: " target/release/app".into(),
                        kind: "path".into(),
                        color: None,
                        tooltip: None,
                    },
                ],
                state: ShellState::Ok,
                exit_code: Some(0),
                started_ms: Some(950),
                completed_ms: Some(1350),
                effects: vec![ShellVizEffect {
                    kind: "fs_write".into(),
                    target: "dist/release.tar.gz".into(),
                    detail: Some("Writes compressed release archive".into()),
                }],
                watches: vec![ShellVizWatch {
                    name: "ARCHIVE".into(),
                    value: "4.2MB".into(),
                    changed: true,
                }],
                output: Some("dist/release.tar.gz (4.2 MB)".into()),
            },
            ShellVizRow {
                id: "verify".into(),
                index: 4,
                raw: "  && ./scripts/verify-checksum.sh".into(),
                pseudo: "Verify SHA-256 checksum before upload".into(),
                segments: vec![
                    ShellVizSegment {
                        text: "&& ".into(),
                        kind: "operator".into(),
                        color: None,
                        tooltip: None,
                    },
                    ShellVizSegment {
                        text: "./scripts/verify-checksum.sh".into(),
                        kind: "cmd".into(),
                        color: None,
                        tooltip: None,
                    },
                ],
                state: ShellState::Ok,
                exit_code: Some(0),
                started_ms: Some(1350),
                completed_ms: Some(1800),
                effects: vec![ShellVizEffect {
                    kind: "fs_read".into(),
                    target: "dist/SHA256SUMS".into(),
                    detail: Some("Checks release checksum manifest".into()),
                }],
                watches: vec![],
                output: Some("SHA-256 verified".into()),
            },
        ],
        total_duration_ms: 1800,
    };
    let mut model = ShellVizModel::new(presentation);
    // Pause mid-run so completed, trail-glow, running playhead, pending, and inspector are all visible.
    model.seek(1050);
    model.select_row(Some(1));
    model
}

/// Gallery page for [`AnsiTerminal`].
pub fn ansi_terminal(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let style_idx = match m.ansi_cursor {
        CursorStyle::Block => 0,
        CursorStyle::Bar => 1,
        CursorStyle::Underline => 2,
    };

    DocPage::of("ansi-terminal")
        .example(
            Example::new(
                "ansi-terminal-live",
                "SGR Attributes, Contrast Guard & OSC 8 Links",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(t.spacing.s2)
                            .child(
                                Segmented::new(
                                    "ansi-cursor-style",
                                    "Cursor style",
                                    [
                                        Choice::new("Block"),
                                        Choice::new("Bar"),
                                        Choice::new("Underline"),
                                    ],
                                )
                                .size(ButtonSize::XSmall)
                                .selected(Some(style_idx))
                                .on_select(|s: &mut App, _, idx| {
                                    st(s).ansi_cursor = match idx {
                                        1 => CursorStyle::Bar,
                                        2 => CursorStyle::Underline,
                                        _ => CursorStyle::Block,
                                    };
                                })
                                .build(cx),
                            ),
                    )
                    .child(
                        AnsiTerminal::new(
                            "ansi-term-main",
                            ansi_labels("weft-tsp session"),
                            &m.ansi_term,
                            |s: &mut App| &mut st(s).ansi_term,
                        )
                        .height(220.0)
                        .cursor_style(m.ansi_cursor)
                        .on_open_link(|s: &mut App, _, url| {
                            st(s).ansi_last_event = format!("Opened link: {url}");
                        })
                        .on_pty_input(|s: &mut App, _, bytes| {
                            let st_a = st(s);
                            st_a.ansi_term.feed_bytes(&bytes);
                            st_a.ansi_last_event = format!("Sent {} bytes to PTY", bytes.len());
                        })
                        .on_copy(|s: &mut App, _| {
                            st(s).ansi_last_event = "Copied terminal output".into();
                        })
                        .build(cx),
                    )
                    .child(readout(cx, "ansi-last-event", &m.ansi_last_event)),
            )
            .description(
                "Virtualized weft::list of weft::rich runs backed by weft_tsp::AnsiScreen, with light/dark ANSI palettes, WCAG AA contrast guards, safe OSC 8 links, cursor styles, copy, and PTY key forwarding.",
            )
            .code(
                r#"AnsiTerminal::new("ansi", labels, &s.term, |s| &mut s.term)
    .height(220.0)
    .cursor_style(CursorStyle::Block)
    .on_open_link(|s, _, url| s.opened = url)
    .on_pty_input(|s, _, bytes| s.pty.write(&bytes))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "ansi-terminal-preview",
                "Collapsed Preview Disclosure",
                AnsiTerminal::new(
                    "ansi-term-preview",
                    ansi_labels("build-log"),
                    &m.ansi_preview,
                    |s: &mut App| &mut st(s).ansi_preview,
                )
                .height(220.0)
                .preview(4)
                .show_cursor(false)
                .build(cx),
            )
            .description(
                "Limits inline embeds to the latest N rows until expanded with the disclosure footer.",
            )
            .code(
                r#"AnsiTerminal::new("log", labels, &s.log, |s| &mut s.log)
    .preview(4)
    .show_cursor(false)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// Gallery page for [`ShellViz`].
pub fn shell_viz(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();

    DocPage::of("shell-viz")
        .example(
            Example::new(
                "shell-viz-pipeline",
                "Interactive Pipeline Timeline & Inspector",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        ShellViz::new(
                            "shell-viz-main",
                            shell_viz_labels("Pipeline"),
                            &m.shell_viz,
                            |s: &mut App| &mut st(s).shell_viz,
                        )
                        .height(240.0)
                        .on_select_row(|s: &mut App, _, idx| {
                            st(s).shell_viz_last = match idx {
                                Some(i) => format!("Selected step {}", i + 1),
                                None => "Selection cleared".into(),
                            };
                        })
                        .on_mode_change(|s: &mut App, _, mode| {
                            st(s).shell_viz_last = format!("Mode: {}", mode.as_str());
                        })
                        .on_layers_change(|s: &mut App, _, layers| {
                            st(s).shell_viz_last = format!(
                                "Layers: color={} inline={} idioms={} effects={} unwrap={}",
                                layers.color,
                                layers.inline,
                                layers.idioms,
                                layers.effects,
                                layers.unwrap
                            );
                        })
                        .build(cx),
                    )
                    .child(readout(cx, "shell-viz-last", &m.shell_viz_last)),
            )
            .description(
                "Renders a ShellVizPresentation with Raw/Pseudo switching, five annotation layers, execution gutter marks, 500 ms completion trails, inline watch pills, effect badges, playback transport, and row inspector.",
            )
            .code(
                r#"ShellViz::new("pipeline", labels, &s.viz, |s| &mut s.viz)
    .height(240.0)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "shell-viz-embed",
                "Compact Embed Preview",
                ShellViz::new(
                    "shell-viz-preview",
                    shell_viz_labels("Compact pipeline"),
                    &m.shell_viz_preview,
                    |s: &mut App| &mut st(s).shell_viz_preview,
                )
                .height(220.0)
                .preview(3)
                .show_inspector(false)
                .build(cx),
            )
            .description(
                "Compact embed mode shows the first N rows without full transport chrome until expanded.",
            )
            .code(
                r#"ShellViz::new("embed", labels, &s.viz, |s| &mut s.viz)
    .preview(3)
    .show_inspector(false)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
