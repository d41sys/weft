//! [`PasswordStrength`] live security meter + criteria checklist, and click-to-reveal [`Spoiler`]
//! secret pill.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, col, el, icon, row, text};

use crate::button::{Button, ButtonSize, ButtonVariant, skin};
use crate::choice::Tone;
use crate::look::{Action, gentle, tone_color};

/// Evaluated password strength summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrengthScore {
    /// Score from `0` (empty) to `4` (strong).
    pub score: u8,
    /// At least 8 characters long.
    pub has_length: bool,
    /// Contains both uppercase and lowercase letters.
    pub has_mixed_case: bool,
    /// Contains at least one ASCII digit.
    pub has_digit: bool,
    /// Contains at least one punctuation/symbol character.
    pub has_symbol: bool,
}

impl StrengthScore {
    /// Evaluates `password` across length, mixed case, digit, and symbol rules.
    pub fn evaluate(password: &str) -> StrengthScore {
        let has_length = password.chars().count() >= 8;
        let has_upper = password.chars().any(|c| c.is_uppercase());
        let has_lower = password.chars().any(|c| c.is_lowercase());
        let has_mixed_case = has_upper && has_lower;
        let has_digit = password.chars().any(|c| c.is_ascii_digit());
        let has_symbol = password
            .chars()
            .any(|c| !c.is_alphanumeric() && !c.is_whitespace());
        let score = if password.is_empty() {
            0
        } else {
            u8::from(has_length)
                + u8::from(has_mixed_case)
                + u8::from(has_digit)
                + u8::from(has_symbol)
        }
        .max(u8::from(!password.is_empty()));
        StrengthScore {
            score,
            has_length,
            has_mixed_case,
            has_digit,
            has_symbol,
        }
    }

    /// Short human-readable label for the score level.
    pub fn label(self) -> &'static str {
        match self.score {
            0 => "Empty",
            1 => "Weak",
            2 => "Fair",
            3 => "Good",
            _ => "Strong",
        }
    }

    /// Semantic tone for the score level.
    pub fn tone(self) -> Tone {
        match self.score {
            0 => Tone::Neutral,
            1 => Tone::Danger,
            2 => Tone::Warning,
            3 => Tone::Accent,
            _ => Tone::Success,
        }
    }
}

/// Live 4-segment password strength indicator with optional requirement checklist.
pub struct PasswordStrength {
    password: String,
    show_rules: bool,
}

impl PasswordStrength {
    /// Creates a live strength meter for `password`.
    pub fn new(password: impl Into<String>) -> PasswordStrength {
        PasswordStrength {
            password: password.into(),
            show_rules: true,
        }
    }

    /// Shows or hides the 4-item criteria checklist below the bars (default `true`).
    pub fn show_rules(mut self, on: bool) -> Self {
        self.show_rules = on;
        self
    }

    /// Builds the strength meter element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let eval = StrengthScore::evaluate(&self.password);
        let active_color = tone_color(t, eval.tone());

        let mut bars = row().w_full().h(5.0).gap(4.0);
        for i in 1..=4u8 {
            bars = bars.child(
                el().w(0.0)
                    .grow(1.0)
                    .h_full()
                    .radius(t.radii.pill)
                    .fill(if i <= eval.score {
                        active_color
                    } else {
                        c.sunken
                    })
                    .animate(gentle(t)),
            );
        }

        let mut root = col()
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text("Password strength")
                            .grow(1.0)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(
                        text(eval.label())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(if eval.score == 0 {
                                c.text_muted
                            } else {
                                active_color
                            }),
                    ),
            )
            .child(bars);

        if self.show_rules {
            let rule = |ok: bool, label: &str| {
                row()
                    .align(Align::Center)
                    .gap(5.0)
                    .child(
                        icon(if ok {
                            Builtin::CircleCheck
                        } else {
                            Builtin::Circle
                        })
                        .size(12.0)
                        .color(if ok { c.success } else { c.text_faint })
                        .el()
                        .shrink(0.0),
                    )
                    .child(text(label).font_size(t.text.xs.size).color(if ok {
                        c.text_strong
                    } else {
                        c.text_muted
                    }))
            };
            root = root.child(
                row()
                    .w_full()
                    .gap(12.0)
                    .child(
                        col()
                            .w(0.0)
                            .grow(1.0)
                            .gap(4.0)
                            .child(rule(eval.has_length, "8+ characters"))
                            .child(rule(eval.has_mixed_case, "Upper & lowercase")),
                    )
                    .child(
                        col()
                            .w(0.0)
                            .grow(1.0)
                            .gap(4.0)
                            .child(rule(eval.has_digit, "Number (0–9)"))
                            .child(rule(eval.has_symbol, "Symbol (!@#$)")),
                    ),
            );
        }

        root
    }
}

/// How many dots stand for a hidden secret, whatever its length.
const MASK_DOTS: usize = 12;

/// Click-to-reveal redacted text or secret token pill (`Spoiler`): a toggle named by its label,
/// on while the secret shows.
pub struct Spoiler<S> {
    key: Key,
    label: String,
    secret: String,
    revealed: bool,
    mono: bool,
    on_toggle: Option<Action<S>>,
}

impl<S: 'static> Spoiler<S> {
    /// Creates a click-to-reveal spoiler pill for `secret`, named `label` ("API key").
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        secret: impl Into<String>,
        revealed: bool,
    ) -> Spoiler<S> {
        Spoiler {
            key: key.into(),
            label: label.into(),
            secret: secret.into(),
            revealed,
            mono: true,
            on_toggle: None,
        }
    }

    /// Uses monospace font (default `true`, ideal for tokens and keys).
    pub fn mono(mut self, on: bool) -> Self {
        self.mono = on;
        self
    }

    /// Called when the user clicks to toggle reveal/hide.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the spoiler pill element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = ButtonSize::Small;
        let mut pill = if self.revealed {
            Button::new(self.key, self.secret)
                .variant(ButtonVariant::Outline)
                .icon(Builtin::EyeOff)
                .mono(self.mono)
        } else {
            // The mask is drawn, not typed: dots of a text font sit on its baseline, below the
            // middle of the line, while these sit on the middle, level with the eye.
            let variant = ButtonVariant::Secondary;
            let ink = skin(t, variant, false).ink;
            let dots = (0..MASK_DOTS).fold(row().gap(3.0).align(Align::Center), |dots, _| {
                dots.child(el().size(5.0, 5.0).radius(2.5).fill(ink))
            });
            Button::new(self.key, "").variant(variant).lead(
                row()
                    .align(Align::Center)
                    .gap(size.gap(t))
                    .child(icon(Builtin::Eye).size(size.glyph()).color(ink).el())
                    .child(dots),
            )
        }
        .size(size);
        if let Some(f) = self.on_toggle {
            pill = pill.on_press(move |s, a| f(s, a));
        }
        pill.build(cx).label(self.label).checked(self.revealed)
    }
}

#[cfg(test)]
mod tests {
    use super::StrengthScore;

    #[test]
    fn strength_score_evaluates_all_four_criteria() {
        assert_eq!(StrengthScore::evaluate("").score, 0);
        assert_eq!(StrengthScore::evaluate("abc").score, 1);
        assert_eq!(StrengthScore::evaluate("abcdefgh").score, 1);
        assert_eq!(StrengthScore::evaluate("Abcdefgh1!").score, 4);
        assert_eq!(StrengthScore::evaluate("Abcdefgh1!").label(), "Strong");
    }
}
