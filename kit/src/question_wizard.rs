//! Chat-embeddable multi-step clarification wizard: [`QuestionWizard`], [`WizardQuestion`],
//! [`WizardOption`], [`WizardMode`], and [`QuestionWizardLabels`].
//!
//! Supports single-choice, multi-choice, and free-text clarification questions with optional
//! free-text fallback, step navigation, answered-summary chips, and submit callback.
//! Every user-visible word is supplied by the caller through [`QuestionWizardLabels`] or question data.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text, wrap_row,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::input_shell::InputSize;
use crate::look::{
    Action, Handler, Press, Pressing, held, hover, hover_selected, pressable, quick, selected_fill,
    tone_color,
};
use crate::tag::{Tag, TagSize};
use crate::text_input::TextInput;

/// Selection mode for a [`WizardQuestion`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WizardMode {
    /// Choose exactly one [`WizardOption`].
    #[default]
    Single,
    /// Toggle zero or more [`WizardOption`]s.
    Multi,
    /// Collect free-form text input.
    FreeText,
}

/// One selectable choice inside a [`WizardQuestion`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WizardOption {
    /// Stable option identifier passed to [`QuestionWizard::on_select`].
    pub id: String,
    /// Primary choice label.
    pub label: String,
    /// Optional supporting description beneath the label.
    pub description: Option<String>,
}

impl WizardOption {
    /// Creates an option with `id` and `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> WizardOption {
        WizardOption {
            id: id.into(),
            label: label.into(),
            description: None,
        }
    }

    /// Attaches a secondary description line beneath the label.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }
}

/// One question step in a [`QuestionWizard`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WizardQuestion {
    /// Stable question identifier passed to callbacks.
    pub id: String,
    /// Prompt shown to the user.
    pub prompt: String,
    /// Input mode for this step.
    pub mode: WizardMode,
    /// Selectable options (used in [`WizardMode::Single`] and [`WizardMode::Multi`]).
    pub options: Vec<WizardOption>,
    /// Currently selected option identifiers.
    pub selected: Vec<String>,
    /// Current free-text value (used in [`WizardMode::FreeText`] or when `allow_free_text` is set).
    pub free_text: String,
    /// Caller-supplied placeholder text for the free-text field.
    pub placeholder: String,
    /// When `true`, shows a free-text input below the choices even in Single/Multi modes.
    pub allow_free_text: bool,
}

impl WizardQuestion {
    /// Creates a question step with `id`, `prompt`, and `mode`.
    pub fn new(
        id: impl Into<String>,
        prompt: impl Into<String>,
        mode: WizardMode,
    ) -> WizardQuestion {
        WizardQuestion {
            id: id.into(),
            prompt: prompt.into(),
            mode,
            options: Vec::new(),
            selected: Vec::new(),
            free_text: String::new(),
            placeholder: String::new(),
            allow_free_text: false,
        }
    }

    /// Sets the selectable choices for this question.
    pub fn options(mut self, options: impl IntoIterator<Item = WizardOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    /// Sets the currently selected option ids.
    pub fn selected(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.selected = ids.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the free-text input value.
    pub fn free_text(mut self, value: impl Into<String>) -> Self {
        self.free_text = value.into();
        self
    }

    /// Sets the placeholder text shown in the free-text input.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Shows a free-text fallback input below choices in Single/Multi modes when `true`.
    pub fn allow_free_text(mut self, allow: bool) -> Self {
        self.allow_free_text = allow;
        self
    }

    /// Returns a compact summary of the current answer for this question, if answered.
    pub fn answer_summary(&self) -> Option<String> {
        let mut parts: Vec<String> = self
            .selected
            .iter()
            .filter_map(|id| {
                self.options
                    .iter()
                    .find(|o| &o.id == id)
                    .map(|o| o.label.clone())
            })
            .collect();
        let trimmed = self.free_text.trim();
        if !trimmed.is_empty() {
            parts.push(trimmed.to_string());
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

/// Caller-supplied words for a [`QuestionWizard`] (the kit carries no strings of its own).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestionWizardLabels {
    /// Card heading and accessible region label.
    pub title: String,
    /// Optional prefix before the numeric step counter (e.g. `"Step"` -> `"Step 1/3"`).
    pub step_prefix: String,
    /// Previous-step button label.
    pub back: String,
    /// Next-step button label.
    pub next: String,
    /// Final submit button label.
    pub submit: String,
    /// Accessible label for the free-text field.
    pub free_text_label: String,
    /// Optional heading over the answered-questions summary strip.
    pub summary_heading: String,
}

/// Callback taking `(question_id, value)`.
type PairHandler<S> = Rc<dyn Fn(&mut S, &mut Act, String, String)>;

/// Multi-step clarification form designed to embed directly inside an agent transcript.
///
/// Keys emitted:
/// - `<key>` — root region
/// - `<key>:dot:<i>` — step indicator pill button
/// - `<key>:opt:<option_id>` — choice button for the active question
/// - `<key>:input` — free-text input field (when active question uses text)
/// - `<key>:prev` — previous step button
/// - `<key>:next` — next step button (non-final steps)
/// - `<key>:submit` — submit button (final step)
pub struct QuestionWizard<S> {
    key: Key,
    questions: Vec<WizardQuestion>,
    active_step: usize,
    labels: QuestionWizardLabels,
    on_select: Option<PairHandler<S>>,
    on_text: Option<PairHandler<S>>,
    on_step: Option<Handler<S, usize>>,
    on_submit: Option<Action<S>>,
}

impl<S: 'static> QuestionWizard<S> {
    /// Creates a clarification wizard over `questions`, showing `active_step`.
    pub fn new(
        key: impl Into<Key>,
        questions: impl IntoIterator<Item = WizardQuestion>,
        active_step: usize,
        labels: QuestionWizardLabels,
    ) -> QuestionWizard<S> {
        QuestionWizard {
            key: key.into(),
            questions: questions.into_iter().collect(),
            active_step,
            labels,
            on_select: None,
            on_text: None,
            on_step: None,
            on_submit: None,
        }
    }

    /// Invoked with `(question_id, option_id)` when a choice is pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Invoked with `(question_id, text)` when free-text input changes.
    pub fn on_text(mut self, f: impl Fn(&mut S, &mut Act, String, String) + 'static) -> Self {
        self.on_text = Some(Rc::new(f));
        self
    }

    /// Invoked with the target step index when navigating via Back, Next, or step indicators.
    pub fn on_step(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_step = Some(Rc::new(f));
        self
    }

    /// Invoked when the final Submit button is pressed.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// Builds the question wizard element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let total = self.questions.len();
        if total == 0 {
            return el().key(self.key).h(0.0);
        }
        let step = self.active_step.min(total - 1);
        let current = &self.questions[step];
        let step_text = if self.labels.step_prefix.is_empty() {
            format!("{}/{total}", step + 1)
        } else {
            format!("{} {}/{total}", self.labels.step_prefix, step + 1)
        };

        // Header: title + step counter + progress segments
        let mut header = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                icon(Builtin::HelpCircle)
                    .size(15.0)
                    .color(c.accent)
                    .el()
                    .shrink(0.0),
            )
            .child(
                text(self.labels.title.clone())
                    .role(Role::Heading)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .grow(1.0)
                    .min_w(0.0)
                    .max_lines(1),
            )
            .child(
                text(step_text)
                    .key(format!("{k}:step-badge"))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false),
            );

        let mut dots = row().w_full().gap(t.spacing.s1);
        for (i, q) in self.questions.iter().enumerate() {
            let is_cur = i == step;
            let answered = q.answer_summary().is_some();
            let fill = if is_cur {
                c.accent
            } else if answered {
                tone_color(t, Tone::Success).with_alpha(0.65)
            } else {
                c.line
            };
            let mut seg = el()
                .key(format!("{k}:dot:{i}"))
                .role(Role::Button)
                .label(q.prompt.clone())
                .selected(is_cur)
                .grow(1.0)
                .h(t.spacing.s1)
                .radius(t.radii.pill)
                .fill(fill)
                .press(t, Press::Card)
                .animate(quick(t));
            if let Some(cb) = &self.on_step {
                let f = Rc::clone(cb);
                seg = seg.on_press_with(move |s, a| f(s, a, i));
            }
            dots = dots.child(pressable(t, seg, false));
        }

        // Question body
        let mut body = col().w_full().gap(t.spacing.s2).child(
            text(current.prompt.clone())
                .key(format!("{k}:prompt"))
                .font_size(t.text.sm.size)
                .weight(t.text.weight.medium)
                .color(c.text_strong),
        );

        if matches!(current.mode, WizardMode::Single | WizardMode::Multi)
            && !current.options.is_empty()
        {
            let opt_count = current.options.len();
            let opt_ids: Vec<String> = current.options.iter().map(|o| o.id.clone()).collect();
            let mut opts = col()
                .role(if current.mode == WizardMode::Single {
                    Role::RadioGroup
                } else {
                    Role::Group
                })
                .label(current.prompt.clone())
                .w_full()
                .gap(t.spacing.s1);

            for (oi, opt) in current.options.iter().enumerate() {
                let is_sel = current.selected.iter().any(|id| id == &opt.id);
                let marker = if current.mode == WizardMode::Single {
                    el().size(15.0, 15.0)
                        .radius(t.radii.pill)
                        .shrink(0.0)
                        .center()
                        .border(1.5, if is_sel { c.accent } else { c.line_strong })
                        .child(el().size(7.0, 7.0).radius(t.radii.pill).fill(if is_sel {
                            c.accent
                        } else {
                            Color::TRANSPARENT
                        }))
                } else {
                    el().size(15.0, 15.0)
                        .radius(t.radii.small)
                        .shrink(0.0)
                        .center()
                        .fill(if is_sel { c.accent } else { Color::TRANSPARENT })
                        .border(1.5, if is_sel { c.accent } else { c.line_strong })
                        .child(if is_sel {
                            icon(Builtin::Check).size(11.0).color(c.on_accent).el()
                        } else {
                            el().size(0.0, 0.0)
                        })
                };

                let mut label_col = col().grow(1.0).min_w(0.0).gap(t.spacing.s1 * 0.25).child(
                    text(opt.label.clone())
                        .font_size(t.text.sm.size)
                        .weight(if is_sel {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.regular
                        })
                        .color(c.text_strong),
                );
                if let Some(desc) = &opt.description {
                    label_col = label_col.child(
                        text(desc.clone())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    );
                }

                let k_nav = k.clone();
                let nav_ids = opt_ids.clone();
                let mut opt_row = row()
                    .key(format!("{k}:opt:{}", opt.id))
                    .role(if current.mode == WizardMode::Single {
                        Role::Radio
                    } else {
                        Role::Checkbox
                    })
                    .label(opt.label.clone())
                    .checked(is_sel)
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .pad_xy(t.spacing.s3, t.spacing.s2)
                    .radius(t.radii.medium)
                    .fill(if is_sel { selected_fill(t) } else { c.sunken })
                    .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                    .pressed_fill(held(t))
                    .border(
                        1.0,
                        if is_sel {
                            c.accent.with_alpha(0.55)
                        } else {
                            c.line
                        },
                    )
                    .press(t, Press::Card)
                    .animate(quick(t))
                    .on_key_with(move |_s, a, ev| {
                        let target = match ev.key.as_str() {
                            "ArrowDown" | "ArrowRight" => {
                                Some((oi + 1).min(opt_count.saturating_sub(1)))
                            }
                            "ArrowUp" | "ArrowLeft" => Some(oi.saturating_sub(1)),
                            "Home" => Some(0),
                            "End" => Some(opt_count.saturating_sub(1)),
                            _ => None,
                        };
                        if let Some(next) = target
                            && next != oi
                        {
                            a.focus(format!("{k_nav}:opt:{}", nav_ids[next]));
                            return true;
                        }
                        false
                    })
                    .child(marker.a11y_hidden(true))
                    .child(label_col);

                if let Some(cb) = &self.on_select {
                    let f = Rc::clone(cb);
                    let qid = current.id.clone();
                    let oid = opt.id.clone();
                    opt_row = opt_row.on_press_with(move |s, a| f(s, a, qid.clone(), oid.clone()));
                }
                opts = opts.child(pressable(t, opt_row, false));
            }
            body = body.child(opts);
        }

        if current.mode == WizardMode::FreeText || current.allow_free_text {
            let field_label = if self.labels.free_text_label.is_empty() {
                current.prompt.clone()
            } else {
                self.labels.free_text_label.clone()
            };
            let mut input =
                TextInput::new(format!("{k}:input"), field_label, current.free_text.clone())
                    .size(InputSize::Small)
                    .placeholder(current.placeholder.clone());
            if let Some(cb) = &self.on_text {
                let f = Rc::clone(cb);
                let qid = current.id.clone();
                input = input.on_change(move |s, a, val| f(s, a, qid.clone(), val));
            }
            body = body.child(input.build(cx));
        }

        // Summary of answered steps (excluding empty answers)
        let summaries: Vec<(usize, String)> = self
            .questions
            .iter()
            .enumerate()
            .filter_map(|(i, q)| q.answer_summary().map(|ans| (i, ans)))
            .collect();
        if !summaries.is_empty() {
            let mut strip = col().w_full().gap(t.spacing.s1);
            if !self.labels.summary_heading.is_empty() {
                strip = strip.child(
                    text(self.labels.summary_heading.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );
            }
            let mut chips = wrap_row().w_full().gap(t.spacing.s1);
            for (qi, ans) in summaries {
                let mut chip = Tag::new(ans)
                    .key(format!("{k}:ans:{qi}"))
                    .lead((qi + 1).to_string())
                    .size(TagSize::Small)
                    .tone(if qi == step {
                        Tone::Accent
                    } else {
                        Tone::Neutral
                    });
                if let Some(cb) = &self.on_step {
                    let f = Rc::clone(cb);
                    chip = chip.on_press(move |s, a| f(s, a, qi));
                }
                chips = chips.child(chip.build(cx));
            }
            body = body.child(strip.child(chips));
        }

        // Footer navigation
        let is_first = step == 0;
        let is_last = step + 1 >= total;
        let mut back_btn = Button::new(format!("{k}:prev"), self.labels.back.clone())
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Small)
            .disabled(is_first || self.on_step.is_none());
        if let Some(cb) = &self.on_step
            && !is_first
        {
            let f = Rc::clone(cb);
            let prev = step - 1;
            back_btn = back_btn.on_press(move |s, a| f(s, a, prev));
        }

        let primary_btn = if is_last {
            let mut btn = Button::new(format!("{k}:submit"), self.labels.submit.clone())
                .variant(ButtonVariant::Primary)
                .size(ButtonSize::Small)
                .disabled(self.on_submit.is_none());
            if let Some(cb) = self.on_submit {
                btn = btn.on_press(move |s, a| cb(s, a));
            }
            btn.build(cx)
        } else {
            let mut btn = Button::new(format!("{k}:next"), self.labels.next.clone())
                .variant(ButtonVariant::Primary)
                .size(ButtonSize::Small)
                .disabled(self.on_step.is_none());
            if let Some(cb) = &self.on_step {
                let f = Rc::clone(cb);
                let next = step + 1;
                btn = btn.on_press(move |s, a| f(s, a, next));
            }
            btn.build(cx)
        };

        let footer = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(back_btn.build(cx))
            .child(el().grow(1.0))
            .child(primary_btn);

        if self.labels.title.is_empty() {
            header = row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(dots)
                .child(
                    text(format!("{}/{total}", step + 1))
                        .key(format!("{k}:step-badge"))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                );
            card_frame(t, CardStyle::Panel, col())
                .key(self.key)
                .role(Role::Region)
                .label(current.prompt.clone())
                .w_full()
                .pad(t.spacing.s3)
                .gap(t.spacing.s3)
                .child(header)
                .child(body)
                .child(Divider::horizontal().build(cx))
                .child(footer)
        } else {
            card_frame(t, CardStyle::Panel, col())
                .key(self.key)
                .role(Role::Region)
                .label(self.labels.title)
                .w_full()
                .pad(t.spacing.s3)
                .gap(t.spacing.s3)
                .child(col().w_full().gap(t.spacing.s2).child(header).child(dots))
                .child(body)
                .child(Divider::horizontal().build(cx))
                .child(footer)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wizard_question_summarizes_selected_and_free_text() {
        let q = WizardQuestion::new("q1", "Target", WizardMode::Multi)
            .options([
                WizardOption::new("mac", "macOS"),
                WizardOption::new("lin", "Linux"),
            ])
            .selected(["mac"])
            .free_text("arm64");
        assert_eq!(q.answer_summary().as_deref(), Some("macOS, arm64"));

        let empty = WizardQuestion::new("q2", "Notes", WizardMode::FreeText);
        assert_eq!(empty.answer_summary(), None);
    }
}
