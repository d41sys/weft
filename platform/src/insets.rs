//! The room a phone's own parts take at the edges of the screen, in logical px: the status bar and
//! the notch above, the gesture bar or navigation bar below, the rounded corners and the cutout at
//! the sides, and the soft keyboard over the bottom.
//!
//! A phone's window runs under all of them (the window is the whole screen), so the app pads its
//! content by what is said here (`Cx::safe_area`, `Cx::keyboard`). The systems say it in their own
//! ways; this file turns each into one shape and is plain Rust, tested without a phone.

use weft_base::{Point, Size};

/// The room taken at each edge of the window, logical px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    /// Inset from the top edge, in logical px.
    pub top: f32,
    /// Inset from the left edge, in logical px.
    pub left: f32,
    /// Inset from the bottom edge, in logical px.
    pub bottom: f32,
    /// Inset from the right edge, in logical px.
    pub right: f32,
}

impl Insets {
    /// Zero insets on all four edges.
    pub const ZERO: Insets = Insets {
        top: 0.0,
        left: 0.0,
        bottom: 0.0,
        right: 0.0,
    };

    /// Creates clamped non-negative insets from the four edges, in logical px.
    pub fn new(top: f32, left: f32, bottom: f32, right: f32) -> Insets {
        Insets {
            top,
            left,
            bottom,
            right,
        }
        .clamped()
    }

    /// Every side at least 0 and a number: a system that reports a negative inset, or none, has
    /// none.
    fn clamped(self) -> Insets {
        let side = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
        Insets {
            top: side(self.top),
            left: side(self.left),
            bottom: side(self.bottom),
            right: side(self.right),
        }
    }

    /// The same room with the keyboard over the bottom: the bottom is the larger of the two,
    /// since the keyboard covers the gesture bar it sits on.
    pub fn with_keyboard(self, keyboard: f32) -> Insets {
        if !keyboard.is_finite() || keyboard <= 0.0 {
            return self;
        }
        Insets {
            bottom: self.bottom.max(keyboard),
            ..self
        }
    }

    /// The part of a window of `size` that is left inside the insets, from its top left.
    pub fn inside(self, size: Size) -> weft_base::Rect {
        weft_base::Rect::new(
            self.left,
            self.top,
            (size.w - self.left - self.right).max(0.0),
            (size.h - self.top - self.bottom).max(0.0),
        )
    }
}

/// What Android's `WindowInsets` say, in physical px.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AndroidInsets {
    /// `getSystemWindowInset*`: the bars, the cutout and, while it is shown, the keyboard (at the
    /// bottom).
    pub system: [i32; 4],
    /// `getStableInset*`: the bars alone, whether or not the keyboard is shown.
    pub stable: [i32; 4],
    /// `DisplayCutout.getSafeInset*`, when the screen has one.
    pub cutout: [i32; 4],
}

/// The insets of the bars and cutout, and the height of the keyboard, from Android's. Each is
/// `[left, top, right, bottom]`; `scale` is the display's density. The keyboard is what the
/// system's bottom inset has more than the stable one.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn android(insets: AndroidInsets, scale: f32) -> (Insets, f32) {
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let px = |v: i32| v as f32 / s;
    let [sl, st, sr, sb] = insets.stable;
    let [cl, ct, cr, cb] = insets.cutout;
    let [_, _, _, system_bottom] = insets.system;
    let safe = Insets::new(
        px(st.max(ct)),
        px(sl.max(cl)),
        px(sb.max(cb)),
        px(sr.max(cr)),
    );
    let keyboard = {
        let k = px(system_bottom) - px(sb);
        if k.is_finite() { k.max(0.0) } else { 0.0 }
    };
    (safe, keyboard)
}

/// The insets of a window that fills the screen from the place and size of the part the system
/// keeps free for content (UIKit's safe area, which the window library reports as the inner
/// rectangle) inside the whole screen: `screen` is the size of the screen, `inner_at` and `inner`
/// the free rectangle, all logical px.
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
pub fn from_inner_rect(screen: Size, inner_at: Point, inner: Size) -> Insets {
    Insets::new(
        inner_at.y,
        inner_at.x,
        screen.h - inner_at.y - inner.h,
        screen.w - inner_at.x - inner.w,
    )
}

/// The height of the keyboard over a window of `screen_height`, from the frame it ends at (UIKit's
/// `UIKeyboardFrameEndUserInfoKey`, in the window's logical px): the part of the frame that is on
/// the screen. A keyboard that is off the screen (below it) has no height.
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
pub fn keyboard_over(screen_height: f32, frame_y: f32, frame_height: f32) -> f32 {
    if !screen_height.is_finite()
        || screen_height <= 0.0
        || !frame_y.is_finite()
        || !frame_height.is_finite()
    {
        return 0.0;
    }
    let top = frame_y.clamp(0.0, screen_height);
    let bottom = (frame_y + frame_height).clamp(0.0, screen_height);
    (bottom - top).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_bars_become_insets_in_logical_px_and_a_shown_keyboard_is_the_difference() {
        // A 3x display: a 72 px status bar (24 dp), a 135 px gesture bar (45 dp).
        let bars = AndroidInsets {
            system: [0, 72, 0, 135],
            stable: [0, 72, 0, 135],
            cutout: [0, 0, 0, 0],
        };
        let (safe, keyboard) = android(bars, 3.0);
        assert_eq!(safe, Insets::new(24.0, 0.0, 45.0, 0.0));
        assert_eq!(keyboard, 0.0);

        // The keyboard comes up: the system's bottom inset becomes its height, the stable one
        // stays the bar's.
        let shown = AndroidInsets {
            system: [0, 72, 0, 1035],
            ..bars
        };
        let (safe, keyboard) = android(shown, 3.0);
        assert_eq!(safe.bottom, 45.0, "the bar is still the bar");
        assert_eq!(keyboard, 300.0);
    }

    #[test]
    fn a_notch_cutout_in_landscape_gives_the_side_its_room() {
        let landscape = AndroidInsets {
            system: [0, 0, 0, 0],
            stable: [0, 0, 0, 0],
            cutout: [132, 0, 0, 0],
        };
        let (safe, _) = android(landscape, 3.0);
        assert_eq!(safe, Insets::new(0.0, 44.0, 0.0, 0.0));
        // Where a bar and the cutout overlap, the larger of the two is the room.
        let both = AndroidInsets {
            stable: [0, 72, 0, 0],
            cutout: [0, 144, 0, 0],
            ..AndroidInsets::default()
        };
        assert_eq!(android(both, 3.0).0.top, 48.0);
    }

    #[test]
    fn a_window_inside_the_safe_rectangle_has_the_rest_as_insets() {
        // An iPhone in portrait: 390 x 844 points, a 47 pt notch and a 34 pt home indicator.
        let insets = from_inner_rect(
            Size::new(390.0, 844.0),
            Point::new(0.0, 47.0),
            Size::new(390.0, 763.0),
        );
        assert_eq!(insets, Insets::new(47.0, 0.0, 34.0, 0.0));
        // Landscape: the notch is at the side.
        let insets = from_inner_rect(
            Size::new(844.0, 390.0),
            Point::new(47.0, 0.0),
            Size::new(750.0, 356.0),
        );
        assert_eq!(insets, Insets::new(0.0, 47.0, 34.0, 47.0));
        // A reading that is off by rounding the other way is no negative room.
        let insets = from_inner_rect(
            Size::new(100.0, 100.0),
            Point::new(0.0, 0.0),
            Size::new(100.5, 100.5),
        );
        assert_eq!(insets, Insets::ZERO);
    }

    #[test]
    fn the_keyboard_is_the_part_of_its_frame_on_the_screen() {
        assert_eq!(keyboard_over(844.0, 544.0, 300.0), 300.0);
        // Animating in: the frame starts below the screen.
        assert_eq!(keyboard_over(844.0, 844.0, 300.0), 0.0);
        assert_eq!(keyboard_over(844.0, 700.0, 300.0), 144.0);
        // Hidden: the frame is below the screen altogether.
        assert_eq!(keyboard_over(844.0, 900.0, 300.0), 0.0);
    }

    #[test]
    fn the_keyboard_covers_the_bar_it_sits_on() {
        let safe = Insets::new(47.0, 0.0, 34.0, 0.0);
        assert_eq!(safe.with_keyboard(0.0), safe);
        assert_eq!(safe.with_keyboard(300.0).bottom, 300.0);
        assert_eq!(safe.with_keyboard(10.0).bottom, 34.0);
        let free = safe.inside(Size::new(390.0, 844.0));
        assert_eq!((free.x, free.y, free.w, free.h), (0.0, 47.0, 390.0, 763.0));
    }

    #[test]
    fn nonsense_from_a_system_is_no_room() {
        assert_eq!(
            Insets::new(-3.0, f32::NAN, f32::INFINITY, 4.0),
            Insets::new(0.0, 0.0, 0.0, 4.0)
        );
    }

    #[test]
    fn keyboard_over_returns_zero_for_invalid_or_non_positive_inputs() {
        assert_eq!(keyboard_over(-10.0, 0.0, 300.0), 0.0);
        assert_eq!(keyboard_over(0.0, 0.0, 300.0), 0.0);
        assert_eq!(keyboard_over(f32::NAN, 0.0, 300.0), 0.0);
        assert_eq!(keyboard_over(f32::INFINITY, 0.0, 300.0), 0.0);
        assert_eq!(keyboard_over(844.0, f32::NAN, 300.0), 0.0);
        assert_eq!(keyboard_over(844.0, f32::INFINITY, 300.0), 0.0);
        assert_eq!(keyboard_over(844.0, 544.0, f32::NAN), 0.0);
        assert_eq!(keyboard_over(844.0, 544.0, f32::INFINITY), 0.0);
    }

    #[test]
    fn android_invalid_scale_defaults_to_one_and_with_keyboard_ignores_non_finite() {
        let bars = AndroidInsets {
            system: [0, 72, 0, 1035],
            stable: [0, 72, 0, 135],
            cutout: [0, 0, 0, 0],
        };
        for bad_scale in [0.0, -2.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let (safe, keyboard) = android(bars, bad_scale);
            assert_eq!(safe, Insets::new(72.0, 0.0, 135.0, 0.0));
            assert_eq!(keyboard, 900.0);
        }

        let safe = Insets::new(47.0, 0.0, 34.0, 0.0);
        assert_eq!(safe.with_keyboard(f32::INFINITY), safe);
        assert_eq!(safe.with_keyboard(f32::NEG_INFINITY), safe);
        assert_eq!(safe.with_keyboard(f32::NAN), safe);
        assert_eq!(safe.with_keyboard(-50.0), safe);
    }
}
