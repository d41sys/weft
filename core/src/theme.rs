//! Tokens: the named values a look is made of.
//!
//! A [`Theme`] is plain data: colours, a spacing scale, radii, type, motion and shadows.
//! A component reads tokens and has no colour of its own, so changing the theme
//! changes every screen. [`Theme::mix`] blends two themes value by value, which is
//! how a switch between light and dark can be animated.

use weft_base::{Color, Point};

use crate::Shadow;
use crate::el::Edges;

/// The two looks the system can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    /// Light appearance.
    Light,
    /// Dark appearance.
    Dark,
}

impl Scheme {
    /// Returns [`Scheme::Dark`] when `dark` is true, otherwise [`Scheme::Light`].
    pub fn from_dark(dark: bool) -> Scheme {
        if dark { Scheme::Dark } else { Scheme::Light }
    }

    /// Returns whether this scheme is dark.
    pub fn is_dark(self) -> bool {
        self == Scheme::Dark
    }

    /// Returns the opposite color scheme.
    pub fn other(self) -> Scheme {
        match self {
            Scheme::Light => Scheme::Dark,
            Scheme::Dark => Scheme::Light,
        }
    }
}

/// Which scheme the view gets: the system's, or the app's own wish that holds when the
/// system's changes. `Scheme` converts into it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SchemeChoice {
    /// Follow the system's light or dark appearance.
    #[default]
    System,
    /// Always use the light appearance.
    Light,
    /// Always use the dark appearance.
    Dark,
}

impl From<Scheme> for SchemeChoice {
    fn from(scheme: Scheme) -> SchemeChoice {
        match scheme {
            Scheme::Light => SchemeChoice::Light,
            Scheme::Dark => SchemeChoice::Dark,
        }
    }
}

/// Colour helpers the base `Color` lacks. `with_alpha` and `lerp` are already on `Color`.
pub trait ColorExt: Sized {
    /// An opaque colour from `0xRRGGBB`.
    fn hex(rgb: u32) -> Self;

    /// Relative luminance of the opaque colour, 0 (black) to 1 (white). Alpha is ignored.
    fn luminance(&self) -> f32;

    /// Contrast ratio against `other`, from 1 (equal) to 21 (black on white). Alpha is ignored.
    fn contrast(&self, other: Color) -> f32;

    /// This colour moved `t` of the way to `other` (0 gives this, 1 gives `other`).
    fn mix(self, other: Color, t: f32) -> Self;
}

impl ColorExt for Color {
    fn hex(rgb: u32) -> Color {
        Color::rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
    }

    fn luminance(&self) -> f32 {
        let [r, g, b, _] = self.linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    fn contrast(&self, other: Color) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn mix(self, other: Color, t: f32) -> Color {
        if t <= 0.0 {
            self
        } else if t >= 1.0 {
            other
        } else {
            self.lerp(other, t)
        }
    }
}

/// Surfaces, text, lines and the colours that mean something.
#[derive(Clone, Debug, PartialEq)]
pub struct Colors {
    /// The window's background.
    pub page: Color,
    /// Cards and panels that sit on the page.
    pub raised: Color,
    /// Wells and fields that sit into the page.
    pub sunken: Color,
    /// Menus and sheets above everything.
    pub overlay: Color,

    /// Primary high-contrast text color for headings and emphasis.
    pub text_strong: Color,
    /// Default body text color.
    pub text_body: Color,
    /// Secondary muted text color.
    pub text_muted: Color,
    /// Low-emphasis faint text color for placeholders and hints.
    pub text_faint: Color,
    /// Text on an `accent` fill.
    pub on_accent: Color,

    /// Subtle divider and border color.
    pub line: Color,
    /// Stronger border and outline color.
    pub line_strong: Color,

    /// Primary interactive accent color.
    pub accent: Color,
    /// Accent color when hovered.
    pub accent_hover: Color,
    /// Semantic color for destructive actions and errors.
    pub danger: Color,
    /// Semantic color for warnings.
    pub warning: Color,
    /// Semantic color for success states.
    pub success: Color,

    /// Color of the keyboard focus ring.
    pub focus_ring: Color,
    /// Background highlight color for selected text or items.
    pub selection: Color,
    /// The wavy dotted line under a word a spelling checker says is wrong.
    pub misspelled: Color,
}

/// A 4-based scale of lengths in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Spacing {
    /// Step 1 spacing (4 px by default).
    pub s1: f32,
    /// Step 2 spacing (8 px by default).
    pub s2: f32,
    /// Step 3 spacing (12 px by default).
    pub s3: f32,
    /// Step 4 spacing (16 px by default).
    pub s4: f32,
    /// Step 5 spacing (24 px by default).
    pub s5: f32,
    /// Step 6 spacing (32 px by default).
    pub s6: f32,
    /// Step 7 spacing (48 px by default).
    pub s7: f32,
    /// Step 8 spacing (64 px by default).
    pub s8: f32,
}

/// Corner radius tokens in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Radii {
    /// Small corner radius for compact controls.
    pub small: f32,
    /// Medium corner radius for cards and inputs.
    pub medium: f32,
    /// Large corner radius for panels and dialogs.
    pub large: f32,
    /// Large enough that any box ends in a half circle.
    pub pill: f32,
}

/// A size of text and the height of one of its lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSize {
    /// Font size in logical px.
    pub size: f32,
    /// Line height in logical px.
    pub line: f32,
}

/// Font weight tokens on the CSS 100-900 scale.
#[derive(Clone, Debug, PartialEq)]
pub struct Weights {
    /// Regular font weight (400).
    pub regular: u16,
    /// Medium font weight (500).
    pub medium: u16,
    /// Semibold font weight (600).
    pub semibold: u16,
    /// Bold font weight (700).
    pub bold: u16,
}

/// Typography tokens: font families, size scale, and weights.
#[derive(Clone, Debug, PartialEq)]
pub struct Type {
    /// Family list in the order the text crate reads it (generic names are fine).
    pub family_text: &'static str,
    /// The serif family: `serif` is the system's (New York on macOS).
    pub family_serif: &'static str,
    /// Monospace font family list.
    pub family_mono: &'static str,
    /// Extra-small text size and line height.
    pub xs: TextSize,
    /// Small text size and line height.
    pub sm: TextSize,
    /// Default body text size and line height.
    pub md: TextSize,
    /// Large text size and line height.
    pub lg: TextSize,
    /// Extra-large text size and line height.
    pub xl: TextSize,
    /// The size of the text of the items of a menu (`menu`) and its shortcuts, in px.
    pub menu: f32,
    /// The size of the text of a select (`select`), on its button and in its list, in px.
    pub select: f32,
    /// The size of the text of a tooltip, in px.
    pub tooltip: f32,
    /// Font weight scale.
    pub weight: Weights,
}

/// A spring by its physical constants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSpec {
    /// Spring stiffness constant.
    pub stiffness: f32,
    /// Spring damping constant.
    pub damping: f32,
}

impl SpringSpec {
    /// Builds a unit-mass physical [`SpringSpec`] from perceptual `(duration, bounce)`
    /// parameters (`duration` in seconds; `bounce = 0.0` is critically damped, `> 0.0`
    /// bounces, `< 0.0` is overdamped).
    pub fn from_duration_bounce(duration: f32, bounce: f32) -> SpringSpec {
        let (response, damping_ratio) = weft_anim::spring_from_duration_bounce(duration, bounce);
        if response <= 0.0 {
            return SpringSpec {
                stiffness: 0.0,
                damping: 0.0,
            };
        }
        let omega = std::f32::consts::TAU / response;
        SpringSpec {
            stiffness: omega * omega,
            damping: 2.0 * damping_ratio * omega,
        }
    }
}

/// Animation durations, interaction delays, and spring presets.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    /// Fast transition duration, in seconds.
    pub fast: f32,
    /// Standard transition duration, in seconds.
    pub normal: f32,
    /// Slow transition duration, in seconds.
    pub slow: f32,
    /// How long the pointer rests on an element before its tooltip shows.
    pub tooltip_delay: f32,
    /// How long the pointer rests on a menu item that has a submenu before the submenu opens
    /// (and, when it moves toward an open submenu, before another item of the menu is allowed
    /// to take its place).
    pub submenu_delay: f32,
    /// Settles quickly with no overshoot.
    pub spring_gentle: SpringSpec,
    /// Quick and a little lively, for presses and toggles.
    pub spring_snappy: SpringSpec,
    /// Overshoots and comes back.
    pub spring_bouncy: SpringSpec,
    /// The light of a list (`El::hover_group`) slides from item to item. Without, it is on the
    /// item the pointer comes to at once, and gone from the last one.
    pub light_slides: bool,
}

/// Corner-radius preset with concentric inner/outer pairings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CornerStyle {
    /// Crisp minimal radii (`2 / 4 / 4 px`) for dense pro workspaces.
    Sharp,
    /// Balanced subtle radii (`4 / 6 / 8 px`).
    Soft,
    /// Rounded modern radii (`6 / 8 / 12 px`, the default).
    #[default]
    Round,
}

/// Shape preset for pill-eligible controls (buttons, inputs, segmented controls, and tags).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ControlShape {
    /// Concentric rounded buttons, inputs, and segments (the default).
    #[default]
    Default,
    /// Full-capsule pill corners on buttons, icon buttons, inputs, segmented tracks, and tags.
    Pill,
    /// Non-pill concentric rounded corners across all controls, including tags.
    Box,
}

/// Spacing density preset for toolbars, cards, and form controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    /// Tighter padding and gaps for information-dense tools.
    Compact,
    /// Balanced default 4 px rhythm.
    #[default]
    Default,
    /// Generous breathing room for editorial or relaxed workspaces.
    Comfortable,
}

/// Elevation shadow tokens.
#[derive(Clone, Debug, PartialEq)]
pub struct Shadows {
    /// Subtle low-elevation shadow.
    pub low: Shadow,
    /// Medium-elevation shadow for cards and popovers.
    pub mid: Shadow,
    /// High-elevation shadow for menus and dialogs.
    pub high: Shadow,
}

/// The overlay bars of a scroll view: they appear when the view scrolls or the pointer is over
/// it, and fade out after `hold` and `fade` seconds of the motion clock.
#[derive(Clone, Debug, PartialEq)]
pub struct Scrollbar {
    /// Width of the thumb at rest, in px.
    pub width: f32,
    /// Width of the thumb and the track while the pointer is over the bar or holds the thumb.
    pub width_active: f32,
    /// Gap between the bar and the edge of the view.
    pub inset: f32,
    /// The shortest the thumb gets, however long the content is.
    pub min_thumb: f32,
    /// Thumb color at rest.
    pub thumb: Color,
    /// The thumb while the pointer is over it or holds it.
    pub thumb_active: Color,
    /// The track, drawn while the pointer is over the bar.
    pub track: Color,
    /// Seconds the bars stay after the last scroll or hover.
    pub hold: f32,
    /// Seconds they then take to fade out.
    pub fade: f32,
    /// The bars come only when a person scrolls with the wheel or drags a thumb: neither the
    /// pointer coming over a view nor the app moving it shows them.
    pub on_scroll_only: bool,
}

/// The look of running text with structure: Markdown, and anything else that stacks headings,
/// paragraphs, lists, quotes and tables. Sizes are logical px.
#[derive(Clone, Debug, PartialEq)]
pub struct Prose {
    /// Space between two blocks.
    pub gap: f32,
    /// Space between the items of a tight list.
    pub gap_tight: f32,
    /// How far a nested block is moved in by a list item.
    pub indent: f32,
    /// The width of the column a bullet or a number sits in.
    pub marker_w: f32,
    /// Level 1 heading text size and line height.
    pub h1: TextSize,
    /// Level 2 heading text size and line height.
    pub h2: TextSize,
    /// Level 3 heading text size and line height.
    pub h3: TextSize,
    /// Level 4 heading text size and line height.
    pub h4: TextSize,
    /// Level 5 heading text size and line height.
    pub h5: TextSize,
    /// Level 6 heading text size and line height.
    pub h6: TextSize,
    /// Font weight used for prose headings.
    pub heading_weight: u16,
    /// Room added above and below a heading, by level (1 to 6, so `heading_margin[0]` is the
    /// `h1`'s). It comes on top of `gap`, which is between every two blocks; none by default.
    pub heading_margin: [Margin; 6],
    /// Room added after each letter of a heading, in px, by level (1 to 6, so `heading_tracking[0]`
    /// is the `h1`'s): negative tightens a large heading. None by default.
    pub heading_tracking: [f32; 6],
    /// Room added above and below a thematic break (`---`), on top of `gap`.
    pub rule_margin: Margin,
    /// The width of the bar at the side of a block quote.
    pub quote_bar: f32,
    /// A quote's room along the line: between its bar and the text, and at the left and right
    /// of a soft panel's text.
    pub quote_pad_x: f32,
    /// A soft quote's room above and below its text.
    pub quote_pad_y: f32,
    /// Room above and below the text of a quote with a bar; the bar is as tall as the quote
    /// is, so it grows with this. None by default: the bar runs the height of the text.
    pub quote_bar_pad_y: f32,
    /// The colour of a quote's text, or `None` for the usual: `text_muted` beside a bar, and
    /// the body's colour on a soft panel.
    pub quote_text: Option<Color>,
    /// Horizontal padding inside a code block and at the sides of its language strip.
    pub code_pad_x: f32,
    /// Vertical padding inside a code block.
    pub code_pad_y: f32,
    /// The size and line height of the text in a table cell, or `None` for `Type::sm`.
    pub cell_text: Option<TextSize>,
    /// The room inside a table cell.
    pub cell_pad: Edges,
}

/// Room above and below a block, in logical px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Margin {
    /// Vertical margin above the block, in logical px.
    pub above: f32,
    /// Vertical margin below the block, in logical px.
    pub below: f32,
}

impl Margin {
    /// Creates a vertical margin with the given space above and below, in logical px.
    pub const fn new(above: f32, below: f32) -> Margin {
        Margin { above, below }
    }
}

impl Prose {
    /// The same margins above and below the headings of every level.
    pub fn heading_margins(mut self, margin: Margin) -> Prose {
        self.heading_margin = [margin; 6];
        self
    }

    /// The same letter spacing, in px, for the headings of every level.
    pub fn heading_trackings(mut self, px: f32) -> Prose {
        self.heading_tracking = [px; 6];
        self
    }
}

/// The colours of code: the surface it sits on and the text drawn on it. Each reads at AA
/// contrast (4.5) on `surface`, in light and in dark.
#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    /// The block a piece of code is drawn on.
    pub surface: Color,
    /// The strip over a block of code that names its language.
    pub strip: Color,
    /// Default color for unstyled code text.
    pub plain: Color,
    /// Color for language keywords.
    pub keyword: Color,
    /// Color for string literals.
    pub string: Color,
    /// Color for numeric literals.
    pub number: Color,
    /// Color for comments.
    pub comment: Color,
    /// Color for function names.
    pub function: Color,
    /// Names of types.
    pub ty: Color,
    /// Color for operators and punctuation.
    pub punctuation: Color,
    /// Color for added lines in a diff.
    pub added: Color,
    /// Color for removed lines in a diff.
    pub removed: Color,
}

/// Every token of a look.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Light or dark color scheme.
    pub scheme: Scheme,
    /// Surface, text, border, and semantic colors.
    pub colors: Colors,
    /// Spacing length scale.
    pub spacing: Spacing,
    /// Corner radius tokens.
    pub radii: Radii,
    /// Pill vs. non-pill shape preset for interactive controls.
    pub control_shape: ControlShape,
    /// Where the fills of the accent and of the tones run to; `None` keeps them one colour.
    pub gradient: Option<FillGradient>,
    /// Typography families, sizes, and weights.
    pub text: Type,
    /// Animation durations, delays, and springs.
    pub motion: Motion,
    /// Elevation shadows.
    pub shadows: Shadows,
    /// Overlay scrollbar styling and fade timings.
    pub scrollbar: Scrollbar,
    /// Structured prose and Markdown typography tokens.
    pub prose: Prose,
    /// Syntax-highlighted code block colors.
    pub code: Code,
}

/// The far ends of the gradients that take the place of the solid colours of a theme
/// ([`Theme::with_gradient`]). A fill of the accent, of its hover colour or of a tone, at any
/// alpha, runs from that colour at the top left to its end here at the bottom right; so do the
/// lines and the fills of vector paths. Text, icons, borders and shadows keep the one colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FillGradient {
    /// The end of the accent.
    pub accent: Color,
    /// The end of `danger`.
    pub danger: Color,
    /// The end of `warning`.
    pub warning: Color,
    /// The end of `success`.
    pub success: Color,
}

/// Values that can be blended: numbers and colours move, names and flags switch halfway.
trait Blend: Clone {
    fn blend(&self, to: &Self, t: f32) -> Self;
}

impl Blend for f32 {
    fn blend(&self, to: &f32, t: f32) -> f32 {
        self * (1.0 - t) + to * t
    }
}

impl Blend for u16 {
    fn blend(&self, to: &u16, t: f32) -> u16 {
        (*self as f32).blend(&(*to as f32), t).round() as u16
    }
}

impl Blend for Color {
    fn blend(&self, to: &Color, t: f32) -> Color {
        self.lerp(*to, t)
    }
}

impl Blend for bool {
    fn blend(&self, to: &bool, t: f32) -> bool {
        if t < 0.5 { *self } else { *to }
    }
}

impl Blend for ControlShape {
    fn blend(&self, to: &ControlShape, t: f32) -> ControlShape {
        if t < 0.5 { *self } else { *to }
    }
}

impl Blend for &'static str {
    fn blend(&self, to: &&'static str, t: f32) -> &'static str {
        if t < 0.5 { self } else { to }
    }
}

impl<T: Blend> Blend for Option<T> {
    fn blend(&self, to: &Option<T>, t: f32) -> Option<T> {
        match (self, to) {
            (Some(a), Some(b)) => Some(a.blend(b, t)),
            _ if t < 0.5 => self.clone(),
            _ => to.clone(),
        }
    }
}

impl<T: Blend, const N: usize> Blend for [T; N] {
    fn blend(&self, to: &[T; N], t: f32) -> [T; N] {
        std::array::from_fn(|i| self[i].blend(&to[i], t))
    }
}

impl Blend for Scheme {
    fn blend(&self, to: &Scheme, t: f32) -> Scheme {
        if t < 0.5 { *self } else { *to }
    }
}

impl Blend for Shadow {
    fn blend(&self, to: &Shadow, t: f32) -> Shadow {
        Shadow {
            offset: Point::new(
                self.offset.x.blend(&to.offset.x, t),
                self.offset.y.blend(&to.offset.y, t),
            ),
            blur: self.blur.blend(&to.blur, t),
            spread: self.spread.blend(&to.spread, t),
            color: self.color.blend(&to.color, t),
            inset: if t < 0.5 { self.inset } else { to.inset },
        }
    }
}

macro_rules! blend_fields {
    ($($ty:ident { $($f:ident),+ $(,)? })+) => {$(
        impl Blend for $ty {
            fn blend(&self, to: &$ty, t: f32) -> $ty {
                $ty { $($f: self.$f.blend(&to.$f, t)),+ }
            }
        }
    )+};
}

blend_fields! {
    Colors {
        page, raised, sunken, overlay,
        text_strong, text_body, text_muted, text_faint, on_accent,
        line, line_strong,
        accent, accent_hover, danger, warning, success,
        focus_ring, selection, misspelled,
    }
    Spacing { s1, s2, s3, s4, s5, s6, s7, s8 }
    Radii { small, medium, large, pill }
    TextSize { size, line }
    Weights { regular, medium, semibold, bold }
    Type { family_text, family_serif, family_mono, xs, sm, md, lg, xl, menu, select, tooltip, weight }
    SpringSpec { stiffness, damping }
    Motion { fast, normal, slow, tooltip_delay, submenu_delay, spring_gentle, spring_snappy, spring_bouncy, light_slides }
    Shadows { low, mid, high }
    Scrollbar {
        width, width_active, inset, min_thumb, thumb, thumb_active, track, hold, fade,
        on_scroll_only,
    }
    Prose {
        gap, gap_tight, indent, marker_w, h1, h2, h3, h4, h5, h6, heading_weight,
        heading_margin, heading_tracking, rule_margin, quote_bar, quote_pad_x, quote_pad_y, quote_bar_pad_y,
        quote_text, code_pad_x, code_pad_y, cell_text, cell_pad,
    }
    Margin { above, below }
    Edges { top, right, bottom, left }
    Code {
        surface, strip, plain, keyword, string, number, comment, function, ty, punctuation,
        added, removed,
    }
    FillGradient { accent, danger, warning, success }
    Theme { scheme, colors, spacing, radii, control_shape, gradient, text, motion, shadows, scrollbar, prose, code }
}

fn shared_spacing() -> Spacing {
    Spacing {
        s1: 4.0,
        s2: 8.0,
        s3: 12.0,
        s4: 16.0,
        s5: 24.0,
        s6: 32.0,
        s7: 48.0,
        s8: 64.0,
    }
}

fn shared_radii() -> Radii {
    Radii {
        small: 6.0,
        medium: 8.0,
        large: 12.0,
        pill: 999.0,
    }
}

fn shared_type() -> Type {
    let size = |size, line| TextSize { size, line };
    Type {
        family_text: "system-ui",
        family_serif: "ui-serif",
        family_mono: "ui-monospace",
        xs: size(11.0, 16.0),
        sm: size(13.0, 18.0),
        md: size(15.0, 22.0),
        lg: size(18.0, 26.0),
        xl: size(26.0, 34.0),
        menu: 13.0,
        select: 12.0,
        tooltip: 13.0,
        weight: Weights {
            regular: 400,
            medium: 500,
            semibold: 600,
            bold: 700,
        },
    }
}

fn shared_prose() -> Prose {
    let size = |size, line| TextSize { size, line };
    Prose {
        gap: 12.0,
        gap_tight: 4.0,
        indent: 8.0,
        marker_w: 22.0,
        h1: size(26.0, 34.0),
        h2: size(21.0, 28.0),
        h3: size(18.0, 26.0),
        h4: size(16.0, 24.0),
        h5: size(15.0, 22.0),
        h6: size(13.0, 20.0),
        heading_weight: 700,
        heading_margin: [Margin::new(0.0, 0.0); 6],
        heading_tracking: [0.0; 6],
        rule_margin: Margin::new(0.0, 0.0),
        quote_bar: 3.0,
        quote_pad_x: 12.0,
        quote_pad_y: 12.0,
        quote_bar_pad_y: 0.0,
        quote_text: None,
        code_pad_x: 12.0,
        code_pad_y: 12.0,
        cell_text: None,
        cell_pad: Edges::xy(10.0, 6.0),
    }
}

fn shared_motion() -> Motion {
    let spring = |stiffness, damping| SpringSpec { stiffness, damping };
    Motion {
        fast: 0.12,
        normal: 0.2,
        slow: 0.35,
        tooltip_delay: 0.5,
        submenu_delay: 0.2,
        // Critically damped: half way in 84 ms and nine tenths in 195 ms.
        spring_gentle: spring(400.0, 40.0),
        spring_snappy: spring(320.0, 28.0),
        spring_bouncy: spring(260.0, 14.0),
        light_slides: true,
    }
}

fn shared_scrollbar(thumb: Color, thumb_active: Color, track: Color) -> Scrollbar {
    Scrollbar {
        width: 6.0,
        width_active: 10.0,
        inset: 2.0,
        min_thumb: 28.0,
        thumb,
        thumb_active,
        track,
        hold: 0.9,
        fade: 0.25,
        on_scroll_only: false,
    }
}

/// Near-black for text on light accents; dark enough that a mid colour always
/// finds either this or white above 4.5.
const INK: u32 = 0x0B0C0F;

/// The text colour for a fill: white when it reads at 4.5 or better, else
/// near-black, else black.
fn on_fill(fill: Color) -> Color {
    [Color::WHITE, Color::hex(INK)]
        .into_iter()
        .find(|c| c.contrast(fill) >= 4.5)
        .unwrap_or(Color::BLACK)
}

/// The hover colour of an accent: nudged for crisp hover feedback while preserving
/// at least 4.5:1 text contrast on monochrome accents.
fn hover_of(accent: Color, on_accent: Color) -> Color {
    let lum = accent.luminance();
    let toward = if lum < 0.03 {
        Color::WHITE
    } else if lum > 0.80 || on_accent.luminance() > 0.5 {
        Color::BLACK
    } else {
        Color::WHITE
    };
    accent.mix(toward, 0.12)
}

/// The colour a gradient of `color` alone runs to: its neighbour on the colour wheel, or a
/// lighter or darker grey for a grey.
fn neighbour(color: Color) -> Color {
    let (hi, lo) = (
        color.r.max(color.g).max(color.b),
        color.r.min(color.g).min(color.b),
    );
    if hi - lo < 0.08 {
        return if color.luminance() < 0.3 {
            color.mix(Color::WHITE, 0.32)
        } else {
            color.mix(Color::BLACK, 0.28)
        };
    }
    // A turn in YIQ, which keeps how light the colour is: onward round the wheel (blue to
    // violet, green to teal), but back to orange from a yellow, whose next is a drab lime.
    let yellow = color.r >= color.g && color.g > 0.5 * color.r && color.b < 0.6 * color.g;
    let (s, c) = (if yellow { 28.0_f32 } else { -40.0 })
        .to_radians()
        .sin_cos();
    let y = 0.299 * color.r + 0.587 * color.g + 0.114 * color.b;
    let i = 0.596 * color.r - 0.274 * color.g - 0.322 * color.b;
    let q = 0.211 * color.r - 0.523 * color.g + 0.312 * color.b;
    let (i, q) = (i * c - q * s, i * s + q * c);
    Color::new(
        (y + 0.956 * i + 0.621 * q).clamp(0.0, 1.0),
        (y - 0.272 * i - 0.647 * q).clamp(0.0, 1.0),
        (y - 1.106 * i + 1.703 * q).clamp(0.0, 1.0),
        color.a,
    )
}

/// `to`, or as much of the way to it from `from` as keeps `ink` readable on the whole run: at
/// 4.5, or at what it has on `from` where that is less.
fn readable_end(from: Color, to: Color, ink: Color) -> Color {
    let floor = ink.contrast(from).min(4.5) - 0.001;
    let reads = |t: f32| {
        [0.25, 0.5, 0.75, 1.0]
            .iter()
            .all(|k| ink.contrast(from.mix(to, t * k)) >= floor)
    };
    let steps = 20;
    let t = (0..=steps)
        .rev()
        .map(|i| i as f32 / steps as f32)
        .find(|&t| reads(t))
        .unwrap_or(0.0);
    from.mix(to, t)
}

/// `color` moved toward black or white (the one the surfaces are further from) until it has
/// contrast `floor` against every one of `surfaces`, as little as that takes. Alpha is left.
fn raise(color: Color, surfaces: &[Color], floor: f32) -> Color {
    let worst = |c: Color| {
        surfaces
            .iter()
            .map(|s| c.contrast(*s))
            .fold(f32::INFINITY, f32::min)
    };
    if worst(color) >= floor {
        return color;
    }
    let light = surfaces.iter().map(ColorExt::luminance).sum::<f32>() / surfaces.len() as f32;
    let end = if light > 0.18 {
        Color::rgba8(0, 0, 0, 255)
    } else {
        Color::rgba8(255, 255, 255, 255)
    };
    let alpha = color.a;
    // The contrast grows along the way to the end: the least step that gets there.
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if worst(color.with_alpha(1.0).mix(end, mid)) >= floor {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    color.with_alpha(1.0).mix(end, hi).with_alpha(alpha)
}

impl Theme {
    /// Returns the default light theme (refined Zinc/Neutral tokens with crisp surface hierarchy).
    pub fn light() -> Theme {
        let hex = Color::hex;
        let accent = hex(0x18181B);
        let on_accent = on_fill(accent);
        Theme {
            scheme: Scheme::Light,
            colors: Colors {
                page: hex(0xF4F4F6),
                raised: hex(0xFFFFFF),
                sunken: hex(0xEAEAEF),
                overlay: hex(0xFFFFFF),
                text_strong: hex(0x09090B),
                text_body: hex(0x27272A),
                text_muted: hex(0x52525B),
                text_faint: hex(0x8A8A94),
                on_accent,
                line: hex(0xDFDFE4),
                line_strong: hex(0xC7C7D0),
                accent,
                accent_hover: hover_of(accent, on_accent),
                danger: hex(0xDC2626),
                warning: hex(0xD97706),
                success: hex(0x059669),
                focus_ring: accent.with_alpha(0.36),
                selection: accent.with_alpha(0.10),
                misspelled: hex(0xDC2626),
            },
            spacing: shared_spacing(),
            radii: shared_radii(),
            text: shared_type(),
            motion: shared_motion(),
            shadows: Shadows {
                low: Shadow::new(0.0, 1.0, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.05)),
                mid: Shadow::new(0.0, 4.0, 12.0, -2.0, Color::new(0.0, 0.0, 0.0, 0.08)),
                high: Shadow::new(0.0, 12.0, 28.0, -4.0, Color::new(0.0, 0.0, 0.0, 0.14)),
            },
            scrollbar: shared_scrollbar(
                Color::new(0.0, 0.0, 0.0, 0.24),
                Color::new(0.0, 0.0, 0.0, 0.44),
                Color::new(0.0, 0.0, 0.0, 0.04),
            ),
            control_shape: ControlShape::Default,
            gradient: None,
            prose: shared_prose(),
            code: Code {
                surface: hex(0xEFEFF3),
                strip: hex(0xE5E5EB),
                plain: hex(0x18181B),
                keyword: hex(0x9333EA),
                string: hex(0x047857),
                number: hex(0xC2410C),
                comment: hex(0x52525B),
                function: hex(0x1D4ED8),
                ty: hex(0x0E7490),
                punctuation: hex(0x3F3F46),
                added: hex(0x127034),
                removed: hex(0xB91C1C),
            },
        }
    }

    /// Returns the default dark theme (Zinc/Neutral tokens).
    pub fn dark() -> Theme {
        let hex = Color::hex;
        let accent = hex(0xFAFAFA);
        let on_accent = on_fill(accent);
        Theme {
            scheme: Scheme::Dark,
            colors: Colors {
                page: hex(0x09090B),
                raised: hex(0x131316),
                sunken: hex(0x1C1C20),
                overlay: hex(0x27272A),
                text_strong: hex(0xFAFAFA),
                text_body: hex(0xD4D4D8),
                text_muted: hex(0xA1A1AA),
                text_faint: hex(0x71717A),
                on_accent,
                line: hex(0x27272A),
                line_strong: hex(0x3F3F46),
                accent,
                accent_hover: hover_of(accent, on_accent),
                danger: hex(0xF87171),
                warning: hex(0xFBBF24),
                success: hex(0x34D399),
                focus_ring: accent.with_alpha(0.36),
                selection: accent.with_alpha(0.12),
                misspelled: hex(0xF87171),
            },
            spacing: shared_spacing(),
            radii: shared_radii(),
            text: shared_type(),
            motion: shared_motion(),
            shadows: Shadows {
                low: Shadow::new(0.0, 1.0, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.25)),
                mid: Shadow::new(0.0, 4.0, 12.0, -2.0, Color::new(0.0, 0.0, 0.0, 0.40)),
                high: Shadow::new(0.0, 12.0, 28.0, -4.0, Color::new(0.0, 0.0, 0.0, 0.55)),
            },
            scrollbar: shared_scrollbar(
                Color::new(1.0, 1.0, 1.0, 0.22),
                Color::new(1.0, 1.0, 1.0, 0.42),
                Color::new(1.0, 1.0, 1.0, 0.05),
            ),
            control_shape: ControlShape::Default,
            gradient: None,
            prose: shared_prose(),
            code: Code {
                surface: hex(0x111114),
                strip: hex(0x1A1A1F),
                plain: hex(0xE4E4E7),
                keyword: hex(0xC084FC),
                string: hex(0x6EE7B7),
                number: hex(0xFDBA74),
                comment: hex(0xA1A1AA),
                function: hex(0x93C5FD),
                ty: hex(0x67E8F9),
                punctuation: hex(0xA1A1AA),
                added: hex(0x4ADE80),
                removed: hex(0xFCA5A5),
            },
        }
    }

    /// Returns the default theme for the given color scheme.
    pub fn for_scheme(scheme: Scheme) -> Theme {
        match scheme {
            Scheme::Light => Theme::light(),
            Scheme::Dark => Theme::dark(),
        }
    }

    /// Returns the classic Weft light theme (original blue accent `#0A60D0`, cool-grey surfaces,
    /// and `6 / 10 / 16 px` corner radii).
    pub fn classic_light() -> Theme {
        let hex = Color::hex;
        let accent = hex(0x0A60D0);
        let on_accent = on_fill(accent);
        Theme {
            scheme: Scheme::Light,
            colors: Colors {
                page: hex(0xF4F4F6),
                raised: hex(0xFFFFFF),
                sunken: hex(0xEAEAEE),
                overlay: hex(0xFCFCFD),
                text_strong: hex(0x16171A),
                text_body: hex(0x3B3D43),
                text_muted: hex(0x666971),
                text_faint: hex(0x8D9099),
                on_accent,
                line: hex(0xDCDCE1),
                line_strong: hex(0xC0C1C8),
                accent,
                accent_hover: hover_of(accent, on_accent),
                danger: hex(0xC9302A),
                warning: hex(0xA85A00),
                success: hex(0x1B7F45),
                focus_ring: accent.with_alpha(0.55),
                selection: accent.with_alpha(0.22),
                misspelled: hex(0xC9302A),
            },
            spacing: shared_spacing(),
            radii: Radii {
                small: 6.0,
                medium: 10.0,
                large: 16.0,
                pill: 999.0,
            },
            text: shared_type(),
            motion: shared_motion(),
            shadows: Shadows {
                low: Shadow::new(0.0, 1.0, 3.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.08)),
                mid: Shadow::new(0.0, 4.0, 14.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.12)),
                high: Shadow::new(0.0, 14.0, 36.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.2)),
            },
            scrollbar: shared_scrollbar(
                Color::new(0.0, 0.0, 0.0, 0.34),
                Color::new(0.0, 0.0, 0.0, 0.55),
                Color::new(0.0, 0.0, 0.0, 0.06),
            ),
            control_shape: ControlShape::Default,
            gradient: None,
            prose: shared_prose(),
            code: Code {
                surface: hex(0xF1F1F4),
                strip: hex(0xEBEBF0),
                plain: hex(0x26282D),
                keyword: hex(0xA0239A),
                string: hex(0x0B7A3E),
                number: hex(0xB3480A),
                comment: hex(0x5F6470),
                function: hex(0x1F58C4),
                ty: hex(0x0E7490),
                punctuation: hex(0x4A4E57),
                added: hex(0x14733A),
                removed: hex(0xB42318),
            },
        }
    }

    /// Returns the classic Weft dark theme (original blue accent `#4C9BFF`, cool-dark surfaces,
    /// and `6 / 10 / 16 px` corner radii).
    pub fn classic_dark() -> Theme {
        let hex = Color::hex;
        let accent = hex(0x4C9BFF);
        let on_accent = on_fill(accent);
        Theme {
            scheme: Scheme::Dark,
            colors: Colors {
                page: hex(0x151517),
                raised: hex(0x222226),
                sunken: hex(0x0F0F11),
                overlay: hex(0x2C2C31),
                text_strong: hex(0xF5F5F7),
                text_body: hex(0xD0D1D6),
                text_muted: hex(0x9C9EA6),
                text_faint: hex(0x6F7179),
                on_accent,
                line: hex(0x36363B),
                line_strong: hex(0x4A4A51),
                accent,
                accent_hover: hover_of(accent, on_accent),
                danger: hex(0xFF6B62),
                warning: hex(0xF2A33A),
                success: hex(0x45D38A),
                focus_ring: accent.with_alpha(0.65),
                selection: accent.with_alpha(0.34),
                misspelled: hex(0xFF6B62),
            },
            spacing: shared_spacing(),
            radii: Radii {
                small: 6.0,
                medium: 10.0,
                large: 16.0,
                pill: 999.0,
            },
            text: shared_type(),
            motion: shared_motion(),
            shadows: Shadows {
                low: Shadow::new(0.0, 1.0, 3.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.35)),
                mid: Shadow::new(0.0, 4.0, 14.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.45)),
                high: Shadow::new(0.0, 14.0, 36.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.6)),
            },
            scrollbar: shared_scrollbar(
                Color::new(1.0, 1.0, 1.0, 0.32),
                Color::new(1.0, 1.0, 1.0, 0.55),
                Color::new(1.0, 1.0, 1.0, 0.07),
            ),
            control_shape: ControlShape::Default,
            gradient: None,
            prose: shared_prose(),
            code: Code {
                surface: hex(0x17171B),
                strip: hex(0x222227),
                plain: hex(0xE2E3E8),
                keyword: hex(0xE08AF0),
                string: hex(0x7DDC9E),
                number: hex(0xF5A56B),
                comment: hex(0x8E93A0),
                function: hex(0x7DB4FF),
                ty: hex(0x5FD4E8),
                punctuation: hex(0xA9ADB8),
                added: hex(0x6FDB95),
                removed: hex(0xFF8A80),
            },
        }
    }

    /// Returns the classic Weft theme for the given color scheme.
    pub fn classic_for_scheme(scheme: Scheme) -> Theme {
        match scheme {
            Scheme::Light => Theme::classic_light(),
            Scheme::Dark => Theme::classic_dark(),
        }
    }

    /// Returns the Penta "Kami Light" theme: warm porcelain surfaces (`#F3F1EC` / `#FAF9F5`),
    /// cool slate ink, hairline slate borders, Tern Cyan accent (`#0E85B8`), and OKLCH-balanced
    /// semantic and syntax colors.
    pub fn penta_light() -> Theme {
        let hex = Color::hex;
        let accent = hex(0x0E85B8);
        let on_accent = on_fill(accent);
        Theme {
            scheme: Scheme::Light,
            colors: Colors {
                page: hex(0xF3F1EC),
                raised: hex(0xFAF9F5),
                sunken: hex(0xEEECE5),
                overlay: hex(0xFAF9F5),
                text_strong: hex(0x11141A),
                text_body: hex(0x1F2430),
                text_muted: hex(0x4B5262),
                text_faint: hex(0x646C7B),
                on_accent,
                line: hex(0xE1DFD8),
                line_strong: hex(0xCFCBC1),
                accent,
                accent_hover: hex(0x0A6D98),
                danger: hex(0xB93829),
                warning: hex(0x9A6012),
                success: hex(0x227942),
                focus_ring: accent.with_alpha(0.50),
                selection: accent.with_alpha(0.12),
                misspelled: hex(0xB93829),
            },
            spacing: shared_spacing(),
            radii: shared_radii(),
            text: shared_type(),
            motion: shared_motion(),
            shadows: Shadows {
                low: Shadow::new(0.0, 1.0, 2.0, 0.0, Color::new(0.06, 0.09, 0.16, 0.06)),
                mid: Shadow::new(0.0, 4.0, 12.0, -2.0, Color::new(0.06, 0.09, 0.16, 0.10)),
                high: Shadow::new(0.0, 12.0, 24.0, -4.0, Color::new(0.06, 0.09, 0.16, 0.16)),
            },
            scrollbar: shared_scrollbar(
                Color::new(0.06, 0.09, 0.16, 0.16),
                Color::new(0.06, 0.09, 0.16, 0.30),
                Color::new(0.06, 0.09, 0.16, 0.04),
            ),
            control_shape: ControlShape::Default,
            gradient: None,
            prose: shared_prose(),
            code: Code {
                surface: hex(0xF3F1EC),
                strip: hex(0xEEECE5),
                plain: hex(0x1F2430),
                keyword: hex(0x6F3F99),
                string: hex(0x2B6D36),
                number: hex(0x8A5612),
                comment: hex(0x5A6270),
                function: hex(0x255B9C),
                ty: hex(0x0D698A),
                punctuation: hex(0x4B5262),
                added: hex(0x227942),
                removed: hex(0xB93829),
            },
        }
    }

    /// Returns the Penta "Dark Glass" theme: deep midnight slate surfaces (`#12151D` / `#151820`
    /// / `#1C202A` / `#242936`), crisp cool ink (`#ECEEF2`), hairline borders, Tern Cyan accent
    /// (`#1BA6E0`), and OKLCH-balanced semantic and syntax colors.
    pub fn penta_dark() -> Theme {
        let hex = Color::hex;
        let accent = hex(0x1BA6E0);
        let on_accent = on_fill(accent);
        Theme {
            scheme: Scheme::Dark,
            colors: Colors {
                page: hex(0x12151D),
                raised: hex(0x151820),
                sunken: hex(0x1C202A),
                overlay: hex(0x242936),
                text_strong: hex(0xECEEF2),
                text_body: hex(0xD0D4DC),
                text_muted: hex(0x9BA3B1),
                text_faint: hex(0x767F8E),
                on_accent,
                line: hex(0x252A36),
                line_strong: hex(0x343B4C),
                accent,
                accent_hover: hex(0x38BDF8),
                danger: hex(0xE86E5C),
                warning: hex(0xE0AE4F),
                success: hex(0x56C785),
                focus_ring: accent.with_alpha(0.55),
                selection: accent.with_alpha(0.16),
                misspelled: hex(0xE86E5C),
            },
            spacing: shared_spacing(),
            radii: shared_radii(),
            text: shared_type(),
            motion: shared_motion(),
            shadows: Shadows {
                low: Shadow::new(0.0, 1.0, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.24)),
                mid: Shadow::new(0.0, 6.0, 16.0, -3.0, Color::new(0.0, 0.0, 0.0, 0.45)),
                high: Shadow::new(0.0, 12.0, 24.0, -6.0, Color::new(0.0, 0.0, 0.0, 0.60)),
            },
            scrollbar: shared_scrollbar(
                Color::new(1.0, 1.0, 1.0, 0.14),
                Color::new(1.0, 1.0, 1.0, 0.28),
                Color::new(1.0, 1.0, 1.0, 0.04),
            ),
            control_shape: ControlShape::Default,
            gradient: None,
            prose: shared_prose(),
            code: Code {
                surface: hex(0x12151D),
                strip: hex(0x181C26),
                plain: hex(0xD8DCE4),
                keyword: hex(0xBF9CE3),
                string: hex(0x78C484),
                number: hex(0xD4A86A),
                comment: hex(0x8E97A6),
                function: hex(0x7FB4EA),
                ty: hex(0x5EC0DD),
                punctuation: hex(0x8E97A6),
                added: hex(0x56C785),
                removed: hex(0xE86E5C),
            },
        }
    }

    /// Returns the Penta theme for the given color scheme (`Kami Light` or `Dark Glass`).
    pub fn penta_for_scheme(scheme: Scheme) -> Theme {
        match scheme {
            Scheme::Light => Theme::penta_light(),
            Scheme::Dark => Theme::penta_dark(),
        }
    }

    /// Applies a mathematically concentric [`CornerStyle`] preset (`Sharp`, `Soft`, or `Round`).
    pub fn with_corners(mut self, style: CornerStyle) -> Theme {
        self.radii = match style {
            CornerStyle::Sharp => Radii {
                small: 2.0,
                medium: 4.0,
                large: 4.0,
                pill: 999.0,
            },
            CornerStyle::Soft => Radii {
                small: 4.0,
                medium: 6.0,
                large: 8.0,
                pill: 999.0,
            },
            CornerStyle::Round => Radii {
                small: 6.0,
                medium: 8.0,
                large: 12.0,
                pill: 999.0,
            },
        };
        self
    }

    /// Applies a [`ControlShape`] preset (`Default`, `Pill`, or `Box`).
    pub fn with_control_shape(mut self, shape: ControlShape) -> Theme {
        self.control_shape = shape;
        self
    }

    /// Applies a [`Density`] spacing preset (`Compact`, `Default`, or `Comfortable`).
    pub fn with_density(mut self, density: Density) -> Theme {
        self.spacing = match density {
            Density::Compact => Spacing {
                s1: 3.0,
                s2: 6.0,
                s3: 8.0,
                s4: 12.0,
                s5: 16.0,
                s6: 24.0,
                s7: 36.0,
                s8: 48.0,
            },
            Density::Default => shared_spacing(),
            Density::Comfortable => Spacing {
                s1: 4.0,
                s2: 10.0,
                s3: 16.0,
                s4: 20.0,
                s5: 28.0,
                s6: 36.0,
                s7: 52.0,
                s8: 68.0,
            },
        };
        self
    }

    /// The same theme with another accent. The text on it, its hover colour, the
    /// focus ring and the selection follow; the ring and the selection keep their
    /// transparency.
    pub fn with_accent(mut self, accent: Color) -> Theme {
        let accent = accent.with_alpha(1.0);
        let c = &mut self.colors;
        c.accent = accent;
        c.on_accent = on_fill(accent);
        c.accent_hover = hover_of(accent, c.on_accent);
        c.focus_ring = accent.with_alpha(c.focus_ring.a);
        c.selection = accent.with_alpha(c.selection.a);
        if self.gradient.is_some() {
            return self.with_gradient(None);
        }
        self
    }

    /// The same theme with its solid colours as gradients: fills of the accent run to `to`, or
    /// to the accent's neighbour on the colour wheel, and those of the tones to theirs. An end
    /// is held where the text on the fill stays readable. Set the accent first:
    /// [`Theme::with_accent`] goes back to the neighbour of the new one.
    pub fn with_gradient(mut self, to: Option<Color>) -> Theme {
        let c = &self.colors;
        let end = |from: Color, ink: Color| readable_end(from, neighbour(from), ink);
        self.gradient = Some(FillGradient {
            accent: readable_end(
                c.accent,
                to.map_or_else(|| neighbour(c.accent), |to| to.with_alpha(1.0)),
                c.on_accent,
            ),
            danger: end(c.danger, on_fill(c.danger)),
            warning: end(c.warning, on_fill(c.warning)),
            success: end(c.success, on_fill(c.success)),
        });
        self
    }

    /// Where a fill of `color` runs to, when it is one of the colours the theme makes gradients
    /// of, at any alpha. A colour on its way to one of them (a fill that is moving) runs part
    /// of the way, so that the gradient comes in with it.
    pub fn gradient_end(&self, color: Color) -> Option<Color> {
        let g = self.gradient?;
        if color.a <= 0.0 {
            return None;
        }
        let c = &self.colors;
        let (d, from, to) = [
            (c.accent, g.accent),
            (c.accent_hover, g.accent),
            (c.danger, g.danger),
            (c.warning, g.warning),
            (c.success, g.success),
        ]
        .into_iter()
        .map(|(from, to)| {
            let (r, g, b) = (color.r - from.r, color.g - from.g, color.b - from.b);
            ((r * r + g * g + b * b).sqrt(), from, to)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let colourful = from.r.max(from.g).max(from.b) - from.r.min(from.g).min(from.b) >= 0.2;
        // A grey accent is near the surfaces and the text: only itself will do.
        let reach = if colourful { 0.3 } else { 0.01 };
        let part = ((1.0 - d / reach) * 2.0).min(1.0);
        (part > 0.0).then(|| {
            let go = |v: f32, a: f32, b: f32| (v + (b - a) * part).clamp(0.0, 1.0);
            Color::new(
                go(color.r, from.r, to.r),
                go(color.g, from.g, to.g),
                go(color.b, from.b, to.b),
                color.a,
            )
        })
    }

    /// The same theme with every size of text, and the height of its lines, `scale` times what
    /// it is: for a person who asked the system for larger (or smaller) text. Lengths that are not
    /// text (spacing, radii) stay.
    pub fn with_text_scale(mut self, scale: f32) -> Theme {
        let by = |t: &mut TextSize| {
            t.size *= scale;
            t.line *= scale;
        };
        let ty = &mut self.text;
        for t in [&mut ty.xs, &mut ty.sm, &mut ty.md, &mut ty.lg, &mut ty.xl] {
            by(t);
        }
        ty.menu *= scale;
        ty.select *= scale;
        ty.tooltip *= scale;
        let p = &mut self.prose;
        for t in [
            &mut p.h1, &mut p.h2, &mut p.h3, &mut p.h4, &mut p.h5, &mut p.h6,
        ] {
            by(t);
        }
        if let Some(t) = p.cell_text.as_mut() {
            by(t);
        }
        self
    }

    /// The same theme with its text and its lines raised to a floor of contrast against the
    /// surfaces they are on: text to 7 (the AAA level), lines to 4.5, the ring of the focus to
    /// 3. A colour moves toward black or white, whichever the surfaces are further from, and no
    /// further than it has to; a colour that is above its floor is left as it is.
    pub fn more_contrast(mut self) -> Theme {
        let c = &mut self.colors;
        let surfaces = [c.page, c.raised, c.sunken, c.overlay];
        for t in [
            &mut c.text_strong,
            &mut c.text_body,
            &mut c.text_muted,
            &mut c.text_faint,
        ] {
            *t = raise(*t, &surfaces, 7.0);
        }
        for l in [&mut c.line, &mut c.line_strong] {
            let a = l.a;
            *l = raise(l.with_alpha(1.0), &surfaces, 4.5).with_alpha(a.max(0.9));
        }
        c.accent = raise(c.accent.with_alpha(1.0), &surfaces, 4.5);
        c.on_accent = on_fill(c.accent);
        c.accent_hover = hover_of(c.accent, c.on_accent);
        for tone in [&mut c.danger, &mut c.warning, &mut c.success] {
            *tone = raise(tone.with_alpha(1.0), &surfaces, 4.5);
        }
        let ring = c.focus_ring.a;
        c.focus_ring =
            raise(c.focus_ring.with_alpha(1.0), &surfaces, 3.0).with_alpha(ring.max(0.9));
        // The floor is for one colour, so the fills are one colour.
        self.gradient = None;
        self
    }

    /// `a` at 0, `b` at 1 and every colour and number in between moved by `t`.
    /// Names and the scheme switch halfway. `t` outside 0 to 1 is held at the ends.
    pub fn mix(a: &Theme, b: &Theme, t: f32) -> Theme {
        if t <= 0.0 {
            a.clone()
        } else if t >= 1.0 {
            b.clone()
        } else {
            a.blend(b, t)
        }
    }
}
