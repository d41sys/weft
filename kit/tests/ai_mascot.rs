//! AiMascot: it moves on the renderer's clock, so the view never runs for its motion; under
//! reduced motion it settles still; and its status words are told when the state changes.

use weft::{Cx, El, Runtime, col};
use weft_kit::{AiMascot, MascotState};

struct Ui {
    state: MascotState,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let words = match s.state {
        MascotState::Idle => "Ready",
        MascotState::Listening => "Listening",
        MascotState::Thinking => "Thinking",
        MascotState::Speaking => "Speaking",
        MascotState::Error => "Something went wrong",
    };
    col().size(200.0, 200.0).child(
        AiMascot::new("mascot", "Assistant")
            .state(s.state)
            .level(0.5)
            .status(words)
            .build(cx),
    )
}

fn runtime(state: MascotState, reduced: bool) -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui { state }, view, (200.0, 200.0), 1.0, false);
    if reduced {
        rt.update(|_, a| a.set_reduced_motion(true));
    }
    rt.frame();
    rt
}

#[test]
fn it_moves_without_running_the_view() {
    let mut rt = runtime(MascotState::Idle, false);
    rt.update(|s, _| s.state = MascotState::Thinking);
    rt.frame();
    assert!(rt.is_animating(), "a thinking mascot moves");
    assert_eq!(rt.timer_delay(), None, "no timer runs the view for it");
    let runs = rt.stats().views_run;
    for _ in 0..5 {
        rt.advance(0.4);
        rt.frame();
    }
    assert!(rt.is_animating(), "it keeps moving while it thinks");
    assert_eq!(
        rt.stats().views_run,
        runs,
        "the view does not run for the motion"
    );
}

#[test]
fn reduced_motion_settles_still() {
    let mut rt = runtime(MascotState::Idle, true);
    rt.update(|s, _| s.state = MascotState::Speaking);
    rt.frame();
    rt.advance(2.0);
    rt.frame();
    assert!(!rt.is_animating());
    assert_eq!(rt.timer_delay(), None);
}

#[test]
fn a_change_of_state_is_told() {
    let mut rt = runtime(MascotState::Idle, false);
    let _ = rt.a11y_tree_update();
    let before = rt.stats().a11y_announced;
    rt.update(|s, _| s.state = MascotState::Error);
    rt.advance(1.0);
    let _ = rt.a11y_update();
    rt.advance(1.0);
    let _ = rt.a11y_update();
    assert!(rt.stats().a11y_announced > before);
}
