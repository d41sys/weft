//! [`InputShell`]: the one frame round a field. A [`TextInput`](crate::TextInput), a
//! [`Textarea`](crate::Textarea), a [`Combobox`](crate::Combobox), a
//! [`ColorInput`](crate::ColorInput), a [`NumberInput`](crate::NumberInput), the date and time
//! fields and a [`TagInput`](crate::TagInput) sit in it, and their inner buttons are
//! [`IconButton`](crate::IconButton)s of [`InputSize::action`], nested by the kit's one
//! [`Inset`]. Its pictures (a leading icon, a trailing one, a chevron) sit in boxes of the
//! same size at the [`Inset`], and what is typed is as far from a picture as the picture is
//! from the frame's edge: measured to the first drawn glyph of a text, and to the box drawn round
//! a segment. A field with no picture, one of several lines and a cell of muted words start
//! their text where the picture would start ([`InputSize::pad_x`]), so the first thing drawn
//! in every field stands on one edge.

use weft::{
    Align, Builtin, Color, Cx, Edges, El, FIELD_TEXT_INSET, Key, Role, Theme, el, icon, row, text,
};

use crate::button::ButtonSize;
use crate::look::{FieldLine, Inset, input_font_size};

/// How high a field is: `32` / `36` / `40` px, the heights of the buttons of the same names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputSize {
    /// Compact 32 px field.
    Small,
    /// Standard 36 px field.
    #[default]
    Medium,
    /// Generous 40 px field.
    Large,
}

impl InputSize {
    /// The height of the field in px.
    pub fn height(self) -> f32 {
        match self {
            InputSize::Small => 32.0,
            InputSize::Medium => 36.0,
            InputSize::Large => 40.0,
        }
    }

    /// [`InputSize::height`], higher where large text needs it: the buttons inside grow with
    /// their words, and the [`Inset`] round them stays.
    pub(crate) fn resolved_height(self, t: &Theme) -> f32 {
        self.action().resolved_height(t) + 2.0 * Inset::GAP
    }

    /// The size of the buttons inside a field of this size: as high as the field less the
    /// [`Inset::GAP`] above and below, so they sit at the kit's one inset.
    pub fn action(self) -> ButtonSize {
        match self {
            InputSize::Small => ButtonSize::XSmall,
            InputSize::Medium => ButtonSize::Compact,
            InputSize::Large => ButtonSize::Small,
        }
    }

    /// From the inner side of the frame's 1 px line to the text of a field with no picture:
    /// where the picture of an [`adornment`](Self::adornment) starts.
    pub(crate) fn pad_x(self) -> f32 {
        match self {
            InputSize::Small => 8.0,
            InputSize::Medium => 10.0,
            InputSize::Large => 12.0,
        }
    }

    /// A picture inside a field of this size, in a box of [`InputSize::action`] that the
    /// field sets at its [`Inset`], as it does a button: a leading icon, a trailing one, the
    /// chevron of a list.
    pub(crate) fn adornment<S: 'static>(self, t: &Theme, glyph: Builtin, color: Color) -> El<S> {
        let action = self.action();
        let side = action.resolved_height(t);
        row()
            .size(side, side)
            .shrink(0.0)
            .align_self(Align::Center)
            .center()
            .child(icon(glyph).size(action.glyph()).color(color).el())
    }

    /// How far in from its [`adornment`](Self::adornment)'s box the picture sits: a box at
    /// the [`Inset`] puts its picture this much further from the frame's edge.
    pub(crate) fn picture_margin(self, t: &Theme) -> f32 {
        let action = self.action();
        (action.resolved_height(t) - action.glyph()) / 2.0
    }

    /// The size of the typed text in a field of this size.
    pub(crate) fn text_size(self, t: &Theme) -> f32 {
        match self {
            InputSize::Small => (input_font_size(t) - 0.5).max(11.0),
            InputSize::Medium => input_font_size(t),
            InputSize::Large => input_font_size(t) + 1.0,
        }
    }
}

/// The room above and below the text of a [`InputShell::multiline`] frame, inside its line: a
/// medium field's room at the sides, so the first line is as far from the top as from the start.
pub(crate) const MULTILINE_PAD_Y: f32 = 10.0;

/// The frame of a field: its height, its fill, its line, its corners, and its slots: a cell and
/// a picture before what is typed, buttons and cells after it. It is sunken when read only or
/// disabled, and dimmed when disabled.
///
/// The focus has two looks. Reached from the keyboard ([`Cx::focus_visible`]), the line is a
/// 2 px accent ring inside the frame, at once, so a person moving by keys sees where they are.
/// Pressed into, or once typing starts, there is no ring: the line deepens one step at the same
/// width and the caret shows where the text goes. Under the pointer the line deepens the same
/// step. An invalid value keeps the danger line in every state. Cells sit flush with the edges,
/// clipped to the frame's inner corners, so their corners are concentric with the frame and the
/// line is drawn over them. It is as wide as what is in it; a field that fills its
/// row says `.w_full()` on what `build` returns. What is typed, and the keys and handlers, are the
/// field's own: it puts them in with [`InputShell::child`] and on the element `build` returns.
pub struct InputShell<S> {
    key: Option<Key>,
    role: Option<Role>,
    label: Option<String>,
    size: InputSize,
    focused: bool,
    inner_focus: bool,
    invalid: bool,
    disabled: bool,
    read_only: bool,
    multiline: bool,
    pad: Option<(f32, f32)>,
    pad_y: Option<f32>,
    gap: f32,
    text_inset: f32,
    segments: bool,
    leading: Option<Leading<S>>,
    lead: Option<El<S>>,
    prefix: Option<String>,
    suffix: Option<String>,
    body: Vec<El<S>>,
    trailing: Vec<El<S>>,
    chevron: bool,
    addon: Option<El<S>>,
}

impl<S: 'static> Default for InputShell<S> {
    fn default() -> Self {
        InputShell::new()
    }
}

impl<S: 'static> InputShell<S> {
    /// An empty medium frame.
    pub fn new() -> InputShell<S> {
        InputShell {
            key: None,
            role: None,
            label: None,
            size: InputSize::Medium,
            focused: false,
            inner_focus: false,
            invalid: false,
            disabled: false,
            read_only: false,
            multiline: false,
            pad: None,
            pad_y: None,
            gap: 6.0,
            text_inset: FIELD_TEXT_INSET,
            segments: false,
            leading: None,
            lead: None,
            prefix: None,
            suffix: None,
            body: Vec::new(),
            trailing: Vec::new(),
            chevron: false,
            addon: None,
        }
    }

    /// Sets the key of the frame.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// The role of the frame for tools (`Group` for a field of several parts, `ComboBox`).
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// The name of the frame for tools.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Sets the height ([`InputSize::Medium`] unless told otherwise).
    pub fn size(mut self, size: InputSize) -> Self {
        self.size = size;
        self
    }

    /// The field has the focus: a ring when the keyboard brought it, a deeper line otherwise.
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    /// What is inside shows where the focus is (the active cell of a code, the chosen segment of
    /// a date), so the frame draws no ring for the keyboard, only the deeper line.
    pub fn inner_focus(mut self, on: bool) -> Self {
        self.inner_focus = on;
        self
    }

    /// The value is not valid: the line is the danger colour (2 px while the focus shows).
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// The field takes no input: sunken and dimmed.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// The value can be read and copied, not changed: sunken.
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    /// The frame grows with what is in it (a text area, tags that wrap), from the height of its
    /// size up, with room above and below.
    pub fn multiline(mut self, on: bool) -> Self {
        self.multiline = on;
        self
    }

    /// The room before and after what is in the frame, in px (where a plain text field starts
    /// its text, unless told otherwise). An end with an adornment (a leading picture, buttons,
    /// the chevron) always takes the [`Inset`].
    pub fn pad_x(mut self, start: f32, end: f32) -> Self {
        self.pad = Some((start, end));
        self
    }

    /// The room above and below what is in a [`InputShell::multiline`] frame, in px, inside its
    /// line ([`MULTILINE_PAD_Y`] unless told otherwise).
    pub fn pad_y(mut self, px: f32) -> Self {
        self.pad_y = Some(px);
        self
    }

    /// The room between the parts of what is typed (6 px unless told otherwise). An adornment
    /// is [`Inset::GAP`] from them whatever this is.
    pub fn gap(mut self, px: f32) -> Self {
        self.gap = px;
        self
    }

    /// How far in from its own box what is typed draws its first glyph:
    /// [`FIELD_TEXT_INSET`] for a text field (unless told otherwise), `0` for words or chips
    /// drawn at their edge. The frame moves what is typed by it, so the drawn text, not its
    /// box, keeps the field's insets.
    pub fn text_inset(mut self, px: f32) -> Self {
        self.text_inset = px;
        self
    }

    /// What is typed is a row of segments, each a box drawn round its digits at the
    /// [`Inset`]. A picture is as far from the nearest segment's box as from the frame's edge;
    /// with no picture, the first box and the last sit at the inset from their ends, as they do
    /// from the top and the bottom.
    pub fn segments(mut self) -> Self {
        self.text_inset = Inset::GAP;
        self.segments = true;
        self
    }

    /// A muted picture before what is typed, in a box of [`InputSize::action`] at the
    /// [`Inset`], so it is as far from the start edge as from the text. Keyed
    /// `<key>:leading` when the frame has a key.
    pub fn leading_icon(mut self, glyph: Builtin) -> Self {
        self.leading = Some(Leading::Icon(glyph));
        self
    }

    /// An element of the app's before what is typed (a swatch), at the [`Inset`] from the
    /// start edge and from the text, as a trailing button is at the end.
    pub fn leading(mut self, el: El<S>) -> Self {
        self.leading = Some(Leading::El(Box::new(el)));
        self
    }

    /// An element of the app's on a cell of its own at the start edge, set off by a line (a
    /// scrub handle, a unit picker). The cell is the frame's height and centres it; it brings
    /// its own fill and padding, and one that says `.h_full()` fills the cell.
    pub fn lead(mut self, el: El<S>) -> Self {
        self.lead = Some(el);
        self
    }

    /// Muted words on a sunken cell before the field (`https://`, `@`).
    pub fn prefix(mut self, words: impl Into<String>) -> Self {
        self.prefix = Some(words.into());
        self
    }

    /// Muted words on a sunken cell after the field (`.dev`, `USD`).
    pub fn suffix(mut self, words: impl Into<String>) -> Self {
        self.suffix = Some(words.into());
        self
    }

    /// Appends what is typed, or a part of it.
    pub fn child(mut self, el: El<S>) -> Self {
        self.body.push(el);
        self
    }

    /// Appends a button (an [`IconButton`](crate::IconButton) or a [`Button`](crate::Button) of
    /// [`InputSize::action`]) or a picture after what is typed. The frame rounds it by the
    /// [`Inset`], so its corners are concentric with the frame's; buttons after one another sit
    /// as far apart as they sit from the frame's line.
    pub fn trailing(mut self, el: El<S>) -> Self {
        self.trailing.push(el);
        self
    }

    /// Ends the frame with the chevron of the list it opens, pointing down, centred in a box of
    /// [`InputSize::action`] that sits at the [`Inset`] like a trailing button, so it is as far
    /// from the end as from the top and the bottom. Keyed `<key>:chevron` when the frame has a
    /// key.
    pub fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }

    /// An element of the app's after the suffix, set off by a line (a copy button, a unit
    /// picker), nested by the [`Inset`] like a trailing button.
    pub fn addon(mut self, el: El<S>) -> Self {
        self.addon = Some(el);
        self
    }

    /// Builds the frame element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let live = !self.disabled;
        // The ring is for the keyboard only; a press or typing gets the deeper line. A keyed
        // shell shows it only while the focus is inside it, so one held focused (a scrub, a
        // demo) shows no ring for a focus elsewhere.
        let ring = live
            && self.focused
            && !self.inner_focus
            && cx.focus_visible()
            && self
                .key
                .as_ref()
                .is_none_or(|k| cx.focus_within(k.as_str()));
        let line = FieldLine::new(t, live, self.focused, ring, self.inner_focus, self.invalid);
        // A wider line takes its room from the padding, so nothing inside moves.
        let give = line.give();
        let fill = if self.disabled || self.read_only {
            c.sunken
        } else {
            c.raised
        };
        let h = self.size.resolved_height(t);
        let nest = Inset::control(t, !self.multiline);
        let pad_x = (self.size.pad_x() - self.text_inset).max(0.0);
        let starts_nested = self.leading.is_some();
        let ends_nested = !self.trailing.is_empty() || self.chevron;
        let pad_x = if self.segments { nest.pad(1.0) } else { pad_x };
        let (pad_start, pad_end) = self.pad.unwrap_or((pad_x, pad_x));
        // An adornment sits at the inset whatever room the field asks for, and what is typed
        // draws as far from the picture in it as the picture is from the frame's edge.
        let pad_start = if starts_nested {
            nest.pad(1.0)
        } else {
            pad_start
        };
        let pad_end = if ends_nested { nest.pad(1.0) } else { pad_end };
        // A segment's box is drawn, so a picture keeps its distance to the box.
        let to_content = content_gap(if self.segments { 0.0 } else { self.text_inset });
        let pad_y = if self.multiline {
            self.pad_y.unwrap_or(MULTILINE_PAD_Y) - give
        } else {
            0.0
        };
        let text_size = self.size.text_size(t);
        let align = if self.multiline {
            Align::Start
        } else {
            Align::Center
        };

        let mut inner = row()
            .align(align)
            .pad_edges(Edges {
                top: pad_y,
                right: 0.0,
                bottom: pad_y,
                left: 0.0,
            })
            .pad_start((pad_start - give).max(0.0))
            .pad_end((pad_end - give).max(0.0));
        let adorned = starts_nested || ends_nested;
        if adorned {
            // Adornments are one inset from the drawn text; its parts keep their own gap.
            inner = inner.gap(to_content);
            if let Some(leading) = self.leading {
                inner = inner.child(match leading {
                    Leading::Icon(glyph) => {
                        let mut picture = self.size.adornment(t, glyph, c.text_muted);
                        if let Some(k) = &self.key {
                            picture = picture.key(format!("{}:leading", k.as_str()));
                        }
                        picture
                    }
                    Leading::El(el) => (*el).shrink(0.0),
                });
            }
            let mut body = row()
                .align(align)
                .gap(self.gap)
                .grow(1.0)
                .min_w(0.0)
                .children(self.body);
            if !self.multiline {
                body = body.h_full();
            }
            if let Some(k) = &self.key {
                body = body.key(format!("{}:body", k.as_str()));
            }
            inner = inner.child(body);
        } else {
            inner = inner.gap(self.gap).children(self.body);
        }
        let mut trailing: Vec<El<S>> = self
            .trailing
            .into_iter()
            .map(|button| button.radius(nest.radius))
            .collect();
        if self.chevron {
            let mut chevron = self.size.adornment(t, Builtin::ChevronDown, c.text_muted);
            if let Some(k) = &self.key {
                chevron = chevron.key(format!("{}:chevron", k.as_str()));
            }
            trailing.push(chevron);
        }
        // Buttons after one another sit as far apart as from the line, so the room round each
        // is the same on every side.
        inner = if trailing.len() > 1 {
            inner.child(
                row()
                    .shrink(0.0)
                    .align(Align::Center)
                    .gap(nest.pad(1.0))
                    .children(trailing),
            )
        } else {
            inner.children(trailing)
        };

        let has_cells = self.lead.is_some()
            || self.prefix.is_some()
            || self.suffix.is_some()
            || self.addon.is_some();
        let mut frame = if has_cells {
            let rule = || el().w(1.0).h_full().shrink(0.0).fill(c.line);
            let cell = |words: String| {
                row()
                    .h_full()
                    .shrink(0.0)
                    .pad_xy(self.size.pad_x(), 0.0)
                    .fill(c.sunken)
                    .center()
                    .child(text(words).font_size(text_size).color(c.text_muted))
            };
            let mut frame = row().align(Align::Center).clip();
            if let Some(lead) = self.lead {
                frame = frame
                    .child(row().h_full().shrink(0.0).align(Align::Center).child(lead))
                    .child(rule());
            }
            if let Some(p) = self.prefix {
                frame = frame.child(cell(p)).child(rule());
            }
            frame = frame.child(inner.grow(1.0).min_w(0.0).h_full());
            let has_suffix = self.suffix.is_some();
            if let Some(sfx) = self.suffix {
                frame = frame.child(rule()).child(cell(sfx));
            }
            if let Some(extra) = self.addon {
                if has_suffix {
                    frame = frame.child(rule());
                }
                frame = frame.child(
                    row()
                        .pad_xy(nest.pad(1.0), 0.0)
                        .center()
                        .child(extra.radius(nest.radius)),
                );
            }
            frame
        } else {
            inner
        };
        if self.multiline {
            frame = frame.min_h(h);
        } else {
            frame = frame.h(h);
        }
        frame = line
            .on(t, frame.fill(fill).radius(nest.outer()))
            .press_to_field();
        if let Some(k) = self.key {
            frame = frame.key(k);
        }
        if let Some(r) = self.role {
            // A shell with a role is the control tools see: it tells them its value is refused.
            frame = frame.role(r).invalid(self.invalid);
        }
        if let Some(l) = self.label {
            frame = frame.label(l);
        }
        if self.disabled {
            frame = frame.disabled(true).opacity(0.55);
        }
        frame
    }
}

/// The room between an adornment's box at the [`Inset`] and what is typed, which draws its text
/// `text_inset` px into its own box: the picture is then as far from the drawn text as from
/// the frame's edge.
pub(crate) fn content_gap(text_inset: f32) -> f32 {
    (Inset::GAP - text_inset).max(0.0)
}

/// What sits before what is typed: a picture of the kit's, or an element of the app's.
enum Leading<S> {
    Icon(Builtin),
    El(Box<El<S>>),
}
