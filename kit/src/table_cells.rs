//! Composable inline [`Table`](crate::Table) cell helpers: [`TableCellMeter`],
//! [`TableCellSpark`], [`TableCellStatus`], [`TableCellBadge`], and [`TableCellAction`].
//!
//! Each builder produces a compact, row-aligned [`El`] designed to fit cleanly inside dense table
//! cells without vertical overflow or extra wrapper chrome.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, Role, el, row, text};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::choice::Tone;
use crate::gauge::Sparkline;
use crate::look::{Action, tone_color};
use crate::meter::LinearGauge;
use crate::status_indicator::{StatusIndicator, StatusSize};
use crate::tag::{Tag, TagSize};

/// One weighted segment of a multi-part [`TableCellMeter`].
#[derive(Clone, Debug, PartialEq)]
pub struct MeterPart {
    /// Accessible label describing this segment.
    pub label: String,
    /// Non-negative share value (normalized against the sum of all parts).
    pub value: f32,
    /// Semantic [`Tone`] colouring this segment.
    pub tone: Tone,
}

impl MeterPart {
    /// Creates a meter segment with `label`, `value`, and `tone`.
    pub fn new(label: impl Into<String>, value: f32, tone: Tone) -> MeterPart {
        MeterPart {
            label: label.into(),
            value: if value.is_finite() {
                value.max(0.0)
            } else {
                0.0
            },
            tone,
        }
    }
}

/// Compact inline utilization or budget meter cell for [`Table`](crate::Table).
///
/// Renders either a single threshold-coloured [`LinearGauge`] (`bar_only`) or a stacked multi-part
/// breakdown bar when [`TableCellMeter::parts`] is supplied, paired with an optional monospace
/// readout.
pub struct TableCellMeter {
    key: Option<Key>,
    label: String,
    value: f32,
    warn_at: f32,
    danger_at: f32,
    base_tone: Tone,
    readout: Option<String>,
    parts: Vec<MeterPart>,
    bar_width: f32,
}

impl TableCellMeter {
    /// Creates a single-value meter cell for `value` in `0.0..=1.0`.
    pub fn new(label: impl Into<String>, value: f32) -> TableCellMeter {
        let value = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        };
        TableCellMeter {
            key: None,
            label: label.into(),
            value,
            warn_at: 0.70,
            danger_at: 0.90,
            base_tone: Tone::Success,
            readout: None,
            parts: Vec::new(),
            bar_width: 72.0,
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets warning and danger thresholds in `0.0..=1.0`.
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

    /// Displays a compact monospace readout beside the meter bar.
    pub fn readout(mut self, words: impl Into<String>) -> Self {
        self.readout = Some(words.into());
        self
    }

    /// Replaces the single bar with a stacked multi-part breakdown bar.
    pub fn parts(mut self, parts: impl IntoIterator<Item = MeterPart>) -> Self {
        self.parts = parts.into_iter().collect();
        self
    }

    /// Sets the meter track width in logical px (default `72.0`, clamped to `36.0..=240.0`).
    pub fn bar_width(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.bar_width = px.clamp(36.0, 240.0);
        }
        self
    }

    /// Builds the inline meter cell element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let bar = if self.parts.is_empty() {
            let mut g = LinearGauge::new(self.label.clone(), self.value)
                .thresholds(self.warn_at, self.danger_at)
                .base_tone(self.base_tone)
                .height(6.0)
                .bar_only(true);
            if let Some(ref k) = self.key {
                g = g.key(format!("{}:bar", k.as_str()));
            }
            el().w(self.bar_width).shrink(0.0).child(g.build(cx))
        } else {
            let total: f32 = self.parts.iter().map(|p| p.value).sum();
            let track_fill = if t.scheme.is_dark() {
                c.sunken
            } else {
                c.line.with_alpha(0.55)
            };
            let mut track = row()
                .w(self.bar_width)
                .h((t.spacing.s1 + t.spacing.s2) * 0.5)
                .shrink(0.0)
                .gap(t.spacing.s1 * 0.25)
                .radius(t.radii.pill)
                .fill(track_fill)
                .clip()
                .role(Role::ProgressBar)
                .label(self.label.clone());
            if total > 0.0 {
                for part in &self.parts {
                    if part.value > 0.0 {
                        track = track.child(
                            el().grow(part.value / total)
                                .h_full()
                                .fill(tone_color(t, part.tone)),
                        );
                    }
                }
            }
            track
        };

        let mut cell = row().align(Align::Center).gap(t.spacing.s2).child(bar);
        if let Some(k) = self.key {
            cell = cell.key(k);
        }
        if let Some(readout) = self.readout {
            cell = cell.child(
                text(readout)
                    .family(Family::Mono)
                    .tabular_nums()
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        }
        cell
    }
}

/// Read-only compact inline [`Sparkline`] cell adapter for [`Table`](crate::Table).
pub struct TableCellSpark {
    key: Key,
    label: String,
    values: Vec<f64>,
    width: f32,
    height: f32,
    area: bool,
    stepped: bool,
    tone: Option<Tone>,
    color: Option<Color>,
    delta: Option<String>,
}

impl TableCellSpark {
    /// Creates a compact read-only sparkline cell from `values`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        values: impl IntoIterator<Item = f64>,
    ) -> TableCellSpark {
        TableCellSpark {
            key: key.into(),
            label: label.into(),
            values: values.into_iter().collect(),
            width: 64.0,
            height: 20.0,
            area: true,
            stepped: false,
            tone: None,
            color: None,
            delta: None,
        }
    }

    /// Sets the sparkline dimensions in logical px (default `76 × 20`).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() {
            self.width = width.clamp(44.0, 220.0);
        }
        if height.is_finite() {
            self.height = height.clamp(18.0, 48.0);
        }
        self
    }

    /// Toggles the translucent area wash under the sparkline (default `true`).
    pub fn area(mut self, on: bool) -> Self {
        self.area = on;
        self
    }

    /// Enables stepped plateau segments (default `false`).
    pub fn stepped(mut self, on: bool) -> Self {
        self.stepped = on;
        self
    }

    /// Sets a semantic [`Tone`] for the stroke and delta text.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Overrides the stroke with an explicit [`Color`].
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Displays a compact trend delta string beside the sparkline.
    pub fn delta(mut self, words: impl Into<String>) -> Self {
        self.delta = Some(words.into());
        self
    }

    /// Builds the read-only sparkline cell element.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let mut spark = Sparkline::<S>::new(self.key, self.label, self.values)
            .size(self.width, self.height)
            .area(self.area)
            .stepped(self.stepped);
        if let Some(tone) = self.tone {
            spark = spark.tone(tone);
        }
        if let Some(color) = self.color {
            spark = spark.color(color);
        }
        if let Some(delta) = self.delta {
            spark = spark.delta(delta);
        }
        spark.build(cx)
    }
}

/// Compact inline status indicator cell (dot + label + optional metadata) for
/// [`Table`](crate::Table).
pub struct TableCellStatus {
    key: Option<Key>,
    tone: Tone,
    label: String,
    detail: Option<String>,
    pulse: bool,
}

impl TableCellStatus {
    /// Creates a status cell with semantic `tone` and visible `label`.
    pub fn new(tone: Tone, label: impl Into<String>) -> TableCellStatus {
        TableCellStatus {
            key: None,
            tone,
            label: label.into(),
            detail: None,
            pulse: false,
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Appends secondary monospace detail text beside the status label.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// Enables the live pulsing halo ring on the status dot (respects `reduced_motion`).
    pub fn pulse(mut self, on: bool) -> Self {
        self.pulse = on;
        self
    }

    /// Builds the inline status cell element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let mut ind = StatusIndicator::tone(self.tone)
            .label(self.label)
            .size(StatusSize::Small)
            .pulse(self.pulse);
        if let Some(k) = self.key {
            ind = ind.key(k);
        }
        if let Some(d) = self.detail {
            ind = ind.detail(d);
        }
        ind.build(cx)
    }
}

/// Compact inline badge / pill cell wrapping [`Tag`] for [`Table`](crate::Table).
pub struct TableCellBadge {
    key: Option<Key>,
    label: String,
    tone: Tone,
    icon: Option<Builtin>,
    detail: Option<String>,
    hue: Option<Color>,
}

impl TableCellBadge {
    /// Creates a compact badge cell displaying `label`.
    pub fn new(label: impl Into<String>) -> TableCellBadge {
        TableCellBadge {
            key: None,
            label: label.into(),
            tone: Tone::Neutral,
            icon: None,
            detail: None,
            hue: None,
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the semantic [`Tone`] of the badge (default [`Tone::Neutral`]).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Adds a leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Appends quiet monospace detail text after the label.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// Colours the badge from a data-driven [`Color`] instead of a semantic tone.
    pub fn hue(mut self, color: Color) -> Self {
        self.hue = Some(color);
        self
    }

    /// Builds the inline badge cell element.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let mut tag = Tag::<S>::new(self.label)
            .size(TagSize::Small)
            .tone(self.tone);
        if let Some(k) = self.key {
            tag = tag.key(k);
        }
        if let Some(g) = self.icon {
            tag = tag.icon(g);
        }
        if let Some(d) = self.detail {
            tag = tag.detail(d);
        }
        if let Some(hue) = self.hue {
            tag = tag.hue(hue);
        }
        tag.build(cx)
    }
}

/// Compact inline action button cell for [`Table`](crate::Table) rows.
pub struct TableCellAction<S> {
    key: Key,
    label: String,
    icon: Option<Builtin>,
    icon_only: bool,
    variant: ButtonVariant,
    tone: Option<Tone>,
    danger: bool,
    disabled: bool,
    tooltip: Option<String>,
    on_press: Option<Action<S>>,
}

impl<S: 'static> TableCellAction<S> {
    /// Creates an inline row action button with `key` and `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> TableCellAction<S> {
        TableCellAction {
            key: key.into(),
            label: label.into(),
            icon: None,
            icon_only: false,
            variant: ButtonVariant::Ghost,
            tone: None,
            danger: false,
            disabled: false,
            tooltip: None,
            on_press: None,
        }
    }

    /// Sets a vector icon for the action button.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Renders as a compact square [`IconButton`] when `true` and an icon is set.
    pub fn icon_only(mut self, on: bool) -> Self {
        self.icon_only = on;
        self
    }

    /// Sets the button variant (default [`ButtonVariant::Ghost`]).
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the semantic tone of the button ink.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Styles the action as destructive when `true`.
    pub fn danger(mut self, on: bool) -> Self {
        self.danger = on;
        self
    }

    /// Disables the action button when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Attaches a hover tooltip explaining the action.
    pub fn tooltip(mut self, words: impl Into<String>) -> Self {
        self.tooltip = Some(words.into());
        self
    }

    /// Called when the action button is pressed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the inline row action button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let built = if self.icon_only
            && let Some(glyph) = self.icon
        {
            let mut btn = IconButton::new(self.key, self.label, glyph)
                .variant(self.variant)
                .size(ButtonSize::XSmall)
                .danger(self.danger)
                .disabled(self.disabled);
            if let Some(tone) = self.tone {
                btn = btn.tone(tone);
            }
            if let Some(f) = self.on_press {
                btn = btn.on_press(move |s, a| f(s, a));
            }
            btn.build(cx)
        } else {
            let mut btn = Button::new(self.key, self.label)
                .variant(self.variant)
                .size(ButtonSize::XSmall)
                .danger(self.danger)
                .disabled(self.disabled);
            if let Some(glyph) = self.icon {
                btn = btn.icon(glyph);
            }
            if let Some(tone) = self.tone {
                btn = btn.tone(tone);
            }
            if let Some(f) = self.on_press {
                btn = btn.on_press(move |s, a| f(s, a));
            }
            btn.build(cx)
        };

        if let Some(tip) = self.tooltip {
            built.tooltip(tip)
        } else {
            built
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_part_sanitizes_non_finite_and_negative_values() {
        assert_eq!(MeterPart::new("a", -5.0, Tone::Accent).value, 0.0);
        assert_eq!(MeterPart::new("b", f32::NAN, Tone::Success).value, 0.0);
        assert_eq!(MeterPart::new("c", f32::INFINITY, Tone::Warning).value, 0.0);
        assert_eq!(MeterPart::new("d", 12.5, Tone::Danger).value, 12.5);
    }

    #[test]
    fn meter_clamps_thresholds_and_value() {
        let m = TableCellMeter::new("CPU", f32::NAN).thresholds(0.8, 0.4);
        assert_eq!(m.value, 0.0);
        assert_eq!(m.warn_at, 0.8);
        assert_eq!(m.danger_at, 0.8);
    }
}
