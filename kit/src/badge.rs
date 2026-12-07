//! Small marks of identity and state: a badge (including semantic workflow pills via
//! [`Badge::workflow`] and [`WorkflowState`]) and an avatar.

use weft::{Align, Builtin, Cx, El, Key, Live, Picture, Role, col, el, icon, image, row, text};

use crate::choice::Tone;
use crate::look::{tone_color, tone_ink, tone_tint};

/// Workflow or repository lifecycle state for [`Badge::workflow`].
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

    /// Leading vector icon for this workflow state.
    pub fn icon(self) -> Builtin {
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

/// A badge: a short word or number in a pill, tinted by its tone, optionally with a leading
/// Vector icon or workflow state preset, or a status dot. It is text for assistive tools;
/// a dot has no text, so it needs a name (`label`).
pub struct Badge {
    words: String,
    tone: Tone,
    dot: bool,
    glyph: Option<Builtin>,
    compact: bool,
    status_role: bool,
    key: Option<Key>,
}

impl Badge {
    /// A pill with these words (the app writes a count as it likes: `9`, `99+`).
    pub fn new(words: impl Into<String>) -> Badge {
        Badge {
            words: words.into(),
            tone: Tone::Neutral,
            dot: false,
            glyph: None,
            compact: false,
            status_role: false,
            key: None,
        }
    }

    /// A semantic workflow pill preconfigured with `state`'s
    /// default label, semantic tone, leading icon, and [`Role::Status`].
    pub fn workflow(state: WorkflowState) -> Badge {
        Badge {
            words: state.default_label().to_string(),
            tone: state.tone(),
            dot: false,
            glyph: Some(state.icon()),
            compact: false,
            status_role: true,
            key: None,
        }
    }

    /// A dot with no words, named `label` for tools.
    pub fn dot(label: impl Into<String>) -> Badge {
        Badge {
            words: label.into(),
            tone: Tone::Accent,
            dot: true,
            glyph: None,
            compact: false,
            status_role: false,
            key: None,
        }
    }

    /// Sets the semantic tone of the badge.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Overrides the badge copy (useful for customizing [`Badge::workflow`] labels).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.words = words.into();
        self
    }

    /// Sets a leading vector icon inside the badge pill.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Uses a tighter `22px` pill height when `true`.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Sets an element key for the badge.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Builds the badge element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut b = if self.dot {
            el().role(Role::Image)
                .label(self.words)
                .size(8.0, 8.0)
                .shrink(0.0)
                .radius(4.0)
                .fill(tone_color(t, self.tone))
        } else if self.glyph.is_some() || self.compact || self.status_role {
            let ink = if self.tone == Tone::Neutral {
                c.text_muted
            } else {
                tone_color(t, self.tone)
            };
            let border_col = if self.tone == Tone::Neutral {
                c.line
            } else {
                ink.with_alpha(0.35)
            };
            let mut pill = row()
                .shrink(0.0)
                .h(if self.compact { 22.0 } else { 26.0 })
                .pad_xy(if self.compact { 7.0 } else { 9.0 }, 0.0)
                .gap(5.0)
                .align(Align::Center)
                .radius(t.radii.pill)
                .fill(tone_tint(t, self.tone))
                .border(1.0, border_col);
            if self.status_role {
                pill = pill
                    .role(Role::Status)
                    .live(Live::Off)
                    .label(self.words.clone());
            }
            if let Some(glyph) = self.glyph {
                pill = pill.child(
                    icon(glyph)
                        .size(if self.compact { 11.0 } else { 13.0 })
                        .color(ink)
                        .el()
                        .a11y_hidden(true)
                        .shrink(0.0),
                );
            }
            pill.child(
                text(self.words)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(tone_ink(t, self.tone))
                    .wrap(false),
            )
        } else {
            row()
                .shrink(0.0)
                .pad_xy(t.spacing.s2, 2.0)
                .radius(t.radii.pill)
                .fill(tone_tint(t, self.tone))
                .border(
                    1.0,
                    if self.tone == Tone::Neutral {
                        c.line
                    } else {
                        tone_color(t, self.tone).with_alpha(if t.scheme.is_dark() {
                            0.32
                        } else {
                            0.22
                        })
                    },
                )
                .center()
                .child(
                    text(self.words)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(tone_ink(t, self.tone)),
                )
        };
        if let Some(k) = self.key {
            b = b.key(k);
        }
        b
    }
}

/// A person or a thing: a picture, or initials on a tint that the name picks (the same name has
/// the same colour in light and dark), in a circle. A status dot may sit at its corner. The
/// name (`label`) and the initials are the app's.
pub struct Avatar {
    label: String,
    initials: String,
    size: f32,
    tone: Option<Tone>,
    picture: Option<Picture>,
    status: Option<(Tone, String)>,
    status_bar: bool,
    key: Option<Key>,
}

impl Avatar {
    /// Creates an avatar with accessible `label` and fallback `initials`.
    pub fn new(label: impl Into<String>, initials: impl Into<String>) -> Avatar {
        Avatar {
            label: label.into(),
            initials: initials.into(),
            size: 32.0,
            tone: None,
            picture: None,
            status: None,
            status_bar: false,
            key: None,
        }
    }

    /// Sets the diameter in pixels (clamped to at least 12; non-finite values are ignored).
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = px.max(12.0);
        }
        self
    }

    /// Overrides the automatic label-derived tint with an explicit semantic [`Tone`].
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Sets the image shown instead of initials.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    /// A dot at the corner; its name ("Online") is said after the person's.
    pub fn status(mut self, tone: Tone, label: impl Into<String>) -> Self {
        self.status = Some((tone, label.into()));
        self
    }

    /// Draws a horizontal white bar inside the status dot (for do-not-disturb badges).
    pub fn status_bar(mut self, on: bool) -> Self {
        self.status_bar = on;
        self
    }

    /// Sets an element key for the avatar.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Builds the avatar element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let tones = [
            Tone::Accent,
            Tone::Success,
            Tone::Warning,
            Tone::Danger,
            Tone::Neutral,
        ];
        let tone = self.tone.unwrap_or_else(|| {
            let pick = self.label.bytes().map(usize::from).sum::<usize>() % tones.len();
            tones[pick]
        });
        let s = self.size;
        let mut face = match &self.picture {
            Some(p) => image(p).size(s, s).radius(s / 2.0).clip(),
            None => el()
                .size(s, s)
                .radius(s / 2.0)
                .fill(c.raised.mix_tone(tone_tint(t, tone)))
                .center()
                .child(
                    text(self.initials)
                        .font_size((s * 0.38).max(11.0))
                        .weight(t.text.weight.semibold)
                        .color(tone_ink(t, tone)),
                ),
        };
        face = face.shrink(0.0);
        // One picture for tools: the name, and the status after it when there is one.
        let name = match &self.status {
            Some((_, status)) => cx.format(
                weft::strings::key::LABEL_STATUS,
                &[("label", &self.label), ("status", status)],
            ),
            None => self.label.clone(),
        };
        let mut out = col()
            .role(Role::Image)
            .label(name)
            .size(s, s)
            .shrink(0.0)
            .child(face);
        if let Some((tone, _)) = self.status {
            let d = (s / 4.0).max(7.0);
            let ring = d + 4.0;
            let mut dot = el()
                .size(d, d)
                .radius(d / 2.0)
                .fill(tone_color(t, tone))
                .center();
            if self.status_bar {
                dot = dot.child(el().size(d * 0.5, 1.5).fill(weft::Color::WHITE));
            }
            out = out.child(
                el().absolute()
                    .end(-2.0)
                    .bottom(-2.0)
                    .size(ring, ring)
                    .radius(ring / 2.0)
                    .fill(c.raised)
                    .center()
                    .child(dot),
            );
        }
        if let Some(k) = self.key {
            out = out.key(k);
        }
        out
    }
}

/// A colour laid over another: what a tint looks like on a surface.
trait Over {
    fn mix_tone(self, tint: weft::Color) -> weft::Color;
}

impl Over for weft::Color {
    fn mix_tone(self, tint: weft::Color) -> weft::Color {
        let a = tint.a;
        weft::Color::new(
            self.r + (tint.r - self.r) * a,
            self.g + (tint.g - self.g) * a,
            self.b + (tint.b - self.b) * a,
            self.a,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workflow_state_defaults_are_distinct() {
        assert_eq!(WorkflowState::Open.tone(), Tone::Success);
        assert_eq!(WorkflowState::InProgress.tone(), Tone::Warning);
        assert_eq!(WorkflowState::Merged.tone(), Tone::Accent);
        assert_eq!(WorkflowState::Closed.tone(), Tone::Danger);
        assert_eq!(WorkflowState::Blocked.tone(), Tone::Danger);
        assert_eq!(WorkflowState::Draft.default_label(), "Draft");
        assert_eq!(WorkflowState::Merged.icon(), Builtin::GitFork);
    }

    #[test]
    fn badge_workflow_preset_carries_state_defaults() {
        let b = Badge::workflow(WorkflowState::InProgress)
            .compact(true)
            .label("Running");
        assert_eq!(b.words, "Running");
        assert_eq!(b.tone, Tone::Warning);
        assert_eq!(b.glyph, Some(Builtin::Clock));
        assert!(b.compact);
        assert!(b.status_role);
    }
}
