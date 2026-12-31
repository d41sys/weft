//! [`AiMascot`]: a small character drawn from paths that shows what an assistant is doing:
//! idle, listening, thinking, speaking or in error.
//!
//! Its life is motion the renderer plays on its own clock, so the view never runs for it: idle,
//! it rests (with `ambient`, it breathes, looks about and blinks now and then); listening, its
//! halo pulses and its eyes open wide; thinking, it looks up while thought bubbles bob above
//! it; speaking, its mouth moves; in error it shakes once and frowns. A new state comes in as
//! the old one fades out, so a change is never a jump. Under reduced motion it holds a still
//! pose of its state. The app's words for the state are a polite live region, so a change of
//! state is told to a screen reader.

use std::f32::consts::TAU;

use weft::motion::{Motion, Transition};
use weft::{
    Cap, Color, Cx, El, Key, Live, Path, Point, Rect, Repeat, Role, el, path, shader, text,
};

use crate::choice::Tone;
use crate::dots::stipple_shader;
use crate::look::{gentle, quick, tone_color};

/// Visual character design for [`AiMascot`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MascotLook {
    /// Expressive organic wobbling companion with eyes and mouth (default).
    #[default]
    Blob,
    /// Luminous layered sphere with glossy specular highlight and concentric aura.
    Orb,
    /// Friendly rounded-visor bot head with glowing LED eyes and antenna dot.
    Bot,
    /// Minimalist kinetic concentric ring emblem that pulses with state and level.
    Ring,
    /// A character made of grains, thick along its outline and thin inside it, with two bright
    /// eyes. Best from 48 px. Listening, rings of grains come in to it; thinking, a light runs
    /// round its outline; speaking, a wave runs through it.
    Stipple(StippleShape),
}

/// Who a stippled mascot ([`MascotLook::Stipple`]) is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StippleShape {
    /// A cat's head.
    #[default]
    Cat,
    /// A ghost with a waving hem.
    Ghost,
    /// A bulb with two leaves.
    Sprout,
    /// A drop of water.
    Drop,
}

/// What the assistant is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MascotState {
    /// Waiting: it breathes, looks about and blinks.
    #[default]
    Idle,
    /// Hearing the person: the halo pulses and the body swells with the input level.
    Listening,
    /// Working out a reply: it looks up while thought bubbles bob above it.
    Thinking,
    /// Talking: the mouth moves, opened as far as the output level.
    Speaking,
    /// Something went wrong: the danger colour, a shake and a frown.
    Error,
}

/// The shape of a mascot in a state: everything its drawing depends on, in unit space (a box
/// of side 1). What moves is played over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MascotPose {
    /// How far the outline ripples, as a part of the radius.
    pub wobble: f32,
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

/// The shape for `state` with input or output `level` (0 to 1).
pub fn mascot_pose(state: MascotState, level: f32) -> MascotPose {
    let level = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let rest = MascotPose {
        wobble: 0.02,
        swell: 1.0,
        gaze: (0.0, 0.0),
        eyes_open: 1.0,
        mouth_open: 0.0,
        smile: 0.5,
    };
    match state {
        MascotState::Idle => rest,
        MascotState::Listening => MascotPose {
            wobble: 0.03 + 0.05 * level,
            swell: 1.0 + 0.06 * level,
            eyes_open: 1.15,
            mouth_open: 0.2,
            smile: 0.2,
            ..rest
        },
        MascotState::Thinking => MascotPose {
            wobble: 0.035,
            gaze: (0.03, -0.04),
            eyes_open: 0.8,
            smile: 0.05,
            ..rest
        },
        MascotState::Speaking => MascotPose {
            wobble: 0.025 + 0.03 * level,
            swell: 1.0 + 0.02 * level,
            mouth_open: 0.35 + 0.65 * level,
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

/// Where the body's centre is, as a part of the side.
const BODY: (f32, f32) = (0.5, 0.52);

/// How far the eyes turn after the pointer at most, and how far the whole leans, as parts of the
/// side.
const GAZE: f32 = 0.075;
const LEAN: f32 = 0.04;

/// The eyes' centres, as parts of the side.
const EYES: [(f32, f32); 2] = [(0.38, 0.45), (0.62, 0.45)];

/// The body's outline in a box of side `side`.
fn body(pose: &MascotPose, side: f32, turn: f32) -> Path {
    let (cx, cy) = (side * BODY.0, side * BODY.1);
    let r = side * 0.4 * pose.swell.min(1.2);
    let n = 64;
    let mut p = Path::new();
    for i in 0..=n {
        let a = i as f32 / n as f32 * TAU;
        let ripple = 1.0
            + pose.wobble * (3.0 * a + turn).sin()
            + pose.wobble * 0.5 * (5.0 * a - turn * 1.3).sin();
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

/// An eye's half width and half height, px.
fn eye_size(pose: &MascotPose, side: f32) -> (f32, f32) {
    (
        side * 0.0375,
        (side * 0.05 * pose.eyes_open).max(side * 0.01),
    )
}

/// The eyes: two ovals, or two crosses in error.
fn eyes(pose: &MascotPose, side: f32, error: bool) -> Path {
    let (gx, gy) = (pose.gaze.0 * side, pose.gaze.1 * side);
    let (w, h) = eye_size(pose, side);
    let mut p = Path::new();
    for (ex, ey) in EYES {
        let (x, y) = (side * ex + gx, side * ey + gy);
        if error {
            let d = w * 1.2;
            p.move_to(Point::new(x - d, y - d));
            p.line_to(Point::new(x + d, y + d));
            p.move_to(Point::new(x + d, y - d));
            p.line_to(Point::new(x - d, y + d));
        } else {
            p.move_to(Point::new(x + w, y));
            p.arc(Point::new(x, y), w, h, 0.0, TAU);
            p.close();
        }
    }
    p
}

/// The eyes of a stippled character, where its shader has them (`eye` in `stipple.wgsl`).
fn stipple_eyes(shape: StippleShape, side: f32) -> Path {
    let (ex, ey) = match shape {
        StippleShape::Cat => (0.135, 0.07),
        StippleShape::Ghost => (0.11, -0.05),
        StippleShape::Sprout => (0.11, 0.12),
        StippleShape::Drop => (0.105, 0.12),
    };
    let mut p = Path::new();
    for x in [-ex, ex] {
        let at = Point::new(side * (0.5 + x), side * (0.5 + ey));
        p.move_to(Point::new(at.x + side * 0.032, at.y));
        p.arc(at, side * 0.032, side * 0.046, 0.0, TAU);
        p.close();
    }
    p
}

/// The mouth in the box `area`: a curve, opened into an oval as `mouth_open` grows.
fn mouth(pose: &MascotPose, area: Rect) -> Path {
    let (cx, y) = (area.x + area.w * 0.5, area.y + area.h * 0.5);
    let w = area.w;
    if pose.mouth_open > 0.05 {
        let h = area.h * pose.mouth_open;
        return Path::ellipse(Rect::new(cx - w * 0.5, y - h * 0.5, w, h));
    }
    let bend = area.h * 0.5 * pose.smile;
    let mut p = Path::new();
    p.move_to(Point::new(cx - w * 0.5, y - bend * 0.5));
    p.quad_to(
        Point::new(cx, y + bend),
        Point::new(cx + w * 0.5, y - bend * 0.5),
    );
    p
}

/// A motion that plays over and over, there and back.
fn sway(seconds: f32) -> Motion {
    Motion::ease(seconds).repeat(Repeat::Forever, true)
}

/// A mascot that shows an assistant's state. It is an image named by the app's `label`; the
/// app's `status` words are a polite live region, told when they change.
///
/// What moves is played by the renderer from the moment the mascot (or its new state) is in
/// the view, the first frame too, so a mascot costs no view runs however long it moves. Idle,
/// it is still and the window can sleep, unless [`AiMascot::ambient`] lets it breathe.
pub struct AiMascot {
    key: Key,
    label: String,
    status: Option<String>,
    state: MascotState,
    level: f32,
    size: f32,
    ambient: bool,
    follows: bool,
    look: MascotLook,
    tone: Option<Tone>,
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
            ambient: false,
            follows: false,
            look: MascotLook::Blob,
            tone: None,
        }
    }

    /// Sets the visual character look ([`MascotLook::Blob`] by default).
    pub fn look(mut self, look: MascotLook) -> Self {
        self.look = look;
        self
    }

    /// Tints the mascot with a semantic tone (overridden by danger in [`MascotState::Error`]).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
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

    /// Idle, it breathes, looks about and blinks (`false` by default: idle is still, so a
    /// window that shows only a resting mascot draws nothing). The window keeps drawing while
    /// it does.
    pub fn ambient(mut self, on: bool) -> Self {
        self.ambient = on;
        self
    }

    /// Its eyes follow the pointer about the window, and it leans that way a little (`false` by
    /// default). It moves only while the pointer does.
    pub fn follows_pointer(mut self, on: bool) -> Self {
        self.follows = on;
        self
    }

    /// Builds the mascot.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let state = self.state;
        let level = if cx.reduced_motion() { 0.0 } else { self.level };
        let pose = mascot_pose(state, level);
        let side = self.size;
        let k = format!("{}:{state:?}", self.key.as_str());
        let error = state == MascotState::Error;
        // Idle with no ambient life: nothing loops.
        let still = state == MascotState::Idle && !self.ambient;
        let tint = if error {
            c.danger
        } else {
            self.tone.map_or(c.accent, |tone| tone_color(t, tone))
        };
        let face = if self
            .tone
            .is_some_and(|tone| tone != Tone::Accent && tone != Tone::Neutral)
            && !error
        {
            Color::WHITE
        } else {
            c.on_accent
        };
        let full = Rect::new(0.0, 0.0, side, side);
        // A drawing of the whole box, or of the part `area` of it laid over that part.
        let layer = |e: El<S>, area: Rect| {
            e.view_box(area)
                .size(area.w, area.h)
                .absolute()
                .left(area.x)
                .top(area.y)
        };
        // An element over the part `area` of the box that what moves is played on.
        let part = |name: &str, area: Rect| {
            el().key(format!("{k}:{name}"))
                .absolute()
                .left(area.x)
                .top(area.y)
                .size(area.w, area.h)
        };

        // What looks at the pointer, up to `reach` of the side across and a little less down.
        let turns = |name: &str, reach: f32, e: El<S>| {
            if !self.follows {
                return e;
            }
            part(name, full)
                .toward_pointer(side * reach, side * reach * 0.8)
                .animate(gentle(t))
                .child(e)
        };

        // The halo: breathes at rest, beats with the voice, pulses while it thinks.
        let (halo_secs, halo_scale) = match state {
            MascotState::Idle => (3.2, 0.92),
            MascotState::Listening => (0.7 - 0.3 * level, 0.82),
            MascotState::Thinking => (1.1, 0.88),
            MascotState::Speaking => (0.45, 0.9),
            MascotState::Error => (0.0, 1.0),
        };
        let mut halo = part("halo", full).child(layer(
            path(Path::circle(
                Point::new(side * BODY.0, side * BODY.1),
                side * (0.46 + 0.04 * level),
            ))
            .path_fill(tint.with_alpha(0.16)),
            full,
        ));
        if halo_secs > 0.0 && !still {
            halo = halo.enter(
                Transition::new(sway(halo_secs))
                    .scale(halo_scale)
                    .opacity(0.45),
            );
        }

        // The eyes, and a lid in the body's colour over each that sweeps down through it now
        // and then: a blink. Each lid runs in a window over its eye, so it shows nowhere else.
        let (ew, eh) = eye_size(&pose, side);
        let mut look = part("eyes", full).child(layer(
            {
                let e = path(eyes(&pose, side, error));
                if error {
                    e.path_stroke(face, side * 0.03).stroke_cap(Cap::Round)
                } else {
                    e.path_fill(face)
                }
            },
            full,
        ));
        if !error && !still {
            let (gx, gy) = (pose.gaze.0 * side, pose.gaze.1 * side);
            for (i, (ex, ey)) in EYES.into_iter().enumerate() {
                let win = Rect::new(
                    side * ex + gx - ew * 1.6,
                    side * ey + gy - eh * 1.4,
                    ew * 3.2,
                    eh * 2.8,
                );
                let sweep = win.h * 26.0;
                look = look.child(
                    part(&format!("lid-{i}"), win).clip().child(
                        el().key(format!("{k}:lid-{i}:lid"))
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(win.w, win.h)
                            .fill(tint)
                            .translate(0.0, win.h)
                            .enter(
                                Transition::new(Motion::linear(4.6).repeat(Repeat::Forever, false))
                                    .offset(0.0, -sweep),
                            ),
                    ),
                );
            }
        }
        // Where the eyes wander: about, slowly, at rest; side to side as it thinks.
        let wander = match state {
            MascotState::Idle => Some((5.0, side * 0.03, side * 0.01)),
            MascotState::Thinking => Some((1.6, -side * 0.05, side * 0.012)),
            MascotState::Listening => Some((2.4, side * 0.015, 0.0)),
            _ => None,
        };
        if let Some((secs, dx, dy)) = wander.filter(|_| !still) {
            look = look.enter(Transition::new(sway(secs)).offset(dx, dy));
        }

        // The mouth, in its own box so that it opens and closes about its own middle.
        let mouth_area = Rect::new(side * 0.42, side * 0.58, side * 0.16, side * 0.12);
        let mut lips = part("mouth", mouth_area).child(
            layer(
                {
                    let m = path(mouth(&pose, mouth_area));
                    if pose.mouth_open > 0.05 {
                        m.path_fill(face)
                    } else {
                        m.path_stroke(face, side * 0.03).stroke_cap(Cap::Round)
                    }
                },
                mouth_area,
            )
            .left(0.0)
            .top(0.0),
        );
        if state == MascotState::Speaking {
            lips = lips.enter(Transition::new(sway(0.2)).scale(0.35 + 0.3 * (1.0 - level)));
        }

        // The body, with the face on it: it breathes, and shakes once in error.
        let body_motion = match state {
            MascotState::Idle => Some(Transition::new(sway(3.2)).scale(0.975)),
            MascotState::Listening => Some(Transition::new(sway(0.8)).scale(0.96)),
            MascotState::Thinking => Some(Transition::new(sway(1.6)).scale(0.98)),
            MascotState::Speaking => Some(Transition::new(sway(0.5)).scale(0.975)),
            MascotState::Error => {
                Some(Transition::new(Motion::spring_bouncy(0.5, 0.7)).offset(side * 0.07, 0.0))
            }
        };
        let turn = match state {
            MascotState::Thinking => 1.4,
            MascotState::Speaking => 2.6,
            _ => 0.0,
        };
        let stippled = matches!(self.look, MascotLook::Stipple(_));
        // At rest its eyes are drawn over the grains, so that they can turn; at work the grains
        // move them.
        let own_eyes = self.follows && state == MascotState::Idle;
        let mut figure_body = match self.look {
            MascotLook::Stipple(shape) => part("body", full)
                .children(own_eyes.then(|| {
                    let eyes = path(stipple_eyes(shape, side)).path_fill(tint);
                    turns("gaze", GAZE, layer(eyes, full))
                }))
                .child(
                    shader(stipple_shader())
                        .key(format!("{k}:grains"))
                        .shader_values([
                            shape as u8 as f32,
                            state as u8 as f32,
                            if level.is_finite() {
                                level.clamp(0.0, 1.0)
                            } else {
                                0.0
                            },
                            tint.r,
                            tint.g,
                            tint.b,
                            tint.a,
                            if own_eyes { -1.0 } else { pose.eyes_open },
                            pose.gaze.0,
                            pose.gaze.1,
                        ])
                        .shader_plays(!still && !cx.reduced_motion())
                        .size(side, side),
                ),
            MascotLook::Blob => part("body", full)
                .child(layer(path(body(&pose, side, turn)).path_fill(tint), full))
                .child(turns("gaze", GAZE, look))
                .child(turns("speech", GAZE * 0.6, lips)),
            MascotLook::Orb => {
                let center = Point::new(side * BODY.0, side * BODY.1);
                let r = side * 0.38 * pose.swell.min(1.15);
                let spec = Path::circle(
                    Point::new(center.x - r * 0.28, center.y - r * 0.28),
                    r * 0.28,
                );
                let inner = Path::circle(center, r * 0.62);
                part("body", full)
                    .child(layer(path(Path::circle(center, r)).path_fill(tint), full))
                    .child(layer(
                        path(inner).path_fill(face.with_alpha(0.18 + 0.14 * level)),
                        full,
                    ))
                    .child(turns(
                        "gaze",
                        GAZE * 1.4,
                        layer(path(spec).path_fill(Color::WHITE.with_alpha(0.45)), full),
                    ))
            }
            MascotLook::Bot => {
                let bw = side * 0.72;
                let bh = side * 0.56;
                let bx = (side - bw) * 0.5;
                let by = side * 0.28;
                let br = side * 0.16;
                let ant = Path::circle(Point::new(side * 0.5, side * 0.13), side * 0.055);
                let mut stem = Path::new();
                stem.move_to(Point::new(side * 0.5, side * 0.18))
                    .line_to(Point::new(side * 0.5, by));
                let visor_w = bw * 0.76;
                let visor_h = bh * 0.48;
                part("body", full)
                    .child(layer(path(stem).path_stroke(tint, side * 0.04), full))
                    .child(layer(path(ant).path_fill(tint), full))
                    .child(
                        el().absolute()
                            .left(bx)
                            .top(by)
                            .size(bw, bh)
                            .radius(br)
                            .fill(tint),
                    )
                    .child(
                        el().absolute()
                            .left(bx + (bw - visor_w) * 0.5)
                            .top(by + bh * 0.18)
                            .size(visor_w, visor_h)
                            .radius(visor_h * 0.45)
                            .fill(Color::BLACK.with_alpha(0.28)),
                    )
                    .child(turns("gaze", GAZE, look))
            }
            MascotLook::Ring => {
                let center = Point::new(side * 0.5, side * 0.5);
                let r_outer = side * 0.36 * pose.swell.min(1.15);
                let r_inner = side * (0.21 + 0.05 * level);
                let r_core = side * (0.09 + 0.04 * pose.mouth_open);
                part("body", full)
                    .child(layer(
                        path(Path::circle(center, r_outer)).path_stroke(tint, side * 0.075),
                        full,
                    ))
                    .child(layer(
                        path(Path::circle(center, r_inner))
                            .path_stroke(tint.with_alpha(0.45), side * 0.04),
                        full,
                    ))
                    .child(turns(
                        "gaze",
                        GAZE,
                        layer(path(Path::circle(center, r_core)).path_fill(tint), full),
                    ))
            }
        };
        // The grains move by themselves; all they share with the others is the shake.
        if let Some(m) = body_motion.filter(|_| !still && (!stippled || error)) {
            figure_body = figure_body.enter(m);
        }

        // The state: it comes in as the last one fades out where it was.
        let mut scene = part("scene", full)
            .enter(Transition::fade(gentle(t)).scale(0.9))
            .exit(Transition::fade(quick(t)).scale(1.06))
            .children((!stippled).then_some(halo))
            .child(turns("lean", LEAN, figure_body));
        if state == MascotState::Thinking && !stippled {
            for (i, (x, y, r, secs)) in [
                (0.8, 0.2, 0.03, 0.7),
                (0.88, 0.11, 0.042, 0.85),
                (0.95, 0.02, 0.054, 1.0),
            ]
            .into_iter()
            .enumerate()
            {
                let d = side * r * 2.0;
                scene = scene.child(
                    el().key(format!("{k}:bubble-{i}"))
                        .absolute()
                        .left(side * x - d / 2.0)
                        .top(side * y)
                        .size(d, d)
                        .radius(d / 2.0)
                        .fill(tint.with_alpha(0.7))
                        .enter(
                            Transition::new(sway(secs))
                                .offset(0.0, side * 0.03)
                                .opacity(0.35),
                        ),
                );
            }
        }

        let figure = el()
            .key(self.key)
            .role(Role::Image)
            .label(self.label)
            .size(side, side)
            .shrink(0.0)
            .child(scene.a11y_hidden(true));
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
    fn idle_does_not_follow_the_level() {
        assert_eq!(
            mascot_pose(MascotState::Idle, 1.0),
            mascot_pose(MascotState::Idle, 0.0)
        );
        assert_ne!(
            mascot_pose(MascotState::Thinking, 0.0),
            mascot_pose(MascotState::Idle, 0.0)
        );
    }

    #[test]
    fn the_level_opens_the_mouth_and_bad_levels_are_zero() {
        let quiet = mascot_pose(MascotState::Speaking, 0.0);
        let loud = mascot_pose(MascotState::Speaking, 1.0);
        assert!(loud.mouth_open > quiet.mouth_open);
        assert_eq!(mascot_pose(MascotState::Speaking, f32::NAN), quiet);
        assert_eq!(mascot_pose(MascotState::Speaking, 9.0), loud);
        assert!(mascot_pose(MascotState::Error, 0.0).smile < 0.0);
    }
}
