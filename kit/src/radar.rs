//! Live status [`Radar`] (animated sonar pulse indicator) and [`Meter`] (threshold gauge bar).

use weft::{Align, Cx, El, Family, Key, Role, col, el, row, text};

use crate::choice::Tone;
use crate::look::{gentle, tone_color};

/// A live sonar / radar pulse status indicator (matching Rune's `feedback::radar`).
///
/// Renders a crisp core dot with an optional soft pulsing halo while [`Self::active`] is `true`.
/// Respects the user's reduced-motion setting automatically.
pub struct Radar {
    key: Option<Key>,
    label: String,
    tone: Tone,
    size: f32,
    active: bool,
    pulse: bool,
}

impl Radar {
    /// Creates an active radar indicator named `label` for assistive tools.
    pub fn new(label: impl Into<String>) -> Radar {
        Radar {
            key: None,
            label: label.into(),
            tone: Tone::Success,
            size: 10.0,
            active: true,
            pulse: true,
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the semantic tone (`Success`, `Accent`, `Warning`, `Danger`, `Neutral`).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the core dot diameter in pixels (default `10.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(6.0);
        self
    }

    /// Controls whether the indicator is active (`true`) or rests idle (`false`).
    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }

    /// Enables or disables the animated sonar wave halo while active (respects `reduced_motion`).
    pub fn pulse(mut self, on: bool) -> Self {
        self.pulse = on;
        self
    }

    /// Builds the radar indicator element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let color = tone_color(t, self.tone);
        let halo_size = self.size * 2.1;
        let core_size = self.size;
        let reduced = cx.reduced_motion();
        let animate = self.active && self.pulse && !reduced;
        // 14 smooth sonar frames driven by `cx.phase` (no `.animate()` so `settle` completes).
        let step = if animate {
            (cx.phase(0.12) % 14) as f32 / 13.0
        } else {
            0.35
        };

        let mut box_el = el()
            .role(Role::Status)
            .label(self.label)
            .size(halo_size, halo_size)
            .shrink(0.0)
            .center();
        if let Some(k) = self.key {
            box_el = box_el.key(k);
        }

        if self.active {
            let ring_scale = if animate { 0.55 + step * 0.65 } else { 0.92 };
            let ring_alpha = if animate {
                (1.0 - step).powf(1.4) * 0.45
            } else {
                0.24
            };
            box_el = box_el.child(
                el().absolute()
                    .size(halo_size, halo_size)
                    .radius(halo_size * 0.5)
                    .scale(ring_scale)
                    .fill(color.with_alpha(ring_alpha)),
            );
        }

        box_el.child(
            el().size(core_size, core_size)
                .radius(core_size * 0.5)
                .fill(if self.active {
                    color
                } else {
                    t.colors.text_muted.with_alpha(0.45)
                }),
        )
    }
}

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
