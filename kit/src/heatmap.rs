//! Activity contribution [`Heatmap`] grid with 5 intensity levels and a Less/More legend.

use weft::{Align, Cx, El, Key, Role, col, el, row, text};

use crate::choice::Tone;
use crate::look::tone_color;

fn scaled(t: &weft::Theme, px: f32) -> f32 {
    px * (t.text.sm.size / 13.0)
}

/// A GitHub / Linear-style contribution activity heatmap arranged in columns (weeks) × rows (days).
pub struct Heatmap {
    key: Option<Key>,
    label: String,
    rows: usize,
    values: Vec<u32>,
    tone: Tone,
    cell: f32,
    gap: f32,
    show_legend: bool,
}

impl Heatmap {
    /// Creates a heatmap with `values` laid out column-major (`rows` cells per column, default `7`).
    pub fn new(label: impl Into<String>, values: impl IntoIterator<Item = u32>) -> Heatmap {
        Heatmap {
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
        let c = &t.colors;
        let base = tone_color(t, self.tone);
        let max_v = self.values.iter().copied().max().unwrap_or(0);
        let cols = self.values.len().div_ceil(self.rows);
        let dark = t.scheme.is_dark();

        let level_fill = |lvl: u8| match lvl {
            0 => c.sunken,
            1 => base.with_alpha(if dark { 0.24 } else { 0.22 }),
            2 => base.with_alpha(if dark { 0.48 } else { 0.45 }),
            3 => base.with_alpha(if dark { 0.74 } else { 0.72 }),
            _ => base,
        };

        let mut grid = row().gap(self.gap).align(Align::Start);
        for col_idx in 0..cols {
            let mut week = col().gap(self.gap);
            for row_idx in 0..self.rows {
                let idx = col_idx * self.rows + row_idx;
                let v = self.values.get(idx).copied().unwrap_or(0);
                let lvl = bucket_level(v, max_v);
                week = week.child(
                    el().size(self.cell, self.cell)
                        .shrink(0.0)
                        .radius(2.5)
                        .fill(level_fill(lvl))
                        .border(
                            0.5,
                            if lvl == 0 {
                                c.line
                            } else {
                                base.with_alpha(0.18)
                            },
                        ),
                );
            }
            grid = grid.child(week);
        }

        let mut root = col()
            .w_full()
            .gap(8.0)
            .role(Role::Image)
            .label(self.label)
            .child(row().w_full().scroll_x().hide_bar_x().child(grid));

        if self.show_legend {
            let mut legend = row()
                .w_full()
                .align(Align::Center)
                .gap(4.0)
                .child(el().grow(1.0))
                .child(text("Less").font_size(scaled(t, 11.0)).color(c.text_muted));
            for lvl in 0..=4u8 {
                legend = legend.child(
                    el().size(10.0, 10.0)
                        .shrink(0.0)
                        .radius(2.0)
                        .fill(level_fill(lvl))
                        .border(
                            0.5,
                            if lvl == 0 {
                                c.line
                            } else {
                                base.with_alpha(0.18)
                            },
                        ),
                );
            }
            legend = legend.child(text("More").font_size(scaled(t, 11.0)).color(c.text_muted));
            root = root.child(legend);
        }

        if let Some(k) = self.key {
            root = root.key(k);
        }
        root
    }
}

/// Maps a value in `0..=max` into a 5-level intensity bucket (`0..=4`).
pub fn bucket_level(value: u32, max: u32) -> u8 {
    if value == 0 || max == 0 {
        return 0;
    }
    let ratio =
        f32::from(value.min(u16::MAX as u32) as u16) / f32::from(max.min(u16::MAX as u32) as u16);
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
    use super::bucket_level;

    #[test]
    fn bucket_level_maps_zero_and_quartiles() {
        assert_eq!(bucket_level(0, 10), 0);
        assert_eq!(bucket_level(2, 10), 1);
        assert_eq!(bucket_level(5, 10), 2);
        assert_eq!(bucket_level(7, 10), 3);
        assert_eq!(bucket_level(10, 10), 4);
    }
}
