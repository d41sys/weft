//! Semantic workflow [`StateLabel`] pills (inspired by GitHub Primer `StateLabel` & Linear issue
//! states): `Open`, `InProgress`, `Merged`, `Closed`, `Draft`, `Blocked`.

use weft::{Align, Builtin, Cx, El, Key, Live, Role, icon, row, text};

use crate::choice::Tone;
use crate::look::{tone_color, tone_tint};

/// Workflow or repository lifecycle state for [`StateLabel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkflowState {
    /// Active / open issue or PR.
    Open,
    /// Work actively underway.
    InProgress,
    /// Merged / shipped.
    Merged,
    /// Closed / completed.
    Closed,
    /// Draft / backlog.
    Draft,
    /// Blocked / failing checks.
    Blocked,
}

impl WorkflowState {
    /// Default visible label for this workflow state.
    pub fn default_label(self) -> &'static str {
        match self {
            WorkflowState::Open => "Open",
            WorkflowState::InProgress => "In progress",
            WorkflowState::Merged => "Merged",
            WorkflowState::Closed => "Closed",
            WorkflowState::Draft => "Draft",
            WorkflowState::Blocked => "Blocked",
        }
    }

    /// Semantic [`Tone`] for this state.
    pub fn tone(self) -> Tone {
        match self {
            WorkflowState::Open => Tone::Success,
            WorkflowState::InProgress => Tone::Warning,
            WorkflowState::Merged => Tone::Accent,
            WorkflowState::Closed | WorkflowState::Blocked => Tone::Danger,
            WorkflowState::Draft => Tone::Neutral,
        }
    }

    fn glyph(self) -> Builtin {
        match self {
            WorkflowState::Open => Builtin::CircleDot,
            WorkflowState::InProgress => Builtin::Clock,
            WorkflowState::Merged => Builtin::GitFork,
            WorkflowState::Closed => Builtin::CircleCheck,
            WorkflowState::Draft => Builtin::Circle,
            WorkflowState::Blocked => Builtin::CircleAlert,
        }
    }
}

/// Compact semantic workflow pill with icon and tonal fill (GitHub Primer / Linear style).
pub struct StateLabel {
    key: Option<Key>,
    state: WorkflowState,
    label: Option<String>,
    compact: bool,
}

impl StateLabel {
    /// Creates a state label for `state`.
    pub fn new(state: WorkflowState) -> StateLabel {
        StateLabel {
            key: None,
            state,
            label: None,
            compact: false,
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Overrides the default label copy.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Uses a tighter `22px` height when `true`.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Builds the state label pill element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let tone = self.state.tone();
        let ink = if tone == Tone::Neutral {
            c.text_muted
        } else {
            tone_color(t, tone)
        };
        let bg = tone_tint(t, tone);
        let border_col = if tone == Tone::Neutral {
            c.line
        } else {
            ink.with_alpha(0.35)
        };
        let words = self
            .label
            .unwrap_or_else(|| self.state.default_label().to_string());

        let mut pill = row()
            .role(Role::Status)
            .live(Live::Off)
            .label(words.clone())
            .h(if self.compact { 22.0 } else { 26.0 })
            .pad_xy(if self.compact { 7.0 } else { 9.0 }, 0.0)
            .gap(5.0)
            .align(Align::Center)
            .radius(t.radii.pill)
            .fill(bg)
            .border(1.0, border_col)
            .child(
                icon(self.state.glyph())
                    .size(if self.compact { 11.0 } else { 13.0 })
                    .color(ink)
                    .el()
                    .a11y_hidden(true)
                    .shrink(0.0),
            )
            .child(
                text(words)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(if tone == Tone::Neutral {
                        c.text_body
                    } else {
                        ink
                    })
                    .wrap(false),
            );
        if let Some(k) = self.key {
            pill = pill.key(k);
        }
        pill
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workflow_state_defaults_are_distinct() {
        assert_eq!(WorkflowState::Open.tone(), Tone::Success);
        assert_eq!(WorkflowState::Merged.tone(), Tone::Accent);
        assert_eq!(WorkflowState::Blocked.tone(), Tone::Danger);
        assert_eq!(WorkflowState::Draft.default_label(), "Draft");
    }
}
