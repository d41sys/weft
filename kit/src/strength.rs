//! [`PasswordStrength`] live security meter + criteria checklist, and click-to-reveal [`Spoiler`]
//! secret pill.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text};

use crate::choice::Tone;
use crate::look::{Action, gentle, held_surface, hover_surface, pressable, quick, tone_color};

fn scaled(t: &weft::Theme, px: f32) -> f32 {
    px * (t.text.sm.size / 13.0)
}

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
                    .radius(2.5)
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
                    .child(text(label).font_size(scaled(t, 11.5)).color(if ok {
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

/// Click-to-reveal redacted text or secret token pill (`Spoiler`).
pub struct Spoiler<S> {
    key: Key,
    secret: String,
    revealed: bool,
    mono: bool,
    on_toggle: Option<Action<S>>,
}

impl<S: 'static> Spoiler<S> {
    /// Creates a click-to-reveal spoiler pill for `secret`.
    pub fn new(key: impl Into<Key>, secret: impl Into<String>, revealed: bool) -> Spoiler<S> {
        Spoiler {
            key: key.into(),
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
        let c = &t.colors;

        let shown = if self.revealed {
            self.secret
        } else {
            "••••••••••••".to_string()
        };
        let mut lbl = text(shown)
            .font_size(t.text.sm.size)
            .color(if self.revealed {
                c.text_strong
            } else {
                c.text_muted
            });
        if self.mono {
            lbl = lbl.family(Family::Mono);
        }

        let reveal_bg = if self.revealed { c.raised } else { c.sunken };
        let mut pill = row()
            .key(self.key)
            .role(Role::Button)
            .label(if self.revealed {
                "Hide secret"
            } else {
                "Reveal secret"
            })
            .min_h(30.0)
            .shrink(0.0)
            .align(Align::Center)
            .gap(7.0)
            .pad_xy(10.0, 0.0)
            .radius(t.radii.small)
            .fill(reveal_bg)
            .hover_fill(hover_surface(t, reveal_bg))
            .pressed_fill(held_surface(t, reveal_bg))
            .pressed_scale(0.98)
            .border(1.0, c.line)
            .animate(quick(t))
            .child(
                icon(if self.revealed {
                    Builtin::EyeOff
                } else {
                    Builtin::Eye
                })
                .size(13.0)
                .color(c.text_muted)
                .el()
                .shrink(0.0),
            )
            .child(lbl);

        if let Some(f) = self.on_toggle {
            pill = pill.on_press_with(move |s, a| f(s, a));
        }
        pressable(t, pill, false).focus_ring(Color::TRANSPARENT)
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
