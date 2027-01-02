//! [`Breakpoint`] and [`Responsive`]: the widths a layout changes at, and a value that changes
//! with them.

use weft::{Cx, El, Key, col, row, wrap_row};

/// Whether the window is narrower than 560 px, as a phone's is: what stands side by side in a
/// component has no room there. It is less than [`Breakpoint::S`], for half the screen of a
/// laptop has the room.
pub(crate) fn is_narrow(cx: &Cx) -> bool {
    is_under(cx, 560.0)
}

/// Whether the window is narrower than `px`: for a component that runs out of room before
/// [`is_narrow`] says so.
pub(crate) fn is_under(cx: &Cx, px: f32) -> bool {
    cx.size().0 < px
}

/// A row, or where it is `narrow` one whose children go on to the next line.
pub(crate) fn row_or_wrap<S>(narrow: bool) -> El<S> {
    if narrow { wrap_row() } else { row() }
}

/// A row, or where it is `narrow` a column.
pub(crate) fn row_or_col<S>(narrow: bool) -> El<S> {
    if narrow { col() } else { row() }
}

/// `strip` as it is, or where it is `narrow` in an area keyed `key` that it scrolls sideways in.
pub(crate) fn scrolled_if<S>(narrow: bool, key: impl Into<Key>, strip: El<S>) -> El<S> {
    if !narrow {
        return strip;
    }
    row()
        .key(key)
        .w_full()
        .scroll_x()
        .hide_bar_x()
        .child(strip.shrink(0.0))
}

/// `table` as wide as the room there is, and at least `least` px: with less room it scrolls
/// sideways, under a bar, in an area keyed `key`.
pub(crate) fn scrolled_below<S>(least: f32, key: impl Into<Key>, table: El<S>) -> El<S> {
    row()
        .key(key)
        .w_full()
        .scroll_x()
        .child(table.w_full().min_w(least).shrink(0.0))
}

/// A band of widths. Each one holds at its width and below; [`Breakpoint::Xl`] is the base above
/// all of them. A value set for a wider band holds for the narrower ones until one of them names
/// its own (see [`Responsive`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Breakpoint {
    /// 480 px and below: a phone held upright.
    Xs,
    /// 768 px and below: a phone on its side, a tablet held upright.
    S,
    /// 1024 px and below: a tablet on its side, a small laptop.
    M,
    /// 1440 px and below: a desktop.
    L,
    /// Above 1440 px: the base.
    #[default]
    Xl,
}

impl Breakpoint {
    /// Every band, narrowest first.
    pub const ALL: [Breakpoint; 5] = [
        Breakpoint::Xs,
        Breakpoint::S,
        Breakpoint::M,
        Breakpoint::L,
        Breakpoint::Xl,
    ];

    /// The widest width of the band in logical px; `None` for [`Breakpoint::Xl`], which has no
    /// upper end.
    pub fn max_width(self) -> Option<f32> {
        match self {
            Breakpoint::Xs => Some(480.0),
            Breakpoint::S => Some(768.0),
            Breakpoint::M => Some(1024.0),
            Breakpoint::L => Some(1440.0),
            Breakpoint::Xl => None,
        }
    }

    /// The band `width` logical px falls in.
    pub fn of(width: f32) -> Breakpoint {
        Breakpoint::ALL
            .into_iter()
            .find(|b| b.max_width().is_some_and(|max| width <= max))
            .unwrap_or(Breakpoint::Xl)
    }

    /// Whether this band is `other` or narrower.
    pub fn at_most(self, other: Breakpoint) -> bool {
        self <= other
    }
}

/// A value that may change at each [`Breakpoint`]: a base, and what a band (and the narrower
/// bands under it) has instead. `Responsive::new(3).at(Breakpoint::M, 2).at(Breakpoint::S, 1)`
/// is three above 1024 px, two up to it and one up to 768 px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Responsive<T> {
    base: T,
    /// What `Xs`, `S`, `M` and `L` name, in that order.
    bands: [Option<T>; 4],
}

impl<T: Copy> Responsive<T> {
    /// The same value at every width.
    pub fn new(base: T) -> Responsive<T> {
        Responsive {
            base,
            bands: [None; 4],
        }
    }

    /// `value` at `band` and the bands narrower than it, until one of them names its own.
    /// [`Breakpoint::Xl`] sets the base.
    pub fn at(mut self, band: Breakpoint, value: T) -> Self {
        match band {
            Breakpoint::Xl => self.base = value,
            b => self.bands[b as usize] = Some(value),
        }
        self
    }

    /// The value at `band`: its own, else that of the nearest wider band that names one, else
    /// the base.
    pub fn resolve(&self, band: Breakpoint) -> T {
        self.named(band).unwrap_or(self.base)
    }

    /// The value at a width of `width` logical px.
    pub fn at_width(&self, width: f32) -> T {
        self.resolve(Breakpoint::of(width))
    }

    /// What `band` takes from a band that names a value (its own, or the nearest wider one),
    /// leaving out the base: `None` when no band at or above it names one.
    pub fn named(&self, band: Breakpoint) -> Option<T> {
        if band == Breakpoint::Xl {
            return None;
        }
        self.bands[band as usize..].iter().find_map(|v| *v)
    }
}

impl<T: Copy> From<T> for Responsive<T> {
    fn from(base: T) -> Self {
        Responsive::new(base)
    }
}

/// The layout a view is built for: the width it
/// measures against and the [`Breakpoint`] that width falls in. The kit's one source for
/// responsive decisions: a part that changes with the width asks a `Layout`, built from the
/// window ([`Layout::of`]) or from the width of the pane it is in ([`Layout::at_width`]), and
/// resolves its [`Responsive`] values through it. The view runs again when the window is
/// resized, so what is built from it follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    width: f32,
    breakpoint: Breakpoint,
}

impl Layout {
    /// The layout of the window.
    pub fn of(cx: &Cx) -> Layout {
        Layout::at_width(cx.size().0)
    }

    /// The layout of a box `width` logical px wide.
    pub fn at_width(width: f32) -> Layout {
        Layout {
            width,
            breakpoint: Breakpoint::of(width),
        }
    }

    /// The layout of the box given `hint` px when there is one, else of the window.
    pub fn of_hint(cx: &Cx, hint: Option<f32>) -> Layout {
        hint.map_or_else(|| Layout::of(cx), Layout::at_width)
    }

    /// The width measured, logical px.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// The band the width falls in.
    pub fn breakpoint(&self) -> Breakpoint {
        self.breakpoint
    }

    /// Whether the width is in `band` or a narrower one (`layout.at_most(Breakpoint::S)`: a
    /// phone).
    pub fn at_most(&self, band: Breakpoint) -> bool {
        self.breakpoint <= band
    }

    /// The value `value` has at this layout's band.
    pub fn resolve<T: Copy>(&self, value: &Responsive<T>) -> T {
        value.resolve(self.breakpoint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_fall_in_the_band_that_holds_them_at_its_top() {
        assert_eq!(Breakpoint::of(320.0), Breakpoint::Xs);
        assert_eq!(Breakpoint::of(480.0), Breakpoint::Xs);
        assert_eq!(Breakpoint::of(481.0), Breakpoint::S);
        assert_eq!(Breakpoint::of(1024.0), Breakpoint::M);
        assert_eq!(Breakpoint::of(1440.0), Breakpoint::L);
        assert_eq!(Breakpoint::of(1441.0), Breakpoint::Xl);
    }

    #[test]
    fn a_band_value_cascades_down_until_a_narrower_band_names_its_own() {
        let cols = Responsive::new(3)
            .at(Breakpoint::M, 2)
            .at(Breakpoint::Xs, 1);
        assert_eq!(cols.resolve(Breakpoint::Xl), 3);
        assert_eq!(cols.resolve(Breakpoint::L), 3);
        assert_eq!(cols.resolve(Breakpoint::M), 2);
        assert_eq!(cols.resolve(Breakpoint::S), 2, "m covers s");
        assert_eq!(cols.resolve(Breakpoint::Xs), 1);
        assert_eq!(cols.at_width(700.0), 2);
    }
}
