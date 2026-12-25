//! Activity [`ContributionCalendar`] grid with 5 intensity levels and a Less/More legend.

use weft::{Align, Color, ColorExt, Cx, El, Key, Role, Theme, col, el, row, text};

use crate::choice::Tone;
use crate::look::{scaled, tone_color};

/// A contribution activity heatmap arranged in columns (weeks) × rows (days).
pub struct ContributionCalendar {
    key: Option<Key>,
    label: String,
    rows: usize,
    values: Vec<u32>,
    tone: Tone,
    cell: f32,
    gap: f32,
    show_legend: bool,
}

impl ContributionCalendar {
    /// Creates a heatmap with `values` laid out column-major (`rows` cells per column, default `7`).
    pub fn new(
        label: impl Into<String>,
        values: impl IntoIterator<Item = u32>,
    ) -> ContributionCalendar {
        ContributionCalendar {
            key: None,
            label: label.into(),
            rows: 7,
            values: values.into_iter().collect(),
            tone: Tone::Success,
            cell: 12.0,
            gap: 3.0,
            show_legend: true,
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets how many rows form one column (default `7` for days of the week).
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.clamp(1, 14);
        self
    }

    /// Sets the intensity semantic tone (default `Tone::Success`).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the square cell size in pixels (default `12.0`).
    pub fn cell_size(mut self, px: f32) -> Self {
        self.cell = px.clamp(8.0, 22.0);
        self
    }

    /// Shows or hides the `Less … More` intensity legend (default `true`).
    pub fn show_legend(mut self, on: bool) -> Self {
        self.show_legend = on;
        self
    }

    /// Builds the heatmap element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let base = tone_color(t, self.tone);
        let max_v = self.values.iter().copied().max().unwrap_or(0);
        let cols = self.values.len().div_ceil(self.rows);

        let mut grid = row().gap(self.gap).align(Align::Start);
        for col_idx in 0..cols {
            let mut week = col().gap(self.gap);
            for row_idx in 0..self.rows {
                let idx = col_idx * self.rows + row_idx;
                let v = self.values.get(idx).copied().unwrap_or(0);
                let lvl = bucket_level(v, max_v);
                week = week.child(
                    heat_cell(t, base, lvl, false)
                        .size(self.cell, self.cell)
                        .radius(2.5),
                );
            }
            grid = grid.child(week);
        }

        // As wide as the grid (and the legend at least), so the legend ends where the grid does.
        let grid_w = cols as f32 * (self.cell + self.gap) - self.gap;
        let mut root = col()
            .w_full()
            .max_w(grid_w.max(scaled(t, 140.0)))
            .gap(8.0)
            .role(Role::Image)
            .label(self.label)
            .child(row().w_full().scroll_x().hide_bar_x().child(grid));

        if self.show_legend {
            root = root.child(heat_scale(cx, base, "Less", "More"));
        }

        if let Some(k) = self.key {
            root = root.key(k);
        }
        root
    }
}

/// One cell of a heat grid at intensity `lvl` (`0..=4`) of `base`: empty cells sunken, the rest
/// `base` at growing strength. A cell that steps `back` (out of the lit row and column) is
/// blended most of the way to the sunken floor: a colour change, which animates without a layer.
/// Shared by [`ContributionCalendar`] and [`Heatmap`](crate::Heatmap), so the two read alike.
pub(crate) fn heat_cell<S>(t: &Theme, base: Color, lvl: u8, back: bool) -> El<S> {
    let c = &t.colors;
    let dark = t.scheme.is_dark();
    let fill = match lvl {
        0 => c.sunken,
        1 => base.with_alpha(if dark { 0.24 } else { 0.22 }),
        2 => base.with_alpha(if dark { 0.48 } else { 0.45 }),
        3 => base.with_alpha(if dark { 0.74 } else { 0.72 }),
        _ => base,
    };
    let fill = if back { fill.mix(c.sunken, 0.6) } else { fill };
    let edge = if lvl == 0 {
        c.line
    } else {
        base.with_alpha(0.18)
    };
    el().shrink(0.0).fill(fill).border(0.5, edge)
}

/// The "less … more" scale under a heat grid, with the app's words at its ends.
pub(crate) fn heat_scale<S>(cx: &Cx, base: Color, less: &str, more: &str) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let mut legend = row()
        .w_full()
        .align(Align::Center)
        .gap(4.0)
        .child(el().grow(1.0))
        .child(text(less).font_size(t.text.xs.size).color(c.text_muted));
    for lvl in 0..=4u8 {
        legend = legend.child(heat_cell(t, base, lvl, false).size(10.0, 10.0).radius(2.0));
    }
    legend.child(text(more).font_size(t.text.xs.size).color(c.text_muted))
}

/// Maps a value in `0..=max` into a 5-level intensity bucket (`0..=4`).
pub fn bucket_level(value: u32, max: u32) -> u8 {
    heat_level(f64::from(value), f64::from(max))
}

/// Maps a value in `0..=max` into a 5-level intensity bucket (`0..=4`): 0 for nothing (zero,
/// negative or not a number), then a quarter of the largest value per step.
pub fn heat_level(value: f64, max: f64) -> u8 {
    if value.is_nan() || max.is_nan() || value <= 0.0 || max <= 0.0 {
        return 0;
    }
    let ratio = value / max;
    if ratio <= 0.25 {
        1
    } else if ratio <= 0.50 {
        2
    } else if ratio <= 0.75 {
        3
    } else {
        4
    }
}

#[cfg(test)]
mod tests {
    use super::{bucket_level, heat_level};

    #[test]
    fn heat_level_takes_quarters_of_the_largest_and_nothing_for_none() {
        assert_eq!(heat_level(f64::NAN, 10.0), 0);
        assert_eq!(heat_level(-3.0, 10.0), 0);
        assert_eq!(heat_level(2.5, 10.0), 1);
        assert_eq!(heat_level(2.6, 10.0), 2);
        assert_eq!(heat_level(10.0, 10.0), 4);
        assert_eq!(heat_level(4.0, 0.0), 0);
    }

    #[test]
    fn bucket_level_maps_zero_and_quartiles() {
        assert_eq!(bucket_level(0, 10), 0);
        assert_eq!(bucket_level(2, 10), 1);
        assert_eq!(bucket_level(5, 10), 2);
        assert_eq!(bucket_level(7, 10), 3);
        assert_eq!(bucket_level(10, 10), 4);
    }
}
