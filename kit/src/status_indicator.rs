//! [`StatusIndicator`]: the one coloured dot that says how something is (online, building,
//! failing), in three sizes, with a pulse while it is live (`cx.phase`, never blocking a headless
//! `settle`) and its words beside it.

use weft::{Align, Color, Cx, El, Key, Role, el, row, text};

use crate::choice::Tone;
use crate::look::tone_color;

/// Seconds between the steps of the pulse around the dot.
const PULSE_STEP: f32 = 0.10;

/// A state with its tone and its words, for [`StatusIndicator::state`].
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

/// How big the dot of a [`StatusIndicator`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusSize {
    /// A 6 px dot, for a row or a tab.
    Small,
    /// An 8 px dot.
    #[default]
    Medium,
    /// A 10 px dot, for a card or a legend.
    Large,
}

impl StatusSize {
    /// The diameter of the dot in px.
    pub fn diameter(self) -> f32 {
        match self {
            StatusSize::Small => 6.0,
            StatusSize::Medium => 8.0,
            StatusSize::Large => 10.0,
        }
    }
}

/// A coloured dot in a tone, with a pulse ring while it is live and its words beside it. Tools
/// hear it as a status named by its words (or the tone's name when it has none).
pub struct StatusIndicator {
    key: Option<Key>,
    tone: Tone,
    fallback_label: &'static str,
    label: Option<String>,
    show_label: bool,
    detail: Option<String>,
    pulse: bool,
    size: StatusSize,
    color: Option<Color>,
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

impl StatusIndicator {
    /// A status from a [`StatusState`]: its tone and its words, pulsing while online or building.
    pub fn state(state: StatusState) -> StatusIndicator {
        StatusIndicator {
            key: None,
            tone: state.tone(),
            fallback_label: state.label(),
            label: Some(state.label().to_string()),
            show_label: true,
            detail: None,
            pulse: matches!(state, StatusState::Online | StatusState::Building),
            size: StatusSize::Medium,
            color: None,
        }
    }

    /// A status in `tone` with no words (tools hear the tone's name).
    pub fn tone(tone: Tone) -> StatusIndicator {
        StatusIndicator {
            key: None,
            tone,
            fallback_label: tone_fallback_label(tone),
            label: None,
            show_label: true,
            detail: None,
            pulse: false,
            size: StatusSize::Medium,
            color: None,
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

    /// Sets the size of the dot ([`StatusSize::Medium`] unless told otherwise).
    pub fn size(mut self, size: StatusSize) -> Self {
        self.size = size;
        self
    }

    /// Paints the dot `color` instead of its tone's, for a surface the theme does not know.
    pub(crate) fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Builds the status element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dot_col = self.color.unwrap_or_else(|| tone_color(t, self.tone));
        let dot = self.size.diameter();
        let box_sz = dot + 6.0;
        let mut indicator = el().size(box_sz, box_sz).shrink(0.0).center();
        if self.pulse && !cx.reduced_motion() {
            let ask = cx.phased(PULSE_STEP);
            let phase = (ask.step % 16) as f32 / 15.0;
            indicator = indicator.phased(ask);
            let ring_sz = dot + phase * 6.0;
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
            el().size(dot, dot)
                .radius(dot * 0.5)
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
