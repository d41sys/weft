//! [`AiMascot`]: a small character drawn from paths that shows what an assistant is doing:
//! idle, listening, thinking, speaking or in error.
//!
//! It moves on [`Cx::phase`] only while it is not idle, so an idle mascot costs no frames (0 Hz),
//! and it holds a still pose of its state under reduced motion. The app's words for the state
//! are a polite live region, so a change of state is told to a screen reader.

use std::f32::consts::TAU;

use weft::{Cap, Color, Cx, El, Key, Live, Path, Point, Rect, Role, el, path, text};

/// What the assistant is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MascotState {
    /// Waiting; the mascot does not move.
    #[default]
    Idle,
    /// Hearing the person: the body swells with the input level.
    Listening,
    /// Working out a reply: the eyes wander and the body turns slowly.
    Thinking,
    /// Talking: the mouth opens with the output level.
    Speaking,
    /// Something went wrong: the danger colour and a frown.
    Error,
}

/// Steps per second of the mascot's motion while it moves.
const RATE: f32 = 24.0;

/// The pose of a mascot at a moment: everything the drawing depends on, in unit space (a box
/// of side 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MascotPose {
    /// How far the outline ripples, as a part of the radius.
    pub wobble: f32,
    /// The ripple's turn, radians.
    pub spin: f32,
    /// The body's scale (1 at rest).
    pub swell: f32,
    /// Where the eyes look, from their place at rest.
    pub gaze: (f32, f32),
    /// How open the eyes are (1 round, 0 shut).
    pub eyes_open: f32,
    /// How open the mouth is (0 a line, 1 wide open).
    pub mouth_open: f32,
    /// The mouth's curve: above 0 a smile, below 0 a frown.
    pub smile: f32,
}

/// The pose for `state` with input or output `level` (0 to 1) at `t` seconds of motion; `t` is
/// 0 for the still pose.
pub fn mascot_pose(state: MascotState, level: f32, t: f32) -> MascotPose {
    let level = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let rest = MascotPose {
        wobble: 0.02,
        spin: 0.0,
        swell: 1.0,
        gaze: (0.0, 0.0),
        eyes_open: 1.0,
        mouth_open: 0.0,
        smile: 0.5,
    };
    match state {
        MascotState::Idle => rest,
        MascotState::Listening => MascotPose {
            wobble: 0.03 + 0.06 * level,
            spin: t * 1.5,
            swell: 1.0 + 0.06 * level,
            eyes_open: 1.15,
            mouth_open: 0.25,
            smile: 0.2,
            ..rest
        },
        MascotState::Thinking => MascotPose {
            wobble: 0.04,
            spin: t * 0.8,
            gaze: (0.035 * (t * 1.3).cos(), -0.03 + 0.015 * (t * 2.1).sin()),
            eyes_open: 0.8,
            smile: 0.0,
            ..rest
        },
        MascotState::Speaking => MascotPose {
            wobble: 0.025 + 0.03 * level,
            spin: t * 2.0,
            swell: 1.0 + 0.02 * level,
            mouth_open: 0.15 + 0.85 * level,
            smile: 0.3,
            ..rest
        },
        MascotState::Error => MascotPose {
            wobble: 0.015,
            eyes_open: 0.45,
            smile: -0.6,
            ..rest
        },
    }
}

/// The body's outline in a box of side `side`.
fn body(pose: &MascotPose, side: f32) -> Path {
    let (cx, cy) = (side * 0.5, side * 0.52);
    let r = side * 0.4 * pose.swell.min(1.2);
    let n = 64;
    let mut p = Path::new();
    for i in 0..=n {
        let a = i as f32 / n as f32 * TAU;
        let ripple = 1.0
            + pose.wobble * (3.0 * a + pose.spin).sin()
            + pose.wobble * 0.5 * (5.0 * a - pose.spin * 1.3).sin();
        let pt = Point::new(cx + r * ripple * a.cos(), cy + r * ripple * a.sin());
        if i == 0 {
            p.move_to(pt);
        } else {
            p.line_to(pt);
        }
    }
    p.close();
    p
}

/// The eyes: two ovals, or two crosses in error.
fn eyes(pose: &MascotPose, side: f32, error: bool) -> Path {
    let (gx, gy) = (pose.gaze.0 * side, pose.gaze.1 * side);
    let y = side * 0.45 + gy;
    let w = side * 0.075;
    let h = (side * 0.1 * pose.eyes_open).max(side * 0.02);
    let mut p = Path::new();
    for x in [side * 0.38 + gx, side * 0.62 + gx] {
        if error {
            let d = w * 0.6;
            p.move_to(Point::new(x - d, y - d));
            p.line_to(Point::new(x + d, y + d));
            p.move_to(Point::new(x + d, y - d));
            p.line_to(Point::new(x - d, y + d));
        } else {
            p.move_to(Point::new(x + w * 0.5, y));
            p.arc(Point::new(x, y), w * 0.5, h * 0.5, 0.0, TAU);
            p.close();
        }
    }
    p
}

/// The mouth: a curve, opened into an oval as `mouth_open` grows.
fn mouth(pose: &MascotPose, side: f32) -> Path {
    let (cx, y) = (side * 0.5, side * 0.64);
    let w = side * 0.16;
    if pose.mouth_open > 0.05 {
        let h = side * 0.12 * pose.mouth_open;
        return Path::ellipse(Rect::new(cx - w * 0.5, y - h * 0.5, w, h));
    }
    let bend = side * 0.06 * pose.smile;
    let mut p = Path::new();
    p.move_to(Point::new(cx - w * 0.5, y - bend * 0.5));
    p.quad_to(
        Point::new(cx, y + bend),
        Point::new(cx + w * 0.5, y - bend * 0.5),
    );
    p
}

/// A mascot that shows an assistant's state. It is an image named by the app's `label`; the
/// app's `status` words are a polite live region, told when they change.
pub struct AiMascot {
    key: Key,
    label: String,
    status: Option<String>,
    state: MascotState,
    level: f32,
    size: f32,
}

impl AiMascot {
    /// A mascot named `label` (the app's words, `"Assistant"`).
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> AiMascot {
        AiMascot {
            key: key.into(),
            label: label.into(),
            status: None,
            state: MascotState::Idle,
            level: 0.0,
            size: 64.0,
        }
    }

    /// What the assistant is doing.
    pub fn state(mut self, state: MascotState) -> Self {
        self.state = state;
        self
    }

    /// The input level while listening or the output level while speaking, 0 to 1.
    pub fn level(mut self, level: f32) -> Self {
        self.level = level;
        self
    }

    /// The side of the mascot's square box, px (64 by default).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(16.0);
        self
    }

    /// The app's words for the state (`"Listening"`), told to a screen reader when they change.
    pub fn status(mut self, words: impl Into<String>) -> Self {
        self.status = Some(words.into());
        self
    }

    /// Builds the mascot.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let c = &cx.theme().colors;
        let still = self.state == MascotState::Idle || cx.reduced_motion();
        let t = if still {
            0.0
        } else {
            let period = 1.0 / RATE;
            cx.phase(period) as f32 * period
        };
        let level = if cx.reduced_motion() { 0.0 } else { self.level };
        let pose = mascot_pose(self.state, level, t);
        let side = self.size;
        let view = Rect::new(0.0, 0.0, side, side);
        let error = self.state == MascotState::Error;
        let tint = if error { c.danger } else { c.accent };
        let face = c.on_accent;
        let layer = |e: El<S>| {
            e.view_box(view)
                .size(side, side)
                .absolute()
                .left(0.0)
                .top(0.0)
                .a11y_hidden(true)
        };

        let glow = Path::circle(Point::new(side * 0.5, side * 0.52), side * 0.46);
        let figure = el()
            .key(self.key)
            .role(Role::Image)
            .label(self.label)
            .size(side, side)
            .shrink(0.0)
            .child(layer(path(glow).path_fill(tint.with_alpha(0.14))))
            .child(layer(path(body(&pose, side)).path_fill(tint)))
            .child(layer({
                let e = path(eyes(&pose, side, error));
                if error {
                    e.path_stroke(face, side * 0.03).stroke_cap(Cap::Round)
                } else {
                    e.path_fill(face)
                }
            }))
            .child(layer({
                let m = path(mouth(&pose, side));
                if pose.mouth_open > 0.05 {
                    m.path_fill(face)
                } else {
                    m.path_stroke(face, side * 0.03).stroke_cap(Cap::Round)
                }
            }));
        let mut root = el().size(side, side).shrink(0.0).child(figure);
        if let Some(words) = self.status {
            // The words are for assistive tools only: a clear, one-pixel live text beside the
            // image (an image's own children are not read).
            root = root.child(
                text(words)
                    .color(Color::TRANSPARENT)
                    .font_size(1.0)
                    .live(Live::Polite)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(1.0, 1.0)
                    .clip(),
            );
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_does_not_move_with_time_or_level() {
        assert_eq!(
            mascot_pose(MascotState::Idle, 1.0, 3.0),
            mascot_pose(MascotState::Idle, 0.0, 0.0)
        );
        assert_ne!(
            mascot_pose(MascotState::Thinking, 0.0, 1.0),
            mascot_pose(MascotState::Thinking, 0.0, 0.0)
        );
    }

    #[test]
    fn the_level_opens_the_mouth_and_bad_levels_are_zero() {
        let quiet = mascot_pose(MascotState::Speaking, 0.0, 0.0);
        let loud = mascot_pose(MascotState::Speaking, 1.0, 0.0);
        assert!(loud.mouth_open > quiet.mouth_open);
        assert_eq!(mascot_pose(MascotState::Speaking, f32::NAN, 0.0), quiet);
        assert_eq!(mascot_pose(MascotState::Speaking, 9.0, 0.0), loud);
        assert!(mascot_pose(MascotState::Error, 0.0, 0.0).smile < 0.0);
    }
}
