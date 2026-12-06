//! Threshold metric gauge [`Meter`] with automatic semantic warning/danger bands and optional
//! discrete pill segments.

use weft::{Align, Cx, El, Family, Key, Role, col, el, row, text};

use crate::choice::Tone;
use crate::look::{gentle, tone_color};

/// A threshold metric gauge bar (e.g., CPU, memory, quota, or storage usage) with automatic
/// semantic color thresholds and optional segmented ticks.
pub struct Meter {
    label: String,
    value: f32,
    warn_at: f32,
    danger_at: f32,
    readout: Option<String>,
    segments: Option<usize>,
    key: Option<Key>,
}

impl Meter {
    /// Creates a meter gauge with `label` and normalized `value` in `0.0..=1.0`.
    pub fn new(label: impl Into<String>, value: f32) -> Meter {
        Meter {
            label: label.into(),
            value: value.clamp(0.0, 1.0),
            warn_at: 0.70,
            danger_at: 0.90,
            readout: None,
            segments: None,
            key: None,
        }
    }

    /// Sets custom warning and danger thresholds in `0.0..=1.0`.
    pub fn thresholds(mut self, warn_at: f32, danger_at: f32) -> Self {
        self.warn_at = warn_at.clamp(0.0, 1.0);
        self.danger_at = danger_at.clamp(self.warn_at, 1.0);
        self
    }

    /// Displays a custom monospace readout string on the right (defaults to percentage).
    pub fn readout(mut self, text: impl Into<String>) -> Self {
        self.readout = Some(text.into());
        self
    }

    /// Splits the track into `count` discrete pill segments instead of a continuous bar.
    pub fn segments(mut self, count: usize) -> Self {
        self.segments = Some(count.clamp(2, 24));
        self
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Builds the meter element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let tone = if self.value >= self.danger_at {
            Tone::Danger
        } else if self.value >= self.warn_at {
            Tone::Warning
        } else {
            Tone::Success
        };
        let fill = tone_color(t, tone);
        let pct = (self.value * 100.0).round() as i32;
        let readout = self.readout.unwrap_or_else(|| format!("{pct}%"));

        let track: El<S> = if let Some(n) = self.segments {
            let filled = ((self.value * n as f32).round() as usize).min(n);
            let mut seg_row = row().w_full().h(7.0).gap(3.0);
            for i in 0..n {
                seg_row = seg_row.child(
                    el().w(0.0)
                        .grow(1.0)
                        .h_full()
                        .radius(3.5)
                        .fill(if i < filled { fill } else { c.sunken })
                        .animate(gentle(t)),
                );
            }
            seg_row
        } else {
            let mut bar = row().w_full().h(7.0).radius(3.5).fill(c.sunken).clip();
            if self.value > 0.0 {
                bar = bar.child(
                    el().w(0.0)
                        .grow(self.value)
                        .h_full()
                        .radius(3.5)
                        .fill(fill)
                        .animate(gentle(t)),
                );
            }
            if self.value < 1.0 {
                bar = bar.child(el().w(0.0).grow(1.0 - self.value).h_full());
            }
            bar
        };

        let mut root = col()
            .w_full()
            .gap(6.0)
            .role(Role::ProgressBar)
            .label(self.label.clone())
            .value_text(readout.clone())
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text(self.label)
                            .grow(1.0)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .child(
                        text(readout)
                            .font_size(t.text.xs.size)
                            .family(Family::Mono)
                            .color(c.text_muted),
                    ),
            )
            .child(track);
        if let Some(k) = self.key {
            root = root.key(k);
        }
        root
    }
}
