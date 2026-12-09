//! Agentic & AI interface primitives:
//! - [`ReasoningCard`]: a Chain-of-Thought block that opens and closes with the kit's one expand
//!   motion, over a timeline of [`ReasoningStep`]s whose active step shimmers
//! - [`ToolCallCard`]: one tool call (`Pending` / `Running` / `Done` / `Error`) with a status
//!   mark that moves with the status, its arguments and output, and Approve / Deny controls
//! - [`SourceCitation`]: a numbered source chip, with a preview of the source on hover
//!
//! The motion of the AI kit lives here too: [`shimmer_text`] (words a band of light crosses
//! while something is worked on) and [`pulse_dot`] (the live mark of what happens now). Both
//! move on the renderer's clock, so the view does not run for them.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, Edges, El, Family, Key, Repeat, Role, Side, col, el,
    icon, row, text,
};

use crate::ai_ops::CitationSource;
use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::disclosure::Disclosure;
use crate::divider::Divider;
use crate::hover::{HoverCard, HoverModel};
use crate::look::{
    Action, disclosure_body, eased_height, ink_on_fill, pop_spring, quick, reveal_slip, tone_color,
};
use crate::progress::Spinner;
use crate::tag::{Tag, TagSize};

/// Words a band of light crosses over and over: the AI kit's "working on it" (a step being
/// thought through, the output of a tool while it runs, a reply that has not begun). The band is
/// the words again in `light`, inside a window that slides across them while the copy inside it
/// slides back the same way, so only the letters light up. Both move on the renderer's clock
/// from the moment they are in the view (the first frame too), so the view does not run for it.
/// The words read in `base` on one line, cut with an ellipsis where the box ends; under reduced
/// motion they are still, in `light`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn shimmer_text<S>(
    cx: &Cx,
    key: Key,
    words: &str,
    family: Family,
    size: f32,
    weight: u16,
    base: Color,
    light: Color,
) -> El<S> {
    let key = key.as_str();
    let line = |color: Color| {
        text(words.to_string())
            .family(family)
            .font_size(size)
            .weight(weight)
            .color(color)
    };
    if cx.reduced_motion() || words.is_empty() {
        return col().key(key).child(line(light).max_lines(1));
    }
    // A pass is the band crossing the words plus a rest after them; the words' width is a
    // guess from their length, so a long rest hides how good the guess is.
    let width = (words.chars().count() as f32 * size * 0.56).max(size);
    let band = (size * 3.0).max(24.0);
    let rest = width * 0.5 + 48.0;
    let travel = width + rest + band;
    let secs = (travel / 170.0).clamp(1.2, 4.0);
    let sign = if cx.direction() == Some(weft::Direction::Rtl) {
        -1.0
    } else {
        1.0
    };
    let sweep = |dx: f32| {
        Transition::new(Motion::linear(secs).repeat(Repeat::Forever, false)).offset(sign * dx, 0.0)
    };
    // A wide faint band round a narrow bright one: the light has soft edges.
    let window = |name: &str, w: f32, color: Color| {
        let at = width + rest - (w - band) / 2.0;
        el().key(format!("{key}:{name}"))
            .absolute()
            .start(0.0)
            .top(0.0)
            .bottom(0.0)
            .w(w)
            .clip()
            .a11y_hidden(true)
            .translate(sign * at, 0.0)
            .enter(sweep(-travel))
            .child(
                line(color)
                    .wrap(false)
                    .key(format!("{key}:{name}:words"))
                    .absolute()
                    .start(0.0)
                    .top(0.0)
                    .translate(-sign * at, 0.0)
                    .enter(sweep(travel)),
            )
    };
    // The lit copies are not cut where the words are: the box clips them instead.
    col()
        .key(key)
        .clip()
        .child(line(base).max_lines(1))
        .child(window("glow", band * 2.0, base.mix(light, 0.5)))
        .child(window("band", band, light))
}

/// A dot whose halo breathes: the live mark of what is happening now (the step being thought
/// through, a call that waits for a person). `size` is the dot's; the box is the halo's, twice
/// that. The halo moves on the renderer's clock and holds still under reduced motion.
pub(crate) fn pulse_dot<S>(key: &str, color: Color, size: f32) -> El<S> {
    let side = size * 2.0;
    el().key(key)
        .size(side, side)
        .shrink(0.0)
        .center()
        .a11y_hidden(true)
        .child(
            el().key(format!("{key}:halo"))
                .absolute()
                .start(0.0)
                .top(0.0)
                .size(side, side)
                .radius(side / 2.0)
                .fill(color.with_alpha(0.28))
                .enter(
                    Transition::new(Motion::ease(0.9).repeat(Repeat::Forever, true))
                        .scale(0.5)
                        .opacity(0.2),
                ),
        )
        .child(el().size(size, size).radius(size / 2.0).fill(color))
}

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

/// Collapsible Chain-of-Thought reasoning block (`"Thought for 1.8s · 3 steps"`). It opens and
/// closes with the kit's one expand motion. Open, it shows a timeline of [`ReasoningStep`]s on
/// one continuous rail: a check on each step done, a breathing dot and a shimmer on the active
/// one, a hollow ring on each to come; a step that arrives slips in, and a step that finishes
/// pops its check. Without steps it shows the plain `content`. While [`ReasoningCard::thinking`]
/// the header has a live dot and the count of steps done, a status named by the app's words.
pub struct ReasoningCard<S> {
    key: Key,
    summary: String,
    content: String,
    steps: Vec<ReasoningStep>,
    thinking: Option<String>,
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
            thinking: None,
            open: false,
            on_toggle: None,
        }
    }

    /// Populates a structured Chain-of-Thought step timeline inside the collapsible body.
    pub fn steps(mut self, steps: impl IntoIterator<Item = ReasoningStep>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    /// The model is still working, said in `words` ("Thinking"): the header shows a live dot
    /// and how many steps are done, and tools hear `words` and the count as a status.
    pub fn thinking(mut self, words: impl Into<String>) -> Self {
        self.thinking = Some(words.into());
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

        let mut trigger = Disclosure::new(format!("{key_str}:toggle"), self.summary, self.open)
            .icon(Builtin::Brain);
        if let Some(words) = self.thinking {
            let mut live = row()
                .key(format!("{key_str}:live"))
                .role(Role::Status)
                .label(words)
                .align(Align::Center)
                .gap(t.spacing.s1);
            if !self.steps.is_empty() {
                let done = self
                    .steps
                    .iter()
                    .filter(|s| s.status == ReasoningStepStatus::Done)
                    .count();
                let count = format!("{done}/{}", self.steps.len());
                live = live.value_text(count.clone()).child(
                    text(count)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false)
                        .a11y_hidden(true),
                );
            }
            trigger = trigger.trailing(live.child(pulse_dot(
                &format!("{key_str}:live:dot"),
                c.accent,
                6.0,
            )));
        }
        if let Some(cb) = self.on_toggle {
            trigger = trigger.on_press(move |s, a| cb(s, a));
        }

        let mut body = col().w_full();
        if self.open {
            let inner = if self.steps.is_empty() {
                col().w_full().child(
                    text(self.content)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                )
            } else {
                timeline(cx, &key_str, self.steps)
            };
            body = body
                .child(Divider::horizontal().build(cx))
                .child(col().w_full().pad(t.spacing.s3).child(inner));
        }
        let wrap = disclosure_body(key_str, t, self.open.then_some(body));

        card_frame(t, CardStyle::Sunken, col())
            .key(self.key)
            .w_full()
            .clip()
            .child(trigger.build(cx))
            .child(wrap)
    }
}

/// The steps of a [`ReasoningCard`] on one rail: each step's mark, and below it the line to the
/// next one, which the rows meet end to end.
fn timeline<S: 'static>(cx: &Cx, key: &str, steps: Vec<ReasoningStep>) -> El<S> {
    const MARK: f32 = 16.0;
    let t = cx.theme();
    let c = &t.colors;
    let count = steps.len();
    let mut out = col().w_full();
    for (i, st) in steps.into_iter().enumerate() {
        let sk = format!("{key}:step:{i}");
        let last = i + 1 == count;
        let mark: El<S> = match st.status {
            ReasoningStepStatus::Done => el()
                .key(format!("{sk}:done"))
                .size(MARK, MARK)
                .shrink(0.0)
                .radius(MARK / 2.0)
                .fill(c.success)
                .center()
                .enter(Transition::fade(pop_spring()).scale(0.4))
                .child(
                    icon(Builtin::Check)
                        .size(10.0)
                        .color(ink_on_fill(c.success))
                        .el(),
                ),
            ReasoningStepStatus::Active => el()
                .key(format!("{sk}:active"))
                .size(MARK, MARK)
                .shrink(0.0)
                .center()
                .enter(Transition::fade(pop_spring()).scale(0.4))
                .child(pulse_dot(&format!("{sk}:dot"), c.accent, 7.0)),
            ReasoningStepStatus::Pending => el()
                .key(format!("{sk}:pending"))
                .size(MARK, MARK)
                .shrink(0.0)
                .center()
                .child(el().size(8.0, 8.0).radius(4.0).border(1.5, c.line_strong)),
        };
        let mut rail = col()
            .w(MARK)
            .shrink(0.0)
            .align_self(Align::Stretch)
            .align(Align::Center)
            .child(mark);
        if !last {
            rail = rail.child(
                el().key(format!("{sk}:line"))
                    .w(1.5)
                    .grow(1.0)
                    .min_h(8.0)
                    .radius(1.0)
                    .fill(if st.status == ReasoningStepStatus::Done {
                        c.success.with_alpha(0.45)
                    } else {
                        c.line
                    })
                    .animate(quick(t)),
            );
        }
        let size = t.text.xs.size;
        let label: El<S> =
            match st.status {
                ReasoningStepStatus::Active => shimmer_text(
                    cx,
                    Key::from(format!("{sk}:label")),
                    &st.label,
                    Family::Text,
                    size,
                    t.text.weight.medium,
                    c.text_muted,
                    c.text_strong,
                ),
                status => text(st.label).font_size(size).color(
                    if status == ReasoningStepStatus::Pending {
                        c.text_muted
                    } else {
                        c.text_body
                    },
                ),
            };
        let mut line = row()
            .w_full()
            .min_h(MARK)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(label.grow(1.0).min_w(0.0));
        if let Some(dur) = st.duration {
            line = line.child(
                text(dur)
                    .shrink(0.0)
                    .family(Family::Mono)
                    .font_size(size)
                    .color(c.text_muted)
                    .wrap(false),
            );
        }
        out = out.child(
            row()
                .key(sk)
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s2 + 2.0)
                .enter(reveal_slip(-4.0))
                .child(rail)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .pad_edges(Edges {
                            top: 0.0,
                            right: 0.0,
                            bottom: if last { 0.0 } else { t.spacing.s3 },
                            left: 0.0,
                        })
                        .child(line),
                ),
        );
    }
    out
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

/// One AI tool call: its name and a status mark that moves with the status (a breathing dot
/// while it waits for a person, a spinner and a shimmer on the output while it runs, a check
/// that pops when it is done, a mark that shakes when it fails), its arguments and output, and
/// Approve / Deny while it waits. The card's edge takes the status's tone, and the card eases
/// to its new height when the output changes.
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

    /// The mark before the status tag, keyed by the status so a new status comes in as itself.
    fn status_mark(&self, cx: &Cx, key: &str) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mk = format!("{key}:mark:{:?}", self.status);
        let pop = Transition::fade(pop_spring()).scale(0.4);
        let mark = match self.status {
            ToolStatus::Pending => pulse_dot(&format!("{mk}:dot"), c.warning, 6.0),
            ToolStatus::Running => Spinner::new(format!("{mk}:spin"), self.status.label())
                .size(14.0)
                .tone(Tone::Accent)
                .build(cx),
            ToolStatus::Done => icon(Builtin::CircleCheck)
                .size(15.0)
                .color(c.success)
                .el()
                .enter(pop),
            // A shake that settles: the call failed.
            ToolStatus::Error => icon(Builtin::CircleAlert)
                .size(15.0)
                .color(c.danger)
                .el()
                .enter(Transition::new(Motion::spring_bouncy(0.45, 0.65)).offset(5.0, 0.0)),
        };
        el().key(mk)
            .size(16.0, 16.0)
            .shrink(0.0)
            .center()
            .a11y_hidden(true)
            .child(mark)
    }

    /// Builds the tool call card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let tone = self.status.tone();
        let mark = self.status_mark(cx, &key_str);

        let mut header = row()
            .w_full()
            .h(36.0)
            .pad_edges(Edges {
                top: 0.0,
                right: t.spacing.s2,
                bottom: 0.0,
                left: t.spacing.s3,
            })
            .gap(t.spacing.s2)
            .align(Align::Center)
            .fill(c.sunken)
            .child(icon(Builtin::Wrench).size(13.0).color(c.text_muted).el())
            .child(
                text(self.tool_name.clone())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .grow(1.0)
                    .min_w(0.0)
                    .max_lines(1),
            );
        if let Some(lat) = self.latency {
            header = header.child(
                text(lat)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false),
            );
        }
        header = header.child(mark).child(
            Tag::new(self.status.label())
                .key(format!("{key_str}:status"))
                .tone(tone)
                .build(cx)
                .animate(quick(t)),
        );

        let edge = match self.status {
            ToolStatus::Done => c.line,
            _ => tone_color(t, tone).with_alpha(if t.scheme.is_dark() { 0.45 } else { 0.35 }),
        };
        let mut card = card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label(format!("Tool {}", self.tool_name))
            .w_full()
            .clip()
            .border(1.0, edge)
            .child(header);

        if self.args.is_some() || self.result.is_some() {
            let field = |name: &'static str, value: El<S>| {
                row()
                    .w_full()
                    .align(Align::Start)
                    .gap(t.spacing.s2)
                    .child(
                        text(name)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_muted)
                            .w(36.0)
                            .shrink(0.0),
                    )
                    .child(value.grow(1.0).min_w(0.0))
            };
            let mut body = col()
                .key(format!("{key_str}:body"))
                .w_full()
                .pad(t.spacing.s3)
                .gap(6.0);
            if let Some(args) = self.args {
                body = body.child(field(
                    "Args",
                    text(args)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ));
            }
            if let Some(res) = self.result {
                let out = if self.status == ToolStatus::Running {
                    shimmer_text(
                        cx,
                        Key::from(format!("{key_str}:out")),
                        &res,
                        Family::Mono,
                        t.text.xs.size,
                        t.text.weight.regular,
                        c.text_muted,
                        c.text_strong,
                    )
                } else {
                    text(res)
                        .key(format!("{key_str}:out:{:?}", self.status))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(if self.status == ToolStatus::Error {
                            tone_color(t, Tone::Danger)
                        } else {
                            c.text_body
                        })
                        .enter(reveal_slip(3.0))
                };
                body = body.child(field("Out", out));
            }
            card = card
                .child(Divider::horizontal().build(cx))
                .child(eased_height(body));
        }

        if self.status == ToolStatus::Pending
            && (self.on_approve.is_some() || self.on_deny.is_some())
        {
            let mut actions = row()
                .key(format!("{key_str}:decide"))
                .w_full()
                .pad_edges(Edges {
                    top: t.spacing.s2,
                    right: t.spacing.s2,
                    bottom: t.spacing.s2,
                    left: t.spacing.s3,
                })
                .gap(t.spacing.s2)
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
            card = card.child(Divider::horizontal().build(cx)).child(actions);
        }

        card
    }
}

/// The preview a [`SourceCitation`] opens on hover: the source, and the model of its card.
struct Preview<S> {
    source: CitationSource,
    model: HoverModel,
    get: fn(&mut S) -> &mut HoverModel,
}

/// A numbered source chip (`(1) weft-core`) for a grounded AI answer: the number in a filled
/// badge, then the source's name. With [`SourceCitation::preview`] the source opens in a card
/// when the pointer rests on the chip or the keyboard reaches it: where it is from, its title
/// and the passage quoted.
pub struct SourceCitation<S> {
    key: Key,
    index: usize,
    title: String,
    active: bool,
    on_press: Option<Action<S>>,
    preview: Option<Preview<S>>,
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
            preview: None,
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

    /// Opens `source` in a card on hover; the state keeps the card's [`HoverModel`], which
    /// `get` finds. The card is keyed `<key>:preview:card`.
    pub fn preview(
        mut self,
        source: CitationSource,
        model: &HoverModel,
        get: fn(&mut S) -> &mut HoverModel,
    ) -> Self {
        self.preview = Some(Preview {
            source,
            model: *model,
            get,
        });
        self
    }

    /// Builds the citation pill element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let label = format!("Source {}: {}", self.index, self.title);
        let key = self.key.as_str().to_string();
        let mut pill = Tag::new(self.title)
            .key(self.key)
            .size(TagSize::Medium)
            .lead(self.index.to_string())
            .selected(self.active);
        if let Some(cb) = self.on_press {
            pill = pill.on_press(move |s, a| cb(s, a));
        }
        let pill = pill.build(cx).label(label).selected(self.active);
        let Some(p) = self.preview else {
            return pill;
        };
        HoverCard::new(
            format!("{key}:preview"),
            p.source.title.clone(),
            pill,
            source_card(cx, &p.source),
        )
        .side(Side::Top)
        .bind(&p.model, p.get)
        .build(cx)
    }
}

/// What a [`SourceCitation`]'s preview shows: where the source is from and when, its title,
/// and the passage quoted beside a rail in the accent.
fn source_card<S: 'static>(cx: &Cx, src: &CitationSource) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    col()
        .w(300.0)
        .gap(t.spacing.s2)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .gap(6.0)
                .child(icon(Builtin::Globe).size(13.0).color(c.accent).el())
                .child(
                    text(src.domain.clone())
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .grow(1.0)
                        .min_w(0.0)
                        .max_lines(1),
                )
                .child(
                    text(src.published.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                ),
        )
        .child(
            text(src.title.clone())
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        )
        .child(
            row()
                .w_full()
                .gap(t.spacing.s2)
                .child(
                    el().w(2.0)
                        .align_self(Align::Stretch)
                        .radius(1.0)
                        .fill(c.accent.with_alpha(0.6)),
                )
                .child(
                    text(src.excerpt.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_body)
                        .grow(1.0)
                        .min_w(0.0),
                ),
        )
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
