//! Agentic & AI interface primitives (inspired by Vercel AI Elements, assistant-ui & Ant Design
//! X):
//! - [`ReasoningCard`]: collapsible chain-of-thought block (`"Thought for 1.8s"`)
//! - [`ToolCallCard`]: structured tool invocation card (`Pending` / `Running` / `Done` / `Error`)
//!   with optional human-in-the-loop Approve / Deny controls
//! - [`SourceCitation`]: compact numbered citation pill (`[1] weft-core`)

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::choice::Tone;
use crate::look::{Action, held, hover, pressable, quick, tone_color, tone_tint};

/// Collapsible chain-of-thought reasoning block (`"Thought for 1.8s"`).
pub struct ReasoningCard<S> {
    key: Key,
    summary: String,
    content: String,
    open: bool,
    on_toggle: Option<Action<S>>,
}

impl<S: 'static> ReasoningCard<S> {
    /// Creates a reasoning card with header `summary` and body `content`.
    pub fn new(
        key: impl Into<Key>,
        summary: impl Into<String>,
        content: impl Into<String>,
    ) -> ReasoningCard<S> {
        ReasoningCard {
            key: key.into(),
            summary: summary.into(),
            content: content.into(),
            open: false,
            on_toggle: None,
        }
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
            .label(self.summary.clone())
            .expanded(self.open)
            .w_full()
            .h(34.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(Color::TRANSPARENT)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .animate(quick(t))
            .child(icon(Builtin::Brain).size(14.0).color(c.text_muted).el())
            .child(
                text(self.summary)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_body)
                    .grow(1.0),
            )
            .child(
                icon(if self.open {
                    Builtin::ChevronDown
                } else {
                    Builtin::ChevronRight
                })
                .size(12.0)
                .color(c.text_muted)
                .el(),
            );
        if let Some(cb) = self.on_toggle {
            trigger = trigger.on_press_with(move |s, a| cb(s, a));
        }

        let mut card = col()
            .key(self.key)
            .w_full()
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(pressable(t, trigger, false));

        if self.open {
            card = card.child(el().w_full().h(1.0).fill(c.line)).child(
                col().w_full().pad(t.spacing.s3).child(
                    text(self.content)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
            );
        }
        card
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
            .pad_xy(t.spacing.s3, 0.0)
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
                    .font_size(10.0)
                    .color(c.text_muted),
            );
        }
        header = header.child(
            row()
                .h(20.0)
                .pad_xy(7.0, 0.0)
                .radius(t.radii.pill)
                .fill(tone_tint(t, tone))
                .center()
                .child(
                    text(self.status.label())
                        .font_size(10.0)
                        .weight(t.text.weight.semibold)
                        .color(badge_ink),
                ),
        );

        let mut card = col()
            .key(self.key)
            .role(Role::Region)
            .label(format!("Tool call {}", self.tool_name))
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(header);

        if self.args.is_some() || self.result.is_some() {
            let mut body = col().w_full().pad(t.spacing.s3).gap(6.0);
            if let Some(a) = self.args {
                body = body.child(
                    text(a)
                        .family(Family::Mono)
                        .font_size(11.0)
                        .color(c.text_muted),
                );
            }
            if let Some(r) = self.result {
                body = body.child(
                    text(r)
                        .family(Family::Mono)
                        .font_size(11.0)
                        .color(c.text_body),
                );
            }
            card = card.child(el().w_full().h(1.0).fill(c.line)).child(body);
        }

        if self.status == ToolStatus::Pending
            && let (Some(app), Some(den)) = (self.on_approve, self.on_deny)
        {
            card = card.child(el().w_full().h(1.0).fill(c.line)).child(
                row()
                    .w_full()
                    .pad_xy(t.spacing.s3, t.spacing.s2)
                    .gap(8.0)
                    .align(Align::Center)
                    .child(
                        text("Allow this tool call?")
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .grow(1.0),
                    )
                    .child(
                        Button::new(format!("{key_str}:deny"), "Deny")
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Small)
                            .on_press(move |s, a| den(s, a))
                            .build(cx),
                    )
                    .child(
                        Button::new(format!("{key_str}:approve"), "Approve")
                            .variant(ButtonVariant::Primary)
                            .size(ButtonSize::Small)
                            .on_press(move |s, a| app(s, a))
                            .build(cx),
                    ),
            );
        }

        card
    }
}

/// Compact inline numbered source citation pill (`[1] weft-core`).
pub struct SourceCitation<S> {
    key: Key,
    index: usize,
    title: String,
    on_press: Option<Action<S>>,
}

impl<S: 'static> SourceCitation<S> {
    /// Creates a numbered citation pill.
    pub fn new(key: impl Into<Key>, index: usize, title: impl Into<String>) -> SourceCitation<S> {
        SourceCitation {
            key: key.into(),
            index,
            title: title.into(),
            on_press: None,
        }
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
        let mut pill = row()
            .key(self.key)
            .role(Role::Button)
            .label(format!("Source {}: {}", self.index, self.title))
            .h(24.0)
            .pad_xy(7.0, 0.0)
            .gap(5.0)
            .align(Align::Center)
            .radius(t.radii.pill)
            .fill(c.sunken)
            .border(1.0, c.line)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .animate(quick(t))
            .child(
                text(self.index.to_string())
                    .family(Family::Mono)
                    .font_size(10.0)
                    .weight(t.text.weight.semibold)
                    .color(c.accent),
            )
            .child(
                text(self.title)
                    .font_size(t.text.xs.size)
                    .color(c.text_body)
                    .wrap(false),
            );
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
    }
}
