//! The model the turning parts share, and the arithmetic that stands a flat panel in space.

use weft::{DragPhase, El};

/// How many items a flick goes on for each item the last move of the drag passed.
const FLING: f32 = 5.0;
/// The most items a flick can add.
const REACH: f32 = 3.0;

/// Where a row of turning items stands: a position counted in items, the drag that holds it and
/// the speed it is let go with. It always comes to rest on an item. Keep one in the state for
/// each [`Ring3d`](crate::Ring3d), [`CoverFlow`](crate::CoverFlow),
/// [`Helix3d`](crate::Helix3d) or [`Corridor`](crate::Corridor).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Orbit {
    pos: f32,
    from: f32,
    speed: f32,
    dragging: bool,
    hovered: bool,
}

impl Orbit {
    /// At rest on item `index`.
    pub fn new(index: usize) -> Orbit {
        Orbit {
            pos: index as f32,
            ..Orbit::default()
        }
    }

    /// Where it is, in items: a whole number at rest, between two while dragged.
    pub fn position(&self) -> f32 {
        self.pos
    }

    /// Whether a drag holds it.
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    pub(crate) fn is_hovered(&self) -> bool {
        self.hovered
    }

    pub(crate) fn hover(&mut self, on: bool) {
        self.hovered = on;
    }

    /// The item it is on, of `count`; 0 when there are none.
    pub fn index(&self, count: usize) -> usize {
        if count == 0 || !self.pos.is_finite() {
            return 0;
        }
        (self.pos.round() as i64).rem_euclid(count as i64) as usize
    }

    /// Turns to item `index` of `count`. With `loops` it takes the shorter way round.
    pub fn go_to(&mut self, index: usize, count: usize, loops: bool) {
        if count == 0 {
            return;
        }
        let index = index.min(count - 1) as f32;
        self.pos = if loops {
            let n = count as f32;
            settle(self.pos + wrap(index - self.pos, n), count, true)
        } else {
            index
        };
        self.dragging = false;
    }

    /// Goes `by` items on from the one it is on.
    pub fn step(&mut self, by: i32, count: usize, loops: bool) {
        self.pos = settle(self.pos.round() + by as f32, count, loops);
        self.dragging = false;
    }

    /// Follows a drag: `items` is how far it has gone since it began, in items, forward being
    /// positive. On letting go it goes on for what the last move asked and stops on an item.
    pub(crate) fn drag(&mut self, phase: DragPhase, items: f32, count: usize, loops: bool) {
        let items = if items.is_finite() { items } else { 0.0 };
        if phase == DragPhase::Start {
            self.from = if self.pos.is_finite() { self.pos } else { 0.0 };
            self.speed = 0.0;
            self.dragging = true;
        }
        if !self.dragging {
            return;
        }
        let mut at = self.from + items;
        if !loops {
            // Past an end it gives a little and no more.
            let last = count.saturating_sub(1) as f32;
            at = at.clamp(-0.3, last + 0.3);
        }
        if at != self.pos {
            self.speed = at - self.pos;
        }
        self.pos = at;
        if phase == DragPhase::End {
            let flick = (self.speed * FLING).clamp(-REACH, REACH);
            self.pos = settle((self.pos + flick).round(), count, loops);
            self.dragging = false;
        }
    }
}

/// The resting position nearest `pos`: inside the row, or for a loop inside one turn.
fn settle(pos: f32, count: usize, loops: bool) -> f32 {
    if count == 0 || !pos.is_finite() {
        return 0.0;
    }
    if loops {
        pos.rem_euclid(count as f32)
    } else {
        pos.clamp(0.0, (count - 1) as f32)
    }
}

/// `v` brought within half a turn of nothing, on a turn of `n`.
pub(crate) fn wrap(v: f32, n: f32) -> f32 {
    if !(n > 0.0 && v.is_finite()) {
        return 0.0;
    }
    (v + n * 0.5).rem_euclid(n) - n * 0.5
}

/// Where a flat panel is drawn: the transform of an element laid out in the middle of its stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pose {
    pub x: f32,
    pub y: f32,
    pub sx: f32,
    pub sy: f32,
    /// Degrees about the upright axis, as `El::rotate_y` takes them.
    pub yaw: f32,
    /// Its face is toward the viewer.
    pub shown: bool,
}

impl Pose {
    /// `el` stood where the pose says, seen from `cam` px away.
    pub(crate) fn on<S>(self, el: El<S>, cam: f32) -> El<S> {
        el.translate(self.x, self.y)
            .scale_xy(self.sx, self.sy)
            .rotate_y(self.yaw)
            .perspective(cam)
    }

    /// The same pose mirrored, for a row that runs right to left.
    pub(crate) fn mirrored(mut self) -> Pose {
        self.x = -self.x;
        self.yaw = -self.yaw;
        self
    }
}

/// The pose that draws a `w` by `h` panel, seen from `cam` px, with its left edge at `x1` and
/// `h1` px high and its right edge at `x2` and `h2` px high, each centred up and down. This is
/// exact: a panel turned about the upright axis looks like just such a shape. A panel whose
/// right edge is not right of its left one is edge on or turned away.
pub(crate) fn quad(x1: f32, h1: f32, x2: f32, h2: f32, w: f32, h: f32, cam: f32) -> Pose {
    let wide = x2 - x1;
    let (w, h) = (w.max(1.0), h.max(1.0));
    let tall = 2.0 * h1 * h2 / (h1 + h2).max(0.001);
    if wide.is_nan() || wide <= 0.5 {
        let (x, turn) = if h1 >= h2 { (x1, 90.0) } else { (x2, -90.0) };
        return Pose {
            x: if x.is_finite() { x } else { 0.0 },
            y: 0.0,
            sx: 0.5,
            sy: if tall.is_finite() { tall / h } else { 1.0 },
            yaw: turn,
            shown: false,
        };
    }
    let k = (h1 - h2) / (h1 + h2);
    let across = wide * (1.0 - k * k);
    let deep = 2.0 * cam * k;
    Pose {
        x: (x1 + x2) * 0.5 + wide * k * 0.5,
        y: 0.0,
        sx: across.hypot(deep) / w,
        sy: tall / h,
        yaw: deep.atan2(across).to_degrees(),
        shown: true,
    }
}

/// The pose of a `w` by `h` panel whose middle is at `at` (right, down, away from the viewer)
/// and which is turned by `yaw` radians (positive takes its right edge away), seen from `cam` px
/// in front of the middle of the stage.
pub(crate) fn panel(at: [f32; 3], yaw: f32, w: f32, h: f32, cam: f32) -> Pose {
    let cam = cam.max(1.0);
    let [x, y, z] = at;
    let (s, c) = yaw.sin_cos();
    let a = w * 0.5;
    let (z1, z2) = (z - a * s, z + a * s);
    let near = cam + z1.min(z2);
    if near.is_nan() || near <= cam * 0.15 {
        return Pose {
            x: 0.0,
            y: 0.0,
            sx: 0.001,
            sy: 1.0,
            yaw: 0.0,
            shown: false,
        };
    }
    let (s1, s2) = (cam / (cam + z1), cam / (cam + z2));
    let mut pose = quad(
        (x - a * c) * s1,
        h * s1,
        (x + a * c) * s2,
        h * s2,
        w,
        h,
        cam,
    );
    pose.y = y * cam / (cam + z).max(1.0);
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the pose draws the corner at `(u, v)` of the laid out panel.
    fn drawn(p: Pose, u: f32, v: f32, cam: f32) -> (f32, f32) {
        let (s, c) = p.yaw.to_radians().sin_cos();
        let (u, v) = (u * p.sx, v * p.sy);
        let over = 1.0 + s * u / cam;
        (c * u / over + p.x, v / over + p.y)
    }

    #[test]
    fn a_pose_draws_the_shape_it_was_asked_for() {
        let p = quad(-30.0, 90.0, 50.0, 60.0, 100.0, 120.0, 500.0);
        let (x1, top1) = drawn(p, -50.0, -60.0, 500.0);
        let (x2, top2) = drawn(p, 50.0, -60.0, 500.0);
        assert!(
            (x1 + 30.0).abs() < 0.01 && (x2 - 50.0).abs() < 0.01,
            "{x1} {x2}"
        );
        assert!((top1 + 45.0).abs() < 0.01 && (top2 + 30.0).abs() < 0.01);
    }

    #[test]
    fn a_panel_faces_the_viewer_until_it_is_turned_round() {
        let front = panel([0.0; 3], 0.0, 100.0, 80.0, 400.0);
        assert!(front.shown && front.yaw == 0.0);
        assert!((front.sx - 1.0).abs() < 1e-5 && (front.sy - 1.0).abs() < 1e-5);
        let right_side = panel([50.0, 0.0, 50.0], 90f32.to_radians(), 100.0, 80.0, 400.0);
        assert!(!right_side.shown, "a side seen from in front is not seen");
        assert!(
            (right_side.x - 50.0).abs() < 0.01,
            "it waits at its near edge"
        );
    }

    #[test]
    fn a_flick_goes_on_and_stops_on_an_item() {
        let mut o = Orbit::new(2);
        o.drag(DragPhase::Start, 0.0, 10, false);
        o.drag(DragPhase::Move, 0.2, 10, false);
        o.drag(DragPhase::Move, 0.7, 10, false);
        o.drag(DragPhase::End, 0.7, 10, false);
        assert_eq!(o.position(), 5.0, "0.7 along and a flick of 2.5 more");
        assert!(!o.is_dragging());
    }

    #[test]
    fn a_loop_takes_the_short_way_and_a_row_stops_at_its_ends() {
        let mut o = Orbit::new(0);
        o.step(-1, 8, true);
        assert_eq!(o.index(8), 7);
        o.go_to(1, 8, true);
        assert_eq!(o.index(8), 1);
        let mut row = Orbit::new(0);
        row.step(-1, 8, false);
        assert_eq!(row.index(8), 0);
        row.step(99, 8, false);
        assert_eq!(row.index(8), 7);
        row.step(1, 0, false);
        assert_eq!(row.index(0), 0);
        row.drag(DragPhase::Start, f32::NAN, 0, true);
        row.drag(DragPhase::End, f32::INFINITY, 0, true);
        assert_eq!(row.position(), 0.0);
    }
}
