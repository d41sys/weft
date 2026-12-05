//! GPU vector [`DonutChart`] and [`DonutSlice`] breakdown ring with centered KPI label and legend.

use weft::{
    Align, Cap, Color, Cx, El, Family, Key, Path, Point, Rect, Role, col, el, path, row, text,
};

use crate::choice::Tone;
use crate::look::{gentle, tone_color};

/// One weighted slice inside a [`DonutChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct DonutSlice {
    /// Human-readable category label.
    pub label: String,
    /// Non-negative numeric value.
    pub value: f64,
    /// Semantic tone used when no explicit [`Self::color`] override is provided.
    pub tone: Tone,
    /// Optional explicit color override.
    pub color: Option<Color>,
}

impl DonutSlice {
    /// Creates a slice with `label`, numeric `value`, and semantic `tone`.
    pub fn new(label: impl Into<String>, value: f64, tone: Tone) -> DonutSlice {
        DonutSlice {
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

/// A vector donut ring chart rendered with [`weft::Path::arc`] segments, centered total KPI text,
/// and a clean right-hand percentage legend.
pub struct DonutChart {
    key: Key,
    label: String,
    slices: Vec<DonutSlice>,
    size: f32,
    thickness: f32,
    center_value: Option<String>,
    center_caption: Option<String>,
    show_legend: bool,
}

impl DonutChart {
    /// Creates a donut chart from `slices`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        slices: impl IntoIterator<Item = DonutSlice>,
    ) -> DonutChart {
        DonutChart {
            key: key.into(),
            label: label.into(),
            slices: slices.into_iter().collect(),
            size: 132.0,
            thickness: 14.0,
            center_value: None,
            center_caption: None,
            show_legend: true,
        }
    }

    /// Sets the ring outer diameter in pixels (default `132.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(64.0, 260.0);
        self
    }

    /// Sets the stroke thickness of the ring in pixels (default `14.0`).
    pub fn thickness(mut self, px: f32) -> Self {
        self.thickness = px.clamp(6.0, 32.0);
        self
    }

    /// Sets the primary value and secondary caption centered inside the ring.
    pub fn center(mut self, value: impl Into<String>, caption: impl Into<String>) -> Self {
        self.center_value = Some(value.into());
        self.center_caption = Some(caption.into());
        self
    }

    /// Controls whether the percentage legend is rendered beside the ring (default `true`).
    pub fn show_legend(mut self, on: bool) -> Self {
        self.show_legend = on;
        self
    }

    /// Builds the donut chart element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let s = self.size;
        let sw = self.thickness.min(s * 0.25);
        let r = (s - sw) * 0.5;
        let view = Rect::new(0.0, 0.0, s, s);
        let total: f64 = self.slices.iter().map(|sl| sl.value).sum();

        let mut base_circle = Path::new();
        base_circle.arc(
            Point::new(s * 0.5, s * 0.5),
            r,
            r,
            -std::f32::consts::FRAC_PI_2,
            std::f32::consts::TAU,
        );

        let mut ring = el()
            .role(Role::Image)
            .label(self.label)
            .size(s, s)
            .shrink(0.0)
            .center()
            .child(
                path(base_circle.clone())
                    .view_box(view)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(s, s)
                    .path_stroke(c.sunken, sw),
            );

        let spans = slice_spans(&self.slices);
        for (i, (start, end)) in spans.iter().enumerate() {
            if *end <= *start {
                continue;
            }
            let color = self.slices[i]
                .color
                .unwrap_or_else(|| tone_color(t, self.slices[i].tone));
            ring = ring.child(
                path(base_circle.clone())
                    .key(format!("{}:s:{i}", self.key))
                    .view_box(view)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(s, s)
                    .path_stroke(color, sw)
                    .stroke_cap(Cap::Butt)
                    .trim(*start, *end)
                    .animate(gentle(t)),
            );
        }

        if let Some(val) = self.center_value {
            let mut center = col().align(Align::Center).gap(1.0).child(
                text(val)
                    .font_size(t.text.lg.size)
                    .family(Family::Mono)
                    .weight(t.text.weight.bold)
                    .color(c.text_strong),
            );
            if let Some(cap) = self.center_caption {
                center = center.child(text(cap).font_size(11.0).color(c.text_muted));
            }
            ring = ring.child(center);
        }

        if !self.show_legend {
            return el().key(self.key).child(ring);
        }

        let mut legend = col().grow(1.0).gap(7.0);
        for slice in &self.slices {
            let color = slice.color.unwrap_or_else(|| tone_color(t, slice.tone));
            let pct = if total > 0.0 {
                (slice.value / total * 100.0).round() as i32
            } else {
                0
            };
            legend = legend.child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(el().size(8.0, 8.0).shrink(0.0).radius(4.0).fill(color))
                    .child(
                        text(slice.label.clone())
                            .grow(1.0)
                            .font_size(t.text.sm.size)
                            .color(c.text_strong),
                    )
                    .child(
                        text(format!("{pct}%"))
                            .shrink(0.0)
                            .font_size(t.text.xs.size)
                            .family(Family::Mono)
                            .color(c.text_muted),
                    ),
            );
        }

        row()
            .key(self.key)
            .w_full()
            .align(Align::Center)
            .gap(18.0)
            .child(ring)
            .child(legend)
    }
}

/// Computes normalized `(start, end)` trim ranges in `0.0..=1.0` for each slice, leaving a subtle
/// gap between adjacent slices when multiple slices are present.
pub fn slice_spans(slices: &[DonutSlice]) -> Vec<(f32, f32)> {
    let total: f64 = slices.iter().map(|s| s.value).sum();
    if total <= 0.0 {
        return vec![(0.0, 0.0); slices.len()];
    }
    let non_zero = slices.iter().filter(|s| s.value > 0.0).count();
    let gap = if non_zero > 1 { 0.008_f32 } else { 0.0 };
    let mut cursor = 0.0_f32;
    let mut out = Vec::with_capacity(slices.len());
    for s in slices {
        let frac = (s.value / total) as f32;
        let start = cursor;
        let end = (cursor + frac - gap).max(start);
        out.push((start, end.min(1.0)));
        cursor += frac;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{DonutSlice, slice_spans};
    use crate::choice::Tone;

    #[test]
    fn donut_slice_spans_partition_unit_circle() {
        let slices = vec![
            DonutSlice::new("A", 50.0, Tone::Accent),
            DonutSlice::new("B", 30.0, Tone::Success),
            DonutSlice::new("C", 20.0, Tone::Warning),
        ];
        let spans = slice_spans(&slices);
        assert_eq!(spans.len(), 3);
        assert!((spans[0].0 - 0.0).abs() < 1e-4);
        assert!((spans[1].0 - 0.5).abs() < 1e-4);
        assert!((spans[2].0 - 0.8).abs() < 1e-4);
        assert!(spans[2].1 <= 1.0);
    }
}
