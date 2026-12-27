//! [`Cube3d`]: six faces of any content, turned by keys, by a drag or by the app's value.

use std::rc::Rc;

use weft::{Act, Cursor, Cx, Direction, DragPhase, El, Key, KeyEvent, Role, Size, el};

use super::follow;
use super::orbit::{Pose, panel, wrap};
use crate::look::Handler;

/// The index of the face on top.
const TOP: usize = 4;
/// The index of the face underneath.
const BOTTOM: usize = 5;

/// Which way a [`Cube3d`] is turned. Faces are counted 0 front, 1 right, 2 back, 3 left, 4 top
/// and 5 bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CubeModel {
    /// Quarter turns round the upright axis.
    yaw: f32,
    /// 1 looks at the top, -1 at the bottom.
    pitch: f32,
    from: (f32, f32),
    /// How it stood before the last turn: what says which faces are seen to move.
    was: (f32, f32),
    upright: Option<bool>,
}

impl CubeModel {
    /// Turned to `face`.
    pub fn new(face: usize) -> CubeModel {
        let mut m = CubeModel::default();
        m.turn_to(face);
        m
    }

    /// The face in front.
    pub fn face(&self) -> usize {
        if self.pitch > 0.5 {
            TOP
        } else if self.pitch < -0.5 {
            BOTTOM
        } else {
            (self.yaw.round() as i64).rem_euclid(4) as usize
        }
    }

    /// Whether a drag holds it.
    pub fn is_dragging(&self) -> bool {
        self.upright.is_some()
    }

    /// Turns to `face`, the shorter way round; a face there is not is the front.
    pub fn turn_to(&mut self, face: usize) {
        self.upright = None;
        self.was = (self.yaw, self.pitch);
        match face {
            TOP => self.pitch = 1.0,
            BOTTOM => self.pitch = -1.0,
            f => {
                let f = if f < 4 { f as f32 } else { 0.0 };
                self.pitch = 0.0;
                self.yaw = (self.yaw.round() + wrap(f - self.yaw.round(), 4.0)).rem_euclid(4.0);
            }
        }
    }

    /// Turns a quarter round the upright axis (`across`) or over it (`over`, 1 toward the top).
    pub fn quarter(&mut self, across: i32, over: i32) {
        self.upright = None;
        self.was = (self.yaw, self.pitch);
        if across != 0 {
            self.pitch = 0.0;
            self.yaw = (self.yaw.round() + across as f32).rem_euclid(4.0);
        } else {
            self.pitch = (self.pitch.round() + over as f32).clamp(-1.0, 1.0);
        }
    }

    /// Follows a drag of `dx` and `dy` faces since it began, along the way it first went.
    fn drag(&mut self, phase: DragPhase, dx: f32, dy: f32) {
        let finite = |v: f32| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        let (dx, dy) = (finite(dx), finite(dy));
        if phase == DragPhase::Start {
            self.from = (self.yaw.round(), self.pitch.round());
            self.upright = Some(false);
            return;
        }
        let Some(mut upright) = self.upright else {
            return;
        };
        if (self.yaw, self.pitch) == self.from {
            upright = dy.abs() > dx.abs();
            self.upright = Some(upright);
        }
        if upright {
            self.yaw = self.from.0;
            self.pitch = (self.from.1 + dy).clamp(-1.0, 1.0);
        } else {
            self.pitch = 0.0;
            self.yaw = self.from.0 - dx;
        }
        if phase == DragPhase::End {
            // A fifth of the way is enough to mean it.
            let past = |now: f32, was: f32| {
                let by = now - was;
                if by.abs() > 0.2 {
                    was + by.signum()
                } else {
                    was
                }
            };
            self.was = (self.yaw, self.pitch);
            self.yaw = past(self.yaw, self.from.0).rem_euclid(4.0);
            self.pitch = past(self.pitch, self.from.1).clamp(-1.0, 1.0);
            self.upright = None;
        }
    }
}

/// The turn of one face: round the upright axis, or over the level one, in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Turned {
    Across(f32),
    Over(f32),
}

fn turned(face: usize, yaw: f32, pitch: f32) -> Turned {
    let quarter = std::f32::consts::FRAC_PI_2;
    let front = (yaw.round() as i64).rem_euclid(4) as usize;
    match face {
        TOP => Turned::Over((pitch - 1.0) * quarter),
        BOTTOM => Turned::Over((pitch + 1.0) * quarter),
        f if pitch != 0.0 && f == front => Turned::Over(pitch * quarter),
        _ if pitch != 0.0 => Turned::Across(2.0 * quarter),
        f => Turned::Across(wrap(f as f32 - yaw, 4.0) * quarter),
    }
}

/// The pose of a face `size` large turned so, and whether it is turned over the level axis.
fn face_pose(t: Turned, size: Size, cam: f32) -> (Pose, bool) {
    let (a, along, across) = match t {
        Turned::Across(a) => (a, size.w, size.h),
        Turned::Over(a) => (a, size.h, size.w),
    };
    let r = along * 0.5;
    let at = [r * a.sin(), 0.0, r * (1.0 - a.cos())];
    (
        panel(at, a, along, across, cam),
        matches!(t, Turned::Over(_)),
    )
}

/// A box of six faces that turns. A face holds any content; the arrow keys and a drag turn it a
/// face at a time, and Home brings the front back.
pub struct Cube3d<S> {
    key: Key,
    label: String,
    faces: [(String, El<S>); 6],
    model: CubeModel,
    get: fn(&mut S) -> &mut CubeModel,
    size: Size,
    on_change: Option<Handler<S, usize>>,
}

fn change<S>(
    s: &mut S,
    a: &mut Act,
    get: fn(&mut S) -> &mut CubeModel,
    on: &Option<Handler<S, usize>>,
    f: impl FnOnce(&mut CubeModel),
) {
    let before = get(s).face();
    f(get(s));
    let after = get(s).face();
    if before != after
        && let Some(on) = on
    {
        on(s, a, after);
    }
}

impl<S: 'static> Cube3d<S> {
    /// A cube named `label` with `faces` (front, right, back, left, top, bottom: each a name and
    /// what is on it), turned as the model `get` finds and `model` is now.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        faces: [(String, El<S>); 6],
        model: &CubeModel,
        get: fn(&mut S) -> &mut CubeModel,
    ) -> Cube3d<S> {
        Cube3d {
            key: key.into(),
            label: label.into(),
            faces,
            model: *model,
            get,
            size: Size::new(200.0, 200.0),
            on_change: None,
        }
    }

    /// The size of a face in px (200 by 200 unless set).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() && height.is_finite() {
            self.size = Size::new(width.clamp(48.0, 4000.0), height.clamp(48.0, 4000.0));
        }
        self
    }

    /// Runs when another face comes to the front, with its index.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the cube.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let (get, size, m) = (self.get, self.size, self.model);
        let k = self.key.as_str().to_owned();
        let face = m.face();
        let cam = size.w.max(size.h) * 4.0;
        let rtl = cx.direction() == Some(Direction::Rtl);
        // Room for a corner that comes forward as it turns.
        let pad = size.w.max(size.h) * 0.14;
        let name = self.faces[face].0.clone();
        let faces = self.faces.into_iter().enumerate().map(|(i, (_, content))| {
            let (mut pose, over) = face_pose(turned(i, m.yaw, m.pitch), size, cam);
            if rtl && !over {
                pose = pose.mirrored();
            }
            let mut face_el = el()
                .key(format!("{k}:face:{i}"))
                .absolute()
                .left(pad)
                .top(pad)
                .size(size.w, size.h)
                .z_index(if pose.shown {
                    1 + i32::from(i == face)
                } else {
                    0
                })
                .child(content)
                .a11y_hidden(i != face);
            // A turn over the level axis is the same shape with across and down exchanged.
            face_el = if over {
                face_el
                    .translate(pose.y, pose.x)
                    .scale_xy(pose.sy, pose.sx)
                    .rotate_x(-pose.yaw)
                    .rotate_y(0.0)
            } else {
                face_el
                    .translate(pose.x, pose.y)
                    .scale_xy(pose.sx, pose.sy)
                    .rotate_x(0.0)
                    .rotate_y(pose.yaw)
            }
            .perspective(cam);
            if i != face {
                face_el = face_el.ignore_pointer();
            }
            // A face that is out of sight before and after goes to its place at once: on the
            // way there it would cross the front.
            let seen = pose.shown || face_pose(turned(i, m.was.0, m.was.1), size, cam).0.shown;
            face_el.animate(follow(t, seen && !m.is_dragging()))
        });
        let (drag_on, key_on) = (self.on_change.clone(), self.on_change);
        el().key(self.key)
            .role(Role::Group)
            .label(self.label)
            .value_text(name)
            .size(size.w + 2.0 * pad, size.h + 2.0 * pad)
            .shrink(0.0)
            .radius(t.radii.large)
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(Cursor::Grab)
            .on_drag_with(move |s, a, ev| {
                if ev.dx.abs() + ev.dy.abs() > 4.0 {
                    a.cancel_press();
                }
                let dx = if ev.rtl { -ev.dx } else { ev.dx };
                // Down shows the top, as a box tipped by its front would.
                change(s, a, get, &drag_on, |m| {
                    m.drag(ev.phase, dx / size.w, ev.dy / size.h);
                });
            })
            .on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let ahead = if a.rtl() { -1 } else { 1 };
                let (across, over) = match ev.key.as_str() {
                    "ArrowRight" => (ahead, 0),
                    "ArrowLeft" => (-ahead, 0),
                    "ArrowUp" => (0, 1),
                    "ArrowDown" => (0, -1),
                    "Home" => {
                        change(s, a, get, &key_on, |m| m.turn_to(0));
                        return true;
                    }
                    _ => return false,
                };
                change(s, a, get, &key_on, |m| m.quarter(across, over));
                true
            })
            .children(faces)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cube_at_rest_shows_one_face() {
        let size = Size::new(200.0, 200.0);
        for front in 0..6 {
            let m = CubeModel::new(front);
            assert_eq!(m.face(), front);
            let shown: Vec<usize> = (0..6)
                .filter(|&i| face_pose(turned(i, m.yaw, m.pitch), size, 800.0).0.shown)
                .collect();
            assert_eq!(shown, [front]);
        }
    }

    #[test]
    fn half_way_round_two_faces_meet_in_the_middle() {
        let size = Size::new(200.0, 200.0);
        let shown = (0..6)
            .filter(|&i| face_pose(turned(i, 0.5, 0.0), size, 800.0).0.shown)
            .count();
        assert_eq!(shown, 2);
    }
}
