//! Extended GPU data visualization components: [`Treemap`], [`LineBarChart`], and
//! [`DivergingBars`].

use std::rc::Rc;

use weft::{
    Act, Align, Cap, Color, ColorExt, Cursor, Cx, El, Family, Join, Justify, Key, KeyEvent, Point,
    Rect, Role, TextAlign, col, el, path, row, text,
};

use crate::chart::smooth_rounded_path;
use crate::choice::Tone;
use crate::look::{
    Handler, gentle, held_surface, hover, hover_selected, hover_surface, pressable, quick,
    selected_fill, slip_spring, tone_color, tone_ink, tone_tint,
};

/// Sanitizes an `f64` so non-finite values (`NaN`, `inf`, `-inf`) safely become `0.0`.
#[inline]
fn finite_f64(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// Formats a numeric value compactly (`142.8k`, `4.2M`, `84`, `12.5`).
fn fmt_compact(v: f64) -> String {
    let v = finite_f64(v);
    let abs = v.abs();
    if abs >= 1_000_000.0 {
        format!("{:.1}M", v / 1_000_000.0)
    } else if abs >= 1_000.0 {
        format!("{:.1}k", v / 1_000.0)
    } else if (v.round() - v).abs() < 1e-3 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// Formats a signed percentage delta (`+4.2%`, `-1.8%`, `0.0%`).
fn fmt_signed_pct(delta: f64) -> String {
    let d = finite_f64(delta);
    if d.abs() < 0.05 {
        "0.0%".to_string()
    } else if d > 0.0 {
        format!("+{d:.1}%")
    } else {
        format!("{d:.1}%")
    }
}

/// Formats a signed numeric value with an optional unit suffix (`+14.2%`, `-8.5ms`).
fn fmt_signed_unit(value: f64, unit: &str) -> String {
    let v = finite_f64(value);
    let body = if (v.round() - v).abs() < 1e-3 {
        format!("{:.0}", v.abs())
    } else {
        format!("{:.1}", v.abs())
    };
    if v.abs() < 1e-6 {
        format!("0{unit}")
    } else if v > 0.0 {
        format!("+{body}{unit}")
    } else {
        format!("-{body}{unit}")
    }
}

// ---------------------------------------------------------------------------
// 1. Treemap (Squarified area-proportional tile map)
// ---------------------------------------------------------------------------

/// One data tile in a [`Treemap`].
#[derive(Clone, Debug, PartialEq)]
pub struct TreemapTile {
    /// Stable identifier passed back to `on_select`.
    pub id: String,
    /// Display label inside the tile.
    pub label: String,
    /// Non-negative weight determining tile area.
    pub value: f64,
    /// Signed percentage delta (e.g. `+4.2` or `-1.8`) driving semantic color.
    pub delta_pct: f64,
    /// Optional category or subtitle shown in the detail summary footer.
    pub category: Option<String>,
}

impl TreemapTile {
    /// Creates a treemap tile with finite-guarded `value` (`>= 0.0`) and signed `delta_pct`.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        value: f64,
        delta_pct: f64,
    ) -> TreemapTile {
        TreemapTile {
            id: id.into(),
            label: label.into(),
            value: finite_f64(value).max(0.0),
            delta_pct: finite_f64(delta_pct),
            category: None,
        }
    }

    /// Sets an optional category or secondary note displayed in the summary footer.
    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.category = Some(category.into());
        self
    }

    /// Maps the signed `delta_pct` to its semantic [`Tone`].
    pub fn tone(&self) -> Tone {
        if self.delta_pct > 0.05 {
            Tone::Success
        } else if self.delta_pct < -0.05 {
            Tone::Danger
        } else {
            Tone::Neutral
        }
    }
}

/// Computes the worst (maximum) aspect ratio of a candidate treemap strip of `areas` laid along
/// a side of length `side`.
fn worst_aspect_ratio(areas: &[f64], side: f64) -> f64 {
    if areas.is_empty() || side <= 0.0 {
        return f64::INFINITY;
    }
    let sum: f64 = areas.iter().sum();
    if sum <= 0.0 {
        return f64::INFINITY;
    }
    let min_a = areas.iter().copied().fold(f64::INFINITY, f64::min);
    let max_a = areas.iter().copied().fold(0.0_f64, f64::max);
    if min_a <= 0.0 {
        return f64::INFINITY;
    }
    let s2 = side * side;
    let sum2 = sum * sum;
    ((s2 * max_a) / sum2).max(sum2 / (s2 * min_a))
}

/// Computes squarified, area-proportional tile rectangles within `bounds` using the
/// Bruls–Huizing–van Wijk squarified treemap algorithm.
///
/// Returns `(original_index, Rect)` pairs sorted descending by weight. Non-finite, zero, or
/// negative weights are ignored; returns an empty vector if no positive finite weights exist or
/// if `bounds` has non-positive or non-finite dimensions.
pub fn squarify_tiles(weights: &[f64], bounds: Rect) -> Vec<(usize, Rect)> {
    if !bounds.x.is_finite()
        || !bounds.y.is_finite()
        || !bounds.w.is_finite()
        || !bounds.h.is_finite()
        || bounds.w <= 0.0
        || bounds.h <= 0.0
    {
        return Vec::new();
    }

    let mut items: Vec<(usize, f64)> = weights
        .iter()
        .enumerate()
        .filter_map(|(i, &w)| {
            if w.is_finite() && w > 0.0 {
                Some((i, w))
            } else {
                None
            }
        })
        .collect();
    if items.is_empty() {
        return Vec::new();
    }

    // Descending by weight, stable tie-break by original index.
    items.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });

    let total_weight: f64 = items.iter().map(|&(_, w)| w).sum();
    if total_weight <= 0.0 || !total_weight.is_finite() {
        return Vec::new();
    }

    let total_area = f64::from(bounds.w) * f64::from(bounds.h);
    let scaled: Vec<(usize, f64)> = items
        .into_iter()
        .map(|(idx, w)| (idx, (w / total_weight) * total_area))
        .collect();

    let mut out = Vec::with_capacity(scaled.len());
    let mut rx = f64::from(bounds.x);
    let mut ry = f64::from(bounds.y);
    let mut rw = f64::from(bounds.w);
    let mut rh = f64::from(bounds.h);

    let mut pos = 0usize;
    while pos < scaled.len() {
        let short_side = rw.min(rh);
        if short_side <= 1e-9 {
            break;
        }
        let mut row_items: Vec<(usize, f64)> = vec![scaled[pos]];
        let mut row_areas: Vec<f64> = vec![scaled[pos].1];
        pos += 1;

        while pos < scaled.len() {
            let cur_worst = worst_aspect_ratio(&row_areas, short_side);
            row_areas.push(scaled[pos].1);
            let next_worst = worst_aspect_ratio(&row_areas, short_side);
            if next_worst <= cur_worst {
                row_items.push(scaled[pos]);
                pos += 1;
            } else {
                row_areas.pop();
                break;
            }
        }

        let row_sum: f64 = row_areas.iter().sum();
        let is_last = pos >= scaled.len();

        if rw >= rh {
            // Vertical strip along the left edge (height = rh).
            let strip_w = if is_last { rw } else { (row_sum / rh).min(rw) };
            let mut cursor_y = ry;
            let count = row_items.len();
            for (k, (orig_idx, area)) in row_items.into_iter().enumerate() {
                let h = if k + 1 == count {
                    (ry + rh - cursor_y).max(0.0)
                } else if strip_w > 1e-9 {
                    (area / strip_w).min((ry + rh - cursor_y).max(0.0))
                } else {
                    0.0
                };
                out.push((
                    orig_idx,
                    Rect::new(rx as f32, cursor_y as f32, strip_w as f32, h as f32),
                ));
                cursor_y += h;
            }
            rx += strip_w;
            rw = (rw - strip_w).max(0.0);
        } else {
            // Horizontal strip along the top edge (width = rw).
            let strip_h = if is_last { rh } else { (row_sum / rw).min(rh) };
            let mut cursor_x = rx;
            let count = row_items.len();
            for (k, (orig_idx, area)) in row_items.into_iter().enumerate() {
                let w = if k + 1 == count {
                    (rx + rw - cursor_x).max(0.0)
                } else if strip_h > 1e-9 {
                    (area / strip_h).min((rx + rw - cursor_x).max(0.0))
                } else {
                    0.0
                };
                out.push((
                    orig_idx,
                    Rect::new(cursor_x as f32, ry as f32, w as f32, strip_h as f32),
                ));
                cursor_x += w;
            }
            ry += strip_h;
            rh = (rh - strip_h).max(0.0);
        }
    }

    out
}

/// Interactive squarified [`Treemap`] showing area-proportional tiles colored by signed
/// performance delta, with keyboard & pointer tile selection and a live detail footer.
pub struct Treemap<S> {
    key: Key,
    label: String,
    tiles: Vec<TreemapTile>,
    width: f32,
    height: f32,
    value_prefix: String,
    selected: Option<String>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> Treemap<S> {
    /// Creates a treemap with accessible `label` and `tiles`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        tiles: impl IntoIterator<Item = TreemapTile>,
    ) -> Treemap<S> {
        Treemap {
            key: key.into(),
            label: label.into(),
            tiles: tiles.into_iter().collect(),
            width: 540.0,
            height: 224.0,
            value_prefix: String::new(),
            selected: None,
            on_select: None,
        }
    }

    /// Sets the canvas dimensions in logical px (default `540.0 × 224.0`).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        let w = if width.is_finite() { width } else { 540.0 };
        let h = if height.is_finite() { height } else { 224.0 };
        self.width = w.clamp(200.0, 1200.0);
        self.height = h.clamp(120.0, 600.0);
        self
    }

    /// Sets an optional prefix prepended to formatted values (e.g. `"$"`).
    pub fn value_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.value_prefix = prefix.into();
        self
    }

    /// Highlights the currently selected tile by `id`.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// Called with the tile's `id` when a tile is clicked or navigated via keyboard.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the treemap element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let k = self.key.as_str().to_owned();
        let weights: Vec<f64> = self.tiles.iter().map(|tile| tile.value).collect();
        let total_val: f64 = weights.iter().sum();
        let layout = squarify_tiles(&weights, Rect::new(0.0, 0.0, self.width, self.height));
        let ordered_ids: Vec<String> = layout
            .iter()
            .map(|&(idx, _)| self.tiles[idx].id.clone())
            .collect();

        let mut canvas = el()
            .w(self.width)
            .h(self.height)
            .shrink(0.0)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .clip();

        for (order_pos, (orig_idx, rect)) in layout.into_iter().enumerate() {
            let tile = &self.tiles[orig_idx];
            let is_sel = self.selected.as_deref() == Some(tile.id.as_str());
            let tone = tile.tone();
            let base_col = tone_color(t, tone);
            let mag = (tile.delta_pct.abs() / 10.0).clamp(0.25, 1.0) as f32;
            let mix_amt = if tone == Tone::Neutral {
                0.0
            } else if dark {
                0.12 + mag * 0.14
            } else {
                0.07 + mag * 0.11
            };
            let rest_fill = if tone == Tone::Neutral {
                c.raised
            } else {
                c.raised.mix(base_col, mix_amt)
            };
            let border_col = if is_sel {
                c.accent
            } else if tone == Tone::Neutral {
                c.line_strong
            } else {
                base_col.with_alpha(if dark { 0.48 } else { 0.36 })
            };

            let gap = 2.0f32;
            let tw = (rect.w - gap * 2.0).max(0.0);
            let th = (rect.h - gap * 2.0).max(0.0);
            if tw < 4.0 || th < 4.0 {
                continue;
            }

            let val_str = format!("{}{}", self.value_prefix, fmt_compact(tile.value));
            let delta_str = fmt_signed_pct(tile.delta_pct);
            let ink = tone_ink(t, tone);

            let mut inner = col()
                .w_full()
                .h_full()
                .pad_xy(if tw >= 90.0 { 8.0 } else { 5.0 }, 6.0)
                .gap(2.0)
                .justify(Justify::SpaceBetween)
                .clip();

            if tw >= 44.0 && th >= 22.0 {
                let mut top_row = row().w_full().align(Align::Center).gap(4.0);
                top_row = top_row.child(
                    text(tile.label.clone())
                        .grow(1.0)
                        .min_w(0.0)
                        .font_size(if tw >= 110.0 { 12.0 } else { 11.0 })
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .wrap(false),
                );
                if tw >= 120.0 && (38.0..62.0).contains(&th) {
                    top_row = top_row.child(
                        text(delta_str.clone())
                            .shrink(0.0)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(ink)
                            .wrap(false),
                    );
                }
                inner = inner.child(top_row);
            }

            if tw >= 56.0 && th >= 42.0 {
                let mut bot = col().w_full().gap(1.0);
                bot = bot.child(
                    text(val_str.clone())
                        .family(Family::Mono)
                        .font_size(if tw >= 110.0 { 12.0 } else { 11.0 })
                        .weight(t.text.weight.medium)
                        .color(c.text_body)
                        .wrap(false),
                );
                if th >= 62.0 && tw >= 64.0 {
                    bot = bot.child(
                        text(delta_str.clone())
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(ink)
                            .wrap(false),
                    );
                }
                inner = inner.child(bot);
            }

            let tile_id = tile.id.clone();
            let mut btn = el()
                .key(format!("{k}:tile-{}", tile.id))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("{}, {}, {}", tile.label, val_str, delta_str))
                .selected(is_sel)
                .absolute()
                .left(rect.x + gap)
                .top(rect.y + gap)
                .size(tw, th)
                .radius(t.radii.small)
                .fill(rest_fill)
                .hover_fill(hover_surface(t, rest_fill))
                .pressed_fill(held_surface(t, rest_fill))
                .border(if is_sel { 2.0 } else { 1.0 }, border_col)
                .clip()
                .animate(quick(t))
                .child(inner);

            if let Some(ref on_sel) = self.on_select {
                let f = Rc::clone(on_sel);
                let id_click = tile_id.clone();
                btn = btn.on_press_with(move |s, a| f(s, a, id_click.clone()));

                let f_key = Rc::clone(on_sel);
                let ids = ordered_ids.clone();
                let k_prefix = k.clone();
                btn = btn.on_key_with(move |s, a, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ids.is_empty() {
                        return false;
                    }
                    let next_pos = match ev.key.as_str() {
                        "ArrowRight" | "ArrowDown" => (order_pos + 1) % ids.len(),
                        "ArrowLeft" | "ArrowUp" => (order_pos + ids.len() - 1) % ids.len(),
                        _ => return false,
                    };
                    let target_id = ids[next_pos].clone();
                    a.focus(Key::from(format!("{k_prefix}:tile-{target_id}")));
                    f_key(s, a, target_id);
                    true
                });
            }

            canvas = canvas.child(pressable(t, btn, false));
        }

        // Detail summary footer
        let sel_tile = self
            .selected
            .as_deref()
            .and_then(|sid| self.tiles.iter().find(|tile| tile.id == sid));

        let footer = match sel_tile {
            Some(tile) => {
                let share = if total_val > 0.0 {
                    (tile.value / total_val * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                };
                let tone = tile.tone();
                let mut frow = row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .pad_xy(10.0, 7.0)
                    .radius(t.radii.small)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(
                        text(tile.label.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    );
                if let Some(ref cat) = tile.category {
                    frow = frow.child(
                        text(cat.clone())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    );
                }
                frow.child(el().grow(1.0))
                    .child(
                        text(format!(
                            "{}{} · {:.1}% share",
                            self.value_prefix,
                            fmt_compact(tile.value),
                            share
                        ))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_body),
                    )
                    .child(
                        row()
                            .pad_xy(7.0, 2.0)
                            .radius(t.radii.pill)
                            .fill(tone_tint(t, tone))
                            .child(
                                text(fmt_signed_pct(tile.delta_pct))
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.semibold)
                                    .color(tone_ink(t, tone)),
                            ),
                    )
            }
            None => row()
                .w_full()
                .align(Align::Center)
                .gap(8.0)
                .pad_xy(10.0, 7.0)
                .radius(t.radii.small)
                .fill(c.sunken)
                .border(1.0, c.line)
                .child(
                    text(format!("{} tiles", self.tiles.len()))
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                )
                .child(el().grow(1.0))
                .child(
                    text(format!(
                        "Total {}{}",
                        self.value_prefix,
                        fmt_compact(total_val)
                    ))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
                ),
        };

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(row().w_full().justify(Justify::Center).child(canvas))
            .child(footer)
    }
}

// ---------------------------------------------------------------------------
// 2. LineBarChart (Dual-metric vertical bars + overlaid GPU vector curve)
// ---------------------------------------------------------------------------

/// One aligned dual-metric sample point in a [`LineBarChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct LineBarPoint {
    /// X-axis category label (e.g. `"Mon"`, `"Q1"`).
    pub label: String,
    /// Primary volume value plotted as a vertical bar (`>= 0.0`).
    pub bar_value: f64,
    /// Secondary rate or latency value plotted on the overlaid vector curve.
    pub line_value: f64,
}

impl LineBarPoint {
    /// Creates a dual-metric point with finite-guarded bar and line values.
    pub fn new(label: impl Into<String>, bar_value: f64, line_value: f64) -> LineBarPoint {
        LineBarPoint {
            label: label.into(),
            bar_value: finite_f64(bar_value).max(0.0),
            line_value: finite_f64(line_value),
        }
    }
}

/// Computes `(max_bar, min_line, max_line)` bounds across `points` with finite guards and safe
/// non-zero spans.
pub fn line_bar_bounds(points: &[LineBarPoint]) -> (f64, f64, f64) {
    let mut max_bar = 0.0_f64;
    let mut min_line = f64::INFINITY;
    let mut max_line = f64::NEG_INFINITY;
    for pt in points {
        let bv = finite_f64(pt.bar_value).max(0.0);
        let lv = finite_f64(pt.line_value);
        max_bar = max_bar.max(bv);
        min_line = min_line.min(lv);
        max_line = max_line.max(lv);
    }
    if max_bar <= 1e-6 {
        max_bar = 1.0;
    }
    if !min_line.is_finite() || !max_line.is_finite() {
        min_line = 0.0;
        max_line = 1.0;
    } else if (max_line - min_line).abs() < 1e-6 {
        min_line = (min_line - 1.0).min(0.0);
        max_line += 1.0;
    }
    (max_bar, min_line, max_line)
}

/// Dual-metric combo chart combining vertical volume bars with an overlaid GPU vector `Path`
/// line series, circular markers, aligned X-axis labels, legend, and point selection.
pub struct LineBarChart<S> {
    key: Key,
    label: String,
    points: Vec<LineBarPoint>,
    bar_name: String,
    line_name: String,
    bar_unit: String,
    line_unit: String,
    bar_tone: Tone,
    line_tone: Tone,
    width: f32,
    height: f32,
    active: Option<usize>,
    on_hover: Option<Handler<S, Option<usize>>>,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> LineBarChart<S> {
    /// Creates a combo chart with accessible `label` and dual-metric `points`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        points: impl IntoIterator<Item = LineBarPoint>,
    ) -> LineBarChart<S> {
        LineBarChart {
            key: key.into(),
            label: label.into(),
            points: points.into_iter().collect(),
            bar_name: "Volume".to_string(),
            line_name: "Rate".to_string(),
            bar_unit: String::new(),
            line_unit: String::new(),
            bar_tone: Tone::Accent,
            line_tone: Tone::Warning,
            width: 520.0,
            height: 184.0,
            active: None,
            on_hover: None,
            on_select: None,
        }
    }

    /// Names the bar series and line series displayed in the legend.
    pub fn series_names(
        mut self,
        bar_name: impl Into<String>,
        line_name: impl Into<String>,
    ) -> Self {
        self.bar_name = bar_name.into();
        self.line_name = line_name.into();
        self
    }

    /// Sets unit suffixes for bar and line readouts (e.g. `" req"` and `" ms"`).
    pub fn units(mut self, bar_unit: impl Into<String>, line_unit: impl Into<String>) -> Self {
        self.bar_unit = bar_unit.into();
        self.line_unit = line_unit.into();
        self
    }

    /// Sets semantic tones for the bar series and overlaid line series.
    pub fn tones(mut self, bar_tone: Tone, line_tone: Tone) -> Self {
        self.bar_tone = bar_tone;
        self.line_tone = line_tone;
        self
    }

    /// Sets the plot canvas dimensions in logical px (default `520.0 × 184.0`).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        let w = if width.is_finite() { width } else { 520.0 };
        let h = if height.is_finite() { height } else { 184.0 };
        self.width = w.clamp(220.0, 1200.0);
        self.height = h.clamp(110.0, 420.0);
        self
    }

    /// Highlights the active/selected point index.
    pub fn active(mut self, idx: Option<usize>) -> Self {
        self.active = idx;
        self
    }

    /// Called with `Some(index)` while hovering a column and `None` on leave.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Called with `index` when a point column is clicked.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the dual-metric combo chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let k = self.key.as_str().to_owned();
        let bar_col = tone_color(t, self.bar_tone);
        let line_col = tone_color(t, self.line_tone);
        let (w, h) = (self.width, self.height);
        let pad_x = 10.0f32;
        let pad_top = 14.0f32;
        let pad_bot = 8.0f32;
        let inner_w = (w - pad_x * 2.0).max(1.0);
        let inner_h = (h - pad_top - pad_bot).max(1.0);
        let baseline_y = pad_top + inner_h;
        let view = Rect::new(0.0, 0.0, w, h);

        let n = self.points.len();
        let active_idx = self.active.filter(|&i| i < n);
        let (max_bar, min_line, max_line) = line_bar_bounds(&self.points);
        let line_span = max_line - min_line;
        let line_min = min_line - line_span * 0.12;
        let line_max = max_line + line_span * 0.12;

        // Top legend + live readout
        let mut header = row()
            .w_full()
            .align(Align::Center)
            .gap(12.0)
            .child(
                row()
                    .align(Align::Center)
                    .gap(5.0)
                    .child(
                        el().size(9.0, 9.0)
                            .radius(2.0)
                            .fill(bar_col.with_alpha(if dark { 0.72 } else { 0.65 })),
                    )
                    .child(
                        text(self.bar_name.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_body),
                    ),
            )
            .child(
                row()
                    .align(Align::Center)
                    .gap(5.0)
                    .child(
                        row()
                            .align(Align::Center)
                            .child(el().size(12.0, 2.0).radius(1.0).fill(line_col)),
                    )
                    .child(
                        text(self.line_name.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_body),
                    ),
            )
            .child(el().grow(1.0));

        if let Some(pt) = active_idx
            .and_then(|i| self.points.get(i))
            .or_else(|| self.points.last())
        {
            header = header.child(
                row()
                    .align(Align::Center)
                    .gap(8.0)
                    .pad_xy(8.0, 3.0)
                    .radius(t.radii.small)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(
                        text(pt.label.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(format!("{}{}", fmt_compact(pt.bar_value), self.bar_unit))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(tone_ink(t, self.bar_tone)),
                    )
                    .child(
                        text(format!("{}{}", fmt_compact(pt.line_value), self.line_unit))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(tone_ink(t, self.line_tone)),
                    ),
            );
        }

        let mut plot = el().size(w, h).shrink(0.0);

        // Horizontal hairline gridlines
        for i in 0..4 {
            let y = pad_top + (i as f32 / 3.0) * inner_h;
            plot = plot.child(
                el().absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(y)
                    .h(1.0)
                    .fill(c.line.with_alpha(0.55)),
            );
        }

        let mut line_pts: Vec<Point> = Vec::with_capacity(n);
        let mut x_axis = el().w(w).h(18.0).shrink(0.0);

        if n > 0 {
            let col_w = inner_w / n as f32;
            let bar_w = (col_w * 0.44).clamp(10.0, 34.0);

            for (i, pt) in self.points.iter().enumerate() {
                let col_left = pad_x + i as f32 * col_w;
                let cx_i = col_left + col_w * 0.5;
                let is_act = active_idx == Some(i);

                let bar_frac = (pt.bar_value / max_bar).clamp(0.0, 1.0) as f32;
                let bar_h = (bar_frac * inner_h).max(if pt.bar_value > 0.0 { 3.0 } else { 0.0 });
                let bar_top = baseline_y - bar_h;

                let line_norm =
                    ((pt.line_value - line_min) / (line_max - line_min)).clamp(0.0, 1.0) as f32;
                let line_y = pad_top + (1.0 - line_norm) * inner_h;
                line_pts.push(Point::new(cx_i, line_y));

                // Interactive hit column behind bar
                let mut hit = el()
                    .key(format!("{k}:col{i}"))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(format!(
                        "{}: {}{}, {}{}",
                        pt.label,
                        fmt_compact(pt.bar_value),
                        self.bar_unit,
                        fmt_compact(pt.line_value),
                        self.line_unit
                    ))
                    .selected(is_act)
                    .absolute()
                    .left(col_left + 1.0)
                    .top(pad_top - 4.0)
                    .size((col_w - 2.0).max(8.0), inner_h + 8.0)
                    .radius(t.radii.small)
                    .fill(if is_act {
                        selected_fill(t)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(if is_act { hover_selected(t) } else { hover(t) })
                    .animate(quick(t));
                if let Some(ref on_h) = self.on_hover {
                    let f = Rc::clone(on_h);
                    hit = hit.on_hover_with(move |s, a, over| {
                        if over {
                            f(s, a, Some(i));
                        }
                    });
                }
                if let Some(ref on_sel) = self.on_select {
                    let f = Rc::clone(on_sel);
                    hit = hit.on_press_with(move |s, a| f(s, a, i));
                }
                plot = plot.child(pressable(t, hit, false));

                // Primary bar
                let bar_alpha = if is_act {
                    if dark { 0.88 } else { 0.85 }
                } else if dark {
                    0.46
                } else {
                    0.38
                };
                plot = plot.child(
                    el().key(format!("{k}:bar{i}"))
                        .absolute()
                        .left(cx_i - bar_w * 0.5)
                        .top(bar_top)
                        .size(bar_w, bar_h)
                        .radius(t.radii.small)
                        .fill(bar_col.with_alpha(bar_alpha))
                        .border(1.0, bar_col.with_alpha(if is_act { 0.95 } else { 0.55 }))
                        .a11y_hidden(true)
                        .animate(gentle(t)),
                );

                // Aligned X-axis label directly below column
                x_axis = x_axis.child(
                    row()
                        .absolute()
                        .left(col_left)
                        .top(0.0)
                        .w(col_w)
                        .h(18.0)
                        .center()
                        .child(
                            text(pt.label.clone())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .weight(if is_act {
                                    t.text.weight.semibold
                                } else {
                                    t.text.weight.regular
                                })
                                .color(if is_act { c.text_strong } else { c.text_muted })
                                .wrap(false),
                        ),
                );
            }

            // Overlaid GPU vector curve
            if line_pts.len() >= 2 {
                let curve = smooth_rounded_path(&line_pts, 8.0);
                plot = plot.child(
                    path(curve)
                        .view_box(view)
                        .size(w, h)
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .path_stroke(line_col, 2.0)
                        .stroke_cap(Cap::Round)
                        .stroke_join(Join::Round)
                        .a11y_hidden(true),
                );
            }

            // Circular markers on curve
            for (i, &pt) in line_pts.iter().enumerate() {
                let is_act = active_idx == Some(i);
                let d = if is_act { 9.0 } else { 6.5 };
                plot = plot.child(
                    el().key(format!("{k}:dot{i}"))
                        .absolute()
                        .left(pt.x - d * 0.5)
                        .top(pt.y - d * 0.5)
                        .size(d, d)
                        .radius(d * 0.5)
                        .fill(c.raised)
                        .border(if is_act { 2.2 } else { 1.75 }, line_col)
                        .a11y_hidden(true)
                        .animate(slip_spring()),
                );
            }
        }

        if let Some(on_h) = self.on_hover {
            plot = plot.on_hover_with(move |s, a, over| {
                if !over {
                    on_h(s, a, None);
                }
            });
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(header)
            .child(
                col()
                    .w_full()
                    .align(Align::Center)
                    .gap(4.0)
                    .child(plot)
                    .child(x_axis),
            )
    }
}

// ---------------------------------------------------------------------------
// 3. DivergingBars (Signed horizontal gain/loss bars around vertical 0-axis)
// ---------------------------------------------------------------------------

/// One signed gain/loss row in [`DivergingBars`].
#[derive(Clone, Debug, PartialEq)]
pub struct DivergingItem {
    /// Stable identifier passed back to `on_select`.
    pub id: String,
    /// Row category label displayed on the left.
    pub label: String,
    /// Signed numeric delta: positive extends right (`Success`), negative extends left (`Danger`).
    pub value: f64,
    /// Optional detail string shown in the accessible name.
    pub detail: Option<String>,
}

impl DivergingItem {
    /// Creates a diverging bar row with finite-guarded signed `value`.
    pub fn new(id: impl Into<String>, label: impl Into<String>, value: f64) -> DivergingItem {
        DivergingItem {
            id: id.into(),
            label: label.into(),
            value: finite_f64(value),
            detail: None,
        }
    }

    /// Sets optional secondary detail context.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// Computes the symmetric maximum absolute magnitude across `items` (clamped to `>= 1e-6`).
pub fn diverging_max_abs(items: &[DivergingItem]) -> f64 {
    items
        .iter()
        .map(|it| finite_f64(it.value).abs())
        .fold(0.0_f64, f64::max)
        .max(1e-6)
}

/// Multi-row horizontal signed gain/loss bar chart sharing a vertical zero centerline:
/// positive values extend right in `Success`, negative values extend left in `Danger`.
pub struct DivergingBars<S> {
    key: Key,
    label: String,
    items: Vec<DivergingItem>,
    unit: String,
    positive_label: String,
    negative_label: String,
    selected: Option<String>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> DivergingBars<S> {
    /// Creates a diverging bar chart with accessible `label` and signed `items`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: impl IntoIterator<Item = DivergingItem>,
    ) -> DivergingBars<S> {
        DivergingBars {
            key: key.into(),
            label: label.into(),
            items: items.into_iter().collect(),
            unit: "%".to_string(),
            positive_label: "Gain".to_string(),
            negative_label: "Loss".to_string(),
            selected: None,
            on_select: None,
        }
    }

    /// Sets the unit suffix appended to numeric readouts (default `"%"`).
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Overrides the legend labels for negative (left) and positive (right) bars.
    pub fn side_labels(
        mut self,
        negative_label: impl Into<String>,
        positive_label: impl Into<String>,
    ) -> Self {
        self.negative_label = negative_label.into();
        self.positive_label = positive_label.into();
        self
    }

    /// Marks the row with `id` as selected.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// Called with the row's `id` when clicked or activated via keyboard.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the diverging bars element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let k = self.key.as_str().to_owned();
        let max_abs = diverging_max_abs(&self.items);

        let header = row()
            .w_full()
            .align(Align::Center)
            .gap(12.0)
            .child(
                row()
                    .align(Align::Center)
                    .gap(5.0)
                    .child(el().size(8.0, 8.0).radius(2.0).fill(c.danger))
                    .child(
                        text(self.negative_label.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_body),
                    ),
            )
            .child(
                row()
                    .align(Align::Center)
                    .gap(5.0)
                    .child(el().size(8.0, 8.0).radius(2.0).fill(c.success))
                    .child(
                        text(self.positive_label.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_body),
                    ),
            )
            .child(el().grow(1.0))
            .child(
                text(format!(
                    "-{}{} · 0 · +{}{}",
                    fmt_compact(max_abs),
                    self.unit,
                    fmt_compact(max_abs),
                    self.unit
                ))
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted),
            );

        let mut rows = col().w_full().gap(4.0);
        for item in self.items {
            let is_sel = self.selected.as_deref() == Some(item.id.as_str());
            let frac = (item.value.abs() / max_abs).clamp(0.0, 1.0) as f32;
            let tone = if item.value > 1e-6 {
                Tone::Success
            } else if item.value < -1e-6 {
                Tone::Danger
            } else {
                Tone::Neutral
            };
            let val_txt = fmt_signed_unit(item.value, &self.unit);

            let neg_half = row()
                .w(0.0)
                .grow(1.0)
                .h(18.0)
                .align(Align::Center)
                .justify(Justify::End)
                .child(el().w(0.0).grow(if item.value < -1e-6 {
                    (1.0 - frac).max(0.0)
                } else {
                    1.0
                }))
                .child(if item.value < -1e-6 {
                    el().w(0.0)
                        .min_w(4.0)
                        .grow(frac)
                        .h(14.0)
                        .radius(t.radii.small)
                        .fill(c.danger.with_alpha(if is_sel {
                            0.92
                        } else if dark {
                            0.72
                        } else {
                            0.68
                        }))
                        .animate(gentle(t))
                } else {
                    el().w(0.0)
                });

            let pos_half = row()
                .w(0.0)
                .grow(1.0)
                .h(18.0)
                .align(Align::Center)
                .justify(Justify::Start)
                .child(if item.value > 1e-6 {
                    el().w(0.0)
                        .min_w(4.0)
                        .grow(frac)
                        .h(14.0)
                        .radius(t.radii.small)
                        .fill(c.success.with_alpha(if is_sel {
                            0.92
                        } else if dark {
                            0.72
                        } else {
                            0.68
                        }))
                        .animate(gentle(t))
                } else {
                    el().w(0.0)
                })
                .child(el().w(0.0).grow(if item.value > 1e-6 {
                    (1.0 - frac).max(0.0)
                } else {
                    1.0
                }));

            let track = row()
                .w(0.0)
                .grow(1.0)
                .min_w(100.0)
                .h(22.0)
                .align(Align::Center)
                .gap(2.0)
                .child(neg_half)
                .child(
                    el().w(1.5)
                        .h(22.0)
                        .shrink(0.0)
                        .fill(c.line_strong)
                        .a11y_hidden(true),
                )
                .child(pos_half);

            let a11y_lbl = match &item.detail {
                Some(d) => format!("{} ({}): {}", item.label, d, val_txt),
                None => format!("{}: {}", item.label, val_txt),
            };
            let item_id = item.id.clone();

            let mut r = row()
                .key(format!("{k}:row-{}", item.id))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(a11y_lbl)
                .selected(is_sel)
                .w_full()
                .align(Align::Center)
                .gap(10.0)
                .pad_xy(8.0, 4.0)
                .radius(t.radii.small)
                .fill(if is_sel {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                .animate(quick(t))
                .child(
                    text(item.label)
                        .w(112.0)
                        .shrink(0.0)
                        .font_size(t.text.sm.size)
                        .weight(if is_sel {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if is_sel { c.text_strong } else { c.text_body })
                        .wrap(false),
                )
                .child(track)
                .child(
                    text(val_txt)
                        .w(62.0)
                        .shrink(0.0)
                        .text_align(TextAlign::End)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(tone_ink(t, tone))
                        .wrap(false),
                );

            if let Some(ref on_sel) = self.on_select {
                let f = Rc::clone(on_sel);
                r = r
                    .cursor(Cursor::Pointer)
                    .on_press_with(move |s, a| f(s, a, item_id.clone()));
            }
            rows = rows.child(pressable(t, r, false));
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(header)
            .child(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squarify_handles_empty_and_invalid_weights() {
        let b = Rect::new(0.0, 0.0, 400.0, 200.0);
        assert!(squarify_tiles(&[], b).is_empty());
        assert!(squarify_tiles(&[0.0, -5.0, f64::NAN, f64::INFINITY], b).is_empty());
        assert!(squarify_tiles(&[10.0, 20.0], Rect::new(0.0, 0.0, 0.0, 200.0)).is_empty());
        assert!(squarify_tiles(&[10.0], Rect::new(0.0, 0.0, f32::NAN, 100.0)).is_empty());
    }

    #[test]
    fn squarify_conserves_exact_area_and_bounds() {
        let bounds = Rect::new(10.0, 20.0, 500.0, 250.0);
        let weights = [60.0, 40.0, 25.0, 15.0, 10.0, 0.0, -4.0, f64::NAN];
        let rects = squarify_tiles(&weights, bounds);
        assert_eq!(rects.len(), 5);

        let expected_area = f64::from(bounds.w) * f64::from(bounds.h);
        let mut sum_area = 0.0_f64;
        for &(_, r) in &rects {
            assert!(r.w > 0.0 && r.h > 0.0);
            assert!(r.x >= bounds.x - 1e-3);
            assert!(r.y >= bounds.y - 1e-3);
            assert!(r.x + r.w <= bounds.x + bounds.w + 1e-2);
            assert!(r.y + r.h <= bounds.y + bounds.h + 1e-2);
            sum_area += f64::from(r.w) * f64::from(r.h);
        }
        assert!(
            (sum_area - expected_area).abs() < 1.0,
            "area drift: {sum_area} vs {expected_area}"
        );

        // Verify largest weight came first and got proportional area (60 / 150 = 40%)
        assert_eq!(rects[0].0, 0);
        let first_area = f64::from(rects[0].1.w) * f64::from(rects[0].1.h);
        let ratio = first_area / expected_area;
        assert!((ratio - 0.4).abs() < 1e-3, "ratio={ratio}");
    }

    #[test]
    fn line_bar_bounds_guards_non_finite_and_flat_series() {
        let pts = [
            LineBarPoint::new("A", f64::NAN, f64::INFINITY),
            LineBarPoint::new("B", -10.0, 5.0),
            LineBarPoint::new("C", 120.0, 5.0),
        ];
        let (max_bar, min_line, max_line) = line_bar_bounds(&pts);
        assert_eq!(max_bar, 120.0);
        assert!(max_line > min_line);
        assert!(min_line.is_finite() && max_line.is_finite());

        let (empty_bar, e_min, e_max) = line_bar_bounds(&[]);
        assert_eq!(empty_bar, 1.0);
        assert_eq!((e_min, e_max), (0.0, 1.0));
    }

    #[test]
    fn diverging_max_abs_guards_empty_and_nan() {
        assert!(diverging_max_abs(&[]) > 0.0);
        let items = [
            DivergingItem::new("a", "A", -18.5),
            DivergingItem::new("b", "B", f64::NAN),
            DivergingItem::new("c", "C", 12.0),
        ];
        assert!((diverging_max_abs(&items) - 18.5).abs() < 1e-6);
    }

    #[test]
    fn treemap_tile_tone_maps_signed_delta() {
        assert_eq!(TreemapTile::new("a", "A", 10.0, 4.2).tone(), Tone::Success);
        assert_eq!(TreemapTile::new("b", "B", 10.0, -1.8).tone(), Tone::Danger);
        assert_eq!(TreemapTile::new("c", "C", 10.0, 0.01).tone(), Tone::Neutral);
        assert_eq!(TreemapTile::new("d", "D", f64::NAN, f64::NAN).value, 0.0);
    }
}
