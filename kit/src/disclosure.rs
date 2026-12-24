//! [`Disclosure`]: the one header row that opens and closes a section, as the header of an
//! accordion item, a collapsible, a section of an inspector or of a sidebar.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Family, Key, Role, col, icon, row, text};

use crate::look::shimmer_text;
use crate::look::{Action, disclosure_chevron, held, hover, pressable, quick};

/// How big a [`Disclosure`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisclosureSize {
    /// A small, quiet title with a little room round it: a section of a sidebar or an
    /// inspector.
    Small,
    /// At least 36 px with the title in the body size: the header of a card or an accordion
    /// item.
    #[default]
    Medium,
}

/// A pressable header row with a chevron that turns as its section opens and closes, a title,
/// and if it has them a picture, a line under the title and things at its end (a tag, a count).
/// Tools hear it as a button that is expanded or not; Space and Enter press it, and the ring
/// shows while the keyboard has the focus. The owner draws the section and flips `expanded`.
pub struct Disclosure<S> {
    key: Key,
    title: String,
    expanded: bool,
    size: DisclosureSize,
    glyph: Option<Builtin>,
    subtitle: Option<String>,
    detail: Option<String>,
    detail_family: Family,
    single_line: bool,
    live: bool,
    trailing: Vec<El<S>>,
    disabled: bool,
    on_press: Option<Action<S>>,
}

/// Where the title of a [`DisclosureSize::Medium`] header with an icon starts, from the row's
/// start: what sits under the header (the body of a transcript row) lines up with it there.
pub(crate) fn disclosure_gutter(t: &weft::Theme) -> f32 {
    disclosure_glyph_start(t) + GLYPH + t.spacing.s2
}

/// Where the icon of a [`DisclosureSize::Medium`] header starts, past the chevron: a row of
/// the same list with no chevron (a plan, an error, a status) puts its icon here, so the icons
/// and the titles of every row stand in two columns.
pub(crate) fn disclosure_glyph_start(t: &weft::Theme) -> f32 {
    t.spacing.s3 + CHEVRON + t.spacing.s2
}

/// The height of a one-line [`DisclosureSize::Medium`] header: its title's line and `s2` over
/// and under it. A row of the same list with no chevron is as high.
pub(crate) fn disclosure_row_h(t: &weft::Theme) -> f32 {
    t.text.sm.line + 2.0 * t.spacing.s2
}

/// The chevron and the icon of a [`DisclosureSize::Medium`] header.
const CHEVRON: f32 = 14.0;
const GLYPH: f32 = 14.0;

impl<S: 'static> Disclosure<S> {
    /// A header named `title` for a section that is open when `expanded`. Its chevron is keyed
    /// `<key>:chevron`.
    pub fn new(key: impl Into<Key>, title: impl Into<String>, expanded: bool) -> Disclosure<S> {
        Disclosure {
            key: key.into(),
            title: title.into(),
            expanded,
            size: DisclosureSize::default(),
            glyph: None,
            subtitle: None,
            detail: None,
            detail_family: Family::Mono,
            single_line: false,
            live: false,
            trailing: Vec::new(),
            disabled: false,
            on_press: None,
        }
    }

    /// Sets the size ([`DisclosureSize::Medium`] unless told otherwise).
    pub fn size(mut self, size: DisclosureSize) -> Self {
        self.size = size;
        self
    }

    /// A picture between the chevron and the title.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// A quiet line under the title.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// Quiet words in the code type on the title's line, after it and cut where the row ends:
    /// what the title is about (the file a tool read, the command it ran).
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// The type of the [`Disclosure::detail`]: the code type unless told otherwise, the body
    /// type for words (the step being worked on).
    pub fn detail_family(mut self, family: Family) -> Self {
        self.detail_family = family;
        self
    }

    /// The title on one line, cut with an ellipsis where the row ends: a summary.
    pub fn single_line(mut self, on: bool) -> Self {
        self.single_line = on;
        self
    }

    /// The title is being worked on: a band of light crosses it, over and over, on one line.
    pub fn live(mut self, on: bool) -> Self {
        self.live = on;
        self
    }

    /// Appends an element to the end of the row, after the title.
    pub fn trailing(mut self, el: El<S>) -> Self {
        self.trailing.push(el);
        self
    }

    /// Takes no press when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs when the header is pressed; the owner flips `expanded`.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the header element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let small = self.size == DisclosureSize::Small;
        let (glyph, title_size, title_ink) = if small {
            (12.0, t.text.xs.size, c.text_muted)
        } else {
            (14.0, t.text.sm.size, c.text_strong)
        };
        let label = match &self.detail {
            Some(d) => format!("{} {d}", self.title),
            None => self.title.clone(),
        };
        let mut head = row()
            .key(self.key.clone())
            .role(Role::Button)
            .label(label)
            .expanded(self.expanded)
            .w_full()
            .align(Align::Center)
            .animate(quick(t))
            .child(
                disclosure_chevron(self.expanded, glyph, c.text_muted)
                    .key(format!("{}:chevron", self.key)),
            );
        head = if small {
            head.gap(6.0)
                .pad_xy(t.spacing.s2, t.spacing.s1)
                .radius(t.radii.small)
        } else {
            head.min_h(36.0)
                .gap(t.spacing.s2)
                .pad_xy(t.spacing.s3, t.spacing.s2)
        };
        if let Some(g) = self.glyph {
            head = head.child(icon(g).size(GLYPH).color(c.text_muted).el().shrink(0.0));
        }
        let title: El<S> = if self.live {
            shimmer_text(
                cx,
                Key::from(format!("{}:title", self.key)),
                &self.title,
                Family::Text,
                title_size,
                t.text.weight.semibold,
                title_ink,
            )
        } else {
            let title = text(self.title)
                .font_size(title_size)
                .weight(t.text.weight.semibold)
                .color(title_ink);
            if self.single_line {
                title.max_lines(1).tooltip_when_cut().min_w(0.0)
            } else {
                title
            }
        };
        head = match (self.subtitle, self.detail) {
            (Some(sub), _) => head.child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(title)
                    .child(text(sub).font_size(t.text.xs.size).color(c.text_muted)),
            ),
            (None, Some(detail)) => head.child(title.shrink(0.0)).child(
                text(detail)
                    .family(self.detail_family)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .max_lines(1)
                    .tooltip_when_cut()
                    .grow(1.0)
                    .min_w(0.0)
                    .a11y_hidden(true),
            ),
            (None, None) => head.child(title.grow(1.0)),
        };
        head = head.children(self.trailing);
        if !self.disabled {
            head = head.hover_fill(hover(t)).pressed_fill(held(t));
            if let Some(f) = self.on_press {
                head = head.on_press_with(move |s, a| f(s, a));
            }
        }
        pressable(t, head, self.disabled)
    }
}
