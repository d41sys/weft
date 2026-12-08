//! Structured outcome / completion panel [`ResultView`]:
//! centered tonal icon medallion, headline, explanation, optional details box, and action buttons.

use weft::{Align, Builtin, Cx, El, Justify, Key, Role, col, el, icon, row, text};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{tone_color, tone_tint};

/// Semantic outcome state for a [`ResultView`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultKind {
    /// Operation succeeded.
    Success,
    /// Neutral informational summary.
    Info,
    /// Completed with warnings or needs follow-up.
    Warning,
    /// Operation failed or access denied.
    Error,
}

impl ResultKind {
    fn tone(self) -> Tone {
        match self {
            ResultKind::Success => Tone::Success,
            ResultKind::Info => Tone::Accent,
            ResultKind::Warning => Tone::Warning,
            ResultKind::Error => Tone::Danger,
        }
    }

    fn glyph(self) -> Builtin {
        match self {
            ResultKind::Success => Builtin::CircleCheck,
            ResultKind::Info => Builtin::CircleAlert,
            ResultKind::Warning => Builtin::Warning,
            ResultKind::Error => Builtin::CircleAlert,
        }
    }
}

/// Centered outcome panel for confirmations, completions, warnings, and fatal errors.
pub struct ResultView<S> {
    key: Key,
    kind: ResultKind,
    title: String,
    subtitle: Option<String>,
    icon: Option<Builtin>,
    detail: Option<El<S>>,
    actions: Vec<El<S>>,
}

impl<S: 'static> ResultView<S> {
    /// Creates a result view with `kind` and `title`.
    pub fn new(key: impl Into<Key>, kind: ResultKind, title: impl Into<String>) -> ResultView<S> {
        ResultView {
            key: key.into(),
            kind,
            title: title.into(),
            subtitle: None,
            icon: None,
            detail: None,
            actions: Vec::new(),
        }
    }

    /// Sets the explanatory subtitle under the headline.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// Overrides the default status icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Adds an optional recessed details block between the subtitle and action buttons.
    pub fn detail(mut self, body: El<S>) -> Self {
        self.detail = Some(body);
        self
    }

    /// Appends an action button (e.g. `Button::new(...)`) to the footer row.
    pub fn action(mut self, button: El<S>) -> Self {
        self.actions.push(button);
        self
    }

    /// Builds the result view element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let tone = self.kind.tone();
        let ink = tone_color(t, tone);
        let glyph = self.icon.unwrap_or_else(|| self.kind.glyph());

        let medallion = el()
            .size(48.0, 48.0)
            .radius(t.radii.pill)
            .fill(tone_tint(t, tone))
            .border(1.0, ink.with_alpha(0.35))
            .center()
            .child(icon(glyph).size(24.0).color(ink).el());

        let mut body = card_frame(
            t,
            CardStyle::Panel,
            col()
                .key(self.key)
                .role(Role::Region)
                .label(self.title.clone())
                .w_full()
                .pad(t.spacing.s5)
                .gap(t.spacing.s3)
                .align(Align::Center)
                .child(medallion)
                .child(
                    text(self.title)
                        .font_size(t.text.lg.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                ),
        );

        if let Some(sub) = self.subtitle {
            body = body.describe(sub.clone()).child(
                text(sub)
                    .font_size(t.text.sm.size)
                    .color(c.text_muted)
                    .text_align(weft::TextAlign::Center)
                    .max_w(420.0),
            );
        }

        if let Some(detail) = self.detail {
            body = body.child(
                col()
                    .w_full()
                    .max_w(440.0)
                    .pad(t.spacing.s3)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.small)
                    .child(detail),
            );
        }

        if !self.actions.is_empty() {
            body = body.child(
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .margin_xy(0.0, t.spacing.s1)
                    .children(self.actions),
            );
        }

        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_kind_maps_tone_and_icon() {
        assert_eq!(ResultKind::Success.tone(), Tone::Success);
        assert_eq!(ResultKind::Error.tone(), Tone::Danger);
        assert_eq!(ResultKind::Warning.glyph(), Builtin::Warning);
    }
}
