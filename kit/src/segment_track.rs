//! [`SegmentTrack`]: the one strip of pill segments in a sunken track, the chosen one raised, side
//! by side or stacked. A [`Segmented`](crate::Segmented) control and [`Tabs`](crate::Tabs) in
//! their pill style are built on it; each says what its segments are for tools and which keys
//! walk them.

use weft::{Builtin, Color, Cx, El, Justify, Key, Role, col, el, icon, row, text};

use crate::breakpoint::is_narrow;
use crate::button::ButtonSize;
use crate::choice::Tone;
use crate::look::{
    Inset, Press, Pressing, held, hover, ink_on_fill, quick, selection_mark, tone_color,
};

/// Visual surface style for [`SegmentTrack`] and [`Segmented`](crate::Segmented).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SegmentedVariant {
    /// Sunken bordered track with a raised spring-sliding pill (default).
    #[default]
    Track,
    /// Full capsule track and capsule active indicator.
    Pill,
    /// Transparent track framed by a crisp border with a raised active pill.
    Outline,
    /// Sunken track with a solid accent (or tone) sliding indicator and contrasting ink.
    Accent,
    /// Borderless trackless strip with a soft sliding pill behind the chosen segment.
    Ghost,
    /// Clean bottom-ruled strip with a sliding accent underline indicator.
    Underline,
}

/// One segment of a [`SegmentTrack`]: its words, a picture before them, and elements of the
/// app's before and after them (a pinned mark, a close button).
pub struct Segment<S> {
    label: String,
    glyph: Option<Builtin>,
    lead: Option<El<S>>,
    trail: Option<El<S>>,
    end_button: Option<(El<S>, f32)>,
    disabled: bool,
}

impl<S: 'static> Segment<S> {
    /// A segment with these words.
    pub fn new(label: impl Into<String>) -> Segment<S> {
        Segment {
            label: label.into(),
            glyph: None,
            lead: None,
            trail: None,
            end_button: None,
            disabled: false,
        }
    }

    /// A picture before the words.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// An element before the picture and the words.
    pub fn lead(mut self, el: El<S>) -> Self {
        self.lead = Some(el);
        self
    }

    /// An element after the words.
    pub fn trail(mut self, el: El<S>) -> Self {
        self.trail = Some(el);
        self
    }

    /// A button at the end of the segment, `height` px high: as far from the end as from the top
    /// and the bottom, where the words keep their wider room.
    pub fn end_button(mut self, el: El<S>, height: f32) -> Self {
        self.end_button = Some((el, height));
        self
    }

    /// The segment is dimmed and takes no press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// A sunken track of [`Segment`]s, the chosen one on a raised pill that slides on a spring from
/// the segment it left to the one chosen ([`selection_mark`]). With [`SegmentTrack::equal`] (the
/// default) the segments share the width; without it each segment is as wide as its words. A
/// [`SegmentTrack::vertical`] track stacks its segments, each as wide as the track.
pub struct SegmentTrack<S> {
    key: Key,
    label: String,
    role: Role,
    size: ButtonSize,
    variant: SegmentedVariant,
    tone: Option<Tone>,
    equal: bool,
    vertical: bool,
    selected: Option<usize>,
    disabled: bool,
    segments: Vec<Segment<S>>,
}

impl<S: 'static> SegmentTrack<S> {
    /// A track keyed `key`, named `label` for tools; a radio group unless told otherwise.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> SegmentTrack<S> {
        SegmentTrack {
            key: key.into(),
            label: label.into(),
            role: Role::RadioGroup,
            size: ButtonSize::Medium,
            variant: SegmentedVariant::Track,
            tone: None,
            equal: true,
            vertical: false,
            selected: None,
            disabled: false,
            segments: Vec::new(),
        }
    }

    /// Sets the visual variant ([`SegmentedVariant::Track`] by default).
    pub fn variant(mut self, variant: SegmentedVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Tints the active indicator for [`SegmentedVariant::Accent`] or [`SegmentedVariant::Underline`].
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The role of the track for tools (`RadioGroup`, `TabList`, `Group`).
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// The height of the track, as a button of this size ([`ButtonSize::Medium`] unless told
    /// otherwise).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Segments that share the width (`true`, the default), or as wide as their words (`false`).
    pub fn equal(mut self, equal: bool) -> Self {
        self.equal = equal;
        self
    }

    /// Stacks the segments top to bottom (`true`), each as wide as the track and its words at
    /// the start, as a list of sections down the side of a page; the pill slides up and down.
    /// Side by side unless told otherwise.
    pub fn vertical(mut self, on: bool) -> Self {
        self.vertical = on;
        self
    }

    /// The place of the chosen segment.
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// Dims the whole track and takes no press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Appends a segment.
    pub fn segment(mut self, segment: Segment<S>) -> Self {
        self.segments.push(segment);
        self
    }

    /// Builds the track element.
    pub fn build(self, cx: &Cx) -> El<S> {
        self.build_with(cx, |_, cell| cell)
    }

    /// Builds the track, handing each built segment and its place to `finish`, which adds what
    /// its owner gives it: its key, its role and state for tools, its press. A segment with
    /// words is already named by them.
    pub fn build_with(self, cx: &Cx, mut finish: impl FnMut(usize, El<S>) -> El<S>) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let count = self.segments.len();
        // One look for every strip of segments: the kit's one inset (a 3 px rim inside a 1 px
        // line), a 1 px gap between the segments, and a track whose corners are the segments'
        // radius plus the inset.
        let gap = 1.0;
        let nest = Inset::control(t, true);
        let track_r = match self.variant {
            SegmentedVariant::Pill => t.radii.pill,
            SegmentedVariant::Underline => 0.0,
            _ => nest.outer(),
        };
        let cell_r = match self.variant {
            SegmentedVariant::Pill => t.radii.pill,
            SegmentedVariant::Underline => t.radii.small,
            _ => nest.radius,
        };
        let pad = if self.variant == SegmentedVariant::Underline {
            0.0
        } else {
            nest.pad(1.0)
        };
        let cell_h = nest.inner(self.size.resolved_height(t));
        let accent = self.tone.map_or(c.accent, |tone| tone_color(t, tone));
        let (track_fill, track_border) = match self.variant {
            SegmentedVariant::Track | SegmentedVariant::Pill | SegmentedVariant::Accent => {
                (c.sunken, c.line)
            }
            SegmentedVariant::Outline => (Color::TRANSPARENT, c.line_strong),
            SegmentedVariant::Ghost | SegmentedVariant::Underline => {
                (Color::TRANSPARENT, Color::TRANSPARENT)
            }
        };
        let (pill_fill, pill_line) = match self.variant {
            SegmentedVariant::Accent => (accent, Color::TRANSPARENT),
            SegmentedVariant::Ghost => (
                c.text_strong
                    .with_alpha(if t.scheme.is_dark() { 0.12 } else { 0.08 }),
                Color::TRANSPARENT,
            ),
            SegmentedVariant::Underline => (Color::TRANSPARENT, Color::TRANSPARENT),
            _ => (
                if t.scheme.is_dark() {
                    c.overlay
                } else {
                    c.raised
                },
                if t.scheme.is_dark() {
                    c.line_strong
                } else {
                    c.line
                },
            ),
        };
        let vertical = self.vertical;
        let mut track = if vertical { col() } else { row() }
            .key(self.key.clone())
            .role(self.role)
            .hover_group()
            .label(self.label)
            .vertical(vertical)
            // In a room too narrow for its words the track gives way, and they end in "…".
            .shrink(1.0)
            .min_w(0.0)
            .pad(pad)
            .gap(gap)
            .fill(track_fill)
            .border(
                if track_border.is_transparent() {
                    0.0
                } else {
                    1.0
                },
                track_border,
            )
            .radius(track_r)
            .clip()
            .disabled(self.disabled);
        let selected = self.selected.filter(|&s| s < count);
        let text_size = self.size.text(t);
        let glyph_size = self.size.glyph() - 2.0;
        // Segments with no words are icons in square cells.
        let icons_only = self.segments.iter().all(|s| s.label.is_empty());
        let min_w = (self.equal && !vertical).then(|| {
            if icons_only {
                return cell_h + 4.0;
            }
            self.segments
                .iter()
                .map(|s| {
                    let even = s.label.chars().count() as f32 * text_size * 0.6;
                    // Wide letters need more than an even share: none is cut while there is room.
                    let words = cx
                        .measure_text(
                            &s.label,
                            text_size,
                            t.text.weight.medium,
                            weft::Family::default(),
                            None,
                        )
                        .width
                        .ceil();
                    even.max(words)
                        + if s.glyph.is_some() {
                            glyph_size.max(14.0) + 6.0
                        } else {
                            0.0
                        }
                        + 28.0
                })
                .fold(56.0_f32, f32::max)
        });
        // Equal segments centre their words, so where there is little room the words can have
        // the sides of their cell before they are cut.
        let side = if icons_only {
            0.0
        } else if min_w.is_some() && is_narrow(cx) {
            t.spacing.s1
        } else {
            t.spacing.s3
        };
        let pad_x = side + 1.0;
        for (i, seg) in self.segments.into_iter().enumerate() {
            let on = selected == Some(i);
            let accent_on = on && self.variant == SegmentedVariant::Accent;
            let ink = if accent_on {
                if self
                    .tone
                    .is_some_and(|tone| tone != Tone::Accent && tone != Tone::Neutral)
                {
                    ink_on_fill(pill_fill)
                } else {
                    c.on_accent
                }
            } else if on {
                c.text_strong
            } else {
                c.text_muted
            };
            let (over, down) = if on {
                (Color::TRANSPARENT, Color::TRANSPARENT)
            } else {
                (hover(t), held(t))
            };
            let mut cell = row()
                .h(cell_h)
                // 1 px all round is the room of the pill's line.
                .pad_xy(pad_x, 1.0)
                .gap(6.0)
                .center()
                .justify(if vertical {
                    Justify::Start
                } else {
                    Justify::Center
                })
                .radius(cell_r)
                .hover_fill(over)
                .pressed_fill(down)
                .press(t, Press::Standard)
                .animate(quick(t));
            if on {
                let mark_el = if self.variant == SegmentedVariant::Underline {
                    let bar = el()
                        .key(format!("{key}:pill:{i}"))
                        .absolute()
                        .radius(nest.radius)
                        .fill(accent)
                        .a11y_hidden(true);
                    if vertical {
                        bar.left(0.0).top(4.0).bottom(4.0).w(2.0)
                    } else {
                        bar.left(6.0).right(6.0).bottom(0.0).h(2.0)
                    }
                } else {
                    el().key(format!("{key}:pill:{i}"))
                        .absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .radius(cell_r)
                        .fill(pill_fill)
                        .border(
                            if pill_line.is_transparent() { 0.0 } else { 1.0 },
                            pill_line,
                        )
                        .a11y_hidden(true)
                };
                // The pill is drawn under the chosen segment's content; it is one pill for the
                // whole track, so it slides here from the segment it was under. The chosen
                // segment is drawn before the others, so the pill passes under their words.
                cell = cell
                    .z_index(-1)
                    .child(selection_mark(format!("{key}:mark"), mark_el));
            }
            if vertical {
                cell = cell.w_full();
            } else if let Some(w) = min_w {
                cell = cell.w(w).min_w(0.0).shrink(1.0).grow(1.0);
            } else {
                cell = cell.shrink(1.0).min_w(0.0);
            }
            if let Some(lead) = seg.lead {
                cell = cell.child(lead);
            }
            if let Some(g) = seg.glyph {
                cell = cell.child(
                    icon(g)
                        .size(glyph_size)
                        .color(if accent_on {
                            ink
                        } else if on {
                            accent
                        } else {
                            c.text_muted
                        })
                        .el()
                        .shrink(0.0),
                );
            }
            if !seg.label.is_empty() {
                cell = cell.label(seg.label.clone());
                // One weight, chosen or not: heavier words are wider, and every segment
                // would shift as the choice moves. The ink and the pill say which is chosen.
                let words = text(seg.label)
                    .font_size(text_size)
                    .weight(t.text.weight.medium)
                    .color(ink);
                let words = words.max_lines(1).tooltip_when_cut().min_w(0.0);
                cell = cell.child(if vertical { words.grow(1.0) } else { words });
            }
            if let Some(trail) = seg.trail {
                cell = cell.child(trail);
            }
            if let Some((button, height)) = seg.end_button {
                let gap = ((cell_h - height) * 0.5).max(0.0);
                cell = cell.child(button.margin_end(gap - pad_x));
            }
            let disabled = self.disabled || seg.disabled;
            cell = cell
                .focus_ring(c.focus_ring)
                .cursor(if disabled {
                    weft::Cursor::NotAllowed
                } else {
                    weft::Cursor::Pointer
                })
                .disabled(disabled)
                .opacity(if disabled { 0.5 } else { 1.0 });
            track = track.child(finish(i, cell));
        }
        track
    }
}
