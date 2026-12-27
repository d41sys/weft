//! End-to-end regressions for Issue #282: reduced-motion NaN/repeat/shorten safety,
//! Transition sanitization, SVG viewBox/reach finiteness, and W3C Space shortcut matching.

use weft_core::motion::Motion;
use weft_core::{
    Color, Cx, El, KeyEvent, Path, Point, Rect, Repeat, Runtime, Shortcuts, Transition, col, el,
    path,
};
use weft_gfx::{Cmd, Join, Paint};

struct RepeatState {
    dim: bool,
    motion: Motion,
}

fn repeat_view(s: &RepeatState, _: &Cx) -> El<RepeatState> {
    col().child(
        el().key("dot")
            .size(10.0, 10.0)
            .fill(Color::BLACK)
            .opacity(if s.dim { 0.2 } else { 1.0 })
            .animate(s.motion),
    )
}

/// The dot's opacity: a layer's, or the colour of the one shape drawn fainter in its place.
fn layer_opacity<S: 'static>(rt: &mut Runtime<S>) -> f32 {
    rt.frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::PushLayer(l) => Some(l.opacity),
            Cmd::Rect {
                paint: Paint::Solid(c),
                ..
            } => Some(c.a),
            _ => None,
        })
        .unwrap_or(1.0)
}

#[test]
fn toggling_reduced_motion_off_preserves_finite_non_alternating_repeat() {
    let mut rt = Runtime::new(
        RepeatState {
            dim: false,
            motion: Motion::linear(1.0).repeat(Repeat::Times(2), false),
        },
        repeat_view,
        (100.0, 50.0),
        1.0,
        false,
    );
    rt.frame();
    rt.set_reduced_motion(true);
    rt.update(|s, _| s.dim = true);
    rt.frame();
    assert!(!rt.is_animating(), "held at midpoint under reduced motion");
    assert!((layer_opacity(&mut rt) - 0.6).abs() < 0.01);

    // Turning reduced motion off must run the 2 non-alternating plays and settle.
    rt.set_reduced_motion(false);
    rt.frame();
    assert!(rt.is_animating());

    // After 1.0s play 1 finishes and jumps back to home (1.0), not alternating back up slowly.
    rt.advance(1.0);
    assert!(rt.is_animating());
    assert!(
        (layer_opacity(&mut rt) - 1.0).abs() < 0.01,
        "non-alternating play 2 restarts from home (1.0), got {}",
        layer_opacity(&mut rt)
    );

    // After another 1.0s play 2 finishes and settles cleanly at 0.2.
    rt.advance(1.0);
    assert!(!rt.is_animating(), "finite repeat must settle");
    assert!((layer_opacity(&mut rt) - 0.2).abs() < 0.01);
}

#[test]
fn non_finite_ease_under_reduced_motion_snaps_without_animating() {
    for dur in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -0.5] {
        let mut rt = Runtime::new(
            RepeatState {
                dim: false,
                motion: Motion::ease(dur),
            },
            repeat_view,
            (100.0, 50.0),
            1.0,
            false,
        );
        rt.set_reduced_motion(true);
        rt.frame();
        rt.update(|s, _| s.dim = true);
        rt.frame();
        assert!(
            !rt.is_animating(),
            "dur={dur} must snap immediately (0 Hz idle)"
        );
        assert!((layer_opacity(&mut rt) - 0.2).abs() < 0.01);
    }
}

#[test]
fn reduced_motion_enabled_near_end_of_fade_does_not_lengthen_it() {
    let mut rt = Runtime::new(
        RepeatState {
            dim: false,
            motion: Motion::linear(0.20),
        },
        repeat_view,
        (100.0, 50.0),
        1.0,
        false,
    );
    rt.frame();
    rt.update(|s, _| s.dim = true);
    rt.advance(0.0);
    rt.advance(0.16); // 0.04s remaining (< REDUCED_FADE = 0.12s)
    assert!(rt.is_animating());

    rt.set_reduced_motion(true);
    rt.advance(0.05);
    assert!(
        !rt.is_animating(),
        "remaining 0.04s fade must not be extended to 0.12s"
    );
    assert!((layer_opacity(&mut rt) - 0.2).abs() < 0.01);
}

struct EnterState {
    show: bool,
}

fn nan_transition_view(s: &EnterState, _: &Cx) -> El<EnterState> {
    col().children(s.show.then(|| {
        el().key("card")
            .size(40.0, 40.0)
            .fill(Color::BLACK)
            .enter(
                Transition::new(Motion::ease(0.2))
                    .opacity(f32::NAN)
                    .offset(f32::INFINITY, f32::NAN)
                    .scale(f32::NAN),
            )
            .exit(
                Transition::new(Motion::ease(0.2))
                    .opacity(f32::INFINITY)
                    .offset(f32::NEG_INFINITY, f32::INFINITY)
                    .scale(f32::INFINITY),
            )
    }))
}

#[test]
fn non_finite_transition_never_emits_non_finite_layer_or_transform() {
    let mut rt = Runtime::new(
        EnterState { show: false },
        nan_transition_view,
        (200.0, 200.0),
        1.0,
        false,
    );
    rt.frame();
    rt.update(|s, _| s.show = true);
    rt.advance(0.05);
    for cmd in &rt.frame().cmds {
        if let Cmd::PushLayer(layer) = cmd {
            assert!(
                layer.opacity.is_finite() && (0.0..=1.0).contains(&layer.opacity),
                "non-finite opacity: {}",
                layer.opacity
            );
            assert!(
                layer.transform.m.iter().all(|v| v.is_finite()),
                "non-finite transform: {:?}",
                layer.transform
            );
        }
    }
    rt.update(|s, _| s.show = false);
    rt.advance(0.05);
    for cmd in &rt.frame().cmds {
        if let Cmd::PushLayer(layer) = cmd {
            assert!(layer.opacity.is_finite());
            assert!(layer.transform.m.iter().all(|v| v.is_finite()));
        }
    }
}

#[test]
fn invalid_view_box_and_infinite_miter_never_emit_non_finite_path_or_bounds() {
    fn view(_: &(), _: &Cx) -> El<()> {
        col()
            .child(
                path(Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)))
                    .key("neg")
                    .view_box(Rect::new(0.0, 0.0, -10.0, 10.0))
                    .size(50.0, 50.0)
                    .path_fill(Color::BLACK),
            )
            .child(
                path(Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)))
                    .key("nan")
                    .view_box(Rect::new(0.0, 0.0, f32::NAN, 10.0))
                    .size(50.0, 50.0)
                    .path_fill(Color::BLACK),
            )
            .child(
                path(Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)))
                    .key("inf_miter")
                    .size(50.0, 50.0)
                    .path_stroke(Color::BLACK, 2.0)
                    .stroke_join(Join::Miter)
                    .stroke_miter_limit(f32::INFINITY),
            )
            .child(
                el().key("clipped")
                    .size(40.0, 40.0)
                    .fill(Color::BLACK)
                    .clip_path_in(
                        Path::circle(Point::new(5.0, 5.0), 5.0),
                        Rect::new(0.0, 0.0, -10.0, 10.0),
                    ),
            )
    }

    let mut rt = Runtime::new((), view, (200.0, 200.0), 1.0, false);
    let list = rt.frame().clone();
    let path_cmds: Vec<_> = list
        .cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Path { .. }))
        .collect();
    // Only the valid `inf_miter` path draws; `neg` and `nan` viewBox paths are skipped.
    assert_eq!(path_cmds.len(), 1);
    for cmd in &list.cmds {
        match cmd {
            Cmd::Path { transform, .. } | Cmd::PushPathClip { transform, .. } => {
                assert!(
                    transform.m.iter().all(|v| v.is_finite()),
                    "non-finite vector transform: {transform:?}"
                );
            }
            _ => {}
        }
    }
    let bounds = rt.rect_of("inf_miter").expect("path rect");
    assert!(
        bounds.x.is_finite()
            && bounds.y.is_finite()
            && bounds.w.is_finite()
            && bounds.h.is_finite()
    );
}

#[test]
fn runtime_shortcuts_trigger_mod_space_from_w3c_space_event() {
    #[derive(Default)]
    struct State {
        hits: u32,
    }
    fn view(_: &State, _: &Cx) -> El<State> {
        col().size(100.0, 100.0)
    }
    let mut rt = Runtime::new(State::default(), view, (100.0, 100.0), 1.0, false);
    rt.set_shortcuts(Shortcuts::new().bind("mod+space", "toggle", |s: &mut State, _| s.hits += 1));
    rt.frame();

    assert!(rt.key_down(&KeyEvent::new(" ").cmd()));
    assert_eq!(rt.state().hits, 1);

    // Shift+Space must not trigger a non-shifted mod+space shortcut.
    assert!(!rt.key_down(&KeyEvent::new(" ").cmd().shift()));
    assert_eq!(rt.state().hits, 1);
}
