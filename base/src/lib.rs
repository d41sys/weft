//! weft-base: the value types every weft crate shares.
//!
//! All geometry is in logical pixels (points) unless a name says `physical`.
//! Colours are straight-alpha sRGB; a component outside 0..=1 is a colour beyond sRGB (see
//! `Color::display_p3`).

#![forbid(unsafe_code)]

use std::ops::{Add, Mul, Sub};

pub mod dev;
mod gamut;

/// A 2D point in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Horizontal coordinate.
    pub x: f32,
    /// Vertical coordinate.
    pub y: f32,
}

impl Point {
    /// The origin `(0.0, 0.0)`.
    pub const ZERO: Point = Point { x: 0.0, y: 0.0 };
    /// Creates a point at `(x, y)`.
    pub const fn new(x: f32, y: f32) -> Self {
        Point { x, y }
    }
}

impl Add for Point {
    type Output = Point;
    fn add(self, o: Point) -> Point {
        Point::new(self.x + o.x, self.y + o.y)
    }
}

impl Sub for Point {
    type Output = Point;
    fn sub(self, o: Point) -> Point {
        Point::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for Point {
    type Output = Point;
    fn mul(self, s: f32) -> Point {
        Point::new(self.x * s, self.y * s)
    }
}

/// A 2D extent in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Size {
    /// Zero width and height.
    pub const ZERO: Size = Size { w: 0.0, h: 0.0 };
    /// Creates a size with width `w` and height `h`.
    pub const fn new(w: f32, h: f32) -> Self {
        Size { w, h }
    }
}

/// An axis-aligned rectangle in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left edge coordinate.
    pub x: f32,
    /// Top edge coordinate.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Rect {
    /// Empty rectangle at the origin.
    pub const ZERO: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };

    /// Creates a rectangle at `(x, y)` with size `(w, h)`.
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }

    /// Creates a rectangle from an `origin` point and `size`.
    pub fn from_origin_size(origin: Point, size: Size) -> Self {
        Rect::new(origin.x, origin.y, size.w, size.h)
    }

    /// Top-left corner `(x, y)`.
    pub fn origin(&self) -> Point {
        Point::new(self.x, self.y)
    }

    /// Extent `(w, h)`.
    pub fn size(&self) -> Size {
        Size::new(self.w, self.h)
    }

    /// Right edge coordinate (`x + w`).
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    /// Bottom edge coordinate (`y + h`).
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// Center point of the rectangle.
    pub fn center(&self) -> Point {
        Point::new(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    /// Returns `true` if width or height is less than or equal to zero.
    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    /// Returns `true` if `p` lies within `[x, right) × [y, bottom)`.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    /// Returns `true` if `self` and `o` have a non-empty overlap.
    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }

    /// The overlap, or an empty rect at `self`'s origin when there is none.
    pub fn intersect(&self, o: &Rect) -> Rect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        if r <= x || b <= y {
            Rect::new(self.x, self.y, 0.0, 0.0)
        } else {
            Rect::new(x, y, r - x, b - y)
        }
    }

    /// The smallest rect holding both; an empty side is ignored.
    pub fn union(&self, o: &Rect) -> Rect {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        let x = self.x.min(o.x);
        let y = self.y.min(o.y);
        Rect::new(
            x,
            y,
            self.right().max(o.right()) - x,
            self.bottom().max(o.bottom()) - y,
        )
    }

    /// Shifts the rectangle by `d`.
    pub fn translate(&self, d: Point) -> Rect {
        Rect::new(self.x + d.x, self.y + d.y, self.w, self.h)
    }

    /// Shrinks by the given edges (negative values grow it).
    pub fn inset(&self, e: Edges<f32>) -> Rect {
        Rect::new(
            self.x + e.left,
            self.y + e.top,
            (self.w - e.left - e.right).max(0.0),
            (self.h - e.top - e.bottom).max(0.0),
        )
    }

    /// Expands the rectangle on all four sides by `d`.
    pub fn outset(&self, d: f32) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }

    /// Scales position and size uniformly by `s`.
    pub fn scale(&self, s: f32) -> Rect {
        Rect::new(self.x * s, self.y * s, self.w * s, self.h * s)
    }

    /// Rounds outwards to whole pixels.
    pub fn round_out(&self) -> Rect {
        let x = self.x.floor();
        let y = self.y.floor();
        Rect::new(x, y, self.right().ceil() - x, self.bottom().ceil() - y)
    }
}

/// Four values in CSS order: top, right, bottom, left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges<T> {
    /// Top edge value.
    pub top: T,
    /// Right edge value.
    pub right: T,
    /// Bottom edge value.
    pub bottom: T,
    /// Left edge value.
    pub left: T,
}

impl<T: Copy> Edges<T> {
    /// Creates edges with `v` on all four sides.
    pub const fn all(v: T) -> Self {
        Edges {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }
    /// Creates edges in CSS order: `top`, `right`, `bottom`, `left`.
    pub const fn new(top: T, right: T, bottom: T, left: T) -> Self {
        Edges {
            top,
            right,
            bottom,
            left,
        }
    }
    /// Transforms each edge value using `f`.
    pub fn map<U>(self, f: impl Fn(T) -> U) -> Edges<U> {
        Edges {
            top: f(self.top),
            right: f(self.right),
            bottom: f(self.bottom),
            left: f(self.left),
        }
    }
}

impl Edges<f32> {
    /// Sum of left and right edges.
    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }
    /// Sum of top and bottom edges.
    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}

/// Corner radii in px: top-left, top-right, bottom-right, bottom-left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Radii {
    /// Top-left corner radius.
    pub tl: f32,
    /// Top-right corner radius.
    pub tr: f32,
    /// Bottom-right corner radius.
    pub br: f32,
    /// Bottom-left corner radius.
    pub bl: f32,
}

impl Radii {
    /// Sharp corners (all radii zero).
    pub const ZERO: Radii = Radii {
        tl: 0.0,
        tr: 0.0,
        br: 0.0,
        bl: 0.0,
    };
    /// Creates uniform corner radii of `r`.
    pub const fn all(r: f32) -> Self {
        Radii {
            tl: r,
            tr: r,
            br: r,
            bl: r,
        }
    }
    /// Returns `true` if all four corner radii are zero or negative.
    pub fn is_zero(&self) -> bool {
        self.tl <= 0.0 && self.tr <= 0.0 && self.br <= 0.0 && self.bl <= 0.0
    }
    /// Scales the radii down so adjacent ones never overlap on a `size` box (CSS rule).
    pub fn clamp_to(&self, size: Size) -> Radii {
        let mut f: f32 = 1.0;
        let pairs = [
            (self.tl + self.tr, size.w),
            (self.bl + self.br, size.w),
            (self.tl + self.bl, size.h),
            (self.tr + self.br, size.h),
        ];
        for (sum, side) in pairs {
            if sum > side && sum > 0.0 {
                f = f.min(side / sum);
            }
        }
        Radii {
            tl: self.tl * f,
            tr: self.tr * f,
            br: self.br * f,
            bl: self.bl * f,
        }
    }
    /// Radii of the box shrunk by `e` (CSS inner border radius).
    pub fn shrink(&self, e: Edges<f32>) -> Radii {
        Radii {
            tl: (self.tl - e.left.max(e.top)).max(0.0),
            tr: (self.tr - e.right.max(e.top)).max(0.0),
            br: (self.br - e.right.max(e.bottom)).max(0.0),
            bl: (self.bl - e.left.max(e.bottom)).max(0.0),
        }
    }
}

/// Straight-alpha sRGB color (extended range values represent wide-gamut colors).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    /// Red channel.
    pub r: f32,
    /// Green channel.
    pub g: f32,
    /// Blue channel.
    pub b: f32,
    /// Alpha channel (`0.0` transparent to `1.0` opaque).
    pub a: f32,
}

impl Color {
    /// Fully transparent black.
    pub const TRANSPARENT: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    /// Opaque black.
    pub const BLACK: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    /// Opaque white.
    pub const WHITE: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };

    /// Creates a color from floating-point RGBA channels.
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Color { r, g, b, a }
    }

    /// Creates a color from 8-bit sRGB RGBA channels (`0..=255`).
    pub fn rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color::new(
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        )
    }

    /// Returns a copy of this color with its alpha replaced by `a`.
    pub fn with_alpha(self, a: f32) -> Self {
        Color { a, ..self }
    }

    /// Returns a copy of this color with its alpha scaled by `f`.
    pub fn mul_alpha(self, f: f32) -> Self {
        Color {
            a: self.a * f,
            ..self
        }
    }

    /// Returns `true` if alpha is zero or negative.
    pub fn is_transparent(&self) -> bool {
        self.a <= 0.0
    }

    /// Premultiplied components, still sRGB-encoded.
    pub fn premul(&self) -> [f32; 4] {
        [self.r * self.a, self.g * self.a, self.b * self.a, self.a]
    }

    /// Linear-light components (for sRGB render targets), straight alpha.
    pub fn linear(&self) -> [f32; 4] {
        fn f(c: f32) -> f32 {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        [f(self.r), f(self.g), f(self.b), self.a]
    }

    /// Interpolates in premultiplied space, as CSS transitions do.
    pub fn lerp(self, o: Color, t: f32) -> Color {
        let a = self.a + (o.a - self.a) * t;
        if a <= 0.0 {
            return Color::TRANSPARENT;
        }
        let p = self.premul();
        let q = o.premul();
        let m = |i: usize| (p[i] + (q[i] - p[i]) * t) / a;
        Color::new(m(0), m(1), m(2), a)
    }

    /// Quantizes the clamped color to 8-bit sRGB RGBA bytes.
    pub fn to_rgba8(&self) -> [u8; 4] {
        let q = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        [q(self.r), q(self.g), q(self.b), q(self.a)]
    }
}

/// 2D affine transform `[a b c d e f]`: x' = a·x + c·y + e, y' = b·x + d·y + f.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// Matrix coefficients `[a, b, c, d, e, f]`.
    pub m: [f32; 6],
}

impl Default for Transform {
    fn default() -> Self {
        Transform::IDENTITY
    }
}

impl Transform {
    /// Identity transform.
    pub const IDENTITY: Transform = Transform {
        m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    };

    /// Translation by `(x, y)`.
    pub fn translate(x: f32, y: f32) -> Self {
        Transform {
            m: [1.0, 0.0, 0.0, 1.0, x, y],
        }
    }
    /// Non-uniform scale by `(sx, sy)`.
    pub fn scale(sx: f32, sy: f32) -> Self {
        Transform {
            m: [sx, 0.0, 0.0, sy, 0.0, 0.0],
        }
    }
    /// Clockwise rotation by `radians`.
    pub fn rotate(radians: f32) -> Self {
        let (s, c) = radians.sin_cos();
        Transform {
            m: [c, s, -s, c, 0.0, 0.0],
        }
    }
    /// Skew by angles `(ax, ay)` in radians.
    pub fn skew(ax: f32, ay: f32) -> Self {
        Transform {
            m: [1.0, ay.tan(), ax.tan(), 1.0, 0.0, 0.0],
        }
    }
    /// Returns `true` if this is the identity transform.
    pub fn is_identity(&self) -> bool {
        *self == Transform::IDENTITY
    }
    /// `self` applied first, then `o`.
    pub fn then(&self, o: &Transform) -> Transform {
        let [a, b, c, d, e, f] = self.m;
        let [a2, b2, c2, d2, e2, f2] = o.m;
        Transform {
            m: [
                a2 * a + c2 * b,
                b2 * a + d2 * b,
                a2 * c + c2 * d,
                b2 * c + d2 * d,
                a2 * e + c2 * f + e2,
                b2 * e + d2 * f + f2,
            ],
        }
    }
    /// Transforms point `p`.
    pub fn apply(&self, p: Point) -> Point {
        let [a, b, c, d, e, f] = self.m;
        Point::new(a * p.x + c * p.y + e, b * p.x + d * p.y + f)
    }
    /// Returns the inverse transform, or `None` if singular.
    pub fn invert(&self) -> Option<Transform> {
        let [a, b, c, d, e, f] = self.m;
        let det = a * d - b * c;
        if det.abs() < 1e-12 {
            return None;
        }
        let i = 1.0 / det;
        Some(Transform {
            m: [
                d * i,
                -b * i,
                -c * i,
                a * i,
                (c * f - d * e) * i,
                (b * e - a * f) * i,
            ],
        })
    }
    /// Bounding box of the transformed rect.
    pub fn map_rect(&self, r: &Rect) -> Rect {
        let pts = [
            self.apply(Point::new(r.x, r.y)),
            self.apply(Point::new(r.right(), r.y)),
            self.apply(Point::new(r.x, r.bottom())),
            self.apply(Point::new(r.right(), r.bottom())),
        ];
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }
}

/// Interface color scheme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    /// Dark appearance.
    #[default]
    Dark,
    /// Light appearance.
    Light,
}

/// Horizontal text alignment within a line box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    /// Align to the paragraph's start edge (left in LTR, right in RTL).
    #[default]
    Start,
    /// Align to the paragraph's end edge (right in LTR, left in RTL).
    End,
    /// Align to the physical left edge.
    Left,
    /// Align to the physical right edge.
    Right,
    /// Center horizontally.
    Center,
    /// Stretch spaces so lines meet both edges.
    Justify,
}

/// The direction text and layout run in: the base direction of a paragraph, and which side of
/// a box is its start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Follows the first strong letter of the text, or, for a layout, of the text in it.
    #[default]
    Auto,
    /// Left-to-right.
    Ltr,
    /// Right-to-left.
    Rtl,
}

impl Direction {
    /// Whether this is `Rtl`.
    pub fn is_rtl(self) -> bool {
        self == Direction::Rtl
    }
}

/// How text breaks into lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextWrap {
    /// Break at word boundaries, then anywhere if a word is too long.
    #[default]
    Word,
    /// Never break except at explicit newlines.
    None,
    /// Break between any two grapheme clusters.
    Anywhere,
    /// Break at word boundaries only: a word wider than the line stays whole and overflows it.
    /// With a width of 0 this is the narrowest the text goes.
    WordsOnly,
}

/// One CSS filter function. Amounts are CSS numbers (1.0 = 100 %), angles in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filter {
    /// Gaussian blur, standard deviation in px.
    Blur(f32),
    /// Brightness multiplier (`1.0` unchanged).
    Brightness(f32),
    /// Contrast multiplier (`1.0` unchanged).
    Contrast(f32),
    /// Saturation multiplier (`1.0` unchanged).
    Saturate(f32),
    /// Grayscale proportion (`0.0..=1.0`).
    Grayscale(f32),
    /// Sepia proportion (`0.0..=1.0`).
    Sepia(f32),
    /// Color inversion proportion (`0.0..=1.0`).
    Invert(f32),
    /// Opacity multiplier (`0.0..=1.0`).
    Opacity(f32),
    /// Hue rotation angle in radians.
    HueRotate(f32),
    /// Drop shadow cast by the alpha channel.
    DropShadow {
        /// Horizontal offset in px.
        x: f32,
        /// Vertical offset in px.
        y: f32,
        /// Gaussian blur radius in px.
        blur: f32,
        /// Shadow color.
        color: Color,
    },
}

/// Compositing blend mode for layers and shapes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlendMode {
    /// Standard source-over blending.
    #[default]
    Normal,
    /// Multiplies source and backdrop channels.
    Multiply,
    /// Inverse-multiply (brightens).
    Screen,
    /// Combines multiply and screen depending on backdrop lightness.
    Overlay,
    /// Keeps the darker of source and backdrop per channel.
    Darken,
    /// Keeps the lighter of source and backdrop per channel.
    Lighten,
    /// Additive blending.
    Plus,
    /// Erases backdrop where source alpha is present.
    DestinationOut,
    /// Keeps backdrop only where source alpha is present.
    DestinationIn,
}

/// Mouse pointer icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cursor {
    /// Platform default arrow cursor.
    #[default]
    Default,
    /// Pointing hand (clickable link or button).
    Pointer,
    /// Text I-beam cursor.
    Text,
    /// Four-way move cursor.
    Move,
    /// Open hand (draggable item).
    Grab,
    /// Closed hand (actively dragging).
    Grabbing,
    /// Action not allowed indicator.
    NotAllowed,
    /// Busy / wait indicator.
    Wait,
    /// Background progress indicator.
    Progress,
    /// Precision crosshair.
    Crosshair,
    /// Horizontal east-west resize arrows.
    EwResize,
    /// Vertical north-south resize arrows.
    NsResize,
    /// Diagonal northeast-southwest resize arrows.
    NeswResize,
    /// Diagonal northwest-southeast resize arrows.
    NwseResize,
    /// Column divider resize cursor.
    ColResize,
    /// Row divider resize cursor.
    RowResize,
}

/// Timing function of a transition or animation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Easing {
    /// Constant rate from 0 to 1.
    Linear,
    /// Cubic Bézier curve with control points `(x1, y1)` and `(x2, y2)`.
    CubicBezier(f32, f32, f32, f32),
    /// Discrete step function with `count` intervals.
    Steps {
        /// Number of equal intervals.
        count: u32,
        /// When each discrete jump occurs.
        jump: StepPosition,
    },
    /// A damped spring settled by physics, not by the duration.
    /// `response` is the period in seconds; `damping` is the ratio (1 = critical).
    Spring {
        /// Natural period in seconds.
        response: f32,
        /// Damping ratio (`1.0` is critically damped, `< 1.0` bounces).
        damping: f32,
    },
}

impl Default for Easing {
    fn default() -> Self {
        Easing::EASE
    }
}

impl Easing {
    /// CSS `ease` timing function (`cubic-bezier(0.25, 0.1, 0.25, 1.0)`).
    pub const EASE: Easing = Easing::CubicBezier(0.25, 0.1, 0.25, 1.0);
    /// CSS `ease-in` timing function (`cubic-bezier(0.42, 0.0, 1.0, 1.0)`).
    pub const EASE_IN: Easing = Easing::CubicBezier(0.42, 0.0, 1.0, 1.0);
    /// CSS `ease-out` timing function (`cubic-bezier(0.0, 0.0, 0.58, 1.0)`).
    pub const EASE_OUT: Easing = Easing::CubicBezier(0.0, 0.0, 0.58, 1.0);
    /// CSS `ease-in-out` timing function (`cubic-bezier(0.42, 0.0, 0.58, 1.0)`).
    pub const EASE_IN_OUT: Easing = Easing::CubicBezier(0.42, 0.0, 0.58, 1.0);
}

/// Jump timing for [`Easing::Steps`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepPosition {
    /// Jump occurs at the start of each interval (`jump-start`).
    Start,
    /// Jump occurs at the end of each interval (`jump-end`).
    #[default]
    End,
    /// No jump at either endpoint (`jump-none`).
    None,
    /// Jump occurs at both endpoints (`jump-both`).
    Both,
}

/// Keyboard modifiers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Shift key pressed.
    pub shift: bool,
    /// Control key pressed.
    pub ctrl: bool,
    /// Alt / Option key pressed.
    pub alt: bool,
    /// Command on macOS.
    pub meta: bool,
}

impl Modifiers {
    /// Returns `true` if no modifier keys are pressed.
    pub fn none(&self) -> bool {
        !(self.shift || self.ctrl || self.alt || self.meta)
    }
}
