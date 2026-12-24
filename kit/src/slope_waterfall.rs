//! Comparative financial & analytics visualizations: [`SlopeChart`] (2-point before/after slope
//! comparison) and [`BridgeWaterfall`] (vertical MRR / financial bridge waterfall with dashed
//! cumulative connector rails).
//!
//! Built directly on `weft::Path` with zero external dependencies, strict `0 Hz` idle behavior,
//! keyboard/pointer selection, and full `reduced_motion` support.

use std::rc::Rc;

use weft::{
    Act, Align, Cap, Color, Cx, El, Family, Join, Justify, Key, KeyEvent, Path, Point, Rect, Role,
    TextAlign, col, el, path, row, text,
};

use crate::choice::Tone;
use crate::data_theme::DataTheme;
use crate::look::{
    Handler, Press, Pressing, draw_in, held, held_surface, hover, hover_selected, hover_surface,
    mark_in, pressable, quick, selected_fill, tone_color, tone_ink,
};

/// The width of the view a slope is drawn in; it is stretched over the plot.
const VIEW_W: f32 = 1000.0;

#[inline]
fn finite_f64(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

fn fmt_num(v: f64, prefix: &str, suffix: &str) -> String {
    let v = finite_f64(v);
    let sign = if v < -1e-6 { "-" } else { "" };
    let abs = v.abs();
    let body = if abs >= 1_000_000.0 {
        format!("{:.1}M", abs / 1_000_000.0)
    } else if abs >= 10_000.0 {
        format!("{:.1}k", abs / 1_000.0)
    } else if (abs.round() - abs).abs() < 1e-3 {
        format!("{abs:.0}")
    } else {
        format!("{abs:.1}")
    };
    format!("{sign}{prefix}{body}{suffix}")
}

fn fmt_signed_num(v: f64, prefix: &str, suffix: &str) -> String {
    let v = finite_f64(v);
    if v.abs() < 1e-6 {
        return format!("{prefix}0{suffix}");
    }
    let sign = if v > 0.0 { "+" } else { "-" };
    let abs = v.abs();
    let body = if abs >= 1_000_000.0 {
        format!("{:.1}M", abs / 1_000_000.0)
    } else if abs >= 10_000.0 {
        format!("{:.1}k", abs / 1_000.0)
    } else if (abs.round() - abs).abs() < 1e-3 {
        format!("{abs:.0}")
    } else {
        format!("{abs:.1}")
    };
    format!("{sign}{prefix}{body}{suffix}")
}

// ---------------------------------------------------------------------------
// 1. SlopeChart (2-Point Before/After Comparison)
// ---------------------------------------------------------------------------

/// One before/after series entry in a [`SlopeChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct SlopeItem {
    /// Stable identifier passed back to `on_select`.
    pub id: String,
    /// Series label shown beside the slope endpoints.
    pub label: String,
    /// Left-axis starting value.
    pub start: f64,
    /// Right-axis ending value.
    pub end: f64,
    /// Optional explicit tone override (defaults to `Success` up, `Danger` down, `Neutral` flat).
    pub tone: Option<Tone>,
}

impl SlopeItem {
    /// Creates a slope entry comparing `start` (left) to `end` (right).
    pub fn new(id: impl Into<String>, label: impl Into<String>, start: f64, end: f64) -> SlopeItem {
        SlopeItem {
            id: id.into(),
            label: label.into(),
            start: finite_f64(start),
            end: finite_f64(end),
            tone: None,
        }
    }

    /// Overrides the semantic tone of this slope line.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Returns the signed change (`end - start`).
    pub fn delta(&self) -> f64 {
        self.end - self.start
    }

    /// Resolves the semantic tone from explicit override or slope direction.
    pub fn resolved_tone(&self) -> Tone {
        if let Some(tone) = self.tone {
            return tone;
        }
        let d = self.delta();
        if d > 1e-6 {
            Tone::Success
        } else if d < -1e-6 {
            Tone::Danger
        } else {
            Tone::Neutral
        }
    }
}

/// Computes finite `(min, max)` bounds across all `items`, padded safely when flat or empty.
pub fn slope_bounds(items: &[SlopeItem]) -> (f64, f64) {
    if items.is_empty() {
        return (0.0, 100.0);
    }
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for item in items {
        let a = finite_f64(item.start);
        let b = finite_f64(item.end);
        lo = lo.min(a).min(b);
        hi = hi.max(a).max(b);
    }
    if !lo.is_finite() || !hi.is_finite() {
        return (0.0, 100.0);
    }
    if (hi - lo).abs() < 1e-6 {
        let pad = (hi.abs() * 0.2).max(1.0);
        return (lo - pad, hi + pad);
    }
    let pad = (hi - lo) * 0.08;
    (lo - pad, hi + pad)
}

/// Resolves vertical label collisions while staying clamped inside `[y_min, y_max]`.
fn resolve_label_ys(raw_ys: &[f32], min_gap: f32, y_min: f32, y_max: f32) -> Vec<f32> {
    let n = raw_ys.len();
    if n == 0 {
        return Vec::new();
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| raw_ys[a].total_cmp(&raw_ys[b]).then_with(|| a.cmp(&b)));

    let mut ys: Vec<f32> = order
        .iter()
        .map(|&i| raw_ys[i].clamp(y_min, y_max))
        .collect();

    // Forward pass: enforce minimum spacing downward.
    for i in 1..n {
        if ys[i] < ys[i - 1] + min_gap {
            ys[i] = ys[i - 1] + min_gap;
        }
    }
    // Backward pass: clamp to bottom bound and pull upward if needed.
    if ys[n - 1] > y_max {
        ys[n - 1] = y_max;
        for i in (0..n - 1).rev() {
            if ys[i] > ys[i + 1] - min_gap {
                ys[i] = (ys[i + 1] - min_gap).max(y_min);
            }
        }
    }

    let mut out = vec![y_min; n];
    for (sorted_idx, &orig_idx) in order.iter().enumerate() {
        out[orig_idx] = ys[sorted_idx].clamp(y_min, y_max);
    }
    out
}

/// Interactive 2-point before/after [`SlopeChart`] connecting left and right vertical value rails
/// with `weft::Path` slope lines, collision-resolved labels, and selectable series rows.
pub struct SlopeChart<S> {
    key: Key,
    label: String,
    start_label: String,
    end_label: String,
    items: Vec<SlopeItem>,
    height: f32,
    value_prefix: String,
    value_suffix: String,
    selected: Option<String>,
    hovered: Option<String>,
    on_select: Option<Handler<S, String>>,
    on_hover: Option<Handler<S, Option<String>>>,
}

impl<S: 'static> SlopeChart<S> {
    /// Creates a slope chart comparing `start_label` (left) to `end_label` (right).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        start_label: impl Into<String>,
        end_label: impl Into<String>,
        items: impl IntoIterator<Item = SlopeItem>,
    ) -> SlopeChart<S> {
        SlopeChart {
            key: key.into(),
            label: label.into(),
            start_label: start_label.into(),
            end_label: end_label.into(),
            items: items.into_iter().collect(),
            height: 220.0,
            value_prefix: String::new(),
            value_suffix: String::new(),
            selected: None,
            hovered: None,
            on_select: None,
            on_hover: None,
        }
    }

    /// Sets the plot height in logical px (default `220.0`); the chart fills its width.
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() {
            self.height = height.clamp(120.0, 520.0);
        }
        self
    }

    /// Prepends `prefix` to formatted numbers (e.g. `"$"`).
    pub fn value_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.value_prefix = prefix.into();
        self
    }

    /// Appends `suffix` to formatted numbers (e.g. `"%"` or `"ms"`).
    pub fn value_suffix(mut self, suffix: impl Into<String>) -> Self {
        self.value_suffix = suffix.into();
        self
    }

    /// Highlights the series matching `id`.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// The series the pointer is on: it is lit as a selected one is, over the selection.
    pub fn hovered(mut self, id: Option<impl Into<String>>) -> Self {
        self.hovered = id.map(Into::into);
        self
    }

    /// Called with the series `id` when selected via pointer or keyboard.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with the series the pointer comes onto in the legend, and `None` when it leaves.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<String>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Builds the slope chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let reduced = cx.reduced_motion();
        let (lo, hi) = slope_bounds(&self.items);
        let span = (hi - lo).max(1e-6);
        let (prefix, suffix) = (self.value_prefix.as_str(), self.value_suffix.as_str());

        let h = self.height;
        let top_pad = 30.0f32;
        let bot_pad = 12.0f32;
        let plot_h = (h - top_pad - bot_pad).max(40.0);
        let y_for = |v: f64| -> f32 {
            let norm = ((finite_f64(v) - lo) / span).clamp(0.0, 1.0) as f32;
            top_pad + (1.0 - norm) * plot_h
        };
        let raw_left: Vec<f32> = self.items.iter().map(|it| y_for(it.start)).collect();
        let raw_right: Vec<f32> = self.items.iter().map(|it| y_for(it.end)).collect();
        let label_gap = (t.text.xs.size * 1.5).max(17.0);
        let left_ys = resolve_label_ys(&raw_left, label_gap, top_pad, top_pad + plot_h);
        let right_ys = resolve_label_ys(&raw_right, label_gap, top_pad, top_pad + plot_h);

        // The words beside each rail are as wide as the longest of them, so the plot between
        // the rails takes the rest of the width.
        let glyph = t.text.xs.size * 0.62;
        let side = |chars: usize| (chars as f32 * glyph + 22.0).clamp(64.0, 220.0);
        let start_texts: Vec<(String, String)> = self
            .items
            .iter()
            .map(|it| (it.label.clone(), fmt_num(it.start, prefix, suffix)))
            .collect();
        let end_texts: Vec<(String, String)> = self
            .items
            .iter()
            .map(|it| {
                (
                    fmt_num(it.end, prefix, suffix),
                    fmt_signed_num(it.delta(), prefix, suffix),
                )
            })
            .collect();
        let left_w = side(
            start_texts
                .iter()
                .map(|(a, b)| a.chars().count() + b.chars().count() + 2)
                .max()
                .unwrap_or(0),
        );
        let right_w = side(
            end_texts
                .iter()
                .map(|(a, b)| a.chars().count() + b.chars().count() + 2)
                .max()
                .unwrap_or(0),
        );

        // The pointer's series, else the selected one, is lit; the others step back.
        let lit = self.hovered.as_deref().or(self.selected.as_deref());
        let view = Rect::new(0.0, 0.0, VIEW_W, h);
        let rail = || {
            el().absolute()
                .top(top_pad - 6.0)
                .bottom(bot_pad - 6.0)
                .w(1.0)
                .fill(c.line)
        };
        let rail_word = |words: String| {
            text(words)
                .absolute()
                .top(0.0)
                .w(96.0)
                .text_align(TextAlign::Center)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_muted)
                .wrap(false)
        };
        let mut plot = el()
            .w(0.0)
            .grow(1.0)
            .min_w(80.0)
            .h(h)
            .child(rail().left(0.0))
            .child(rail().right(0.0))
            .child(rail_word(self.start_label.clone()).left(-48.0))
            .child(rail_word(self.end_label.clone()).right(-48.0));
        let mut left = el().w(left_w).shrink(0.0).h(h);
        let mut right = el().w(right_w).shrink(0.0).h(h);

        for (i, item) in self.items.iter().enumerate() {
            let on = lit.is_none_or(|id| id == item.id);
            let strong = lit == Some(item.id.as_str());
            let tone = item.resolved_tone();
            let color = tone_color(t, tone);
            let fade = if on { 1.0 } else { 0.22 };
            let (y0, y1) = (raw_left[i], raw_right[i]);

            let mut seg = Path::new();
            seg.move_to(Point::new(0.0, y0));
            seg.line_to(Point::new(VIEW_W, y1));
            plot = plot.child(
                path(seg)
                    .key(format!("{k}:line:{}", item.id))
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w_full()
                    .h(h)
                    .view_box_stretched(view)
                    .path_stroke(color, if strong { 2.5 } else { 2.0 })
                    .stroke_cap(Cap::Round)
                    .opacity(fade)
                    .animate(quick(t))
                    .enter(draw_in(t, i)),
            );
            let d = if strong { 9.0 } else { 7.0 };
            let dot = |y: f32, order: usize| {
                el().absolute()
                    .top(y - d * 0.5)
                    .size(d, d)
                    .radius(d * 0.5)
                    .fill(color)
                    .border(1.5, c.raised)
                    .opacity(fade)
                    .animate(quick(t))
                    .enter(mark_in(t, order, 0.0, 0.0).scale(0.3))
            };
            plot = plot
                .child(
                    dot(y0, i)
                        .key(format!("{k}:from:{}", item.id))
                        .left(-d * 0.5),
                )
                .child(
                    dot(y1, 16)
                        .key(format!("{k}:to:{}", item.id))
                        .right(-d * 0.5),
                );

            let name_ink = if strong {
                c.text_strong
            } else if on {
                c.text_body
            } else {
                c.text_muted
            };
            let weight = if strong {
                t.text.weight.semibold
            } else {
                t.text.weight.medium
            };
            let mono = |words: String, color: Color| {
                text(words)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(weight)
                    .color(color)
                    .wrap(false)
            };
            let (name, from) = start_texts[i].clone();
            left = left.child(
                row()
                    .key(format!("{k}:start:{}", item.id))
                    .absolute()
                    .left(0.0)
                    .right(12.0)
                    .top(left_ys[i] - 8.0)
                    .h(16.0)
                    .gap(6.0)
                    .align(Align::Center)
                    .justify(Justify::End)
                    .child(
                        text(name)
                            .font_size(t.text.xs.size)
                            .weight(weight)
                            .color(name_ink)
                            .wrap(false),
                    )
                    .child(mono(from, c.text_muted))
                    .animate(quick(t))
                    .enter(mark_in(t, i, 6.0, 0.0)),
            );
            let (to, delta) = end_texts[i].clone();
            right = right.child(
                row()
                    .key(format!("{k}:end:{}", item.id))
                    .absolute()
                    .left(12.0)
                    .right(0.0)
                    .top(right_ys[i] - 8.0)
                    .h(16.0)
                    .gap(6.0)
                    .align(Align::Center)
                    .child(mono(to, name_ink))
                    .child(mono(
                        delta,
                        if on { tone_ink(t, tone) } else { c.text_muted },
                    ))
                    .animate(quick(t))
                    .enter(mark_in(t, 16, -6.0, 0.0)),
            );
        }

        // Interactive series legend strip for pointer & keyboard selection.
        let ids: Vec<String> = self.items.iter().map(|it| it.id.clone()).collect();
        let mut pills = weft::wrap_row().w_full().gap(6.0);
        for (idx, item) in self.items.iter().enumerate() {
            let is_sel = self.selected.as_deref() == Some(item.id.as_str());
            let tone = item.resolved_tone();
            let dot_col = tone_color(t, tone);
            let delta_str = fmt_signed_num(item.delta(), prefix, suffix);
            let mut pill = row()
                .key(format!("{k}:item-{}", item.id))
                .role(Role::Button)
                .label(format!(
                    "{}: {} → {} ({})",
                    item.label,
                    fmt_num(item.start, prefix, suffix),
                    fmt_num(item.end, prefix, suffix),
                    delta_str
                ))
                .selected(is_sel)
                .h(26.0)
                .pad_xy(10.0, 0.0)
                .gap(6.0)
                .align(Align::Center)
                .radius(t.radii.pill)
                .fill(if is_sel {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .press(t, Press::Standard)
                .border(1.0, if is_sel { c.line_strong } else { c.line })
                .child(
                    el().size(7.0, 7.0)
                        .radius(t.radii.pill)
                        .fill(dot_col)
                        .shrink(0.0),
                )
                .child(
                    text(item.label.clone())
                        .font_size(t.text.xs.size)
                        .weight(if is_sel {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if is_sel { c.text_strong } else { c.text_body })
                        .wrap(false),
                )
                .child(
                    text(delta_str)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(tone_ink(t, tone))
                        .wrap(false),
                );
            if !reduced {
                pill = pill.animate(quick(t));
            }
            if let Some(f) = &self.on_select {
                let cb = Rc::clone(f);
                let id_c = item.id.clone();
                pill = pill.on_press_with(move |s, a| cb(s, a, id_c.clone()));
            }
            if let Some(f) = &self.on_hover {
                let cb = Rc::clone(f);
                let id_c = item.id.clone();
                pill = pill.on_hover_with(move |s, a, over| cb(s, a, over.then(|| id_c.clone())));
            }
            let nav_ids = ids.clone();
            let k_nav = k.clone();
            let on_sel_k = self.on_select.clone();
            pill = pill.on_key_with(move |s, a, ev: &KeyEvent| {
                if nav_ids.is_empty() {
                    return false;
                }
                let next = match ev.key.as_str() {
                    "ArrowRight" | "ArrowDown" => Some((idx + 1) % nav_ids.len()),
                    "ArrowLeft" | "ArrowUp" => Some((idx + nav_ids.len() - 1) % nav_ids.len()),
                    _ => None,
                };
                if let Some(ni) = next {
                    let tid = nav_ids[ni].clone();
                    a.focus(Key::from(format!("{k_nav}:item-{tid}")));
                    if let Some(cb) = &on_sel_k {
                        cb(s, a, tid);
                    }
                    true
                } else {
                    false
                }
            });
            pills = pills.child(pressable(t, pill, false));
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .gap(12.0)
            .child(
                row()
                    .w_full()
                    .a11y_hidden(true)
                    .child(left)
                    .child(plot)
                    .child(right),
            )
            .child(pills)
    }
}

// ---------------------------------------------------------------------------
// 2. BridgeWaterfall (Vertical MRR / Financial Bridge Waterfall)
// ---------------------------------------------------------------------------

/// Bar semantic role inside a [`BridgeWaterfall`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterfallKind {
    /// Explicit total anchored from zero (e.g. starting MRR or closing target).
    Total,
    /// Signed change floating from the previous cumulative running total.
    Delta,
    /// Auto-computed cumulative subtotal anchored from zero.
    Subtotal,
}

/// One vertical column definition in a [`BridgeWaterfall`].
#[derive(Clone, Debug, PartialEq)]
pub struct WaterfallBar {
    /// Stable identifier passed back to `on_select`.
    pub id: String,
    /// Category label printed along the horizontal axis.
    pub label: String,
    /// Explicit total or signed delta value (ignored for [`WaterfallKind::Subtotal`]).
    pub value: f64,
    /// Bar kind (`Total`, `Delta`, or `Subtotal`).
    pub kind: WaterfallKind,
    /// Optional explicit tone override.
    pub tone: Option<Tone>,
}

impl WaterfallBar {
    /// Creates an explicit total column anchored from `0.0` to `value`.
    pub fn total(id: impl Into<String>, label: impl Into<String>, value: f64) -> WaterfallBar {
        WaterfallBar {
            id: id.into(),
            label: label.into(),
            value: finite_f64(value),
            kind: WaterfallKind::Total,
            tone: None,
        }
    }

    /// Creates a signed delta bar floating from the running cumulative total.
    pub fn delta(id: impl Into<String>, label: impl Into<String>, delta: f64) -> WaterfallBar {
        WaterfallBar {
            id: id.into(),
            label: label.into(),
            value: finite_f64(delta),
            kind: WaterfallKind::Delta,
            tone: None,
        }
    }

    /// Creates an automatic cumulative subtotal bar anchored from `0.0` to the running total.
    pub fn subtotal(id: impl Into<String>, label: impl Into<String>) -> WaterfallBar {
        WaterfallBar {
            id: id.into(),
            label: label.into(),
            value: 0.0,
            kind: WaterfallKind::Subtotal,
            tone: None,
        }
    }

    /// Overrides the semantic tone of this column.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
}

/// Computed cumulative interval for one bar in a [`BridgeWaterfall`].
#[derive(Clone, Debug, PartialEq)]
pub struct WaterfallStep {
    /// Bar identifier.
    pub id: String,
    /// Category label.
    pub label: String,
    /// Starting value of this bar (`0.0` for totals/subtotals, prior cumulative for deltas).
    pub start: f64,
    /// Ending cumulative value after this bar.
    pub end: f64,
    /// Signed display value (`end` for totals, signed delta for steps).
    pub display_value: f64,
    /// Whether this bar is anchored at zero (`Total` or `Subtotal`).
    pub is_total: bool,
    /// Resolved semantic tone.
    pub tone: Tone,
}

/// Computes exact running cumulative `(start, end)` intervals for a [`BridgeWaterfall`].
pub fn compute_bridge_steps(bars: &[WaterfallBar]) -> Vec<WaterfallStep> {
    let mut running = 0.0f64;
    let mut out = Vec::with_capacity(bars.len());
    for bar in bars {
        match bar.kind {
            WaterfallKind::Total => {
                let v = finite_f64(bar.value);
                running = v;
                out.push(WaterfallStep {
                    id: bar.id.clone(),
                    label: bar.label.clone(),
                    start: 0.0,
                    end: v,
                    display_value: v,
                    is_total: true,
                    tone: bar.tone.unwrap_or(Tone::Accent),
                });
            }
            WaterfallKind::Delta => {
                let d = finite_f64(bar.value);
                let start = running;
                let next = running + d;
                let end = if next.is_finite() { next } else { running };
                running = end;
                let default_tone = if d > 1e-6 {
                    Tone::Success
                } else if d < -1e-6 {
                    Tone::Danger
                } else {
                    Tone::Neutral
                };
                out.push(WaterfallStep {
                    id: bar.id.clone(),
                    label: bar.label.clone(),
                    start,
                    end,
                    display_value: d,
                    is_total: false,
                    tone: bar.tone.unwrap_or(default_tone),
                });
            }
            WaterfallKind::Subtotal => {
                let v = running;
                out.push(WaterfallStep {
                    id: bar.id.clone(),
                    label: bar.label.clone(),
                    start: 0.0,
                    end: v,
                    display_value: v,
                    is_total: true,
                    tone: bar.tone.unwrap_or(Tone::Accent),
                });
            }
        }
    }
    out
}

/// Vertical financial / MRR bridge waterfall chart with anchored total bars, floating positive
/// and negative delta bars, `weft::Path` dashed cumulative connector rails, and interactive
/// bar selection.
pub struct BridgeWaterfall<S> {
    key: Key,
    label: String,
    bars: Vec<WaterfallBar>,
    width: f32,
    height: f32,
    value_prefix: String,
    value_suffix: String,
    selected: Option<String>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> BridgeWaterfall<S> {
    /// Creates a vertical bridge waterfall chart from ordered `bars`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        bars: impl IntoIterator<Item = WaterfallBar>,
    ) -> BridgeWaterfall<S> {
        BridgeWaterfall {
            key: key.into(),
            label: label.into(),
            bars: bars.into_iter().collect(),
            width: 440.0,
            height: 210.0,
            value_prefix: String::new(),
            value_suffix: String::new(),
            selected: None,
            on_select: None,
        }
    }

    /// Sets the canvas dimensions in logical px (default `440.0 × 210.0`).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() {
            self.width = width.clamp(240.0, 960.0);
        }
        if height.is_finite() {
            self.height = height.clamp(140.0, 520.0);
        }
        self
    }

    /// Prepends `prefix` to formatted values (e.g. `"$"`).
    pub fn value_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.value_prefix = prefix.into();
        self
    }

    /// Appends `suffix` to formatted values (e.g. `"k"`).
    pub fn value_suffix(mut self, suffix: impl Into<String>) -> Self {
        self.value_suffix = suffix.into();
        self
    }

    /// Highlights the bar matching `id`.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// Called with the bar's `id` when clicked or navigated via keyboard.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the bridge waterfall element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let reduced = cx.reduced_motion();
        let steps = compute_bridge_steps(&self.bars);

        let w = self.width;
        let h = self.height;
        let pad_l = 12.0f32;
        let pad_r = 12.0f32;
        let pad_t = 24.0f32;
        let pad_b = 30.0f32;
        let plot_w = (w - pad_l - pad_r).max(60.0);
        let plot_h = (h - pad_t - pad_b).max(60.0);

        let mut min_v = 0.0f64;
        let mut max_v = 0.0f64;
        for s in &steps {
            min_v = min_v.min(s.start).min(s.end);
            max_v = max_v.max(s.start).max(s.end);
        }
        if (max_v - min_v).abs() < 1e-6 {
            max_v = 100.0;
        }
        let range = (max_v - min_v).max(1e-6);
        let lo = if min_v < 0.0 {
            min_v - range * 0.10
        } else {
            0.0
        };
        let hi = max_v + range * 0.12;
        let span = (hi - lo).max(1e-6);

        let y_for = |v: f64| -> f32 {
            let norm = ((finite_f64(v) - lo) / span).clamp(0.0, 1.0) as f32;
            pad_t + (1.0 - norm) * plot_h
        };

        // Background gridlines + zero baseline.
        let mut grid = Path::new();
        for g in 0..=3 {
            let gy = pad_t + (g as f32 / 3.0) * plot_h;
            grid.move_to(Point::new(pad_l, gy));
            grid.line_to(Point::new(pad_l + plot_w, gy));
        }
        let zero_y = y_for(0.0);
        let mut zero_line = Path::new();
        zero_line.move_to(Point::new(pad_l, zero_y));
        zero_line.line_to(Point::new(pad_l + plot_w, zero_y));

        let n = steps.len().max(1);
        let slot_w = plot_w / (n as f32);
        let bar_w = (slot_w * 0.56).min(62.0).max(18.0_f32.min(slot_w));

        // Dashed cumulative connector rails between adjacent bars.
        let mut connectors = Path::new();
        for (i, step) in steps.iter().enumerate().take(steps.len().saturating_sub(1)) {
            let x1 = pad_l + (i as f32 + 0.5) * slot_w + bar_w * 0.5;
            let x2 = pad_l + ((i + 1) as f32 + 0.5) * slot_w - bar_w * 0.5;
            if x2 > x1 + 1.0 {
                let cy = y_for(step.end);
                connectors.move_to(Point::new(x1, cy));
                connectors.line_to(Point::new(x2, cy));
            }
        }

        let mut canvas = el()
            .w(w)
            .h(h)
            .shrink(0.0)
            .child(
                path(grid)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w(w)
                    .h(h)
                    .view_box(Rect::new(0.0, 0.0, w, h))
                    .path_stroke(c.line.with_alpha(0.65), 1.0),
            )
            .child(
                path(zero_line)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w(w)
                    .h(h)
                    .view_box(Rect::new(0.0, 0.0, w, h))
                    .path_stroke(c.line_strong, 1.0),
            );

        if !connectors.is_empty() {
            canvas = canvas.child(
                path(connectors)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w(w)
                    .h(h)
                    .view_box(Rect::new(0.0, 0.0, w, h))
                    .path_stroke(c.text_faint, 1.0)
                    .stroke_dash([3.0, 3.0])
                    .stroke_join(Join::Round),
            );
        }

        let step_ids: Vec<String> = steps.iter().map(|s| s.id.clone()).collect();
        for (idx, step) in steps.iter().enumerate() {
            let is_sel = self.selected.as_deref() == Some(step.id.as_str());
            let cx_slot = pad_l + (idx as f32 + 0.5) * slot_w;
            let bx = (cx_slot - bar_w * 0.5).round();
            let y_a = y_for(step.start);
            let y_b = y_for(step.end);
            let top_y = y_a.min(y_b);
            let bar_h = (y_b - y_a).abs().max(4.0);
            let base_col = tone_color(t, step.tone);
            let fill_col = if step.is_total {
                base_col
            } else {
                base_col.with_alpha(if t.scheme.is_dark() { 0.88 } else { 0.85 })
            };
            let val_txt = if step.is_total {
                fmt_num(step.display_value, &self.value_prefix, &self.value_suffix)
            } else {
                fmt_signed_num(step.display_value, &self.value_prefix, &self.value_suffix)
            };

            let mut bar_btn = DataTheme::current()
                .bar(t, el(), fill_col, 0.0)
                .key(format!("{k}:bar-{}", step.id))
                .role(Role::Button)
                .label(format!("{}: {}", step.label, val_txt))
                .selected(is_sel)
                .press(t, Press::Standard)
                .absolute()
                .left(bx)
                .top(top_y)
                .w(bar_w)
                .h(bar_h)
                .radius(t.radii.small)
                .hover_fill(hover_surface(t, base_col))
                .pressed_fill(held_surface(t, base_col))
                .border(
                    if is_sel { 1.5 } else { 0.0 },
                    if is_sel {
                        c.text_strong
                    } else {
                        Color::TRANSPARENT
                    },
                );

            if !reduced {
                bar_btn = bar_btn.animate(quick(t));
            }
            if let Some(ref f) = self.on_select {
                let cb = Rc::clone(f);
                let sid = step.id.clone();
                bar_btn = bar_btn.on_press_with(move |s, a| cb(s, a, sid.clone()));
            }
            let nav_ids = step_ids.clone();
            let k_nav = k.clone();
            let on_sel_k = self.on_select.clone();
            bar_btn = bar_btn.on_key_with(move |s, a, ev: &KeyEvent| {
                if nav_ids.is_empty() {
                    return false;
                }
                let next = match ev.key.as_str() {
                    "ArrowRight" => Some((idx + 1) % nav_ids.len()),
                    "ArrowLeft" => Some((idx + nav_ids.len() - 1) % nav_ids.len()),
                    "Home" => Some(0),
                    "End" => Some(nav_ids.len() - 1),
                    _ => None,
                };
                if let Some(ni) = next {
                    let tid = nav_ids[ni].clone();
                    a.focus(Key::from(format!("{k_nav}:bar-{tid}")));
                    if let Some(ref cb) = on_sel_k {
                        cb(s, a, tid);
                    }
                    true
                } else {
                    false
                }
            });

            let val_y = (top_y - 16.0).max(2.0);
            canvas = canvas
                .child(pressable(t, bar_btn, false))
                .child(
                    text(val_txt)
                        .absolute()
                        .left(cx_slot - slot_w * 0.5)
                        .top(val_y)
                        .w(slot_w)
                        .text_align(TextAlign::Center)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(if is_sel {
                            c.text_strong
                        } else {
                            tone_ink(t, step.tone)
                        })
                        .wrap(false),
                )
                .child(
                    text(step.label.clone())
                        .absolute()
                        .left(cx_slot - slot_w * 0.5)
                        .top(pad_t + plot_h + 8.0)
                        .w(slot_w)
                        .text_align(TextAlign::Center)
                        .font_size(t.text.xs.size)
                        .weight(if is_sel {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if is_sel { c.text_strong } else { c.text_muted })
                        .wrap(false),
                );
        }

        let summary = self
            .selected
            .as_deref()
            .and_then(|id| steps.iter().find(|s| s.id == id))
            .map(|s| {
                if s.is_total {
                    format!(
                        "{}: {}",
                        s.label,
                        fmt_num(s.end, &self.value_prefix, &self.value_suffix)
                    )
                } else {
                    format!(
                        "{}: {} ({} → {})",
                        s.label,
                        fmt_signed_num(s.display_value, &self.value_prefix, &self.value_suffix),
                        fmt_num(s.start, &self.value_prefix, &self.value_suffix),
                        fmt_num(s.end, &self.value_prefix, &self.value_suffix),
                    )
                }
            })
            .unwrap_or_else(|| match (steps.first(), steps.last()) {
                (Some(first), Some(last)) => format!(
                    "{} → {} (net {})",
                    fmt_num(first.end, &self.value_prefix, &self.value_suffix),
                    fmt_num(last.end, &self.value_prefix, &self.value_suffix),
                    fmt_signed_num(last.end - first.end, &self.value_prefix, &self.value_suffix),
                ),
                _ => self.label.clone(),
            });

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .gap(8.0)
            .child(
                text(summary)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted),
            )
            .child(
                row()
                    .w_full()
                    .justify(Justify::Center)
                    .scroll_x()
                    .child(canvas),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_bounds_and_label_collision_avoid_overlap() {
        let items = [
            SlopeItem::new("a", "A", 10.0, 40.0),
            SlopeItem::new("b", "B", 12.0, 39.0),
            SlopeItem::new("c", "C", f64::NAN, 20.0),
        ];
        let (lo, hi) = slope_bounds(&items);
        assert!(lo < 0.0 && hi > 40.0);

        let resolved = resolve_label_ys(&[50.0, 51.0, 52.0], 16.0, 20.0, 200.0);
        assert!(resolved[1] - resolved[0] >= 15.9);
        assert!(resolved[2] - resolved[1] >= 15.9);
    }

    #[test]
    fn compute_bridge_steps_tracks_cumulative_mrr() {
        let bars = [
            WaterfallBar::total("start", "Start", 120.0),
            WaterfallBar::delta("new", "New", 48.0),
            WaterfallBar::delta("exp", "Expand", 26.0),
            WaterfallBar::delta("churn", "Churn", -18.0),
            WaterfallBar::subtotal("end", "End"),
        ];
        let steps = compute_bridge_steps(&bars);
        assert_eq!(steps.len(), 5);
        assert_eq!((steps[0].start, steps[0].end), (0.0, 120.0));
        assert_eq!((steps[1].start, steps[1].end), (120.0, 168.0));
        assert_eq!((steps[2].start, steps[2].end), (168.0, 194.0));
        assert_eq!((steps[3].start, steps[3].end), (194.0, 176.0));
        assert_eq!((steps[4].start, steps[4].end), (0.0, 176.0));
        assert_eq!(steps[3].tone, Tone::Danger);
        assert!(steps[4].is_total);
    }

    #[test]
    fn compute_bridge_steps_guards_cumulative_overflow() {
        let bars = [
            WaterfallBar::total("start", "Start", f64::MAX),
            WaterfallBar::delta("boom", "Boom", f64::MAX),
            WaterfallBar::subtotal("end", "End"),
        ];
        let steps = compute_bridge_steps(&bars);
        assert!(
            steps
                .iter()
                .all(|s| s.start.is_finite() && s.end.is_finite())
        );
        assert_eq!(steps[1].end, f64::MAX);
        assert_eq!(steps[2].end, f64::MAX);
    }
}
