//! [`Flex`]: the one-axis layout box with Once UI's props: a direction that may change per
//! [`Breakpoint`], alignment by side rather than by axis, and spacing, surface, border, radius
//! and elevation from the theme's tokens ([`Space`], [`Surface`], [`Corner`], [`Elevation`]).

use weft::{Align, Cx, El, Justify, Key, Role, Theme, col, row, wrap_row};

use crate::breakpoint::{Breakpoint, Layout, Responsive};
use crate::choice::Tone;
use crate::look::tone_tint;

/// A step of the theme's spacing scale (`t.spacing.s1` to `s8`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Space {
    /// No room.
    #[default]
    None,
    /// 4 px on the default scale.
    S1,
    /// 8 px.
    S2,
    /// 12 px.
    S3,
    /// 16 px.
    S4,
    /// 24 px.
    S5,
    /// 32 px.
    S6,
    /// 48 px.
    S7,
    /// 64 px.
    S8,
}

impl Space {
    /// The step in logical px in theme `t`.
    pub fn px(self, t: &Theme) -> f32 {
        let s = &t.spacing;
        match self {
            Space::None => 0.0,
            Space::S1 => s.s1,
            Space::S2 => s.s2,
            Space::S3 => s.s3,
            Space::S4 => s.s4,
            Space::S5 => s.s5,
            Space::S6 => s.s6,
            Space::S7 => s.s7,
            Space::S8 => s.s8,
        }
    }
}

/// What a box is filled with, from the theme's surfaces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    /// No fill: what is behind shows.
    #[default]
    None,
    /// The page.
    Page,
    /// A raised surface: a card, a panel.
    Raised,
    /// A sunken well.
    Sunken,
    /// The surface of what floats: a menu, a popover.
    Overlay,
    /// The wash of a tone.
    Tone(Tone),
}

impl Surface {
    /// The colour of the surface in theme `t`; `None` for no fill.
    pub fn color(self, t: &Theme) -> Option<weft::Color> {
        let c = &t.colors;
        match self {
            Surface::None => None,
            Surface::Page => Some(c.page),
            Surface::Raised => Some(c.raised),
            Surface::Sunken => Some(c.sunken),
            Surface::Overlay => Some(c.overlay),
            Surface::Tone(tone) => Some(tone_tint(t, tone)),
        }
    }
}

/// How round the corners of a box are, from the theme's radii.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corner {
    /// Square.
    #[default]
    None,
    /// The small radius.
    Small,
    /// The medium radius.
    Medium,
    /// The large radius.
    Large,
    /// Ends as round as the box is short.
    Pill,
}

impl Corner {
    /// The radius in logical px in theme `t`.
    pub fn px(self, t: &Theme) -> f32 {
        match self {
            Corner::None => 0.0,
            Corner::Small => t.radii.small,
            Corner::Medium => t.radii.medium,
            Corner::Large => t.radii.large,
            Corner::Pill => t.radii.pill,
        }
    }
}

/// How far a box stands off what is under it, from the theme's shadows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Elevation {
    /// Flat.
    #[default]
    None,
    /// A low shadow.
    Low,
    /// A middle shadow.
    Mid,
    /// A high shadow.
    High,
}

/// Which way the children of a [`Flex`] run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlexAxis {
    /// Side by side, from the leading edge.
    #[default]
    Row,
    /// One under another.
    Column,
}

/// Where the children of a [`Flex`] sit along one side of it, whichever way they run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// At the start: the leading edge, or the top.
    #[default]
    Start,
    /// In the middle.
    Center,
    /// At the end: the trailing edge, or the bottom.
    End,
    /// Stretched across (across the run only; along it, the same as `Start`).
    Stretch,
    /// The room left shared out between the children (along the run only).
    Between,
    /// The room left shared out round each child (along the run only).
    Around,
    /// The room left shared out evenly, ends too (along the run only).
    Evenly,
}

impl Place {
    fn justify(self) -> Justify {
        match self {
            Place::Start | Place::Stretch => Justify::Start,
            Place::Center => Justify::Center,
            Place::End => Justify::End,
            Place::Between => Justify::SpaceBetween,
            Place::Around => Justify::SpaceAround,
            Place::Evenly => Justify::SpaceEvenly,
        }
    }

    fn align(self) -> Align {
        match self {
            Place::Center => Align::Center,
            Place::End => Align::End,
            Place::Stretch => Align::Stretch,
            Place::Start | Place::Between | Place::Around | Place::Evenly => Align::Start,
        }
    }
}

/// A box that lays its children out along one axis (Once UI's `Flex`), with every value from the
/// theme's tokens. Its direction, spacing and whether it shows may change at a [`Breakpoint`] of
/// the window (or of the width given to [`Flex::width_hint`]); its alignment is said by side
/// (`horizontal`, `vertical`), so a box that turns from a row into a column keeps its children
/// where they were meant to be.
pub struct Flex<S> {
    key: Option<Key>,
    role: Option<Role>,
    label: Option<String>,
    axis: Responsive<FlexAxis>,
    horizontal: Place,
    vertical: Place,
    wrap: bool,
    gap: Responsive<Space>,
    pad_x: Responsive<Space>,
    pad_y: Responsive<Space>,
    surface: Surface,
    border: bool,
    corner: Corner,
    elevation: Elevation,
    fill_width: bool,
    fill_height: bool,
    max_width: Option<f32>,
    hidden: Responsive<bool>,
    width_hint: Option<f32>,
    children: Vec<El<S>>,
}

impl<S: 'static> Flex<S> {
    /// A box whose children run along `axis`.
    pub fn new(axis: FlexAxis) -> Flex<S> {
        Flex {
            key: None,
            role: None,
            label: None,
            axis: Responsive::new(axis),
            horizontal: Place::Start,
            vertical: Place::Start,
            wrap: false,
            gap: Responsive::new(Space::None),
            pad_x: Responsive::new(Space::None),
            pad_y: Responsive::new(Space::None),
            surface: Surface::None,
            border: false,
            corner: Corner::None,
            elevation: Elevation::None,
            fill_width: false,
            fill_height: false,
            max_width: None,
            hidden: Responsive::new(false),
            width_hint: None,
            children: Vec::new(),
        }
    }

    /// A box whose children run side by side (Once UI's `Row`).
    pub fn row() -> Flex<S> {
        Flex::new(FlexAxis::Row)
    }

    /// A box whose children run one under another (Once UI's `Column`).
    pub fn column() -> Flex<S> {
        Flex::new(FlexAxis::Column)
    }

    /// Sets the element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// The role tools hear the box as (a plain group of nothing by default).
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// The name tools hear for the box.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// The children run along `axis` at `band` and narrower (a row that stacks into a column on
    /// a phone is `Flex::row().axis_at(Breakpoint::S, FlexAxis::Column)`).
    pub fn axis_at(mut self, band: Breakpoint, axis: FlexAxis) -> Self {
        self.axis = self.axis.at(band, axis);
        self
    }

    /// Where the children sit across the width of the box.
    pub fn horizontal(mut self, place: Place) -> Self {
        self.horizontal = place;
        self
    }

    /// Where the children sit across the height of the box.
    pub fn vertical(mut self, place: Place) -> Self {
        self.vertical = place;
        self
    }

    /// The children sit in the middle both ways.
    pub fn center(self) -> Self {
        self.horizontal(Place::Center).vertical(Place::Center)
    }

    /// Children that do not fit go on to another line (a row) instead of shrinking.
    pub fn wrap(mut self, on: bool) -> Self {
        self.wrap = on;
        self
    }

    /// The room between the children.
    pub fn gap(mut self, space: impl Into<Responsive<Space>>) -> Self {
        self.gap = space.into();
        self
    }

    /// The room inside, all four sides.
    pub fn pad(self, space: impl Into<Responsive<Space>>) -> Self {
        let space = space.into();
        self.pad_x(space).pad_y(space)
    }

    /// The room inside, at the leading and trailing edges.
    pub fn pad_x(mut self, space: impl Into<Responsive<Space>>) -> Self {
        self.pad_x = space.into();
        self
    }

    /// The room inside, at the top and bottom.
    pub fn pad_y(mut self, space: impl Into<Responsive<Space>>) -> Self {
        self.pad_y = space.into();
        self
    }

    /// What the box is filled with (nothing by default).
    pub fn surface(mut self, surface: Surface) -> Self {
        self.surface = surface;
        self
    }

    /// A hairline round the box in the theme's line colour.
    pub fn border(mut self, on: bool) -> Self {
        self.border = on;
        self
    }

    /// How round its corners are.
    pub fn corner(mut self, corner: Corner) -> Self {
        self.corner = corner;
        self
    }

    /// How far it stands off what is under it.
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// The box takes the whole width of what it is in.
    pub fn fill_width(mut self) -> Self {
        self.fill_width = true;
        self
    }

    /// The box takes the whole height of what it is in.
    pub fn fill_height(mut self) -> Self {
        self.fill_height = true;
        self
    }

    /// The box is never wider than `px`: the usual way to hold a column of text to a measure.
    pub fn max_width(mut self, px: f32) -> Self {
        self.max_width = Some(px.max(0.0));
        self
    }

    /// The box is left out at `band` and narrower.
    pub fn hide_at(mut self, band: Breakpoint) -> Self {
        self.hidden = self.hidden.at(band, true);
        self
    }

    /// The width the breakpoints are measured against, in logical px: the box's own when the app
    /// knows it (a pane of a split). The window's by default.
    pub fn width_hint(mut self, px: f32) -> Self {
        self.width_hint = Some(px);
        self
    }

    /// Appends a child.
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    /// Appends children.
    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.children.extend(children);
        self
    }

    /// Builds the box. Left out at a band where it is hidden: an empty element of no size.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let band = Layout::of_hint(cx, self.width_hint).breakpoint();
        let mut out = if self.hidden.resolve(band) {
            weft::el()
        } else {
            let axis = self.axis.resolve(band);
            let (justify, align) = match axis {
                FlexAxis::Row => (self.horizontal.justify(), self.vertical.align()),
                FlexAxis::Column => (self.vertical.justify(), self.horizontal.align()),
            };
            let base = match (axis, self.wrap) {
                (FlexAxis::Row, true) => wrap_row().line_gap(self.gap.resolve(band).px(t)),
                (FlexAxis::Row, false) => row(),
                (FlexAxis::Column, _) => col(),
            };
            let mut b = base
                .justify(justify)
                .align(align)
                .gap(self.gap.resolve(band).px(t))
                .pad_xy(
                    self.pad_x.resolve(band).px(t),
                    self.pad_y.resolve(band).px(t),
                )
                .children(self.children);
            if let Some(fill) = self.surface.color(t) {
                b = b.fill(fill);
            }
            if self.border {
                b = b.border(1.0, t.colors.line);
            }
            if self.corner != Corner::None {
                b = b.radius(self.corner.px(t));
            }
            b = match self.elevation {
                Elevation::None => b,
                Elevation::Low => b.shadow(t.shadows.low),
                Elevation::Mid => b.shadow(t.shadows.mid),
                Elevation::High => b.shadow(t.shadows.high),
            };
            if self.fill_width {
                b = b.w_full();
            }
            if self.fill_height {
                b = b.h_full();
            }
            if let Some(w) = self.max_width {
                b = b.max_w(w);
            }
            if let Some(role) = self.role {
                b = b.role(role);
            }
            if let Some(words) = self.label {
                b = b.label(words);
            }
            b
        };
        if let Some(k) = self.key {
            out = out.key(k);
        }
        out
    }
}
