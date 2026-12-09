//! How things are going: progress bars, circular progress rings, spinners, and skeletons.

use weft::{
    Align, Cap, Color, ColorExt, Cx, El, Key, Path, Point, Rect, Role, col, el, path, row, text,
};

use crate::choice::Tone;
use crate::look::{gentle, tone_color};

/// Steps of the moving part of a bar with no end, and of the spokes of a spinner, in seconds.
/// The window wakes at each and at no other time: a spinner does not draw at the display's
/// rate.
const BAR_STEP: f32 = 0.05;
const SPIN_STEP: f32 = 0.1;
const DOTS_STEP: f32 = 0.18;
const ARC_STEP: f32 = 0.08;
const PULSE_STEP: f32 = 0.12;

/// Steps in one pass of the bar, and the share of the bar's width that moves.
const BAR_PASS: u64 = 36;
const BAR_PART: f32 = 0.35;

/// A progress bar. With a value (0 to 1) it fills that much, as `range` for assistive tools;
/// with none it is busy with no end in sight, and a short part runs back and forth, a few
/// times a second (reduced motion: it rests in the middle). The name is `label`, the value in
/// words (`value_text`) the app's.
pub struct ProgressBar {
    key: Key,
    label: String,
    value: Option<f64>,
    value_text: Option<String>,
    tone: Tone,
    colors: Option<(Color, Color)>,
}

impl ProgressBar {
    /// Creates a determinate progress bar starting at 0% with accessible `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> ProgressBar {
        ProgressBar {
            key: key.into(),
            label: label.into(),
            value: Some(0.0),
            value_text: None,
            tone: Tone::Accent,
            colors: None,
        }
    }

    /// How far it has got, 0 to 1; `None` for a bar with no end.
    pub fn value(mut self, value: Option<f64>) -> Self {
        self.value = value;
        self
    }

    /// Sets a human-readable value description for assistive tools.
    pub fn value_text(mut self, words: impl Into<String>) -> Self {
        self.value_text = Some(words.into());
        self
    }

    /// Sets the semantic tone of the progress fill.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Paints the fill `fill` on a `track` instead of its tone's, for a surface the theme does
    /// not know.
    pub(crate) fn colors(mut self, fill: Color, track: Color) -> Self {
        self.colors = Some((fill, track));
        self
    }

    /// Builds the progress bar element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let color = self
            .colors
            .map_or_else(|| tone_color(t, self.tone), |(fill, _)| fill);
        let track = self.colors.map_or_else(
            || color.with_alpha(if t.scheme.is_dark() { 0.20 } else { 0.14 }),
            |(_, track)| track,
        );
        let mut bar = row()
            .key(self.key.clone())
            .role(Role::ProgressBar)
            .label(self.label)
            .h(8.0)
            .min_w(48.0)
            .radius(t.radii.pill)
            .fill(track)
            .clip();
        if let Some(words) = self.value_text {
            bar = bar.value_text(words);
        }
        match self.value {
            Some(v) => {
                let v = if v.is_finite() {
                    v.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                bar.range(v * 100.0, 0.0, 100.0, 1.0)
                    .child(
                        el().key(format!("{}:fill", self.key))
                            .grow(v as f32)
                            .radius(t.radii.pill)
                            .fill(color)
                            .animate(gentle(t)),
                    )
                    .child(el().grow(1.0 - v as f32))
            }
            None => {
                // Where the moving part is: a pass there and a pass back.
                let at = if cx.reduced_motion() {
                    0.5
                } else {
                    let step = cx.phased(BAR_STEP) % (2 * BAR_PASS);
                    let along = if step < BAR_PASS {
                        step
                    } else {
                        2 * BAR_PASS - step
                    };
                    along as f32 / BAR_PASS as f32
                };
                let left = at * (1.0 - BAR_PART);
                bar.busy(true)
                    .phased(BAR_STEP)
                    .child(el().grow(left))
                    .child(
                        el().key(format!("{}:run", self.key))
                            .grow(BAR_PART)
                            .radius(t.radii.pill)
                            .fill(color),
                    )
                    .child(el().grow(1.0 - BAR_PART - left))
            }
        }
    }
}

/// Visual style of a [`Spinner`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpinnerVariant {
    /// Eight dots arranged around a ring, lit in turn (default).
    #[default]
    Ring,
    /// Minimal three-dot pulsing horizontal loader for inline or compact busy states.
    Dots,
}

/// A spinner: either eight dots round a ring ([`SpinnerVariant::Ring`]) or three pulsing inline
/// dots ([`SpinnerVariant::Dots`], constructed via [`Spinner::dots`]). Reduced motion draws it
/// still. Tools are told it is busy, by `label`.
pub struct Spinner {
    key: Key,
    label: String,
    variant: SpinnerVariant,
    size: f32,
    tone: Tone,
    ink: Option<Color>,
}

impl Spinner {
    /// Creates a ring spinner with the given key and accessible label.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Spinner {
        Spinner {
            key: key.into(),
            label: label.into(),
            variant: SpinnerVariant::Ring,
            size: 20.0,
            tone: Tone::Accent,
            ink: None,
        }
    }

    /// Creates a three-dot pulsing inline spinner with accessible `label`.
    pub fn dots(key: impl Into<Key>, label: impl Into<String>) -> Spinner {
        Spinner {
            key: key.into(),
            label: label.into(),
            variant: SpinnerVariant::Dots,
            size: 6.0,
            tone: Tone::Accent,
            ink: None,
        }
    }

    /// Sets the spinner visual variant ([`SpinnerVariant::Ring`] or [`SpinnerVariant::Dots`]).
    pub fn variant(mut self, variant: SpinnerVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the diameter in pixels (ring diameter, clamped to ≥ 8; or dot diameter, clamped to ≥ 3).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(3.0);
        self
    }

    /// Sets the semantic tone of the spinner.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Draws it in this colour instead of a tone's (on a fill that no tone reads on).
    pub fn ink(mut self, ink: Color) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Builds the spinner element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let color = self.ink.unwrap_or_else(|| tone_color(t, self.tone));
        if self.variant == SpinnerVariant::Dots {
            let phase = if cx.reduced_motion() {
                1u64
            } else {
                cx.phased(DOTS_STEP) % 6
            };
            let d = self.size.max(3.0);
            let mut out = row()
                .key(self.key)
                .role(Role::ProgressBar)
                .label(self.label)
                .busy(true)
                .align(Align::Center)
                .gap((d * 0.7).max(3.0))
                .shrink(0.0)
                .phased(DOTS_STEP);
            for i in 0..3u64 {
                let active = (phase == i * 2) || (phase == i * 2 + 1);
                let opacity = if cx.reduced_motion() {
                    0.6
                } else if active {
                    1.0
                } else {
                    0.28
                };
                out = out.child(el().size(d, d).radius(d * 0.5).fill(color).opacity(opacity));
            }
            return out;
        }

        let size = self.size.max(8.0);
        let lit = if cx.reduced_motion() {
            0
        } else {
            (cx.phased(SPIN_STEP) % 8) as usize
        };
        let dot = (size / 5.0).max(2.0);
        let ring = (size - dot) / 2.0;
        let mut spinner = el()
            .key(self.key)
            .role(Role::ProgressBar)
            .label(self.label)
            .busy(true)
            .size(size, size)
            .shrink(0.0)
            .phased(SPIN_STEP);
        for i in 0..8usize {
            let angle = i as f32 * std::f32::consts::FRAC_PI_4;
            // Eight steps of fading behind the lit one.
            let age = (lit + 8 - i) % 8;
            spinner = spinner.child(
                el().absolute()
                    .left(ring + ring * angle.sin())
                    .top(ring - ring * angle.cos())
                    .size(dot, dot)
                    .radius(dot / 2.0)
                    .fill(color)
                    .opacity(1.0 - age as f32 * 0.11),
            );
        }
        spinner
    }
}

/// A circular vector progress ring (`0.0..=1.0` determinate, or `None` for an indeterminate arc).
///
/// Drawn with `weft::path` stroke trimming so updates animate smoothly with Weft's gentle spring.
pub struct ProgressCircle {
    key: Key,
    label: String,
    value: Option<f64>,
    size: f32,
    stroke: f32,
    tone: Tone,
    show_value: bool,
}

impl ProgressCircle {
    /// Creates a circular progress indicator with accessible `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> ProgressCircle {
        ProgressCircle {
            key: key.into(),
            label: label.into(),
            value: Some(0.0),
            size: 32.0,
            stroke: 3.0,
            tone: Tone::Accent,
            show_value: false,
        }
    }

    /// Sets progress in `0.0..=1.0`, or `None` for an indeterminate spinning arc.
    pub fn value(mut self, value: Option<f64>) -> Self {
        self.value = value;
        self
    }

    /// Sets the outer diameter in logical px (minimum `16.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(16.0);
        self
    }

    /// Sets the ring stroke thickness in logical px.
    pub fn stroke(mut self, px: f32) -> Self {
        self.stroke = px.clamp(1.5, 10.0);
        self
    }

    /// Sets the semantic tone of the active arc.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Shows the rounded percentage label in the center when determinate.
    pub fn show_value(mut self, on: bool) -> Self {
        self.show_value = on;
        self
    }

    /// Builds the circular progress indicator element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let color = tone_color(t, self.tone);
        let s = self.size;
        let sw = self.stroke.min(s * 0.25);
        let r = (s - sw) * 0.5;
        let view = Rect::new(0.0, 0.0, s, s);

        // Start the circle at 12 o'clock (top) going clockwise.
        let mut ring = Path::new();
        ring.arc(
            Point::new(s * 0.5, s * 0.5),
            r,
            r,
            -std::f32::consts::FRAC_PI_2,
            std::f32::consts::TAU,
        );

        let track = path(ring.clone())
            .view_box(view)
            .size(s, s)
            .path_stroke(t.colors.line, sw);

        let (start, end, busy) = match self.value {
            Some(v) => {
                let v = if v.is_finite() {
                    v.clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                (0.0, v, false)
            }
            None => {
                let step = if cx.reduced_motion() {
                    0.0
                } else {
                    (cx.phased(ARC_STEP) % 24) as f32 / 24.0
                };
                (step, (step + 0.30) % 1.0, true)
            }
        };

        let mut arc = path(ring)
            .key(format!("{}:arc", self.key))
            .view_box(view)
            .size(s, s)
            .absolute()
            .left(0.0)
            .top(0.0)
            .path_stroke(color, sw)
            .stroke_cap(Cap::Round)
            .trim(start, end);
        if !busy {
            arc = arc.animate(gentle(t));
        }

        let mut root = el()
            .key(self.key)
            .role(Role::ProgressBar)
            .label(self.label)
            .size(s, s)
            .shrink(0.0)
            .child(track)
            .child(arc);

        if busy {
            root = root.busy(true).phased(ARC_STEP);
        } else if let Some(v) = self.value {
            let clean = if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pct = (clean * 100.0).round() + 0.0;
            let pct_text = format!("{pct:.0}%");
            root = root
                .range(pct, 0.0, 100.0, 1.0)
                .value_text(pct_text.clone());
            if self.show_value && s >= 28.0 {
                root = root.child(
                    el().absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(s, s)
                        .center()
                        .child(
                            text(pct_text)
                                .font_size((s * 0.25).clamp(11.0, t.text.sm.size))
                                .weight(t.text.weight.semibold)
                                .color(t.colors.text_strong),
                        ),
                );
            }
        }
        root
    }
}

/// Shape of a [`Skeleton`] loading placeholder.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SkeletonKind {
    Rect {
        w: Option<f32>,
        h: f32,
        radius: Option<f32>,
    },
    Circle(f32),
    Lines {
        count: usize,
        line_h: f32,
    },
}

/// A calm pulsing placeholder shown while content is loading.
///
/// Respects `reduced_motion`: renders a steady surface tint with no animation.
pub struct Skeleton {
    kind: SkeletonKind,
    label: Option<String>,
}

impl Skeleton {
    /// A rectangular skeleton block (`h` px tall, full width unless `.w(...)` is called).
    pub fn rect(h: f32) -> Skeleton {
        Skeleton {
            kind: SkeletonKind::Rect {
                w: None,
                h: h.max(4.0),
                radius: None,
            },
            label: None,
        }
    }

    /// A circular skeleton placeholder (e.g. for an avatar).
    pub fn circle(diameter: f32) -> Skeleton {
        Skeleton {
            kind: SkeletonKind::Circle(diameter.max(8.0)),
            label: None,
        }
    }

    /// A stacked block of `count` text-line skeletons (last line shorter for natural rhythm).
    pub fn text(count: usize) -> Skeleton {
        Skeleton {
            kind: SkeletonKind::Lines {
                count: count.max(1),
                line_h: 11.0,
            },
            label: None,
        }
    }

    /// Sets an explicit width in logical px (applies to `Skeleton::rect`).
    pub fn w(mut self, px: f32) -> Self {
        if let SkeletonKind::Rect { w, .. } = &mut self.kind {
            *w = Some(px.max(4.0));
        }
        self
    }

    /// Sets an explicit corner radius in logical px (applies to `Skeleton::rect`).
    pub fn radius(mut self, px: f32) -> Self {
        if let SkeletonKind::Rect { radius, .. } = &mut self.kind {
            *radius = Some(px.max(0.0));
        }
        self
    }

    /// Sets an accessible label for assistive tools (default is decorative).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Builds the skeleton element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let pulse = if cx.reduced_motion() {
            0.5
        } else {
            let p = (cx.phased(PULSE_STEP) % 16) as f32 / 16.0;
            0.5 - 0.5 * (p * std::f32::consts::TAU).cos()
        };
        let fill = t.colors.sunken.mix(t.colors.line, 0.35 + pulse * 0.45);
        let mut out = match self.kind {
            SkeletonKind::Rect { w, h, radius } => {
                let mut e = el()
                    .h(h)
                    .radius(radius.unwrap_or(t.radii.medium))
                    .fill(fill);
                if let Some(w) = w {
                    e = e.w(w).shrink(0.0);
                } else {
                    e = e.w_full();
                }
                e
            }
            SkeletonKind::Circle(d) => el().size(d, d).shrink(0.0).radius(d * 0.5).fill(fill),
            SkeletonKind::Lines { count, line_h } => {
                let mut stack = col().w_full().gap(t.spacing.s2);
                for i in 0..count {
                    let is_last = count > 1 && i + 1 == count;
                    let mut line = el().h(line_h).radius(t.radii.small).fill(fill);
                    if is_last {
                        line = row().w_full().child(line.grow(0.68)).child(el().grow(0.32));
                    } else {
                        line = line.w_full();
                    }
                    stack = stack.child(line);
                }
                stack
            }
        };
        if let Some(label) = self.label {
            out = out.role(Role::ProgressBar).label(label).busy(true);
        }
        out.phased(PULSE_STEP)
    }
}
