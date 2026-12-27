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
    /// When neither side has the room, the overlay keeps its size and moves over its anchor as
    /// far as it takes to stay inside the window, rather than being cut: a submenu over the
    /// menu it opens from.
    pub overlap: bool,
}

impl Default for Placement {
    fn default() -> Placement {
        Placement {
            side: Side::Bottom,
            cross: Cross::Start,
            gap: 4.0,
            margin: 8.0,
            rtl: false,
            overlap: false,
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

    /// Whether the overlay moves over its anchor, whole, when neither side has the room.
    pub fn overlap(mut self, overlap: bool) -> Placement {
        self.overlap = overlap;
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

fn non_neg_finite(v: f32) -> f32 {
    if v.is_finite() && v > 0.0 { v } else { 0.0 }
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// Places a box of `size` against `anchor` inside a window of `window`.
///
/// The box goes on `p.side` when the room there is as big as it is along that axis. Otherwise
/// it flips to the opposite side when that has the room; when neither does it takes the side
/// with more room, and there `fits` says it is cut or, with `p.overlap`, it keeps its size and
/// goes over the anchor as far as the window's margin makes it. Across the axis it lines up as `p.cross` says and
/// is then moved as little as it takes to be inside the window's margin.
pub fn place(anchor: Rect, size: Size, window: Size, p: &Placement) -> Placed {
    let win_w = f64::from(non_neg_finite(window.w));
    let win_h = f64::from(non_neg_finite(window.h));
    let size_w = f64::from(non_neg_finite(size.w));
    let size_h = f64::from(non_neg_finite(size.h));
    let margin = f64::from(non_neg_finite(p.margin));
    let gap = f64::from(non_neg_finite(p.gap));
    let ax = f64::from(finite_or_zero(anchor.x));
    let ay = f64::from(finite_or_zero(anchor.y));
    let aw = f64::from(non_neg_finite(anchor.w));
    let ah = f64::from(non_neg_finite(anchor.h));
    let a_right = ax + aw;
    let a_bottom = ay + ah;

    let mx = margin.min(win_w * 0.5);
    let my = margin.min(win_h * 0.5);
    let (x0, y0) = (mx, my);
    let (x1, y1) = (win_w - mx, win_h - my);
    let span_x = (x1 - x0).max(0.0);
    let span_y = (y1 - y0).max(0.0);
    let room_of = |side: Side| match side {
        Side::Bottom => y1 - (a_bottom + gap),
        Side::Top => (ay - gap) - y0,
        Side::Right | Side::End => x1 - (a_right + gap),
        Side::Left | Side::Start => (ax - gap) - x0,
    };
    let need = |side: Side| if side.vertical() { size_h } else { size_w };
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
    let max_main = if side.vertical() { span_y } else { span_x };
    let over = p.overlap && room_of(side) < need(side);
    // Overlapping, the side's room is the whole window: the box is moved in below.
    let main_room = if over {
        max_main
    } else {
        room_of(side).clamp(0.0, max_main)
    };
    let across_room = if side.vertical() { span_x } else { span_y };
    let (mut w, mut h) = (size_w, size_h);
    if side.vertical() {
        h = h.min(main_room);
        w = w.min(across_room);
    } else {
        w = w.min(main_room);
        h = h.min(across_room);
    }
    let fits = (w - size_w).abs() < 1e-3 && (h - size_h).abs() < 1e-3;
    // Along the page, `Start` is the right edge in a right-to-left placement.
    let cross = match p.cross {
        Cross::Start if p.rtl && side.vertical() => Cross::End,
        Cross::End if p.rtl && side.vertical() => Cross::Start,
        c => c,
    };
    let line_up = |start: f64, len: f64, own: f64| match cross {
        Cross::Start => start,
        Cross::Center => start + (len - own) * 0.5,
        Cross::End => start + len - own,
    };
    let (mut x, mut y) = match side {
        Side::Bottom => (line_up(ax, aw, w), a_bottom + gap),
        Side::Top => (line_up(ax, aw, w), ay - gap - h),
        Side::Right | Side::End => (a_right + gap, line_up(ay, ah, h)),
        Side::Left | Side::Start => (ax - gap - w, line_up(ay, ah, h)),
    };
    x = x.min(x1 - w).max(x0);
    y = y.min(y1 - h).max(y0);
    let room = if side.vertical() {
        Size::new(across_room as f32, main_room as f32)
    } else {
        Size::new(main_room as f32, across_room as f32)
    };
    Placed {
        rect: Rect::new(x as f32, y as f32, w as f32, h as f32),
        side,
        fits,
        room,
    }
}

/// A box of `size` in the middle of the window, inside its margin.
pub fn centered(size: Size, window: Size, margin: f32) -> Rect {
    let win_w = f64::from(non_neg_finite(window.w));
    let win_h = f64::from(non_neg_finite(window.h));
    let size_w = f64::from(non_neg_finite(size.w));
    let size_h = f64::from(non_neg_finite(size.h));
    let margin = f64::from(non_neg_finite(margin));
    let w = size_w.min((win_w - 2.0 * margin).max(0.0));
    let h = size_h.min((win_h - 2.0 * margin).max(0.0));
    Rect::from_origin_size(
        Point::new(((win_w - w) * 0.5) as f32, ((win_h - h) * 0.5) as f32),
        Size::new(w as f32, h as f32),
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
    fn an_overlapping_box_keeps_its_size_and_moves_over_its_anchor_when_no_side_has_room() {
        // A submenu 200 wide beside a menu item at 100..300 in a 400 window: 92 on the right,
        // 90 on the left.
        let item = Rect::new(100.0, 40.0, 200.0, 24.0);
        let side = Placement::default().side(Side::Right).gap(0.0);
        let cut = place(item, Size::new(200.0, 100.0), WINDOW, &side);
        assert!(!cut.fits);
        let over = place(item, Size::new(200.0, 100.0), WINDOW, &side.overlap(true));
        assert!(over.fits);
        assert_eq!(over.rect, Rect::new(192.0, 40.0, 200.0, 100.0));
        // With the room, it is where it would be anyway.
        let roomy = Rect::new(20.0, 40.0, 80.0, 24.0);
        let plain = place(roomy, Size::new(200.0, 100.0), WINDOW, &side);
        let overlapping = place(roomy, Size::new(200.0, 100.0), WINDOW, &side.overlap(true));
        assert_eq!(plain, overlapping);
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

    fn assert_finite_non_neg_rect(r: Rect) {
        assert!(r.x.is_finite(), "x must be finite: {r:?}");
        assert!(r.y.is_finite(), "y must be finite: {r:?}");
        assert!(
            r.w.is_finite() && r.w >= 0.0,
            "w must be finite >= 0: {r:?}"
        );
        assert!(
            r.h.is_finite() && r.h >= 0.0,
            "h must be finite >= 0: {r:?}"
        );
    }

    #[test]
    fn place_sanitizes_non_finite_and_negative_inputs() {
        let bad_vals = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -50.0,
            0.0,
            500.0,
            f32::MAX,
            -f32::MAX,
        ];
        for &v in &bad_vals {
            let cases = [
                (
                    Rect::new(v, v, v, v),
                    Size::new(120.0, 80.0),
                    WINDOW,
                    Placement::default(),
                ),
                (
                    anchor(20.0, 20.0),
                    Size::new(v, v),
                    WINDOW,
                    Placement::default(),
                ),
                (
                    anchor(20.0, 20.0),
                    Size::new(120.0, 80.0),
                    Size::new(v, v),
                    Placement::default(),
                ),
                (
                    anchor(20.0, 20.0),
                    Size::new(120.0, 80.0),
                    WINDOW,
                    Placement::default().margin(v).gap(v),
                ),
                (
                    anchor(20.0, 20.0),
                    Size::new(120.0, 80.0),
                    WINDOW,
                    Placement::default().side(Side::Right).margin(v).gap(v),
                ),
            ];
            for (a, sz, win, pl) in cases {
                let placed = place(a, sz, win, &pl);
                assert_finite_non_neg_rect(placed.rect);
                assert!(
                    placed.room.w.is_finite() && placed.room.w >= 0.0,
                    "room.w invalid: {placed:?}"
                );
                assert!(
                    placed.room.h.is_finite() && placed.room.h >= 0.0,
                    "room.h invalid: {placed:?}"
                );
            }
        }
        // Oversized margin in a valid window must stay inside the window with zero dimensions.
        let p = place(
            anchor(20.0, 20.0),
            Size::new(100.0, 50.0),
            WINDOW,
            &Placement::default().margin(500.0),
        );
        assert_eq!(p.rect, Rect::new(200.0, 150.0, 0.0, 0.0));
        assert_eq!(p.room, Size::new(0.0, 0.0));
        assert!(!p.fits);
    }

    #[test]
    fn centered_sanitizes_non_finite_and_negative_inputs() {
        let bad_vals = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -50.0,
            0.0,
            500.0,
            f32::MAX,
        ];
        for &v in &bad_vals {
            assert_finite_non_neg_rect(centered(Size::new(v, v), WINDOW, 8.0));
            assert_finite_non_neg_rect(centered(Size::new(100.0, 60.0), Size::new(v, v), 8.0));
            assert_finite_non_neg_rect(centered(Size::new(100.0, 60.0), WINDOW, v));
        }
        assert_eq!(
            centered(Size::new(-20.0, -30.0), WINDOW, 8.0),
            Rect::new(200.0, 150.0, 0.0, 0.0)
        );
        assert_eq!(
            centered(Size::new(100.0, 60.0), WINDOW, f32::NAN),
            Rect::new(150.0, 120.0, 100.0, 60.0)
        );
        assert_eq!(
            centered(Size::new(100.0, 60.0), WINDOW, f32::MAX),
            Rect::new(200.0, 150.0, 0.0, 0.0)
        );
    }
}
