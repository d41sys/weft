//! Dashboard telemetry strips (inspired by Tremor, Statuspage & macOS Storage):
//! - [`Tracker`]: uptime / daily health bar strip (`99.98% uptime`)
//! - [`DeltaBar`]: bidirectional positive/negative change bar centered at `0`
//! - [`CategoryBar`]: proportional multi-segment breakdown bar with legend

use weft::{Align, Color, Cx, El, Family, Key, Role, col, el, row, text, wrap_row};

use crate::choice::Tone;
use crate::look::tone_color;

/// One day / bucket inside a [`Tracker`] uptime strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackerSlice {
    /// Semantic health tone (`Success`, `Warning`, `Danger`, `Neutral`, `Accent`).
    pub tone: Tone,
    /// Accessible description for this bucket (e.g. `"Dec 5 — Operational"`).
    pub label: String,
}

impl TrackerSlice {
    /// Creates a tracker slice with `tone` and accessible `label`.
    pub fn new(tone: Tone, label: impl Into<String>) -> TrackerSlice {
        TrackerSlice {
            tone,
            label: label.into(),
        }
    }
}

/// Horizontal uptime / health status bar strip (like Tremor `Tracker` and Statuspage).
pub struct Tracker {
    key: Key,
    label: String,
    summary: Option<String>,
    slices: Vec<TrackerSlice>,
    height: f32,
}

impl Tracker {
    /// Creates a tracker strip with `label` and ordered `slices`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        slices: impl IntoIterator<Item = TrackerSlice>,
    ) -> Tracker {
        Tracker {
            key: key.into(),
            label: label.into(),
            summary: None,
            slices: slices.into_iter().collect(),
            height: 26.0,
        }
    }

    /// Optional right-aligned summary readout (e.g. `"99.98% uptime"`).
    pub fn summary(mut self, words: impl Into<String>) -> Self {
        self.summary = Some(words.into());
        self
    }

    /// Sets the vertical pill height in logical px (default `26.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.clamp(12.0, 48.0);
        self
    }

    /// Builds the tracker element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut head = row().w_full().align(Align::Center).child(
            text(self.label.clone())
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(c.text_strong)
                .grow(1.0),
        );
        if let Some(sum) = self.summary {
            head = head.child(
                text(sum)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        }

        let mut bars = row().w_full().h(self.height).gap(3.0).align(Align::Stretch);
        for (i, sl) in self.slices.into_iter().enumerate() {
            let fill = if sl.tone == Tone::Neutral {
                c.line_strong
            } else {
                tone_color(t, sl.tone)
            };
            bars = bars.child(
                el().key(format!("{}:s{i}", self.key))
                    .label(sl.label)
                    .w(0.0)
                    .grow(1.0)
                    .h_full()
                    .radius(2.5)
                    .fill(fill),
            );
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .gap(6.0)
            .child(head)
            .child(bars)
    }
}

/// Bidirectional positive/negative change bar centered at `0` (inspired by Tremor `DeltaBar`).
pub struct DeltaBar {
    key: Key,
    label: String,
    value: f64,
    max_abs: f64,
    increase_is_positive: bool,
}

impl DeltaBar {
    /// Creates a delta bar for signed `value` (default scale `-100.0..=100.0`).
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: f64) -> DeltaBar {
        DeltaBar {
            key: key.into(),
            label: label.into(),
            value,
            max_abs: 100.0,
            increase_is_positive: true,
        }
    }

    /// Sets the maximum absolute scale value (default `100.0`).
    pub fn max_abs(mut self, max: f64) -> Self {
        self.max_abs = max.abs().max(1.0);
        self
    }

    /// When `false`, negative deltas are colored green (e.g. latency reduction).
    pub fn increase_is_positive(mut self, positive: bool) -> Self {
        self.increase_is_positive = positive;
        self
    }

    /// Normalized signed fraction in `[-1.0, 1.0]`.
    pub fn fraction(&self) -> f32 {
        (self.value / self.max_abs).clamp(-1.0, 1.0) as f32
    }

    /// Builds the delta bar element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let frac = self.fraction();
        let good = if self.increase_is_positive {
            frac >= 0.0
        } else {
            frac <= 0.0
        };
        let bar_col = if frac.abs() < 1e-4 {
            c.text_muted
        } else if good {
            c.success
        } else {
            c.danger
        };
        let mag = frac.abs();

        let left_half = row()
            .w(0.0)
            .grow(1.0)
            .h(8.0)
            .child(el().w(0.0).grow(1.0 - if frac < 0.0 { mag } else { 0.0 }))
            .child(
                el().w(0.0)
                    .grow(if frac < 0.0 { mag } else { 0.0 })
                    .h_full()
                    .radius(3.0)
                    .fill(bar_col),
            );
        let right_half = row()
            .w(0.0)
            .grow(1.0)
            .h(8.0)
            .child(
                el().w(0.0)
                    .grow(if frac > 0.0 { mag } else { 0.0 })
                    .h_full()
                    .radius(3.0)
                    .fill(bar_col),
            )
            .child(el().w(0.0).grow(1.0 - if frac > 0.0 { mag } else { 0.0 }));

        let track = row()
            .w_full()
            .h(12.0)
            .align(Align::Center)
            .pad_xy(2.0, 0.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.pill)
            .child(left_half)
            .child(el().w(1.5).h(12.0).fill(c.text_muted).shrink(0.0))
            .child(right_half);

        let sign = if self.value > 0.0 { "+" } else { "" };
        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label.clone())
            .w_full()
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text(self.label)
                            .font_size(t.text.xs.size)
                            .color(c.text_body)
                            .grow(1.0),
                    )
                    .child(
                        text(format!("{sign}{:.1}%", self.value))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(bar_col),
                    ),
            )
            .child(track)
    }
}

/// One proportional category in a [`CategoryBar`].
#[derive(Clone, Debug)]
pub struct CategorySlice {
    /// Legend label (e.g. `"Apps"`, `"System"`).
    pub label: String,
    /// Non-negative numeric value.
    pub value: f64,
    /// Optional explicit color (defaults to semantic palette).
    pub color: Option<Color>,
    /// Optional formatted readout (e.g. `"48 GB"`).
    pub detail: Option<String>,
}

impl CategorySlice {
    /// Creates a category slice with `label` and `value`.
    pub fn new(label: impl Into<String>, value: f64) -> CategorySlice {
        CategorySlice {
            label: label.into(),
            value: value.max(0.0),
            color: None,
            detail: None,
        }
    }

    /// Sets an explicit segment color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets a formatted readout shown in the legend.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }
}

/// Proportional multi-segment breakdown bar (inspired by macOS Storage & Tremor `CategoryBar`).
pub struct CategoryBar {
    key: Key,
    label: String,
    slices: Vec<CategorySlice>,
    height: f32,
}

impl CategoryBar {
    /// Creates a category breakdown bar from `slices`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        slices: impl IntoIterator<Item = CategorySlice>,
    ) -> CategoryBar {
        CategoryBar {
            key: key.into(),
            label: label.into(),
            slices: slices.into_iter().collect(),
            height: 10.0,
        }
    }

    /// Sets the bar thickness in logical px (default `10.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.clamp(6.0, 24.0);
        self
    }

    /// Builds the category bar with legend.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let palette = [
            c.accent,
            c.success,
            c.warning,
            c.danger,
            c.text_muted,
            c.line_strong,
        ];
        let total: f64 = self.slices.iter().map(|s| s.value).sum::<f64>().max(1e-9);

        let mut strip = row()
            .w_full()
            .h(self.height)
            .gap(2.0)
            .radius(t.radii.pill)
            .clip();
        let mut legend = wrap_row().w_full().gap(t.spacing.s3);

        for (i, sl) in self.slices.into_iter().enumerate() {
            let colr = sl.color.unwrap_or(palette[i % palette.len()]);
            let frac = (sl.value / total) as f32;
            if frac > 0.0 {
                strip = strip.child(el().w(0.0).grow(frac).h_full().fill(colr));
            }
            let detail = sl
                .detail
                .unwrap_or_else(|| format!("{:.0}%", (sl.value / total) * 100.0));
            legend = legend.child(
                row()
                    .align(Align::Center)
                    .gap(5.0)
                    .child(el().size(8.0, 8.0).radius(4.0).fill(colr))
                    .child(text(sl.label).font_size(t.text.xs.size).color(c.text_body))
                    .child(
                        text(detail)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            );
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .gap(8.0)
            .child(strip)
            .child(legend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delta_bar_clamps_signed_fraction() {
        assert!((DeltaBar::new("d", "x", 50.0).fraction() - 0.5).abs() < 1e-6);
        assert!((DeltaBar::new("d", "x", -25.0).fraction() + 0.25).abs() < 1e-6);
        assert_eq!(DeltaBar::new("d", "x", 240.0).fraction(), 1.0);
        assert_eq!(DeltaBar::new("d", "x", -240.0).fraction(), -1.0);
    }
}
