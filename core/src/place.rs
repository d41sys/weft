//! Where a box goes when it is placed against another: on the side it asks for, flipped to
//! the opposite side when the room is not enough there, and held inside the window.

use weft_base::{Point, Rect, Size};

/// Which side of its anchor an overlay goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// Under the anchor.
    #[default]
    Bottom,
    /// Over the anchor.
    Top,
    /// To the right of the anchor.
    Right,
    /// To the left of the anchor.
    Left,
    /// Before the anchor in the direction of the text: the left in a box laid out left to right,
    /// the right in one laid out right to left.
    Start,
    /// After the anchor in the direction of the text: the right, or the left when right to left.
    End,
}

impl Side {
    /// The side across the anchor.
    pub fn opposite(self) -> Side {
        match self {
            Side::Bottom => Side::Top,
            Side::Top => Side::Bottom,
            Side::Right => Side::Left,
            Side::Left => Side::Right,
            Side::Start => Side::End,
            Side::End => Side::Start,
        }
    }

    /// The side it is on the page: `Start` and `End` as the left or the right.
    pub fn physical(self, rtl: bool) -> Side {
        match (self, rtl) {
            (Side::Start, false) | (Side::End, true) => Side::Left,
            (Side::End, false) | (Side::Start, true) => Side::Right,
            (side, _) => side,
        }
    }

    fn vertical(self) -> bool {
        matches!(self, Side::Bottom | Side::Top)
    }

    /// Returns the lowercase side name string.
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Start => "start",
            Side::End => "end",
            Side::Bottom => "bottom",
            Side::Top => "top",
            Side::Right => "right",
            Side::Left => "left",
        }
    }
}

/// How an overlay lines up with its anchor along the anchor's edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cross {
    /// Its start edge on the anchor's (left edges for a box under or over, right edges when the
    /// placement is right to left, top edges beside).
    #[default]
    Start,
    /// Centered along the anchor's edge.
    Center,
    /// Its end edge on the anchor's.
    End,
}

/// What an overlay asks of its place: the side it prefers, how it lines up, and the room it
/// leaves around itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Preferred side of the anchor on which to place the overlay.
    pub side: Side,
    /// Alignment along the anchor's edge.
    pub cross: Cross,
    /// Space between the anchor and the overlay, in px.
    pub gap: f32,
    /// The least space between the overlay and the window's edge, in px.
    pub margin: f32,
    /// Laid out right to left: `Side::Start`/`End` and `Cross::Start`/`End` go the other way.
    pub rtl: bool,
}

impl Default for Placement {
    fn default() -> Placement {
        Placement {
            side: Side::Bottom,
            cross: Cross::Start,
            gap: 4.0,
            margin: 8.0,
            rtl: false,
        }
    }
}

impl Placement {
    /// Sets the preferred side of the anchor.
    pub fn side(mut self, side: Side) -> Placement {
        self.side = side;
        self
    }

    /// Sets the alignment along the anchor's edge.
    pub fn cross(mut self, cross: Cross) -> Placement {
        self.cross = cross;
        self
    }

    /// Sets the gap between the anchor and overlay, in logical px.
    pub fn gap(mut self, gap: f32) -> Placement {
        self.gap = gap;
        self
    }

    /// Sets the minimum margin from the window edge, in logical px.
    pub fn margin(mut self, margin: f32) -> Placement {
        self.margin = margin;
        self
    }

    /// Whether `Start` and `End` are right to left.
    pub fn rtl(mut self, rtl: bool) -> Placement {
        self.rtl = rtl;
        self
    }
}

/// Where an overlay went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Its box, in window space.
    pub rect: Rect,
    /// The side it is on: the one it asked for, or the opposite after a flip.
    pub side: Side,
    /// It is as big as it wanted to be. When not, `room` is the most it can be on this side
    /// and it is to be laid out again at that size.
    pub fits: bool,
    /// The most the overlay can take where it is: along the side's axis, the room that side of
    /// the anchor leaves; across it, the room inside the window.
    pub room: Size,
}

/// Places a box of `size` against `anchor` inside a window of `window`.
///
/// The box goes on `p.side` when the room there is as big as it is along that axis. Otherwise
/// it flips to the opposite side when that has the room; when neither does it takes the side
/// with more room, and `fits` says it is cut. Across the axis it lines up as `p.cross` says and
/// is then moved as little as it takes to be inside the window's margin.
pub fn place(anchor: Rect, size: Size, window: Size, p: &Placement) -> Placed {
    let (x0, y0) = (p.margin, p.margin);
    let (x1, y1) = (window.w - p.margin, window.h - p.margin);
    let room_of = |side: Side| match side {
        Side::Bottom => y1 - (anchor.bottom() + p.gap),
        Side::Top => (anchor.y - p.gap) - y0,
        Side::Right | Side::End => x1 - (anchor.right() + p.gap),
        Side::Left | Side::Start => (anchor.x - p.gap) - x0,
    };
    let need = |side: Side| if side.vertical() { size.h } else { size.w };
    let first = p.side.physical(p.rtl);
    let second = first.opposite();
    let side = if room_of(first) >= need(first) {
        first
    } else if room_of(second) >= need(second) || room_of(second) > room_of(first) {
        // It fits there, or neither does and there is more room there.
        second
    } else {
        first
    };
    let main_room = room_of(side).max(0.0);
    let across_room = if side.vertical() { x1 - x0 } else { y1 - y0 }.max(0.0);
    let (mut w, mut h) = (size.w, size.h);
    if side.vertical() {
        h = h.min(main_room);
        w = w.min(across_room);
    } else {
        w = w.min(main_room);
        h = h.min(across_room);
    }
    let fits = (w - size.w).abs() < 1e-3 && (h - size.h).abs() < 1e-3;
    // Along the page, `Start` is the right edge in a right-to-left placement.
    let cross = match p.cross {
        Cross::Start if p.rtl && side.vertical() => Cross::End,
        Cross::End if p.rtl && side.vertical() => Cross::Start,
        c => c,
    };
    let line_up = |start: f32, len: f32, own: f32| match cross {
        Cross::Start => start,
        Cross::Center => start + (len - own) * 0.5,
        Cross::End => start + len - own,
    };
    let (mut x, mut y) = match side {
        Side::Bottom => (line_up(anchor.x, anchor.w, w), anchor.bottom() + p.gap),
        Side::Top => (line_up(anchor.x, anchor.w, w), anchor.y - p.gap - h),
        Side::Right | Side::End => (anchor.right() + p.gap, line_up(anchor.y, anchor.h, h)),
        Side::Left | Side::Start => (anchor.x - p.gap - w, line_up(anchor.y, anchor.h, h)),
    };
    x = x.min(x1 - w).max(x0);
    y = y.min(y1 - h).max(y0);
    let room = if side.vertical() {
        Size::new(across_room, main_room)
    } else {
        Size::new(main_room, across_room)
    };
    Placed {
        rect: Rect::new(x, y, w, h),
        side,
        fits,
        room,
    }
}

/// A box of `size` in the middle of the window, inside its margin.
pub fn centered(size: Size, window: Size, margin: f32) -> Rect {
    let w = size.w.min((window.w - 2.0 * margin).max(0.0));
    let h = size.h.min((window.h - 2.0 * margin).max(0.0));
    Rect::from_origin_size(
        Point::new((window.w - w) * 0.5, (window.h - h) * 0.5),
        Size::new(w, h),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Size = Size::new(400.0, 300.0);

    fn anchor(x: f32, y: f32) -> Rect {
        Rect::new(x, y, 80.0, 24.0)
    }

    #[test]
    fn goes_under_its_anchor_when_there_is_room() {
        let p = place(
            anchor(20.0, 20.0),
            Size::new(120.0, 100.0),
            WINDOW,
            &Placement::default(),
        );
        assert_eq!(p.side, Side::Bottom);
        assert!(p.fits);
        assert_eq!(p.rect, Rect::new(20.0, 48.0, 120.0, 100.0));
    }

    #[test]
    fn flips_over_the_anchor_when_the_room_under_it_is_short() {
        let p = place(
            anchor(20.0, 240.0),
            Size::new(120.0, 100.0),
            WINDOW,
            &Placement::default(),
        );
        assert_eq!(p.side, Side::Top);
        assert!(p.fits);
        assert_eq!(p.rect, Rect::new(20.0, 136.0, 120.0, 100.0));
    }

    #[test]
    fn stays_on_the_preferred_side_when_the_other_is_no_better() {
        // 290 fits neither above (122) nor below (130): the first side stays, with the same room or more.
        let p = place(
            anchor(20.0, 134.0),
            Size::new(60.0, 290.0),
            WINDOW,
            &Placement::default(),
        );
        assert_eq!(p.side, Side::Bottom);
        assert!(!p.fits);
        assert_eq!(p.rect.h, 300.0 - 8.0 - 162.0);
        assert_eq!(p.room.h, p.rect.h);
    }

    #[test]
    fn takes_the_side_with_more_room_when_neither_fits() {
        let p = place(
            anchor(20.0, 200.0),
            Size::new(60.0, 290.0),
            WINDOW,
            &Placement::default(),
        );
        assert_eq!(p.side, Side::Top);
        assert!(!p.fits);
        assert_eq!(p.rect.y, 8.0);
        assert_eq!(p.rect.bottom(), 196.0);
    }

    #[test]
    fn is_held_inside_the_window_across_the_axis() {
        let p = place(
            anchor(340.0, 20.0),
            Size::new(120.0, 50.0),
            WINDOW,
            &Placement::default(),
        );
        assert_eq!(p.rect.right(), 392.0);
        let p = place(
            anchor(-30.0, 20.0),
            Size::new(120.0, 50.0),
            WINDOW,
            &Placement::default(),
        );
        assert_eq!(p.rect.x, 8.0);
    }

    #[test]
    fn lines_up_by_the_cross_alignment() {
        let a = anchor(100.0, 20.0);
        let size = Size::new(40.0, 20.0);
        let at = |cross| {
            place(a, size, WINDOW, &Placement::default().cross(cross))
                .rect
                .x
        };
        assert_eq!(at(Cross::Start), 100.0);
        assert_eq!(at(Cross::Center), 120.0);
        assert_eq!(at(Cross::End), 140.0);
    }

    #[test]
    fn goes_beside_and_flips_to_the_other_side() {
        let side = Placement::default().side(Side::Right).gap(6.0);
        let p = place(anchor(20.0, 20.0), Size::new(100.0, 40.0), WINDOW, &side);
        assert_eq!(p.side, Side::Right);
        assert_eq!(p.rect, Rect::new(106.0, 20.0, 100.0, 40.0));
        let p = place(anchor(300.0, 20.0), Size::new(100.0, 40.0), WINDOW, &side);
        assert_eq!(p.side, Side::Left);
        assert_eq!(p.rect, Rect::new(194.0, 20.0, 100.0, 40.0));
    }

    #[test]
    fn a_box_with_no_anchor_is_in_the_middle() {
        let r = centered(Size::new(100.0, 60.0), WINDOW, 8.0);
        assert_eq!(r, Rect::new(150.0, 120.0, 100.0, 60.0));
        let r = centered(Size::new(900.0, 900.0), WINDOW, 8.0);
        assert_eq!(r, Rect::new(8.0, 8.0, 384.0, 284.0));
    }
}
