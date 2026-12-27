//! How well words in one colour read on another.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, ColorExt, Cx, El, Key, Role, col, el, row, text, wrap_row};

use super::swatches::hex_of;
use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::choice::Tone;
use crate::look::{Action, Travel, switch_in, tone_ink, tone_tint};

/// The words of a [`ContrastCheck`].
#[derive(Clone, Debug)]
pub struct ContrastLabels {
    /// The name of the whole check.
    pub name: String,
    /// A sentence shown in the two colours.
    pub sample: String,
    /// A short line shown large in them.
    pub heading: String,
    /// The colour of the words.
    pub text: String,
    /// The colour behind them.
    pub background: String,
    /// The button that swaps the two.
    pub swap: String,
    /// A level that is reached.
    pub pass: String,
    /// A level that is not.
    pub fail: String,
    /// The levels: 4.5 and 7 for running text, 3 and 4.5 for large text.
    pub levels: [String; 4],
}

/// The least contrast of each of the four levels.
const LEVELS: [f32; 4] = [4.5, 7.0, 3.0, 4.5];

/// Two colours, the ratio of their contrast, and which levels it reaches.
pub struct ContrastCheck<S> {
    key: Key,
    labels: ContrastLabels,
    text: Color,
    background: Color,
    on_swap: Option<Action<S>>,
}

impl<S: 'static> ContrastCheck<S> {
    /// A check of words in `text` on `background`.
    pub fn new(
        key: impl Into<Key>,
        labels: ContrastLabels,
        text: Color,
        background: Color,
    ) -> ContrastCheck<S> {
        ContrastCheck {
            key: key.into(),
            labels,
            text,
            background,
            on_swap: None,
        }
    }

    /// Offers a button that swaps the two colours.
    pub fn on_swap(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_swap = Some(Rc::new(f));
        self
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let l = self.labels;
        let (ink, paper) = (self.text.with_alpha(1.0), self.background.with_alpha(1.0));
        let ratio = paper.contrast(ink);
        // Cut, not rounded: 4.499 does not reach 4.5.
        let words = format!("{:.2}:1", (ratio * 100.0).floor() / 100.0);
        let sample = col()
            .gap(t.spacing.s2)
            .pad(t.spacing.s5)
            .radius(t.radii.medium)
            .fill(paper)
            .border(1.0, c.line)
            .child(
                text(l.heading)
                    .font_size(t.text.lg.size * 1.3)
                    .weight(t.text.weight.semibold)
                    .color(ink),
            )
            .child(text(l.sample).font_size(t.text.md.size).color(ink));
        let chip = |name: &str, color: Color| {
            row()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    el().size(24.0, 24.0)
                        .shrink(0.0)
                        .radius(t.radii.small)
                        .fill(color)
                        .border(1.0, c.line_strong),
                )
                .child(
                    col()
                        .child(text(name).font_size(t.text.xs.size).color(c.text_muted))
                        .child(
                            text(hex_of(color))
                                .tabular_nums()
                                .font_size(t.text.sm.size)
                                .color(c.text_strong),
                        ),
                )
        };
        let mut pair = row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(chip(&l.text, ink));
        if let Some(swap) = self.on_swap {
            pair = pair.child(
                IconButton::new(
                    format!("{}:swap", self.key),
                    l.swap.clone(),
                    Builtin::ArrowUpDown,
                )
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Compact)
                .on_press(move |s, a| swap(s, a))
                .build(cx),
            );
        }
        pair = pair.child(chip(&l.background, paper));
        let verdicts = l
            .levels
            .into_iter()
            .zip(LEVELS)
            .enumerate()
            .map(|(i, (name, least))| {
                let pass = ratio >= least;
                let (tone, word) = if pass {
                    (Tone::Success, &l.pass)
                } else {
                    (Tone::Danger, &l.fail)
                };
                row()
                    .key(format!("{}:level{i}", self.key))
                    .role(Role::Status)
                    .label(format!("{name}: {word}"))
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .pad_xy(t.spacing.s3, t.spacing.s1)
                    .radius(t.radii.pill)
                    .fill(tone_tint(t, tone))
                    .child(
                        text(name)
                            .a11y_hidden(true)
                            .font_size(t.text.sm.size)
                            .color(c.text_body),
                    )
                    .child(switch_in(
                        format!("{}:level{i}:{pass}", self.key),
                        Travel::Swap,
                        t,
                        text(word.clone())
                            .a11y_hidden(true)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(tone_ink(t, tone)),
                    ))
            });
        col()
            .key(self.key.clone())
            .role(Role::Group)
            .label(l.name)
            .min_w(240.0)
            .gap(t.spacing.s3)
            .child(sample)
            .child(
                wrap_row()
                    .align(Align::Center)
                    .gap(t.spacing.s4)
                    .line_gap(t.spacing.s2)
                    .child(
                        text(words.clone())
                            .key(format!("{}:ratio", self.key))
                            .label(words)
                            .grow(1.0)
                            .tabular_nums()
                            .font_size(t.text.lg.size * 1.6)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(pair),
            )
            .child(
                wrap_row()
                    .gap(t.spacing.s2)
                    .line_gap(t.spacing.s2)
                    .children(verdicts),
            )
    }
}
