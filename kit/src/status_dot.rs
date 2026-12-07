//! Semantic live [`StatusDot`] indicator: compact coloured
//! indicator dot with optional smooth pulse halo (`cx.phase`, never blocking headless `settle`)
//! and optional status label.

use weft::{Align, Cx, El, Key, Role, el, row, text};

use crate::choice::Tone;
use crate::look::tone_color;

/// Built-in semantic preset for [`StatusDot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusState {
    /// Healthy / online (green).
    Online,
    /// In progress / deploying (accent).
    Building,
    /// Degraded / warning (amber).
    Degraded,
    /// Incident / failed (red).
    Error,
    /// Inactive / muted (neutral).
    Offline,
}

impl StatusState {
    /// Maps this state to its semantic [`Tone`].
    pub fn tone(self) -> Tone {
        match self {
            StatusState::Online => Tone::Success,
            StatusState::Building => Tone::Accent,
            StatusState::Degraded => Tone::Warning,
            StatusState::Error => Tone::Danger,
            StatusState::Offline => Tone::Neutral,
        }
    }

    /// Default human-readable label for this state.
    pub fn label(self) -> &'static str {
        match self {
            StatusState::Online => "Online",
            StatusState::Building => "Building",
            StatusState::Degraded => "Degraded",
            StatusState::Error => "Error",
            StatusState::Offline => "Offline",
        }
    }
}

/// Compact semantic status dot with optional smooth pulse ring and text label.
pub struct StatusDot {
    key: Option<Key>,
    tone: Tone,
    fallback_label: &'static str,
    label: Option<String>,
    show_label: bool,
    detail: Option<String>,
    pulse: bool,
    size: f32,
}

fn tone_fallback_label(tone: Tone) -> &'static str {
    match tone {
        Tone::Success => "Success",
        Tone::Accent => "Info",
        Tone::Warning => "Warning",
        Tone::Danger => "Error",
        Tone::Neutral => "Status",
    }
}

impl StatusDot {
    /// Creates a status dot from a [`StatusState`] preset.
    pub fn state(state: StatusState) -> StatusDot {
        StatusDot {
            key: None,
            tone: state.tone(),
            fallback_label: state.label(),
            label: Some(state.label().to_string()),
            show_label: true,
            detail: None,
            pulse: matches!(state, StatusState::Online | StatusState::Building),
            size: 8.0,
        }
    }

    /// Creates a status dot with an explicit [`Tone`] and no text label.
    pub fn tone(tone: Tone) -> StatusDot {
        StatusDot {
            key: None,
            tone,
            fallback_label: tone_fallback_label(tone),
            label: None,
            show_label: true,
            detail: None,
            pulse: false,
            size: 8.0,
        }
    }

    /// Attaches an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets or overrides the status label (shown beside the dot unless [`Self::dot_only`] is set;
    /// always exposed to assistive tools).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Hides the visible text label (dot-only mode) while preserving any accessible [`Self::label`].
    pub fn dot_only(mut self) -> Self {
        self.show_label = false;
        self
    }

    /// Adds secondary metadata beside the label (e.g. `"99.98%"`, `"2m ago"`).
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// Enables or disables the live pulsing halo ring (respects `reduced_motion`).
    pub fn pulse(mut self, on: bool) -> Self {
        self.pulse = on;
        self
    }

    /// Sets the core dot diameter in logical px (default `8.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(5.0, 16.0);
        self
    }

    /// Builds the status dot element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dot_col = tone_color(t, self.tone);
        let box_sz = self.size + 6.0;
        let mut indicator = el().size(box_sz, box_sz).shrink(0.0).center();
        if self.pulse && !cx.reduced_motion() {
            let phase = (cx.phase(0.10) % 16) as f32 / 15.0;
            let ring_sz = self.size + phase * 6.0;
            let alpha = ((1.0 - phase) * 0.45).clamp(0.0, 0.45);
            let offset = (box_sz - ring_sz) * 0.5;
            indicator = indicator.child(
                el().absolute()
                    .left(offset)
                    .top(offset)
                    .size(ring_sz, ring_sz)
                    .radius(ring_sz * 0.5)
                    .fill(dot_col.with_alpha(alpha))
                    .a11y_hidden(true),
            );
        }
        indicator = indicator.child(
            el().size(self.size, self.size)
                .radius(self.size * 0.5)
                .fill(dot_col)
                .a11y_hidden(true),
        );

        let a11y_label = self
            .label
            .clone()
            .unwrap_or_else(|| self.fallback_label.to_string());
        let mut r = row()
            .role(Role::Status)
            .label(a11y_label)
            .align(Align::Center)
            .gap(4.0);
        if let Some(k) = self.key {
            r = r.key(k);
        }
        r = r.child(indicator);
        if let Some(lbl) = self.label
            && self.show_label
        {
            r = r.child(
                text(lbl)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
        }
        if let Some(det) = self.detail {
            r = r.describe(det.clone()).child(
                text(det)
                    .margin_start(2.0)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_state_maps_tones_and_labels() {
        assert_eq!(StatusState::Online.tone(), Tone::Success);
        assert_eq!(StatusState::Building.tone(), Tone::Accent);
        assert_eq!(StatusState::Degraded.tone(), Tone::Warning);
        assert_eq!(StatusState::Error.tone(), Tone::Danger);
        assert_eq!(StatusState::Offline.tone(), Tone::Neutral);
        assert_eq!(StatusState::Degraded.label(), "Degraded");
    }
}
