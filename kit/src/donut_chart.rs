//! [`PieChart`]: parts of a whole as a pie or a donut, with [`PieSlice`] rows, a legend beside
//! it, labels on the slices, and a slice lit by the pointer or the arrow keys.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use weft::{
    Act, Align, Cap, Color, Cursor, Cx, El, Family, Key, KeyEvent, Path, Point, Rect, Role, col,
    el, path, row, text,
};

use crate::chart_parts::{ChartBase, LegendEntry, chart_builders};
use crate::choice::{Axis, Move, Tone, key_move};
use crate::data_theme::{DataMode, DataVariant, run_outward};
use crate::look::{Handler, gentle, tone_color};

/// One weighted slice of a [`PieChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct PieSlice {
    /// Human-readable category label.
    pub label: String,
    /// Non-negative numeric value.
    pub value: f64,
    /// Semantic tone used when no explicit [`Self::color`] override is provided.
    pub tone: Tone,
    /// Optional explicit color override.
    pub color: Option<Color>,
}

impl PieSlice {
    /// Creates a slice with `label`, numeric `value`, and semantic `tone`.
    pub fn new(label: impl Into<String>, value: f64, tone: Tone) -> PieSlice {
        PieSlice {
            label: label.into(),
            value: value.max(0.0),
            tone,
            color: None,
        }
    }

    /// Overrides the slice color directly.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// What is written on each slice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PieLabels {
    /// Nothing.
    #[default]
    None,
    /// Its share of the whole.
    Percent,
    /// Its value, in the chart's value format.
    Value,
}

/// Parts of a whole as a pie or a donut. [`PieChart::ring`] sets the inner and outer radius as
/// percentages of the half size: an inner of `0` is a solid pie, anything above it a donut, whose
/// hole holds [`PieChart::center`] or the lit slice's share. The pointer over a slice (or over its
/// legend entry) lights it; so do the arrow keys, Home and End once the pie has the focus, and
/// Escape puts it out. It takes the shared chart parts: a header, the loading, error and empty
/// states, and legend toggles that hide slices.
pub struct PieChart<S = ()> {
    key: Key,
    label: String,
    slices: Vec<PieSlice>,
    size: f32,
    ring: (f32, f32),
    gap: f32,
    labels: PieLabels,
    center_value: Option<String>,
    center_caption: Option<String>,
    show_legend: bool,
    active: Option<usize>,
    on_hover: Option<Handler<S, Option<usize>>>,
    base: ChartBase<S>,
}

impl<S: 'static> PieChart<S> {
    /// Creates a donut from `slices`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        slices: impl IntoIterator<Item = PieSlice>,
    ) -> PieChart<S> {
        PieChart {
            key: key.into(),
            label: label.into(),
            slices: slices.into_iter().collect(),
            size: 132.0,
            ring: (79.0, 100.0),
            gap: 2.0,
            labels: PieLabels::None,
            center_value: None,
            center_caption: None,
            show_legend: true,
            active: None,
            on_hover: None,
            base: ChartBase::default(),
        }
    }

    chart_builders!();

    /// Sets the pie's diameter in pixels (default `132.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(64.0, 360.0);
        self
    }

    /// Sets the inner and outer radius as percentages of the half size. `inner` `0` is a solid
    /// pie; the default `(79, 100)` is a thin donut.
    pub fn ring(mut self, inner: f32, outer: f32) -> Self {
        let outer = outer.clamp(10.0, 100.0);
        self.ring = (inner.clamp(0.0, outer - 5.0), outer);
        self
    }

    /// Sets the room between a donut's slices in px (default `2`); a solid pie has none.
    pub fn gap(mut self, px: f32) -> Self {
        self.gap = px.clamp(0.0, 12.0);
        self
    }

    /// Writes each slice's share or value on it.
    pub fn labels(mut self, labels: PieLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Sets the primary value and secondary caption centered inside a donut.
    pub fn center(mut self, value: impl Into<String>, caption: impl Into<String>) -> Self {
        self.center_value = Some(value.into());
        self.center_caption = Some(caption.into());
        self
    }

    /// Controls whether the legend is drawn beside the pie (default `true`).
    pub fn show_legend(mut self, on: bool) -> Self {
        self.show_legend = on;
        self
    }

    /// Lights the slice at this position (the others dim, and a donut's hole shows its share).
    pub fn active(mut self, idx: Option<usize>) -> Self {
        self.active = idx;
        self
    }

    /// Called with `Some(index)` when the pointer or a key lights a slice and `None` when it
    /// leaves the pie or the legend, or Escape is pressed.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Builds the pie.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.base.theme();
        let n = self.slices.len();
        let shown: Vec<bool> = (0..n).map(|i| !self.base.is_hidden(i)).collect();
        let values: Vec<f64> = self
            .slices
            .iter()
            .zip(&shown)
            .map(|(sl, on)| if *on { sl.value } else { 0.0 })
            .collect();
        let total: f64 = values.iter().sum();
        let no_data = total <= 0.0 && self.base.hidden.is_empty();
        let colors: Vec<Color> = self
            .slices
            .iter()
            .enumerate()
            .map(|(i, sl)| {
                sl.color.unwrap_or_else(|| {
                    if theme.mode == DataMode::Categorical {
                        tone_color(t, sl.tone)
                    } else {
                        theme.series_color(t, i, n)
                    }
                })
            })
            .collect();
        let active_idx = self.active.filter(|&i| i < n && shown[i]);
        let shares: Vec<f64> = values
            .iter()
            .map(|v| if total > 0.0 { v / total } else { 0.0 })
            .collect();
        let pct = |i: usize| format!("{}%", (shares[i] * 100.0).round() as i32);

        let legend = self.show_legend.then(|| {
            let entries = self
                .slices
                .iter()
                .enumerate()
                .map(|(i, sl)| LegendEntry::new(sl.label.clone(), colors[i]).value(pct(i)))
                .collect();
            let mut legend = self
                .base
                .legend(format!("{}:legend", self.key), entries)
                .column(true)
                .active(active_idx);
            if let Some(h) = &self.on_hover {
                let f = Rc::clone(h);
                legend = legend.on_hover(move |s, a, i| f(s, a, i));
            }
            legend.build(cx).grow(1.0)
        });

        let s = self.size;
        let half = s * 0.5;
        let outer_r = half * self.ring.1 / 100.0;
        let inner_r = half * self.ring.0 / 100.0;
        let solid = inner_r <= 0.5;
        let band = outer_r - inner_r;
        let mid_r = (outer_r + inner_r) * 0.5;
        let gap_frac = if solid {
            0.0
        } else {
            self.gap / (TAU * mid_r.max(1.0))
        };
        let spans = spans_of(&values, gap_frac);
        let key = self.key.as_str().to_string();
        let center = Point::new(half, half);
        let view = Rect::new(0.0, 0.0, s, s);

        let slice_label = |i: usize| match self.labels {
            PieLabels::None => None,
            PieLabels::Percent => Some(pct(i)),
            PieLabels::Value => Some(theme.format_value(cx, values[i])),
        };
        let center_display = match active_idx {
            Some(i) if !solid => Some((pct(i), Some(self.slices[i].label.clone()))),
            _ if !solid => self
                .center_value
                .clone()
                .map(|v| (v, self.center_caption.clone())),
            _ => None,
        };
        let label_text: Vec<Option<String>> = (0..n).map(slice_label).collect();
        let on_hover = self.on_hover;
        let summary_name = self.label.clone();

        self.base.frame(
            cx,
            self.key,
            self.label,
            Role::Group,
            no_data,
            s,
            move || {
                let c = &t.colors;
                let mut pie = el()
                    .key(format!("{key}:pie"))
                    .role(Role::Image)
                    .label(summary_name)
                    .size(s, s)
                    .shrink(0.0)
                    .center();
                if !solid {
                    let mut base_circle = Path::new();
                    base_circle.arc(center, mid_r, mid_r, -FRAC_PI_2, TAU);
                    pie = pie.child(
                        path(base_circle)
                            .view_box(view)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(s, s)
                            .path_stroke(if t.scheme.is_dark() { c.sunken } else { c.line }, band),
                    );
                }
                for (i, &(start, end)) in spans.iter().enumerate() {
                    if end <= start {
                        continue;
                    }
                    let lit = active_idx == Some(i);
                    let dimmed = active_idx.is_some() && !lit;
                    let shape = if solid {
                        let mut p = Path::new();
                        p.move_to(center);
                        p.arc(
                            center,
                            outer_r,
                            outer_r,
                            -FRAC_PI_2 + start * TAU,
                            (end - start) * TAU,
                        );
                        p.close();
                        theme.shape(path(p), colors[i], |rim, mid| {
                            run_outward((0.0, mid), (outer_r, rim))
                        })
                    } else {
                        let mut p = Path::new();
                        p.arc(center, mid_r, mid_r, -FRAC_PI_2, TAU);
                        path(p)
                            .path_stroke_gradient(
                                match theme.variant {
                                    DataVariant::Gradient => run_outward(
                                        (outer_r - band * 1.6, colors[i].with_alpha(0.4)),
                                        (outer_r, colors[i]),
                                    ),
                                    _ => run_outward((0.0, colors[i]), (outer_r, colors[i])),
                                },
                                if lit { band + 3.0 } else { band },
                            )
                            .stroke_cap(Cap::Butt)
                            .trim(start, end)
                    };
                    pie = pie.child(
                        shape
                            .key(format!("{key}:s:{i}"))
                            .view_box(view)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(s, s)
                            .opacity(if dimmed { 0.35 } else { 1.0 })
                            .animate(gentle(t)),
                    );
                }

                for (i, words) in label_text.into_iter().enumerate() {
                    let Some(words) = words else { continue };
                    let (start, end) = spans[i];
                    if end - start < 0.04 {
                        continue;
                    }
                    let r = if solid {
                        outer_r * 0.62
                    } else if band >= 20.0 {
                        mid_r
                    } else {
                        outer_r + 12.0
                    };
                    let at = point_at(center, r, (start + end) * 0.5);
                    let on_slice = solid || band >= 20.0;
                    pie = pie.child(
                        row()
                            .key(format!("{key}:label:{i}"))
                            .absolute()
                            .left(at.x - 20.0)
                            .top(at.y - 8.0)
                            .size(40.0, 16.0)
                            .center()
                            .a11y_hidden(true)
                            .child(
                                text(words)
                                    .family(Family::Mono)
                                    .font_size(theme.tick_size(t))
                                    .weight(t.text.weight.semibold)
                                    .color(if on_slice { c.on_accent } else { c.text_body })
                                    .wrap(false),
                            ),
                    );
                }

                if let Some((val, cap)) = center_display {
                    let mut middle = col().align(Align::Center).gap(1.0).child(
                        // Tabular figures keep a changing share still; a mono face would give
                        // the point and the percent sign a digit's width ("99 . 9%").
                        text(val)
                            .font_size(t.text.lg.size)
                            .tabular_nums()
                            .weight(t.text.weight.bold)
                            .color(c.text_strong),
                    );
                    if let Some(cap) = cap {
                        middle =
                            middle.child(text(cap).font_size(t.text.xs.size).color(c.text_muted));
                    }
                    pie = pie.child(middle);
                }

                if let Some(h) = on_hover {
                    // Rects along each slice take the pointer; the pie keeps the keys.
                    let hit_r = if solid { outer_r * 0.55 } else { mid_r };
                    let hit = if solid { outer_r * 0.5 } else { band.max(14.0) };
                    for (i, &(start, end)) in spans.iter().enumerate() {
                        if end <= start {
                            continue;
                        }
                        let steps = ((end - start) * 36.0).ceil().max(1.0) as usize;
                        for j in 0..steps {
                            let f = start + (end - start) * (j as f32 + 0.5) / steps as f32;
                            let at = point_at(center, hit_r, f);
                            let hf = Rc::clone(&h);
                            pie = pie.child(
                                el().key(format!("{key}:hit:{i}:{j}"))
                                    .absolute()
                                    .left(at.x - hit * 0.5)
                                    .top(at.y - hit * 0.5)
                                    .size(hit, hit)
                                    .cursor(Cursor::Pointer)
                                    .on_hover_with(move |st, a, over| {
                                        if over {
                                            hf(st, a, Some(i));
                                        }
                                    }),
                            );
                        }
                    }
                    let leave = Rc::clone(&h);
                    pie = pie
                        .focusable()
                        .on_hover_with(move |st, a, over| {
                            if !over {
                                leave(st, a, None);
                            }
                        })
                        .on_key_with(move |st, a: &mut Act, ev: &KeyEvent| {
                            if ev.key == "Escape" {
                                h(st, a, None);
                                return active_idx.is_some();
                            }
                            let Some(mv) = key_move(ev, Axis::Both, a.rtl()) else {
                                return false;
                            };
                            let to = step_slice(&spans, active_idx, mv);
                            if to.is_some() {
                                h(st, a, to);
                            }
                            to.is_some()
                        });
                }

                let mut body = row().w_full().align(Align::Center).gap(18.0).child(pie);
                if let Some(legend) = legend {
                    body = body.child(legend);
                }
                body
            },
        )
    }
}

/// `(start, end)` trims in `0.0..=1.0` for each value, `gap` (a fraction of the turn) cut from
/// the end of each when more than one is above zero. All zero when the total is not.
fn spans_of(values: &[f64], gap: f32) -> Vec<(f32, f32)> {
    let total: f64 = values.iter().sum();
    if total <= 0.0 {
        return vec![(0.0, 0.0); values.len()];
    }
    let gap = if values.iter().filter(|v| **v > 0.0).count() > 1 {
        gap
    } else {
        0.0
    };
    let mut cursor = 0.0_f32;
    values
        .iter()
        .map(|v| {
            let frac = (v / total) as f32;
            let start = cursor;
            cursor += frac;
            if frac <= 0.0 {
                (start, start)
            } else {
                (start, (cursor - gap).max(start).min(1.0))
            }
        })
        .collect()
}

/// Computes normalized `(start, end)` trim ranges in `0.0..=1.0` for each slice, leaving a subtle
/// gap between adjacent slices when multiple slices are present.
pub fn slice_spans(slices: &[PieSlice]) -> Vec<(f32, f32)> {
    let values: Vec<f64> = slices.iter().map(|s| s.value).collect();
    spans_of(&values, 0.008)
}

/// The point at `frac` of the turn (0 at the top, clockwise) on the circle of `r` round
/// `center`.
fn point_at(center: Point, r: f32, frac: f32) -> Point {
    let a = -FRAC_PI_2 + frac * TAU;
    Point::new(center.x + r * a.cos(), center.y + r * a.sin())
}

/// The slice a key's move reaches from `from`, over the slices that show (a non-empty span); the
/// ends are joined.
pub(crate) fn step_slice(spans: &[(f32, f32)], from: Option<usize>, mv: Move) -> Option<usize> {
    let shown: Vec<usize> = (0..spans.len())
        .filter(|&i| spans[i].1 > spans[i].0)
        .collect();
    let last = shown.len().checked_sub(1)?;
    let pos = from.and_then(|f| shown.iter().position(|&i| i == f));
    let to = match (mv, pos) {
        (Move::First, _) | (Move::Next, None) => 0,
        (Move::Last, _) | (Move::Previous, None) => last,
        (Move::Next, Some(p)) => (p + 1) % shown.len(),
        (Move::Previous, Some(p)) => (p + last) % shown.len(),
    };
    Some(shown[to])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slice_spans_partition_the_turn() {
        let slices = vec![
            PieSlice::new("A", 50.0, Tone::Accent),
            PieSlice::new("B", 30.0, Tone::Success),
            PieSlice::new("C", 20.0, Tone::Warning),
        ];
        let spans = slice_spans(&slices);
        assert_eq!(spans.len(), 3);
        assert!((spans[0].0 - 0.0).abs() < 1e-4);
        assert!((spans[1].0 - 0.5).abs() < 1e-4);
        assert!((spans[2].0 - 0.8).abs() < 1e-4);
        assert!(spans[2].1 <= 1.0);
    }

    #[test]
    fn a_hidden_or_zero_slice_takes_no_room_and_a_lone_slice_no_gap() {
        let spans = spans_of(&[0.0, 10.0, 0.0], 0.05);
        assert_eq!(spans, vec![(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        let spans = spans_of(&[1.0, 1.0], 0.05);
        assert!((spans[0].1 - 0.45).abs() < 1e-5);
    }

    #[test]
    fn keys_walk_the_shown_slices_and_wrap() {
        let spans = spans_of(&[1.0, 0.0, 1.0, 1.0], 0.0);
        assert_eq!(step_slice(&spans, None, Move::Next), Some(0));
        assert_eq!(step_slice(&spans, Some(0), Move::Next), Some(2));
        assert_eq!(step_slice(&spans, Some(3), Move::Next), Some(0));
        assert_eq!(step_slice(&spans, Some(0), Move::Previous), Some(3));
        assert_eq!(step_slice(&spans, Some(2), Move::Last), Some(3));
        assert_eq!(step_slice(&spans_of(&[], 0.0), None, Move::Next), None);
    }

    #[test]
    fn points_run_clockwise_from_the_top() {
        let c = Point::new(50.0, 50.0);
        let top = point_at(c, 10.0, 0.0);
        let right = point_at(c, 10.0, 0.25);
        assert!((top.x - 50.0).abs() < 1e-3 && (top.y - 40.0).abs() < 1e-3);
        assert!((right.x - 60.0).abs() < 1e-3 && (right.y - 50.0).abs() < 1e-3);
    }
}
