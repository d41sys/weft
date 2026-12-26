//! Integration tests for ShellViz presentation and timeline playback math.

use serde_json::json;
use weft_tsp::{
    MAX_PLAYBACK_SPEED, MIN_PLAYBACK_SPEED, PlaybackState, ShellState, ShellVizEffect,
    ShellVizLayers, ShellVizMode, ShellVizPresentation, ShellVizRow, ShellVizSegment,
    ShellVizWatch, TRAIL_DURATION_MS,
};

fn sample_presentation() -> ShellVizPresentation {
    ShellVizPresentation {
        title: Some("Build & test pipeline".into()),
        mode: ShellVizMode::Pseudo,
        layers: ShellVizLayers {
            color: true,
            inline: true,
            idioms: true,
            effects: true,
            unwrap: true,
        },
        rows: vec![
            ShellVizRow {
                id: "r0".into(),
                index: 0,
                raw: "cargo fmt --check".into(),
                pseudo: "Verify formatting".into(),
                segments: vec![ShellVizSegment {
                    text: "cargo".into(),
                    kind: "cmd".into(),
                    color: Some("accent".into()),
                    tooltip: Some("Rust package manager".into()),
                }],
                state: ShellState::Ok,
                exit_code: Some(0),
                started_ms: Some(0),
                completed_ms: Some(400),
                effects: vec![],
                watches: vec![ShellVizWatch {
                    name: "RUSTFLAGS".into(),
                    value: "-D warnings".into(),
                    changed: false,
                }],
                output: Some("ok".into()),
            },
            ShellVizRow {
                id: "r1".into(),
                index: 1,
                raw: "cargo test -p weft-tsp".into(),
                pseudo: "Run protocol test suite".into(),
                segments: vec![],
                state: ShellState::Ok,
                exit_code: Some(0),
                started_ms: Some(400),
                completed_ms: Some(1_200),
                effects: vec![ShellVizEffect {
                    kind: "proc".into(),
                    target: "cargo-test".into(),
                    detail: Some("42 passed".into()),
                }],
                watches: vec![ShellVizWatch {
                    name: "EXIT".into(),
                    value: "0".into(),
                    changed: true,
                }],
                output: None,
            },
            ShellVizRow {
                id: "r2".into(),
                index: 2,
                raw: "deploy --dry-run".into(),
                pseudo: "Dry-run deployment".into(),
                segments: vec![],
                state: ShellState::Skipped,
                exit_code: None,
                started_ms: None,
                completed_ms: None,
                effects: vec![],
                watches: vec![],
                output: None,
            },
        ],
        total_duration_ms: 1_200,
    }
}

#[test]
fn presentation_json_round_trip_and_timeline_queries() {
    let pres = sample_presentation();
    let encoded = pres.to_json();
    let decoded = ShellVizPresentation::from_json(&encoded).unwrap();
    assert_eq!(decoded, pres);

    assert_eq!(decoded.rows[0].duration_ms(), Some(400));
    assert_eq!(decoded.rows[1].duration_ms(), Some(800));
    assert_eq!(decoded.rows[2].duration_ms(), None);

    assert_eq!(
        ShellVizPresentation::row_state_at(&decoded.rows[1], 100),
        ShellState::Pending
    );
    assert_eq!(
        ShellVizPresentation::row_state_at(&decoded.rows[1], 600),
        ShellState::Running
    );
    assert_eq!(
        ShellVizPresentation::row_state_at(&decoded.rows[1], 1_200),
        ShellState::Ok
    );
    assert_eq!(
        ShellVizPresentation::row_state_at(&decoded.rows[2], 600),
        ShellState::Skipped
    );

    assert_eq!(decoded.active_row_at(200), Some(0));
    assert_eq!(decoded.active_row_at(500), Some(1));

    // Rejects invalid state strings
    let bad = json!({"rows": [{"state": "bogus"}]});
    assert!(ShellVizPresentation::from_json(&bad).is_err());
}

#[test]
fn playback_controls_and_speed_clamping() {
    let pres = sample_presentation();
    let mut pb = PlaybackState::new(pres.total_duration_ms);
    assert!(!pb.playing);
    assert_eq!(pb.position_ms, 0);

    // Speed clamping (normal, too low, too high, NaN, Inf)
    pb.set_speed(2.0);
    assert!((pb.speed - 2.0).abs() < f32::EPSILON);
    pb.set_speed(0.01);
    assert!((pb.speed - MIN_PLAYBACK_SPEED).abs() < f32::EPSILON);
    pb.set_speed(50.0);
    assert!((pb.speed - MAX_PLAYBACK_SPEED).abs() < f32::EPSILON);
    pb.set_speed(f32::NAN);
    assert!((pb.speed - 1.0).abs() < f32::EPSILON);
    pb.set_speed(f32::INFINITY);
    assert!((pb.speed - 1.0).abs() < f32::EPSILON);

    // Play & advance
    pb.set_speed(2.0);
    pb.play();
    pb.advance(300); // 300 * 2.0 = 600 ms
    assert_eq!(pb.position_ms, 600);
    assert!(pb.playing);

    // Advance past end clamps to duration and pauses
    pb.advance(500);
    assert_eq!(pb.position_ms, 1_200);
    assert!(!pb.playing);

    // Step forward/backward across rows
    pb.reset();
    pb.step(&pres.rows, 1);
    assert_eq!(pb.selected_row, Some(0));
    assert_eq!(pb.position_ms, 400);
    pb.step(&pres.rows, 1);
    assert_eq!(pb.selected_row, Some(1));
    assert_eq!(pb.position_ms, 1_200);
    pb.step(&pres.rows, -1);
    assert_eq!(pb.selected_row, Some(0));

    // Seek & live mode
    pb.seek(9_999);
    assert_eq!(pb.position_ms, 1_200);
    pb.seek(250);
    assert_eq!(pb.position_ms, 250);
    pb.set_live(true);
    assert!(pb.live);
    assert_eq!(pb.position_ms, 1_200);

    // Pause and select_row bounds check
    pb.pause();
    assert!(!pb.live);
    assert!(!pb.playing);
    pb.select_row(Some(99), pres.rows.len());
    assert_eq!(pb.selected_row, None);
    pb.select_row(Some(1), pres.rows.len());
    assert_eq!(pb.selected_row, Some(1));
}

#[test]
fn completion_trail_alpha_decays_linearly_over_500_ms() {
    assert_eq!(TRAIL_DURATION_MS, 500);
    assert_eq!(PlaybackState::trail_alpha(1_000, 999), 0.0);
    assert!((PlaybackState::trail_alpha(1_000, 1_000) - 1.0).abs() < 1e-6);
    assert!((PlaybackState::trail_alpha(1_000, 1_250) - 0.5).abs() < 1e-6);
    assert!((PlaybackState::trail_alpha(1_000, 1_499) - 0.002).abs() < 1e-3);
    assert_eq!(PlaybackState::trail_alpha(1_000, 1_500), 0.0);
    assert_eq!(PlaybackState::trail_alpha(1_000, 5_000), 0.0);
}

#[test]
fn playback_step_handles_extreme_isize_deltas() {
    let pres = sample_presentation();
    let mut pb = PlaybackState::new(pres.total_duration_ms);

    pb.step(&pres.rows, isize::MAX);
    assert_eq!(pb.selected_row, Some(pres.rows.len() - 1));

    pb.step(&pres.rows, isize::MAX);
    assert_eq!(pb.selected_row, Some(pres.rows.len() - 1));

    pb.step(&pres.rows, isize::MIN);
    assert_eq!(pb.selected_row, Some(0));

    pb.reset();
    pb.step(&pres.rows, isize::MIN);
    assert_eq!(pb.selected_row, Some(0));
}
