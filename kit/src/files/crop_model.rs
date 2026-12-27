//! The arithmetic of a crop frame: [`CropperModel`] and what a person does to it.

use super::crop::Crop;

/// The most a picture is enlarged.
pub(super) const ZOOM_MAX: f32 = 8.0;
/// The room kept round the picture, where the handles of a full frame sit.
const PAD: f32 = 14.0;
/// The side of a picture the cropper takes: larger sides are held to this.
const SIDE_MAX: u32 = 1 << 20;
/// The smallest side of a frame on the screen, so its handles stay apart.
const FRAME_MIN: f32 = 32.0;

/// Where a frame is taken hold of: its middle, an edge or a corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropHandle {
    /// The frame as a whole.
    Move,
    /// The picture under the frame, which stays where it is on the screen (enlarged only: a
    /// picture that shows whole does not move).
    Picture,
    /// The top edge.
    North,
    /// The bottom edge.
    South,
    /// The right edge.
    East,
    /// The left edge.
    West,
    /// The top right corner.
    NorthEast,
    /// The top left corner.
    NorthWest,
    /// The bottom right corner.
    SouthEast,
    /// The bottom left corner.
    SouthWest,
}

impl CropHandle {
    pub(super) const SIZING: [CropHandle; 8] = [
        CropHandle::North,
        CropHandle::South,
        CropHandle::East,
        CropHandle::West,
        CropHandle::NorthWest,
        CropHandle::NorthEast,
        CropHandle::SouthWest,
        CropHandle::SouthEast,
    ];

    /// Which way it sizes along each axis: -1 the start edge, 1 the end edge, 0 neither.
    pub(super) fn signs(self) -> (i8, i8) {
        match self {
            CropHandle::Move | CropHandle::Picture => (0, 0),
            CropHandle::North => (0, -1),
            CropHandle::South => (0, 1),
            CropHandle::East => (1, 0),
            CropHandle::West => (-1, 0),
            CropHandle::NorthEast => (1, -1),
            CropHandle::NorthWest => (-1, -1),
            CropHandle::SouthEast => (1, 1),
            CropHandle::SouthWest => (-1, 1),
        }
    }

    pub(super) fn id(self) -> &'static str {
        match self {
            CropHandle::Move => "frame",
            CropHandle::Picture => "stage",
            CropHandle::North => "n",
            CropHandle::South => "s",
            CropHandle::East => "e",
            CropHandle::West => "w",
            CropHandle::NorthEast => "ne",
            CropHandle::NorthWest => "nw",
            CropHandle::SouthEast => "se",
            CropHandle::SouthWest => "sw",
        }
    }
}

/// What a person did to a [`CropperModel`]. Distances are in logical px on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CropEvent {
    /// A handle was taken hold of.
    Grab(CropHandle),
    /// The pointer is this far from where it took hold.
    Drag(f32, f32),
    /// The pointer let go.
    Drop,
    /// The drag is given up: the frame goes back.
    Cancel,
    /// A key moved the frame.
    Nudge(f32, f32),
    /// A key sized the frame by its bottom right corner.
    Grow(f32, f32),
    /// The picture is enlarged this many times (1 shows all of it).
    Zoom(f32),
    /// A quarter turn clockwise.
    Turn,
    /// The frame takes this width over height, or any with `None`.
    Aspect(Option<f32>),
    /// Everything as it was at the start, keeping the aspect.
    Reset,
}

/// A rectangle in the pixels of the turned picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Frame {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

impl Frame {
    fn centre(self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// Its place held inside a picture of `side`, its size held to it.
    fn held(mut self, side: (f32, f32)) -> Frame {
        self.w = self.w.clamp(1.0, side.0);
        self.h = self.h.clamp(1.0, side.1);
        self.x = self.x.min(side.0 - self.w).max(0.0);
        self.y = self.y.min(side.1 - self.h).max(0.0);
        self
    }
}

/// `from` sized by `handle` moved `(dx, dy)` picture px, in a picture of `side`, no side under
/// `min`, keeping `aspect` (width over height) when there is one.
fn resized(
    from: Frame,
    handle: CropHandle,
    (dx, dy): (f32, f32),
    aspect: Option<f32>,
    side: (f32, f32),
    min: f32,
) -> Frame {
    if matches!(handle, CropHandle::Move | CropHandle::Picture) {
        return Frame {
            x: from.x + dx,
            y: from.y + dy,
            ..from
        }
        .held(side);
    }
    let (sx, sy) = handle.signs();
    let min = min.min(from.w.min(from.h));
    // The ends are held one after the other and not with `clamp`, which panics when rounding
    // puts the least a hair past the most: a frame as small as it goes, at the picture's edge.
    let (mut left, mut right) = (from.x, from.x + from.w);
    let (mut top, mut bottom) = (from.y, from.y + from.h);
    if sx < 0 {
        left = (left + dx).min(right - min).max(0.0);
    } else if sx > 0 {
        right = (right + dx).max(left + min).min(side.0);
    }
    if sy < 0 {
        top = (top + dy).min(bottom - min).max(0.0);
    } else if sy > 0 {
        bottom = (bottom + dy).max(top + min).min(side.1);
    }
    let free = Frame {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    };
    let Some(a) = aspect else {
        return free;
    };
    let (cx, cy) = from.centre();
    // What room there is from the edge that stays, or about the middle that stays.
    let room_w = match sx {
        1 => side.0 - from.x,
        -1 => from.x + from.w,
        _ => 2.0 * cx.min(side.0 - cx),
    };
    let room_h = match sy {
        1 => side.1 - from.y,
        -1 => from.y + from.h,
        _ => 2.0 * cy.min(side.1 - cy),
    };
    let asked = match (sx, sy) {
        (0, _) => free.h * a,
        (_, 0) => free.w,
        _ => free.w.max(free.h * a),
    };
    let w = asked.max(min.max(min * a)).min(room_w.min(room_h * a));
    let h = w / a;
    Frame {
        x: match sx {
            1 => from.x,
            -1 => from.x + from.w - w,
            _ => cx - w / 2.0,
        },
        y: match sy {
            1 => from.y,
            -1 => from.y + from.h - h,
            _ => cy - h / 2.0,
        },
        w,
        h,
    }
    .held(side)
}

/// The largest frame of `aspect` in the middle of a picture of `side`, taken `share` of the way.
fn centred(aspect: Option<f32>, side: (f32, f32), share: f32) -> Frame {
    let (mut w, mut h) = side;
    if let Some(a) = aspect {
        if w / h > a {
            w = h * a;
        } else {
            h = w / a;
        }
    }
    let (w, h) = (w * share, h * share);
    Frame {
        x: (side.0 - w) / 2.0,
        y: (side.1 - h) / 2.0,
        w,
        h,
    }
    .held(side)
}

pub(super) fn clean_aspect(a: Option<f32>) -> Option<f32> {
    a.filter(|a| a.is_finite() && *a > 0.0)
        .map(|a| a.clamp(0.05, 20.0))
}

/// What an [`ImageCropper`] keeps: the picture's size, the frame, the turn and the zoom.
#[derive(Clone, Debug, PartialEq)]
pub struct CropperModel {
    pub(super) source: (u32, u32),
    pub(super) stage: (f32, f32),
    /// Quarter turns clockwise, not reduced, so a turn always goes the same way round.
    pub(super) turns: i32,
    pub(super) frame: Frame,
    pub(super) aspect: Option<f32>,
    pub(super) zoom: f32,
    /// The point of the turned picture shown in the middle of the stage.
    pub(super) centre: (f32, f32),
    pub(super) drag: Option<(CropHandle, Frame)>,
}

impl CropperModel {
    /// A frame over a picture of `width` by `height` pixels (each held to `1..=1048576`).
    pub fn new(width: u32, height: u32) -> CropperModel {
        let source = (width.clamp(1, SIDE_MAX), height.clamp(1, SIDE_MAX));
        let mut m = CropperModel {
            source,
            stage: (400.0, 300.0),
            turns: 0,
            frame: Frame::default(),
            aspect: None,
            zoom: 1.0,
            centre: (0.0, 0.0),
            drag: None,
        };
        m.apply(CropEvent::Reset);
        m
    }

    /// The size in logical px of the place the picture is shown in (`400 x 300`).
    pub fn stage(mut self, width: f32, height: f32) -> CropperModel {
        let held = |v: f32, d: f32| {
            if v.is_finite() {
                v.clamp(120.0, 4096.0)
            } else {
                d
            }
        };
        self.stage = (held(width, 400.0), held(height, 300.0));
        self
    }

    /// The frame starts and stays at `aspect`, width over height.
    pub fn with_aspect(mut self, aspect: f32) -> CropperModel {
        self.apply(CropEvent::Aspect(Some(aspect)));
        self.apply(CropEvent::Reset);
        self
    }

    /// Width over height of the turned picture's frame, or `None` when it is free.
    pub fn aspect(&self) -> Option<f32> {
        self.aspect
    }

    /// How much the picture is enlarged, `1` to `8`.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Whether the pointer holds the frame or one of its handles.
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The chosen part, in whole pixels of the picture turned by [`Crop::turns`].
    pub fn crop(&self) -> Crop {
        let (tw, th) = self.turned();
        let side = |v: f32, max: u32| (v.round() as u32).clamp(1, max);
        let mut width = side(self.frame.w, tw);
        let mut height = side(self.frame.h, th);
        if self.aspect == Some(1.0) {
            width = width.min(height);
            height = width;
        }
        Crop {
            x: (self.frame.x.round() as u32).min(tw - width),
            y: (self.frame.y.round() as u32).min(th - height),
            width,
            height,
            turns: self.turns.rem_euclid(4) as u8,
        }
    }

    pub(super) fn turned(&self) -> (u32, u32) {
        if self.turns.rem_euclid(2) == 0 {
            self.source
        } else {
            (self.source.1, self.source.0)
        }
    }

    pub(super) fn side(&self) -> (f32, f32) {
        let (w, h) = self.turned();
        (w as f32, h as f32)
    }

    /// Screen px for one picture pixel.
    pub(super) fn scale(&self) -> f32 {
        let side = self.side();
        let fit = ((self.stage.0 - 2.0 * PAD) / side.0).min((self.stage.1 - 2.0 * PAD) / side.1);
        fit * self.zoom
    }

    /// Where a point of the turned picture is on the stage.
    pub(super) fn on_stage(&self, x: f32, y: f32) -> (f32, f32) {
        let s = self.scale();
        (
            self.stage.0 / 2.0 + (x - self.centre.0) * s,
            self.stage.1 / 2.0 + (y - self.centre.1) * s,
        )
    }

    /// Puts the frame over another part of the picture, the picture moving under it.
    fn pan_to(&mut self, to: Frame) {
        self.centre.0 += to.x - self.frame.x;
        self.centre.1 += to.y - self.frame.y;
        self.frame = to;
    }

    /// Moves what is shown so that the whole frame is on the stage.
    fn keep_in_view(&mut self) {
        let side = self.side();
        if self.zoom <= 1.0 {
            self.centre = (side.0 / 2.0, side.1 / 2.0);
            return;
        }
        let s = self.scale();
        let hold = |centre: f32, at: f32, len: f32, stage: f32| {
            let half = (stage / 2.0 - PAD) / s;
            let (lo, hi) = (at + len - half, at + half);
            if lo <= hi {
                centre.clamp(lo, hi)
            } else {
                at + len / 2.0
            }
        };
        self.centre.0 = hold(self.centre.0, self.frame.x, self.frame.w, self.stage.0);
        self.centre.1 = hold(self.centre.1, self.frame.y, self.frame.h, self.stage.1);
    }

    /// The part of the picture on the stage, inside the room kept for the handles, with the
    /// whole of `frame`: as far as a drag takes the frame, so it never leaves the stage.
    fn shown(&self, frame: Frame) -> Frame {
        let side = self.side();
        if self.zoom <= 1.0 {
            return Frame {
                x: 0.0,
                y: 0.0,
                w: side.0,
                h: side.1,
            };
        }
        let s = self.scale();
        let span = |centre: f32, stage: f32, side: f32, at: f32, len: f32| {
            let half = (stage / 2.0 - PAD) / s;
            let lo = (centre - half).max(0.0).min(at);
            let hi = (centre + half).min(side).max(at + len);
            (lo, hi - lo)
        };
        let (x, w) = span(self.centre.0, self.stage.0, side.0, frame.x, frame.w);
        let (y, h) = span(self.centre.1, self.stage.1, side.1, frame.y, frame.h);
        Frame { x, y, w, h }
    }

    /// Changes the frame, the turn or the zoom as `ev` says.
    pub fn apply(&mut self, ev: CropEvent) {
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        match ev {
            CropEvent::Grab(handle) => self.drag = Some((handle, self.frame)),
            CropEvent::Drag(dx, dy) => {
                if let Some((handle, from)) = self.drag {
                    let s = self.scale();
                    let by = (finite(dx) / s, finite(dy) / s);
                    if handle == CropHandle::Picture {
                        if self.zoom > 1.0 {
                            let to = resized(
                                from,
                                handle,
                                (-by.0, -by.1),
                                None,
                                self.side(),
                                FRAME_MIN / s,
                            );
                            self.pan_to(to);
                        }
                        return;
                    }
                    let room = self.shown(from);
                    let inside = Frame {
                        x: from.x - room.x,
                        y: from.y - room.y,
                        ..from
                    };
                    let to = resized(
                        inside,
                        handle,
                        by,
                        self.aspect,
                        (room.w, room.h),
                        FRAME_MIN / s,
                    );
                    self.frame = Frame {
                        x: to.x + room.x,
                        y: to.y + room.y,
                        ..to
                    };
                }
            }
            CropEvent::Drop => {
                self.drag = None;
                self.keep_in_view();
            }
            CropEvent::Cancel => match self.drag.take() {
                Some((CropHandle::Picture, from)) => self.pan_to(from),
                Some((_, from)) => self.frame = from,
                None => {}
            },
            CropEvent::Nudge(dx, dy) | CropEvent::Grow(dx, dy) => {
                let handle = if matches!(ev, CropEvent::Nudge(..)) {
                    CropHandle::Move
                } else if self.aspect.is_some() && dx == 0.0 {
                    CropHandle::South
                } else {
                    CropHandle::SouthEast
                };
                let s = self.scale();
                let by = (finite(dx) / s, finite(dy) / s);
                // A kept aspect follows whichever side the key moved.
                let by = match (self.aspect, handle) {
                    (Some(a), CropHandle::SouthEast) if by.0 < 0.0 => (by.0, by.0 / a),
                    _ => by,
                };
                self.frame = resized(
                    self.frame,
                    handle,
                    by,
                    self.aspect,
                    self.side(),
                    FRAME_MIN / s,
                );
                self.keep_in_view();
            }
            CropEvent::Zoom(z) => {
                if !z.is_finite() {
                    return;
                }
                let side = self.side();
                // The frame keeps its size on the screen, so it holds less of the picture;
                // never less than one pixel.
                let most = (self.zoom * self.frame.w.min(self.frame.h)).clamp(1.0, ZOOM_MAX);
                let z = z.clamp(1.0, most);
                let by = self.zoom / z;
                let (cx, cy) = self.frame.centre();
                let (w, h) = (self.frame.w * by, self.frame.h * by);
                let fits = (side.0 / w).min(side.1 / h).min(1.0);
                let (w, h) = (w * fits, h * fits);
                self.frame = Frame {
                    x: cx - w / 2.0,
                    y: cy - h / 2.0,
                    w,
                    h,
                }
                .held(side);
                let (nx, ny) = self.frame.centre();
                self.centre = (
                    nx - (cx - self.centre.0) * by,
                    ny - (cy - self.centre.1) * by,
                );
                self.zoom = z;
                self.keep_in_view();
            }
            CropEvent::Turn => {
                let tall = self.side().1;
                let f = self.frame;
                let (cx, cy) = self.centre;
                self.turns = self.turns.wrapping_add(1);
                self.frame = Frame {
                    x: tall - f.y - f.h,
                    y: f.x,
                    w: f.h,
                    h: f.w,
                };
                self.centre = (tall - cy, cx);
                self.drag = None;
                if self.aspect.is_some() {
                    self.apply(CropEvent::Aspect(self.aspect));
                }
                self.keep_in_view();
            }
            CropEvent::Aspect(a) => {
                self.aspect = clean_aspect(a);
                self.drag = None;
                if let Some(a) = self.aspect {
                    // The same middle and about the same amount of picture.
                    let side = self.side();
                    let area = self.frame.w * self.frame.h;
                    let (cx, cy) = self.frame.centre();
                    let w = (area * a).sqrt().min(side.0).min(side.1 * a);
                    let h = w / a;
                    self.frame = Frame {
                        x: cx - w / 2.0,
                        y: cy - h / 2.0,
                        w,
                        h,
                    }
                    .held(side);
                }
                self.keep_in_view();
            }
            CropEvent::Reset => {
                self.turns = self.turns.div_euclid(4).wrapping_mul(4);
                self.zoom = 1.0;
                self.drag = None;
                self.frame = centred(self.aspect, self.side(), 0.8);
                self.keep_in_view();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: (f32, f32) = (200.0, 100.0);
    const FROM: Frame = Frame {
        x: 50.0,
        y: 25.0,
        w: 40.0,
        h: 40.0,
    };

    #[test]
    fn a_sized_frame_stays_in_the_picture_and_keeps_its_shape() {
        for handle in CropHandle::SIZING {
            for by in [(-900.0, -900.0), (900.0, 900.0), (7.0, -3.0)] {
                let f = resized(FROM, handle, by, Some(2.0), SIDE, 8.0);
                assert!((f.w / f.h - 2.0).abs() < 1e-3, "{handle:?} {by:?} {f:?}");
                assert!(f.x >= -1e-3 && f.y >= -1e-3, "{handle:?} {f:?}");
                assert!(
                    f.x + f.w <= 200.001 && f.y + f.h <= 100.001,
                    "{handle:?} {f:?}"
                );
            }
        }
    }
}
