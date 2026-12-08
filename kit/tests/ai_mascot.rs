//! AiMascot: no frames while idle or under reduced motion, frames while it works, and its
//! status words told when the state changes.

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
fn idle_asks_for_no_frames_and_working_does() {
    let rt = runtime(MascotState::Idle, false);
    assert_eq!(rt.timer_delay(), None);
    assert!(!rt.is_animating());

    let mut rt = runtime(MascotState::Thinking, false);
    let delay = rt.timer_delay().expect("a thinking mascot moves");
    assert!(delay <= 1.0 / 24.0 + 1e-4);
    let runs = rt.stats().views_run;
    rt.advance(0.1);
    rt.frame();
    assert!(
        rt.stats().views_run > runs,
        "the view runs again as it moves"
    );
}

#[test]
fn reduced_motion_holds_a_still_pose() {
    let rt = runtime(MascotState::Speaking, true);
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
