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
    base_tone: Tone,
    readout: Option<String>,
    segments: Option<usize>,
    height: f32,
    bar_only: bool,
    animated: bool,
    key: Option<Key>,
}

impl Meter {
    /// Creates a meter gauge with `label` and normalized `value` in `0.0..=1.0`.
    pub fn new(label: impl Into<String>, value: f32) -> Meter {
        let value = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Meter {
            label: label.into(),
            value,
            warn_at: 0.70,
            danger_at: 0.90,
            base_tone: Tone::Success,
            readout: None,
            segments: None,
            height: 7.0,
            bar_only: false,
            animated: true,
            key: None,
        }
    }

    /// Sets custom warning and danger thresholds in `0.0..=1.0` (pass `danger_at > 1.0` to disable
    /// the danger band). Non-finite inputs fall back safely without panicking.
    pub fn thresholds(mut self, warn_at: f32, danger_at: f32) -> Self {
        let w = if warn_at.is_finite() {
            warn_at.clamp(0.0, 1.0)
        } else {
            0.70
        };
        let d = if danger_at.is_finite() {
            if danger_at > 1.0 {
                1.01
            } else {
                danger_at.clamp(w, 1.0)
            }
        } else {
            0.90_f32.max(w)
        };
        self.warn_at = w;
        self.danger_at = d;
        self
    }

    /// Sets the semantic tone used below the warning threshold (default [`Tone::Success`]).
    pub fn base_tone(mut self, tone: Tone) -> Self {
        self.base_tone = tone;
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

    /// Sets the bar track height in logical pixels (default `7.0`). Non-finite inputs are ignored.
    pub fn height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.height = px.clamp(4.0, 24.0);
        }
        self
    }

    /// Renders only the gauge track (omitting the label/readout header row) when `true`.
    ///
    /// When keyed, the track carries the meter's key, `Role::ProgressBar`, accessible label,
    /// numeric range (`0..=100`), and its fill segment carries `{key}:fill`.
    pub fn bar_only(mut self, bar_only: bool) -> Self {
        self.bar_only = bar_only;
        self
    }

    /// Enables or disables smooth transition animation on the fill bar (default `true`).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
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
        let tone = if self.danger_at <= 1.0 && self.value >= self.danger_at {
            Tone::Danger
        } else if self.value >= self.warn_at {
            Tone::Warning
        } else {
            self.base_tone
        };
        let fill = tone_color(t, tone);
        let radius = self.height * 0.5;
        let pct = (self.value * 100.0).round() as i32;
        let custom_readout = self.readout.clone();
        let readout = self.readout.unwrap_or_else(|| format!("{pct}%"));

        let track: El<S> = if let Some(n) = self.segments {
            let filled = ((self.value * n as f32).round() as usize).min(n);
            let mut seg_row = row().w_full().h(self.height).gap(3.0);
            for i in 0..n {
                let mut seg = el()
                    .w(0.0)
                    .grow(1.0)
                    .h_full()
                    .radius(radius)
                    .fill(if i < filled { fill } else { c.sunken });
                if self.animated {
                    seg = seg.animate(gentle(t));
                }
                seg_row = seg_row.child(seg);
            }
            seg_row
        } else {
            let mut bar = row()
                .w_full()
                .h(self.height)
                .radius(radius)
                .fill(c.sunken)
                .clip();
            if self.bar_only {
                let mut fill_el = el()
                    .w(0.0)
                    .grow(self.value)
                    .h_full()
                    .radius(radius)
                    .fill(fill);
                if let Some(ref k) = self.key {
                    fill_el = fill_el.key(format!("{k}:fill"));
                }
                if self.animated {
                    fill_el = fill_el.animate(gentle(t));
                }
                bar = bar
                    .child(fill_el)
                    .child(el().w(0.0).grow(1.0 - self.value).h_full());
            } else {
                if self.value > 0.0 {
                    let mut fill_el = el()
                        .w(0.0)
                        .grow(self.value)
                        .h_full()
                        .radius(radius)
                        .fill(fill);
                    if self.animated {
                        fill_el = fill_el.animate(gentle(t));
                    }
                    bar = bar.child(fill_el);
                }
                if self.value < 1.0 {
                    bar = bar.child(el().w(0.0).grow(1.0 - self.value).h_full());
                }
            }
            bar
        };

        if self.bar_only {
            let mut root = track.role(Role::ProgressBar).label(self.label).range(
                f64::from(self.value) * 100.0,
                0.0,
                100.0,
                1.0,
            );
            if let Some(val_text) = custom_readout {
                root = root.value_text(val_text);
            }
            if let Some(k) = self.key {
                root = root.key(k);
            }
            return root;
        }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_guards_non_finite_without_panicking() {
        let m = Meter::new("CPU", 0.5).thresholds(f32::NAN, 0.9);
        assert_eq!(m.warn_at, 0.70);
        assert_eq!(m.danger_at, 0.90);

        let m2 = Meter::new("CPU", 0.5).thresholds(0.95, f32::NAN);
        assert_eq!(m2.warn_at, 0.95);
        assert_eq!(m2.danger_at, 0.95);

        let m3 = Meter::new("CPU", 0.5).thresholds(f32::INFINITY, f32::NEG_INFINITY);
        assert!(m3.warn_at.is_finite());
        assert!(m3.danger_at.is_finite());
        assert!(m3.warn_at <= m3.danger_at);

        let disabled = Meter::new("CPU", 0.5).thresholds(0.6, 1.5);
        assert_eq!(disabled.warn_at, 0.6);
        assert!(disabled.danger_at > 1.0);
    }

    #[test]
    fn height_ignores_non_finite_and_clamps_finite() {
        let m = Meter::new("Mem", 0.4).height(f32::NAN);
        assert_eq!(m.height, 7.0);

        let m2 = Meter::new("Mem", 0.4).height(12.0).height(f32::INFINITY);
        assert_eq!(m2.height, 12.0);

        let m3 = Meter::new("Mem", 0.4).height(f32::NEG_INFINITY);
        assert_eq!(m3.height, 7.0);

        assert_eq!(Meter::new("Mem", 0.4).height(1.0).height, 4.0);
        assert_eq!(Meter::new("Mem", 0.4).height(100.0).height, 24.0);
    }
}
