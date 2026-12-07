//! Agentic & AI interface primitives:
//! - [`ReasoningCard`]: collapsible Chain-of-Thought block with structured [`ReasoningStep`]
//!   timeline, smooth `ease_height` expand/collapse, and optional live thinking badge
//! - [`ToolCallCard`]: structured tool invocation card (`Pending` / `Running` / `Done` / `Error`)
//!   with framed input/output previews and human-in-the-loop Approve / Deny controls
//! - [`SourceCitation`]: compact numbered citation pill (`[1] weft-core`)

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::choice::Tone;
use crate::look::{
    Action, collapse_exit, expand_spring, held, hover, pressable, quick, reveal_slip, scaled,
    slip_spring, tone_color, tone_tint,
};

/// Status of an individual step inside a [`ReasoningCard`] Chain-of-Thought timeline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReasoningStepStatus {
    /// Step finished cleanly.
    #[default]
    Done,
    /// Step currently executing.
    Active,
    /// Step queued behind active work.
    Pending,
}

/// One structured Chain-of-Thought step shown inside [`ReasoningCard`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReasoningStep {
    /// Step description.
    pub label: String,
    /// Optional timing readout (e.g. `"0.4s"`).
    pub duration: Option<String>,
    /// Execution status.
    pub status: ReasoningStepStatus,
}

impl ReasoningStep {
    /// Creates a completed reasoning step with `label`.
    pub fn done(label: impl Into<String>) -> ReasoningStep {
        ReasoningStep {
            label: label.into(),
            duration: None,
            status: ReasoningStepStatus::Done,
        }
    }

    /// Creates an active in-progress reasoning step with `label`.
    pub fn active(label: impl Into<String>) -> ReasoningStep {
        ReasoningStep {
            label: label.into(),
            duration: None,
            status: ReasoningStepStatus::Active,
        }
    }

    /// Creates a pending reasoning step with `label`.
    pub fn pending(label: impl Into<String>) -> ReasoningStep {
        ReasoningStep {
            label: label.into(),
            duration: None,
            status: ReasoningStepStatus::Pending,
        }
    }

    /// Attaches a short duration badge (e.g. `"0.4s"`).
    pub fn duration(mut self, words: impl Into<String>) -> Self {
        self.duration = Some(words.into());
        self
    }
}

/// Collapsible Chain-of-Thought reasoning block (`"Thought for 1.8s · 3 steps"`) with smooth
/// `ease_height` expand/collapse, optional live thinking badge, and either plain text content
/// or structured [`ReasoningStep`] timeline items.
pub struct ReasoningCard<S> {
    key: Key,
    summary: String,
    content: String,
    steps: Vec<ReasoningStep>,
    thinking: bool,
    open: bool,
    on_toggle: Option<Action<S>>,
}

impl<S: 'static> ReasoningCard<S> {
    /// Creates a reasoning card with header `summary` and fallback prose `content`.
    pub fn new(
        key: impl Into<Key>,
        summary: impl Into<String>,
        content: impl Into<String>,
    ) -> ReasoningCard<S> {
        ReasoningCard {
            key: key.into(),
            summary: summary.into(),
            content: content.into(),
            steps: Vec::new(),
            thinking: false,
            open: false,
            on_toggle: None,
        }
    }

    /// Populates a structured Chain-of-Thought step timeline inside the collapsible body.
    pub fn steps(mut self, steps: impl IntoIterator<Item = ReasoningStep>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    /// Shows a subtle live thinking status indicator on the header when `true`.
    pub fn thinking(mut self, on: bool) -> Self {
        self.thinking = on;
        self
    }

    /// Controls whether the reasoning body is expanded.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called when the header is pressed to expand or collapse.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the reasoning card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();

        let mut trigger = row()
            .key(format!("{key_str}:toggle"))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(self.summary.clone())
            .expanded(self.open)
            .w_full()
            .h(36.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(Color::TRANSPARENT)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .animate(quick(t))
            .child(
                icon(Builtin::Brain)
                    .size(14.0)
                    .color(if self.thinking {
                        c.accent
                    } else {
                        c.text_muted
                    })
                    .el()
                    .shrink(0.0),
            )
            .child(
                text(self.summary)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong)
                    .grow(1.0),
            );

        if self.thinking {
            trigger = trigger.child(
                row()
                    .h(18.0)
                    .pad_xy(6.0, 0.0)
                    .radius(t.radii.pill)
                    .fill(tone_tint(t, Tone::Accent))
                    .center()
                    .child(
                        text("Thinking")
                            .font_size(scaled(t, 11.0))
                            .weight(t.text.weight.semibold)
                            .color(c.accent),
                    ),
            );
        }

        trigger = trigger.child(
            icon(Builtin::ChevronRight)
                .size(12.0)
                .color(c.text_muted)
                .el()
                .key(format!("{key_str}:chev"))
                .rotate(if self.open { 90.0 } else { 0.0 })
                .animate(slip_spring()),
        );
        if let Some(cb) = self.on_toggle {
            trigger = trigger.on_press_with(move |s, a| cb(s, a));
        }

        let mut wrap = col()
            .key(format!("{key_str}:wrap"))
            .w_full()
            .clip()
            .ease_height(expand_spring());

        if self.open {
            let inner = if !self.steps.is_empty() {
                let total = self.steps.len();
                let mut timeline = col().w_full().gap(6.0);
                for (i, st) in self.steps.into_iter().enumerate() {
                    let dot_col = match st.status {
                        ReasoningStepStatus::Done => c.success,
                        ReasoningStepStatus::Active => c.accent,
                        ReasoningStepStatus::Pending => c.line_strong,
                    };
                    let mut rail = col().w(14.0).shrink(0.0).align(Align::Center).gap(3.0);
                    rail = rail.child(
                        el().size(7.0, 7.0)
                            .radius(3.5)
                            .fill(if st.status == ReasoningStepStatus::Pending {
                                Color::TRANSPARENT
                            } else {
                                dot_col
                            })
                            .border(
                                if st.status == ReasoningStepStatus::Pending {
                                    1.5
                                } else {
                                    0.0
                                },
                                dot_col,
                            )
                            .margin_xy(0.0, 4.0),
                    );
                    if i + 1 < total {
                        rail = rail.child(el().w(1.0).h(12.0).fill(c.line));
                    }
                    let mut line = row()
                        .w_full()
                        .align(Align::Start)
                        .gap(8.0)
                        .child(rail)
                        .child(
                            text(st.label)
                                .font_size(t.text.xs.size)
                                .color(if st.status == ReasoningStepStatus::Pending {
                                    c.text_muted
                                } else {
                                    c.text_body
                                })
                                .grow(1.0),
                        );
                    if let Some(dur) = st.duration {
                        line = line.child(
                            text(dur)
                                .w(36.0)
                                .shrink(0.0)
                                .text_align(weft::TextAlign::End)
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .color(c.text_muted),
                        );
                    }
                    timeline = timeline.child(line);
                }
                timeline
            } else {
                col().w_full().child(
                    text(self.content)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                )
            };

            wrap = wrap.child(
                col()
                    .key(format!("{key_str}:body"))
                    .w_full()
                    .enter(reveal_slip(-4.0))
                    .exit(collapse_exit(t))
                    .child(el().w_full().h(1.0).fill(c.line))
                    .child(col().w_full().pad(t.spacing.s3).child(inner)),
            );
        }

        col()
            .key(self.key)
            .w_full()
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(pressable(t, trigger, false))
            .child(wrap)
    }
}

/// Execution status of a [`ToolCallCard`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStatus {
    /// Waiting for approval or dispatch.
    Pending,
    /// Actively executing.
    Running,
    /// Completed successfully.
    Done,
    /// Failed with an error.
    Error,
}

impl ToolStatus {
    /// Human-readable status label.
    pub fn label(self) -> &'static str {
        match self {
            ToolStatus::Pending => "Approval needed",
            ToolStatus::Running => "Running",
            ToolStatus::Done => "Done",
            ToolStatus::Error => "Failed",
        }
    }

    /// Maps status to semantic [`Tone`].
    pub fn tone(self) -> Tone {
        match self {
            ToolStatus::Pending => Tone::Warning,
            ToolStatus::Running => Tone::Accent,
            ToolStatus::Done => Tone::Success,
            ToolStatus::Error => Tone::Danger,
        }
    }
}

/// Structured AI tool invocation card with status badge, args/output preview, and optional
/// Approve/Deny human-in-the-loop actions.
pub struct ToolCallCard<S> {
    key: Key,
    tool_name: String,
    status: ToolStatus,
    latency: Option<String>,
    args: Option<String>,
    result: Option<String>,
    on_approve: Option<Action<S>>,
    on_deny: Option<Action<S>>,
}

impl<S: 'static> ToolCallCard<S> {
    /// Creates a tool call card for `tool_name` in `status`.
    pub fn new(
        key: impl Into<Key>,
        tool_name: impl Into<String>,
        status: ToolStatus,
    ) -> ToolCallCard<S> {
        ToolCallCard {
            key: key.into(),
            tool_name: tool_name.into(),
            status,
            latency: None,
            args: None,
            result: None,
            on_approve: None,
            on_deny: None,
        }
    }

    /// Sets formatted execution latency (e.g. `"38 ms"`).
    pub fn latency(mut self, words: impl Into<String>) -> Self {
        self.latency = Some(words.into());
        self
    }

    /// Sets formatted tool argument summary.
    pub fn args(mut self, words: impl Into<String>) -> Self {
        self.args = Some(words.into());
        self
    }

    /// Sets formatted tool output summary.
    pub fn result(mut self, words: impl Into<String>) -> Self {
        self.result = Some(words.into());
        self
    }

    /// Adds Approve / Deny buttons when awaiting human-in-the-loop confirmation.
    pub fn on_decision(
        mut self,
        approve: impl Fn(&mut S, &mut Act) + 'static,
        deny: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.on_approve = Some(Rc::new(approve));
        self.on_deny = Some(Rc::new(deny));
        self
    }

    /// Builds the tool call card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let tone = self.status.tone();
        let badge_ink = tone_color(t, tone);

        let mut header = row()
            .w_full()
            .h(34.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 7.0,
                bottom: 0.0,
                left: t.spacing.s3,
            })
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken)
            .child(icon(Builtin::Wrench).size(13.0).color(c.text_muted).el())
            .child(
                text(self.tool_name.clone())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .grow(1.0),
            );
        if let Some(lat) = self.latency {
            header = header.child(
                text(lat)
                    .family(Family::Mono)
                    .font_size(scaled(t, 11.0))
                    .color(c.text_muted),
            );
        }
        header = header.child(
            row()
                .h(20.0)
                .pad_xy(7.0, 0.0)
                .gap(5.0)
                .radius(t.radii.pill)
                .fill(tone_tint(t, tone))
                .align(Align::Center)
                .child(el().size(5.0, 5.0).radius(2.5).fill(badge_ink))
                .child(
                    text(self.status.label())
                        .font_size(scaled(t, 11.0))
                        .weight(t.text.weight.semibold)
                        .color(badge_ink),
                ),
        );

        let mut card = col()
            .key(self.key)
            .role(Role::Region)
            .label(format!("Tool {}", self.tool_name))
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(header);

        if self.args.is_some() || self.result.is_some() {
            let mut body = col().w_full().pad(t.spacing.s3).gap(6.0);
            if let Some(args) = self.args {
                body = body.child(
                    row()
                        .w_full()
                        .align(Align::Start)
                        .gap(8.0)
                        .child(
                            text("Args")
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .weight(t.text.weight.semibold)
                                .color(c.text_muted)
                                .w(36.0)
                                .shrink(0.0),
                        )
                        .child(
                            text(args)
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .color(c.text_muted)
                                .grow(1.0),
                        ),
                );
            }
            if let Some(res) = self.result {
                body = body.child(
                    row()
                        .w_full()
                        .align(Align::Start)
                        .gap(8.0)
                        .child(
                            text("Out")
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .weight(t.text.weight.semibold)
                                .color(c.text_muted)
                                .w(36.0)
                                .shrink(0.0),
                        )
                        .child(
                            text(res)
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .color(c.text_body)
                                .grow(1.0),
                        ),
                );
            }
            card = card.child(el().w_full().h(1.0).fill(c.line)).child(body);
        }

        if self.status == ToolStatus::Pending
            && (self.on_approve.is_some() || self.on_deny.is_some())
        {
            let mut actions = row()
                .w_full()
                .pad_edges(weft::Edges {
                    top: t.spacing.s2,
                    right: t.spacing.s2,
                    bottom: t.spacing.s2,
                    left: t.spacing.s3,
                })
                .gap(8.0)
                .align(Align::Center)
                .child(
                    text("Allow this tool call?")
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .grow(1.0),
                );
            if let Some(deny) = self.on_deny {
                actions = actions.child(
                    Button::new(format!("{key_str}:deny"), "Deny")
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Small)
                        .on_press(move |s, a| deny(s, a))
                        .build(cx),
                );
            }
            if let Some(approve) = self.on_approve {
                actions = actions.child(
                    Button::new(format!("{key_str}:approve"), "Approve")
                        .variant(ButtonVariant::Primary)
                        .size(ButtonSize::Small)
                        .on_press(move |s, a| approve(s, a))
                        .build(cx),
                );
            }
            card = card.child(el().w_full().h(1.0).fill(c.line)).child(actions);
        }

        card
    }
}

/// Compact numbered source citation pill (`[1] weft-core`) for grounded AI answers.
pub struct SourceCitation<S> {
    key: Key,
    index: usize,
    title: String,
    active: bool,
    on_press: Option<Action<S>>,
}

impl<S: 'static> SourceCitation<S> {
    /// Creates a citation pill numbered `index` titled `title`.
    pub fn new(key: impl Into<Key>, index: usize, title: impl Into<String>) -> SourceCitation<S> {
        SourceCitation {
            key: key.into(),
            index,
            title: title.into(),
            active: false,
            on_press: None,
        }
    }

    /// Highlights the citation pill as the active/selected source when `true`.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Runs when the citation pill is clicked.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the citation pill element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let is_active = self.active;
        let mut pill = row()
            .key(self.key)
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(format!("Source {}: {}", self.index, self.title))
            .h(24.0)
            .pad_xy(8.0, 0.0)
            .gap(5.0)
            .align(Align::Center)
            .fill(if is_active { c.accent } else { c.sunken })
            .hover_fill(if is_active {
                c.accent_hover
            } else {
                crate::look::hover_surface(t, c.sunken)
            })
            .pressed_fill(if is_active {
                crate::look::held_surface(t, c.accent)
            } else {
                crate::look::held_surface(t, c.sunken)
            })
            .border(1.0, if is_active { c.accent } else { c.line })
            .radius(t.radii.pill)
            .animate(quick(t))
            .child(
                text(self.index.to_string())
                    .family(Family::Mono)
                    .font_size(scaled(t, 11.0))
                    .weight(t.text.weight.bold)
                    .color(if is_active { c.on_accent } else { c.accent }),
            )
            .child(
                text(self.title)
                    .font_size(t.text.xs.size)
                    .color(if is_active { c.on_accent } else { c.text_body }),
            );
        if is_active {
            pill = pill.selected(true);
        }
        if let Some(cb) = self.on_press {
            pill = pill.on_press_with(move |s, a| cb(s, a));
        }
        pressable(t, pill, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_status_maps_labels_and_tones() {
        assert_eq!(ToolStatus::Pending.tone(), Tone::Warning);
        assert_eq!(ToolStatus::Done.tone(), Tone::Success);
        assert_eq!(ToolStatus::Error.label(), "Failed");
        let step = ReasoningStep::done("Audit layout").duration("0.4s");
        assert_eq!(step.duration.as_deref(), Some("0.4s"));
        assert_eq!(step.status, ReasoningStepStatus::Done);
    }
}
