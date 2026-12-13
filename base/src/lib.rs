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

    /// Returns `true` if width or height is not positive, or if any coordinate is `NaN`.
    pub fn is_empty(&self) -> bool {
        self.x.is_nan() || self.y.is_nan() || !(self.w > 0.0 && self.h > 0.0)
    }

    /// Returns `true` if `p` lies within `[x, right) × [y, bottom)`.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    /// Returns `true` if `self` and `o` have a non-empty overlap.
    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }

    /// The overlap, or an empty rect at `self`'s origin (or [`Rect::ZERO`] if any coordinate is
    /// `NaN`) when there is none.
    pub fn intersect(&self, o: &Rect) -> Rect {
        let sr = self.right();
        let sb = self.bottom();
        let or = o.right();
        let ob = o.bottom();
        if self.x.is_nan()
            || self.y.is_nan()
            || self.w.is_nan()
            || self.h.is_nan()
            || o.x.is_nan()
            || o.y.is_nan()
            || o.w.is_nan()
            || o.h.is_nan()
            || sr.is_nan()
            || sb.is_nan()
            || or.is_nan()
            || ob.is_nan()
        {
            return Rect::ZERO;
        }
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = sr.min(or);
        let b = sb.min(ob);
        if !(r > x && b > y) {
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
    ///
    /// Non-finite or non-positive box dimensions yield [`Radii::ZERO`]; negative or `NaN`
    /// corner radii are clamped to `0.0`.
    pub fn clamp_to(&self, size: Size) -> Radii {
        if !size.w.is_finite() || !size.h.is_finite() || size.w <= 0.0 || size.h <= 0.0 {
            return Radii::ZERO;
        }
        // 2^254: exact power of two well above f32::MAX and below f64::MAX / 2, so `+inf`
        // dominates finite radii and divides/multiplies without mantissa rounding loss.
        const INF_CAP: f64 = ((1u128 << 127) as f64) * ((1u128 << 127) as f64);
        let sanitize = |r: f32| -> f64 {
            if r.is_nan() || r <= 0.0 {
                0.0
            } else if r.is_infinite() {
                INF_CAP
            } else {
                f64::from(r)
            }
        };
        let (tl, tr, br, bl) = (
            sanitize(self.tl),
            sanitize(self.tr),
            sanitize(self.br),
            sanitize(self.bl),
        );
        let w = f64::from(size.w);
        let h = f64::from(size.h);
        let mut f: f64 = 1.0;
        let pairs = [(tl + tr, w), (bl + br, w), (tl + bl, h), (tr + br, h)];
        for (sum, side) in pairs {
            if sum > side && sum > 0.0 {
                f = f.min(side / sum);
            }
        }
        Radii {
            tl: (tl * f) as f32,
            tr: (tr * f) as f32,
            br: (br * f) as f32,
            bl: (bl * f) as f32,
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

    /// Linear-light components (for extended sRGB render targets, IEC 61966-2-1 odd symmetry),
    /// straight alpha.
    pub fn linear(&self) -> [f32; 4] {
        [
            gamut::decode(self.r),
            gamut::decode(self.g),
            gamut::decode(self.b),
            self.a,
        ]
    }

    /// Interpolates in premultiplied space, as CSS transitions do.
    pub fn lerp(self, o: Color, t: f32) -> Color {
        if t.is_nan() || t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return o;
        }
        let a = self.a + (o.a - self.a) * t;
        if !a.is_finite() || a <= 0.0 {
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

    /// Parses an ASCII hexadecimal sRGB color (`RGB`, `RGBA`, `RRGGBB`, or `RRGGBBAA`, with or
    /// without a leading `#`).
    pub fn parse_hex(raw: &str) -> Option<Color> {
        let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
        if !hex.is_ascii() {
            return None;
        }
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some(Color::rgba8(r, g, b, 255))
            }
            4 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                let a = u8::from_str_radix(&hex[3..4], 16).ok()? * 17;
                Some(Color::rgba8(r, g, b, a))
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Color::rgba8(r, g, b, 255))
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(Color::rgba8(r, g, b, a))
            }
            _ => None,
        }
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
    /// Returns the inverse transform, or `None` if singular or non-finite.
    pub fn invert(&self) -> Option<Transform> {
        if !self.m.iter().all(|v| v.is_finite()) {
            return None;
        }
        let [a, b, c, d, e, f] = self.m.map(f64::from);
        let det = a * d - b * c;
        if !det.is_finite() || det.abs() < 1e-12 {
            return None;
        }
        let m = [
            (d / det) as f32,
            (-b / det) as f32,
            (-c / det) as f32,
            (a / det) as f32,
            ((c * f - d * e) / det) as f32,
            ((b * e - a * f) / det) as f32,
        ];
        if !m.iter().all(|v| v.is_finite()) {
            return None;
        }
        Some(Transform { m })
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

/// Maximum byte length accepted by [`safe_open_url`].
pub const MAX_SAFE_URL_BYTES: usize = 4_096;

/// Truncates `s` to at most `max_bytes` on a valid UTF-8 character boundary.
pub fn clamp_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Strips `prefix` from the start of `s` using ASCII case-insensitive comparison.
pub fn strip_prefix_ignore_ascii_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        s.get(prefix.len()..)
    } else {
        None
    }
}

/// Validates a URL for safe external opening.
///
/// Rejects payloads over [`MAX_SAFE_URL_BYTES`], any Unicode control character (including `\r`,
/// `\n`, `\t`, C0, DEL, and C1) before trimming surrounding ASCII spaces, internal whitespace,
/// protocol-relative URLs (`//`), and disallowed schemes (`javascript:`, `file:`, `data:`).
/// Allows only `http://`, `https://`, and `mailto:` with a non-empty body that does not start
/// with `/`.
pub fn safe_open_url(raw: &str) -> Option<String> {
    if raw.len() > MAX_SAFE_URL_BYTES || raw.chars().any(char::is_control) {
        return None;
    }
    let trimmed = raw.trim_matches(' ');
    if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    for prefix in ["https://", "http://", "mailto:"] {
        if let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, prefix) {
            if !rest.is_empty() && !rest.starts_with('/') {
                return Some(trimmed.to_string());
            }
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_linear_extended_srgb_odd_symmetry() {
        let p3_green = Color::display_p3(0.0, 1.0, 0.0, 1.0);
        let lin = p3_green.linear();
        let want = [-0.224_940, 1.042_057, -0.078_636, 1.0];
        for (got, expected) in lin.iter().zip(want.iter()) {
            assert!(
                (got - expected).abs() < 1e-4,
                "got {lin:?}, expected {want:?}"
            );
        }

        // Exact odd symmetry on both linear and gamma segments.
        for v in [0.01_f32, 0.04045, 0.25, 0.5, 1.0, 1.25] {
            let pos = Color::new(v, v, v, 0.75).linear();
            let neg = Color::new(-v, -v, -v, 0.75).linear();
            assert_eq!(neg[0], -pos[0]);
            assert_eq!(neg[1], -pos[1]);
            assert_eq!(neg[2], -pos[2]);
            assert_eq!(neg[3], 0.75);
        }

        // Exact values for [0, 1] sRGB inputs.
        assert_eq!(Color::BLACK.linear(), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(Color::WHITE.linear(), [1.0, 1.0, 1.0, 1.0]);
        let mid = Color::new(0.02, 0.04045, 0.5, 0.4).linear();
        assert_eq!(mid[0], 0.02_f32 / 12.92);
        assert_eq!(mid[1], 0.04045_f32 / 12.92);
        assert_eq!(mid[2], ((0.5_f32 + 0.055) / 1.055).powf(2.4));
        assert_eq!(mid[3], 0.4);
    }

    #[test]
    fn radii_clamp_to_sanitizes_box_and_corners() {
        // Non-finite or non-positive box dimensions yield ZERO.
        for size in [
            Size::new(-20.0, 100.0),
            Size::new(100.0, -20.0),
            Size::new(0.0, 100.0),
            Size::new(100.0, 0.0),
            Size::new(f32::NAN, 100.0),
            Size::new(100.0, f32::NAN),
            Size::new(f32::INFINITY, 100.0),
            Size::new(100.0, f32::NEG_INFINITY),
        ] {
            assert_eq!(Radii::all(10.0).clamp_to(size), Radii::ZERO);
        }

        // Negative, NaN, and -Inf corner radii clamp to 0.0 without corrupting valid corners.
        let mixed = Radii {
            tl: -5.0,
            tr: f32::NAN,
            br: f32::NEG_INFINITY,
            bl: 12.0,
        };
        assert_eq!(
            mixed.clamp_to(Size::new(100.0, 100.0)),
            Radii {
                tl: 0.0,
                tr: 0.0,
                br: 0.0,
                bl: 12.0,
            }
        );

        // +Inf radii match CSS B&B L3 §5.5 limit behavior without Inf * 0.0 = NaN.
        assert_eq!(
            Radii::all(f32::INFINITY).clamp_to(Size::new(100.0, 100.0)),
            Radii::all(50.0)
        );
        assert_eq!(
            Radii::all(f32::INFINITY).clamp_to(Size::new(100.0, 40.0)),
            Radii::all(20.0)
        );
        let single_inf = Radii {
            tl: f32::INFINITY,
            tr: 0.0,
            br: 0.0,
            bl: 0.0,
        };
        assert_eq!(
            single_inf.clamp_to(Size::new(100.0, 100.0)),
            Radii {
                tl: 100.0,
                tr: 0.0,
                br: 0.0,
                bl: 0.0,
            }
        );
        assert_eq!(
            single_inf.clamp_to(Size::new(100.0, 50.0)),
            Radii {
                tl: 50.0,
                tr: 0.0,
                br: 0.0,
                bl: 0.0,
            }
        );

        // Finite unequal radii preserve CSS proportional scaling.
        let unequal = Radii {
            tl: 1000.0,
            tr: 2000.0,
            br: 0.0,
            bl: 0.0,
        };
        assert_eq!(
            unequal.clamp_to(Size::new(300.0, 300.0)),
            Radii {
                tl: 100.0,
                tr: 200.0,
                br: 0.0,
                bl: 0.0,
            }
        );

        // f32::MAX radii on f32::MAX box do not overflow sum in f64.
        let huge = Radii::all(f32::MAX).clamp_to(Size::new(f32::MAX, f32::MAX));
        assert_eq!(huge, Radii::all(f32::MAX * 0.5));
    }

    #[test]
    fn transform_invert_handles_overflow_nan_and_singular() {
        // Large scale whose f32 determinant overflows (1e20^2 > f32::MAX) succeeds via f64.
        let big = Transform::scale(1e20, 1e20);
        let inv = big.invert().expect("1e20 scale should be invertible");
        assert_eq!(inv, Transform::scale(1e-20, 1e-20));

        // NaN or Inf in any entry returns None.
        for bad in [
            Transform {
                m: [f32::NAN, 0.0, 0.0, 1.0, 0.0, 0.0],
            },
            Transform {
                m: [1.0, 0.0, 0.0, 1.0, f32::NAN, 0.0],
            },
            Transform {
                m: [f32::INFINITY, 0.0, 0.0, 1.0, 0.0, 0.0],
            },
            Transform {
                m: [1.0, 0.0, 0.0, 1.0, 0.0, f32::NEG_INFINITY],
            },
            Transform::scale(0.0, 1.0),
            Transform::scale(1e-7, 1e-7),
            // Invertible determinant, but translation overflows f32 on inversion.
            Transform {
                m: [1e-6, 0.0, 0.0, 1e-6, 1e35, 0.0],
            },
        ] {
            assert_eq!(bad.invert(), None, "expected None for {bad:?}");
        }

        // General affine round-trip.
        let xf = Transform::translate(12.0, -7.5)
            .then(&Transform::rotate(0.7))
            .then(&Transform::scale(2.5, 0.5));
        let inv = xf.invert().expect("general affine should invert");
        let id = xf.then(&inv);
        for (got, want) in id.m.iter().zip(Transform::IDENTITY.m.iter()) {
            assert!((got - want).abs() < 1e-5, "{id:?}");
        }
    }

    #[test]
    fn rect_is_empty_and_intersect_handle_nan() {
        let normal = Rect::new(0.0, 0.0, 20.0, 20.0);
        for nan_rect in [
            Rect::new(0.0, 0.0, f32::NAN, 10.0),
            Rect::new(0.0, 0.0, 10.0, f32::NAN),
            Rect::new(f32::NAN, 0.0, 10.0, 10.0),
            Rect::new(0.0, f32::NAN, 10.0, 10.0),
        ] {
            assert!(nan_rect.is_empty(), "{nan_rect:?} should be empty");
            assert_eq!(nan_rect.intersect(&normal), Rect::ZERO);
            assert_eq!(normal.intersect(&nan_rect), Rect::ZERO);
            assert!(nan_rect.intersect(&normal).is_empty());
        }

        // -Inf + Inf produces NaN right edge; must return Rect::ZERO.
        let degenerated = Rect::new(f32::NEG_INFINITY, 0.0, f32::INFINITY, 10.0);
        assert_eq!(degenerated.intersect(&normal), Rect::ZERO);

        // Positive infinite clip rect remains non-empty and intersects cleanly.
        let inf_clip = Rect::new(0.0, 0.0, f32::INFINITY, f32::INFINITY);
        assert!(!inf_clip.is_empty());
        assert_eq!(inf_clip.intersect(&normal), normal);
        assert_eq!(normal.intersect(&inf_clip), normal);

        // Standard empty/overlap/disjoint cases preserved.
        assert!(Rect::new(0.0, 0.0, 0.0, 10.0).is_empty());
        assert!(Rect::new(0.0, 0.0, -5.0, 10.0).is_empty());
        assert_eq!(
            Rect::new(0.0, 0.0, 10.0, 10.0).intersect(&Rect::new(5.0, 5.0, 10.0, 10.0)),
            Rect::new(5.0, 5.0, 5.0, 5.0)
        );
        let disjoint = Rect::new(2.0, 3.0, 5.0, 5.0).intersect(&Rect::new(20.0, 20.0, 5.0, 5.0));
        assert!(disjoint.is_empty());
        assert_eq!(disjoint, Rect::new(2.0, 3.0, 0.0, 0.0));
    }

    #[test]
    fn color_lerp_guards_non_finite_t_and_alpha() {
        assert_eq!(Color::BLACK.lerp(Color::WHITE, f32::NAN), Color::BLACK);
        assert_eq!(
            Color::BLACK.lerp(Color::WHITE, f32::NEG_INFINITY),
            Color::BLACK
        );
        assert_eq!(Color::BLACK.lerp(Color::WHITE, -0.5), Color::BLACK);
        assert_eq!(Color::BLACK.lerp(Color::WHITE, 0.0), Color::BLACK);
        assert_eq!(Color::BLACK.lerp(Color::WHITE, 1.0), Color::WHITE);
        assert_eq!(Color::BLACK.lerp(Color::WHITE, 1.5), Color::WHITE);
        assert_eq!(Color::BLACK.lerp(Color::WHITE, f32::INFINITY), Color::WHITE);
        assert_eq!(
            Color::BLACK.lerp(Color::WHITE, 0.5),
            Color::new(0.5, 0.5, 0.5, 1.0)
        );

        let nan_alpha = Color::new(1.0, 0.0, 0.0, f32::NAN);
        assert_eq!(nan_alpha.lerp(Color::WHITE, 0.5), Color::TRANSPARENT);
    }

    #[test]
    fn shared_text_url_and_hex_helpers() {
        assert_eq!(clamp_utf8("héllo", 2), "h");
        assert_eq!(clamp_utf8("héllo", 3), "hé");
        assert_eq!(
            strip_prefix_ignore_ascii_case("HTTPS://weft.dev", "https://"),
            Some("weft.dev")
        );
        assert_eq!(
            safe_open_url("  HTTPS://weft.dev/docs  "),
            Some("HTTPS://weft.dev/docs".to_string())
        );
        assert_eq!(
            safe_open_url("MAILTO:ops@example.com"),
            Some("MAILTO:ops@example.com".to_string())
        );
        assert_eq!(safe_open_url("https://"), None);
        assert_eq!(safe_open_url("https:///etc/passwd"), None);
        assert_eq!(safe_open_url("\nhttps://weft.dev"), None);
        assert_eq!(safe_open_url("\r\nhttps://weft.dev"), None);
        assert_eq!(safe_open_url("\thttps://weft.dev"), None);
        assert_eq!(safe_open_url("https://weft.dev\u{0085}"), None);
        assert_eq!(safe_open_url("https://a.com/\x07bell"), None);
        assert_eq!(safe_open_url("https://a.com/two words"), None);
        assert_eq!(safe_open_url("//evil.example/path"), None);
        assert_eq!(safe_open_url("file:///etc/passwd"), None);
        assert_eq!(safe_open_url("data:text/html,hi"), None);
        assert_eq!(safe_open_url("javascript:alert(1)"), None);
        assert_eq!(safe_open_url(""), None);
        assert_eq!(
            Color::parse_hex("#0f8"),
            Some(Color::rgba8(0, 255, 136, 255))
        );
        assert_eq!(
            Color::parse_hex("#10203080"),
            Some(Color::rgba8(0x10, 0x20, 0x30, 0x80))
        );
        assert_eq!(Color::parse_hex("zzzzzz"), None);
    }
}
