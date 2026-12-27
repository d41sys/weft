//! Agentic & AI interface primitives:
//! - [`ReasoningCard`]: a Chain-of-Thought block that opens and closes with the kit's one expand
//!   motion, over a timeline of [`ReasoningStep`]s whose active step shimmers
//! - [`ToolCallCard`]: one tool call, as a card (`Pending` / `Running` / `Done` / `Error`, with
//!   a status mark that moves with the status, its arguments and output, and Approve / Deny
//!   controls) or as the row of a [`ToolCall`] in a transcript that opens on what it did
//! - [`SourceCitation`]: a numbered source chip, with a preview of the source on hover
//!
//! The live mark of the AI kit lives here too: `pulse_dot` (what happens now), on the
//! renderer's clock, so the view does not run for it. Words being worked on shimmer, as the
//! output of a running call does.

use std::cell::Cell;
use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Color, Cx, Edges, El, Family, Key, Repeat, Role, Side, col, el, icon, row,
    text,
};

use crate::ai_ops::CitationSource;
use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::code_block::CodeBlock;
use crate::diff::DiffModel;
use crate::diff_view::{Diff, DiffLabels, copy_of, rows_height};
use crate::disclosure::{Disclosure, disclosure_gutter, disclosure_row_h};
use crate::divider::Divider;
use crate::hover::{HoverCard, HoverModel};
use crate::look::{
    Action, disclosure_body, eased_height, ink_on_fill, pop_spring, quick, reveal_slip,
    shimmer_text, solid_success_fill, tone_color,
};
use crate::progress::Spinner;
use crate::tag::{Tag, TagSize};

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

/// Collapsible Chain-of-Thought reasoning block (`"Thought for 1.8s"`). It opens and
/// closes with the kit's one expand motion. Open, it shows a timeline of [`ReasoningStep`]s on
/// one continuous rail: a check on each step done, a breathing dot on the active one, a hollow
/// ring on each to come; a step that arrives slips in, and a step that finishes pops its check.
/// Without steps it shows the plain `content`.
///
/// While [`ReasoningCard::thinking`] the header is one calm line: the title with a soft sheen
/// crossing it, the step being worked on after it, and at its end how long it has been
/// ([`ReasoningCard::elapsed`]) and a small live dot; tools hear the app's words and the count
/// of steps done as a status. Done, the header is the one-line summary.
pub struct ReasoningCard<S> {
    key: Key,
    summary: String,
    content: String,
    steps: Vec<ReasoningStep>,
    thinking: Option<String>,
    elapsed: Option<String>,
    open: bool,
    bare: bool,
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
            elapsed: None,
            open: false,
            bare: false,
            on_toggle: None,
        }
    }

    /// Populates a structured Chain-of-Thought step timeline inside the collapsible body.
    pub fn steps(mut self, steps: impl IntoIterator<Item = ReasoningStep>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    /// The model is still working, said in `words` ("Thinking"): the title shines, the step
    /// being worked on follows it, a live dot ends the header, and tools hear `words` and how
    /// many steps are done as a status.
    pub fn thinking(mut self, words: impl Into<String>) -> Self {
        self.thinking = Some(words.into());
        self
    }

    /// How long the model has been working, in the app's words (`"12s"`), at the end of the
    /// header while it is [`ReasoningCard::thinking`]. The app moves it on as time passes.
    pub fn elapsed(mut self, words: impl Into<String>) -> Self {
        self.elapsed = Some(words.into());
        self
    }

    /// Controls whether the reasoning body is expanded.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Draws the card as a row of a transcript rather than a card: no frame, the header a
    /// one-line row, and the body under it lined up with the summary.
    pub fn bare(mut self, on: bool) -> Self {
        self.bare = on;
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
            .icon(Builtin::Brain)
            .single_line(true)
            .live(self.thinking.is_some());
        if let Some(words) = self.thinking {
            // What is being worked on now follows the title, quiet and cut to the row.
            // Open, the step is in the list under it and the header does not say it again.
            if let Some(now) = self
                .steps
                .iter()
                .find(|s| s.status == ReasoningStepStatus::Active)
                .filter(|_| !self.open)
            {
                trigger = trigger
                    .detail(now.label.clone())
                    .detail_family(Family::Text);
            }
            let mut live = row()
                .key(format!("{key_str}:live"))
                .role(Role::Status)
                .label(words)
                .shrink(0.0)
                .align(Align::Center)
                .gap(t.spacing.s2)
                .enter(Transition::fade(quick(t)))
                .exit(Transition::fade(quick(t)));
            if !self.steps.is_empty() {
                let done = self
                    .steps
                    .iter()
                    .filter(|s| s.status == ReasoningStepStatus::Done)
                    .count();
                live = live.value_text(format!("{done}/{}", self.steps.len()));
            }
            if let Some(time) = self.elapsed {
                live = live.child(
                    text(time)
                        .key(format!("{key_str}:elapsed"))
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
                5.0,
            )));
        }
        if let Some(cb) = self.on_toggle {
            trigger = trigger.on_press(move |s, a| cb(s, a));
        }

        if self.bare {
            let body = self.open.then(|| {
                let inner = if self.steps.is_empty() {
                    text(self.content)
                        .font_size(t.text.sm.size)
                        .color(c.text_muted)
                } else {
                    timeline(cx, &key_str, self.steps)
                };
                col()
                    .w_full()
                    .pad_edges(Edges {
                        top: t.spacing.s1,
                        right: 0.0,
                        bottom: t.spacing.s2,
                        left: 0.0,
                    })
                    .pad_start(disclosure_gutter(t))
                    .pad_end(t.spacing.s3)
                    .child(inner)
            });
            return col()
                .key(self.key)
                .w_full()
                .child(
                    trigger
                        .build(cx)
                        .min_h(disclosure_row_h(t))
                        .radius(t.radii.medium),
                )
                .child(disclosure_body(key_str, t, body));
        }

        let body = self.open.then(|| {
            let inner = if self.steps.is_empty() {
                text(self.content)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
            } else {
                timeline(cx, &key_str, self.steps)
            };
            col()
                .w_full()
                .child(Divider::horizontal().build(cx))
                .child(col().w_full().pad(t.spacing.s3).child(inner))
        });
        card_frame(t, CardStyle::Sunken, col())
            .key(self.key)
            .w_full()
            .clip()
            .child(trigger.build(cx))
            .child(disclosure_body(key_str, t, body))
    }
}

/// The steps of a [`ReasoningCard`] on one rail: each step's mark, and below it the line to the
/// next one, which the rows meet end to end.
pub(crate) fn timeline<S: 'static>(cx: &Cx, key: &str, steps: Vec<ReasoningStep>) -> El<S> {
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
                .fill(solid_success_fill(t))
                .center()
                .enter(Transition::fade(pop_spring()).scale(0.4))
                .child(
                    icon(Builtin::Check)
                        .size(10.0)
                        .color(ink_on_fill(solid_success_fill(t)))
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
        // A step reads at the size of the row titles over it; its time is a meta figure.
        let size = t.text.sm.size;
        // The step being worked on reads strongest; its live dot says it is the one.
        let (ink, weight) = match st.status {
            ReasoningStepStatus::Active => (c.text_strong, t.text.weight.medium),
            ReasoningStepStatus::Done => (c.text_body, t.text.weight.regular),
            ReasoningStepStatus::Pending => (c.text_muted, t.text.weight.regular),
        };
        let label: El<S> = text(st.label)
            .key(format!("{sk}:label"))
            .font_size(size)
            .weight(weight)
            .color(ink)
            .animate(quick(t));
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
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false),
            );
        }
        out = out.child(
            row()
                .key(sk)
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s2)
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

/// Execution status of a tool call ([`ToolCallCard`], and a call of an
/// [`AgentChat`](crate::AgentChat)).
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
    /// Stopped before it finished: the person stopped the turn, or denied the call.
    Cancelled,
}

impl ToolStatus {
    /// Maps status to semantic [`Tone`].
    pub fn tone(self) -> Tone {
        match self {
            ToolStatus::Pending => Tone::Warning,
            ToolStatus::Running => Tone::Accent,
            ToolStatus::Done => Tone::Success,
            ToolStatus::Error => Tone::Danger,
            ToolStatus::Cancelled => Tone::Neutral,
        }
    }
}

/// The mark of a tool call's status, keyed by the status so a new status comes in as itself: a
/// breathing dot while it waits for a person, a spinner while it runs, a check that pops when
/// it is done, a mark that shakes when it fails, a quiet stop when it was cancelled. `words`
/// name the status for tools.
pub(crate) fn tool_status_mark<S>(cx: &Cx, key: &str, status: ToolStatus, words: &str) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let mk = format!("{key}:mark:{status:?}");
    let pop = Transition::fade(pop_spring()).scale(0.4);
    let mark = match status {
        ToolStatus::Pending => pulse_dot(&format!("{mk}:dot"), c.warning, 6.0),
        ToolStatus::Running => Spinner::new(format!("{mk}:spin"), words)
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
        ToolStatus::Cancelled => icon(Builtin::CircleMinus)
            .size(15.0)
            .color(c.text_muted)
            .el()
            .enter(Transition::fade(quick(t)).scale(0.8)),
    };
    el().key(mk)
        .size(16.0, 16.0)
        .shrink(0.0)
        .center()
        .a11y_hidden(true)
        .child(mark)
}

/// Every word a tool call says, which the app gives (the kit has none of its own): the names of
/// the statuses, the exit code's lead, what a card's fields and its question are called, and
/// what the diff of an edit tells tools.
#[derive(Clone)]
pub struct ToolCallWords {
    /// The names of the statuses: waiting for a person or a turn.
    pub waiting: String,
    /// See [`ToolCallWords::waiting`].
    pub running: String,
    /// See [`ToolCallWords::waiting`].
    pub done: String,
    /// See [`ToolCallWords::waiting`].
    pub failed: String,
    /// See [`ToolCallWords::waiting`].
    pub cancelled: String,
    /// Before the exit code of a command ("exit").
    pub exit: String,
    /// The name of a card's arguments ("Args").
    pub args: String,
    /// The name of a card's output ("Out").
    pub output: String,
    /// The name of the button that copies a command's whole output ("Copy output").
    pub copy: String,
    /// Over a finished command's output that shows only its end: how many lines before it are
    /// not shown ("1,204 earlier lines").
    pub earlier: Rc<dyn Fn(usize) -> String>,
    /// The question over a card's Approve and Deny ("Allow this tool call?").
    pub ask: String,
    /// The approve button's name.
    pub approve: String,
    /// The deny button's name.
    pub deny: String,
    /// What the diff of an edit tells tools.
    pub diff: DiffLabels,
}

impl Default for ToolCallWords {
    fn default() -> ToolCallWords {
        ToolCallWords {
            waiting: String::new(),
            running: String::new(),
            done: String::new(),
            failed: String::new(),
            cancelled: String::new(),
            exit: String::new(),
            args: String::new(),
            output: String::new(),
            copy: String::new(),
            earlier: Rc::new(|n| n.to_string()),
            ask: String::new(),
            approve: String::new(),
            deny: String::new(),
            diff: DiffLabels::default(),
        }
    }
}

impl ToolCallWords {
    /// The name of `status`.
    pub fn status(&self, status: ToolStatus) -> &str {
        match status {
            ToolStatus::Pending => &self.waiting,
            ToolStatus::Running => &self.running,
            ToolStatus::Done => &self.done,
            ToolStatus::Error => &self.failed,
            ToolStatus::Cancelled => &self.cancelled,
        }
    }
}

/// One line a search found: the file, the line (from 1) and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    /// The file the line is in.
    pub path: String,
    /// The number of the line, from 1.
    pub line: usize,
    /// The text of the line.
    pub text: String,
}

impl SearchHit {
    /// A hit at `line` of `path`.
    pub fn new(path: impl Into<String>, line: usize, text: impl Into<String>) -> SearchHit {
        SearchHit {
            path: path.into(),
            line,
            text: text.into(),
        }
    }
}

/// What a tool call did, shown when its row is opened.
pub enum ToolDetail {
    /// A command: its output as it comes, and the code it exited with once it has.
    Shell {
        /// What was run.
        command: String,
        /// What it wrote, so far.
        output: String,
        /// The code it exited with, once it has.
        exit: Option<i32>,
    },
    /// A file read: an excerpt of it, numbered from the line it starts at.
    Read {
        /// The file.
        path: String,
        /// The language of the file, as a code fence names it (empty for plain text).
        lang: String,
        /// The first line of the excerpt, from 1.
        first_line: usize,
        /// The lines read.
        excerpt: String,
    },
    /// A file edited: the diff of it.
    Edit {
        /// The file.
        path: String,
        /// The change.
        diff: DiffModel,
    },
    /// A search: the lines it found.
    Search {
        /// What was looked for.
        query: String,
        /// The lines found.
        hits: Vec<SearchHit>,
    },
}

impl ToolDetail {
    /// The picture of the kind of call.
    fn glyph(&self) -> Builtin {
        match self {
            ToolDetail::Shell { .. } => Builtin::SquareTerminal,
            ToolDetail::Read { .. } => Builtin::File,
            ToolDetail::Edit { .. } => Builtin::Pencil,
            ToolDetail::Search { .. } => Builtin::Search,
        }
    }
}

/// One call of a tool: a verb ("Ran"), what it was on (the command, the file), its status and
/// the time it took or has taken, and what it did. [`ToolCallCard::row`] draws it as one row
/// that opens.
pub struct ToolCall {
    /// What the call did, in a word.
    pub verb: String,
    /// What it was on: the command, the file, the pattern.
    pub target: String,
    /// Where the call is.
    pub status: ToolStatus,
    /// The time it took, or has taken so far ("1.2s").
    pub elapsed: Option<String>,
    /// What it did.
    pub detail: ToolDetail,
    /// The row is open.
    pub open: bool,
    /// How many lines of a finished command's output come before the ones its row shows,
    /// with the output's length they were counted at: counted again only when it grows.
    earlier: Cell<(usize, usize)>,
}

impl ToolCall {
    /// A call that is running.
    pub fn new(verb: impl Into<String>, target: impl Into<String>, detail: ToolDetail) -> ToolCall {
        ToolCall {
            verb: verb.into(),
            target: target.into(),
            status: ToolStatus::Running,
            elapsed: None,
            detail,
            open: false,
            earlier: Cell::new((0, 0)),
        }
    }

    /// What a copy of the call's row gives: the lines of the diff it is open on, which are all
    /// the text of a call that can be selected.
    pub(crate) fn copied(&self) -> String {
        match &self.detail {
            ToolDetail::Edit { diff, .. } if self.open => copy_of(diff),
            _ => String::new(),
        }
    }

    /// How many lines of `output`, this call's, come before the `shown` ones at its end:
    /// counted the first time a row asks, and again only once the output's length changes.
    fn earlier(&self, output: &str, shown: &str) -> usize {
        let (len, n) = self.earlier.get();
        if len == output.len() {
            return n;
        }
        let body = output.strip_suffix('\n').map_or(output.len(), str::len);
        let n = output.as_bytes()[..body - shown.len()]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        self.earlier.set((output.len(), n));
        n
    }
}

/// How many lines of a command's output show while it runs: the newest.
const LIVE_TAIL: usize = 12;

/// How many lines of a finished command's output show, the last: what a row costs to build
/// does not grow with what the command wrote.
const OUTPUT_TAIL: usize = 400;

/// The tallest a tool's output, file or diff is drawn before it scrolls.
const DETAIL_MAX: f32 = 240.0;

/// The last `n` lines of `text`, found from its end: nothing before them is looked at.
fn last_lines(text: &str, n: usize) -> &str {
    let body = text.strip_suffix('\n').unwrap_or(text);
    match body.rmatch_indices('\n').nth(n.saturating_sub(1)) {
        Some((at, _)) if n > 0 => &body[at + 1..],
        _ => body,
    }
}

/// Finds the model of an edit's diff in the state, for its folds.
type DiffFn<S> = Rc<dyn Fn(&mut S) -> &mut DiffModel>;

/// A row's copy button: what reads the command's whole output from the state, and what runs
/// once it is copied.
struct CopyOutput<S> {
    copied: bool,
    read: crate::button::ReadText<S>,
    done: Action<S>,
}

/// What a [`ToolCallCard`] draws: a card of a call by name, or the row of a [`ToolCall`].
enum Form<'a, S> {
    Card {
        name: String,
        status: ToolStatus,
        latency: Option<String>,
        args: Option<String>,
        result: Option<String>,
        on_approve: Option<Action<S>>,
        on_deny: Option<Action<S>>,
    },
    Row {
        call: &'a ToolCall,
        diff: DiffFn<S>,
        output: Option<CopyOutput<S>>,
        on_toggle: Option<Action<S>>,
    },
}

/// One AI tool call, in one of two forms.
///
/// - [`ToolCallCard::new`]: a card with the call's name and a status mark that moves with the
///   status (a breathing dot while it waits for a person, a spinner and a shimmer on the output
///   while it runs, a check that pops when it is done, a mark that shakes when it fails), its
///   arguments and output, and Approve / Deny while it waits. The card's edge takes the
///   status's tone, and the card eases to its new height when the output changes.
/// - [`ToolCallCard::row`]: a [`ToolCall`] as a row of a transcript: the kind of call, its
///   verb, what it was on, the time and the status mark, which opens with the kit's one expand
///   motion on what it did: a command's output and exit code, a file's lines, an edit's diff, a
///   search's hits. Its parts are keyed from the key: `:out`, `:exit`, `:code`, `:diff`,
///   `:hits` (`:hit:<n>`), `:elapsed`.
///
/// Both say only the app's [`ToolCallWords`].
pub struct ToolCallCard<'a, S> {
    key: Key,
    words: &'a ToolCallWords,
    form: Form<'a, S>,
}

impl<'a, S: 'static> ToolCallCard<'a, S> {
    /// A card for the call `tool_name` in `status`, saying `words`.
    pub fn new(
        key: impl Into<Key>,
        tool_name: impl Into<String>,
        status: ToolStatus,
        words: &'a ToolCallWords,
    ) -> ToolCallCard<'a, S> {
        ToolCallCard {
            key: key.into(),
            words,
            form: Form::Card {
                name: tool_name.into(),
                status,
                latency: None,
                args: None,
                result: None,
                on_approve: None,
                on_deny: None,
            },
        }
    }

    /// The row of `call`, saying `words`. `diff` finds the call's diff in the state when it is
    /// an edit, for its folds to open; it is not asked for any other call.
    pub fn row(
        key: impl Into<Key>,
        call: &'a ToolCall,
        words: &'a ToolCallWords,
        diff: impl Fn(&mut S) -> &mut DiffModel + 'static,
    ) -> ToolCallCard<'a, S> {
        ToolCallCard {
            key: key.into(),
            words,
            form: Form::Row {
                call,
                diff: Rc::new(diff),
                output: None,
                on_toggle: None,
            },
        }
    }

    /// Sets formatted execution latency (e.g. `"38 ms"`) on a card.
    pub fn latency(mut self, words: impl Into<String>) -> Self {
        if let Form::Card { latency, .. } = &mut self.form {
            *latency = Some(words.into());
        }
        self
    }

    /// Sets formatted tool argument summary on a card.
    pub fn args(mut self, words: impl Into<String>) -> Self {
        if let Form::Card { args, .. } = &mut self.form {
            *args = Some(words.into());
        }
        self
    }

    /// Sets formatted tool output summary on a card.
    pub fn result(mut self, words: impl Into<String>) -> Self {
        if let Form::Card { result, .. } = &mut self.form {
            *result = Some(words.into());
        }
        self
    }

    /// Adds Approve / Deny buttons to a card while it waits for a person.
    pub fn on_decision(
        mut self,
        approve: impl Fn(&mut S, &mut Act) + 'static,
        deny: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        if let Form::Card {
            on_approve,
            on_deny,
            ..
        } = &mut self.form
        {
            *on_approve = Some(Rc::new(approve));
            *on_deny = Some(Rc::new(deny));
        }
        self
    }

    /// Gives a row's command output a copy button (named by [`ToolCallWords::copy`]) that
    /// copies the whole output, which `f` reads from the state when it is pressed: the row
    /// shows only the end of a long one. The button shows its check while `copied`;
    /// `on_copy` runs after it copies, to say so.
    pub fn copy_output(
        mut self,
        copied: bool,
        f: impl Fn(&S) -> String + 'static,
        on_copy: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        if let Form::Row { output, .. } = &mut self.form {
            *output = Some(CopyOutput {
                copied,
                read: Rc::new(f),
                done: Rc::new(on_copy),
            });
        }
        self
    }

    /// Runs when a row's header is pressed, to open or close it.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        if let Form::Row { on_toggle, .. } = &mut self.form {
            *on_toggle = Some(Rc::new(f));
        }
        self
    }

    /// Builds the card or the row.
    pub fn build(self, cx: &Cx) -> El<S> {
        let key = self.key.as_str().to_string();
        match self.form {
            Form::Card {
                name,
                status,
                latency,
                args,
                result,
                on_approve,
                on_deny,
            } => card(
                cx,
                self.key,
                self.words,
                CardParts {
                    name,
                    status,
                    latency,
                    args,
                    result,
                    on_approve,
                    on_deny,
                },
            ),
            Form::Row {
                call,
                diff,
                output,
                on_toggle,
            } => call_row(cx, &key, self.words, call, diff, output, on_toggle),
        }
    }
}

/// What a card of a [`ToolCallCard`] shows.
struct CardParts<S> {
    name: String,
    status: ToolStatus,
    latency: Option<String>,
    args: Option<String>,
    result: Option<String>,
    on_approve: Option<Action<S>>,
    on_deny: Option<Action<S>>,
}

/// The card form of a [`ToolCallCard`].
fn card<S: 'static>(cx: &Cx, key: Key, words: &ToolCallWords, p: CardParts<S>) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let key_str = key.as_str().to_string();
    let tone = p.status.tone();
    let status_words = words.status(p.status);
    let mark = tool_status_mark(cx, &key_str, p.status, status_words);

    let mut header = row()
        .w_full()
        .h(36.0)
        .pad_start(t.spacing.s3)
        .pad_end(t.spacing.s2)
        .gap(t.spacing.s2)
        .align(Align::Center)
        .fill(c.sunken)
        .child(icon(Builtin::Wrench).size(13.0).color(c.text_muted).el())
        .child(
            text(p.name.clone())
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong)
                .grow(1.0)
                .min_w(0.0)
                .max_lines(1),
        );
    if let Some(lat) = p.latency {
        header = header.child(
            text(lat)
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(false),
        );
    }
    header = header.child(mark).child(
        Tag::new(status_words.to_string())
            .key(format!("{key_str}:status"))
            .tone(tone)
            .build(cx)
            .animate(quick(t)),
    );

    let edge = match p.status {
        ToolStatus::Done => c.line,
        _ => tone_color(t, tone).with_alpha(if t.scheme.is_dark() { 0.45 } else { 0.35 }),
    };
    let mut frame = card_frame(t, CardStyle::Panel, col())
        .key(key)
        .role(Role::Region)
        .label(p.name)
        .w_full()
        .clip()
        .border(1.0, edge)
        .child(header);

    if p.args.is_some() || p.result.is_some() {
        let field = |name: &str, value: El<S>| {
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s2)
                .child(
                    text(name.to_string())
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
        if let Some(args) = p.args {
            body = body.child(field(
                &words.args,
                text(args)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            ));
        }
        if let Some(res) = p.result {
            let out = if p.status == ToolStatus::Running {
                shimmer_text(
                    cx,
                    Key::from(format!("{key_str}:out")),
                    &res,
                    Family::Mono,
                    t.text.xs.size,
                    t.text.weight.regular,
                    c.text_strong,
                )
            } else {
                text(res)
                    .key(format!("{key_str}:out:{:?}", p.status))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(if p.status == ToolStatus::Error {
                        tone_color(t, Tone::Danger)
                    } else {
                        c.text_body
                    })
                    .enter(reveal_slip(3.0))
            };
            body = body.child(field(&words.output, out));
        }
        frame = frame
            .child(Divider::horizontal().build(cx))
            .child(eased_height(body));
    }

    if p.status == ToolStatus::Pending && (p.on_approve.is_some() || p.on_deny.is_some()) {
        let mut actions = row()
            .key(format!("{key_str}:decide"))
            .w_full()
            .pad_xy(0.0, t.spacing.s2)
            .pad_start(t.spacing.s3)
            .pad_end(t.spacing.s2)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .child(
                text(words.ask.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .grow(1.0),
            );
        if let Some(deny) = p.on_deny {
            actions = actions.child(
                Button::new(format!("{key_str}:deny"), words.deny.clone())
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Small)
                    .on_press(move |s, a| deny(s, a))
                    .build(cx),
            );
        }
        if let Some(approve) = p.on_approve {
            actions = actions.child(
                Button::new(format!("{key_str}:approve"), words.approve.clone())
                    .variant(ButtonVariant::Primary)
                    .size(ButtonSize::Small)
                    .on_press(move |s, a| approve(s, a))
                    .build(cx),
            );
        }
        frame = frame.child(Divider::horizontal().build(cx)).child(actions);
    }

    frame
}

/// The row form of a [`ToolCallCard`]: one row (the kind, the verb, what it was on, the time
/// and the status) that opens on what the call did.
fn call_row<S: 'static>(
    cx: &Cx,
    key: &str,
    words: &ToolCallWords,
    call: &ToolCall,
    diff: DiffFn<S>,
    output: Option<CopyOutput<S>>,
    on_toggle: Option<Action<S>>,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let mut head = Disclosure::new(key.to_string(), call.verb.clone(), call.open)
        .icon(call.detail.glyph())
        .detail(call.target.clone())
        .live(call.status == ToolStatus::Running);
    if let Some(time) = &call.elapsed {
        head = head.trailing(
            text(time.clone())
                .key(format!("{key}:elapsed"))
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(false),
        );
    }
    let status = words.status(call.status);
    head = head.trailing(tool_status_mark(cx, key, call.status, status));
    if let Some(f) = on_toggle {
        head = head.on_press(move |s, a| f(s, a));
    }
    let head = head
        .build(cx)
        .value_text(status.to_string())
        .min_h(disclosure_row_h(t))
        .radius(t.radii.medium);
    let body = call.open.then(|| {
        col()
            .w_full()
            .gap(t.spacing.s2)
            .pad_edges(Edges {
                top: t.spacing.s1,
                right: 0.0,
                bottom: t.spacing.s2,
                left: 0.0,
            })
            .pad_start(disclosure_gutter(t))
            .pad_end(t.spacing.s3)
            .child(call_detail(cx, key, words, call, diff, output))
    });
    col()
        .w_full()
        .child(head)
        .child(disclosure_body(key.to_string(), t, body))
}

/// What a call did: a command's output and exit code, a file's lines, an edit's diff, a
/// search's hits.
fn call_detail<S: 'static>(
    cx: &Cx,
    key: &str,
    words: &ToolCallWords,
    call: &ToolCall,
    diff: DiffFn<S>,
    whole: Option<CopyOutput<S>>,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    match &call.detail {
        ToolDetail::Shell {
            command,
            output,
            exit,
        } => {
            // The command, then what it wrote: while it runs the newest lines, once it is done
            // the last of it, held in height. Both are one slice of the output, found from its
            // end, so a long output is never split into lines nor joined again.
            let tail = if call.status == ToolStatus::Running {
                LIVE_TAIL
            } else {
                OUTPUT_TAIL
            };
            let shown = last_lines(output, tail);
            let mut source = String::with_capacity(command.len() + shown.len() + 3);
            source.push_str("$ ");
            source.push_str(command);
            if !shown.is_empty() {
                source.push('\n');
                source.push_str(shown);
            }
            let mut out = col().w_full().gap(t.spacing.s2);
            // A finished output cut to its end says how much is not shown, over it.
            let earlier = if call.status == ToolStatus::Running {
                0
            } else {
                call.earlier(output, shown)
            };
            if earlier > 0 {
                out = out.child(
                    text((words.earlier)(earlier))
                        .key(format!("{key}:earlier"))
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .max_lines(1),
                );
            }
            let mut code = CodeBlock::new(format!("{key}:out"), "", source)
                .label(call.target.clone())
                .max_height(DETAIL_MAX);
            if let Some(CopyOutput { copied, read, done }) = whole {
                code = code
                    .copy(words.copy.clone(), copied)
                    .copy_from(move |s| read(s))
                    .on_copy(move |s, a| done(s, a));
            }
            out = out.child(code.build(cx));
            if let Some(code) = exit {
                out = out.child(
                    row().child(
                        Tag::new(format!("{} {code}", words.exit))
                            .key(format!("{key}:exit"))
                            .tone(if *code == 0 {
                                Tone::Success
                            } else {
                                Tone::Danger
                            })
                            .size(TagSize::Small)
                            .build(cx),
                    ),
                );
            }
            out
        }
        ToolDetail::Read {
            path,
            lang,
            first_line,
            excerpt,
        } => CodeBlock::new(format!("{key}:code"), lang.clone(), excerpt.clone())
            .filename(path.clone())
            .line_numbers(true)
            .first_line(*first_line)
            .max_height(DETAIL_MAX)
            .build(cx),
        ToolDetail::Edit { path, diff: model } => {
            // As tall as the rows the diff draws (its unchanged stretches folded away), up to
            // the most a detail is.
            let height = rows_height(model, t).min(DETAIL_MAX);
            Diff::new(format!("{key}:diff"), path.clone(), model, move |s| diff(s))
                .labels(words.diff.clone())
                .height(height)
                .build(cx)
        }
        ToolDetail::Search { hits, .. } => {
            let mut list = col()
                .key(format!("{key}:hits"))
                .role(Role::List)
                .w_full()
                .gap(2.0)
                .pad(t.spacing.s2)
                .fill(c.sunken)
                .radius(t.radii.medium);
            for (n, hit) in hits.iter().enumerate() {
                list = list.child(
                    row()
                        .key(format!("{key}:hit:{n}"))
                        .role(Role::ListItem)
                        .w_full()
                        .gap(t.spacing.s2)
                        .align(Align::Center)
                        .child(
                            text(format!("{}:{}", hit.path, hit.line))
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.accent)
                                .wrap(false)
                                .shrink(0.0),
                        )
                        .child(
                            text(hit.text.trim().to_string())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_body)
                                .max_lines(1)
                                .grow(1.0)
                                .min_w(0.0),
                        ),
                );
            }
            list
        }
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
    fn tool_status_maps_tones() {
        assert_eq!(ToolStatus::Pending.tone(), Tone::Warning);
        assert_eq!(ToolStatus::Done.tone(), Tone::Success);
        assert_eq!(ToolStatus::Cancelled.tone(), Tone::Neutral);
        let step = ReasoningStep::done("Audit layout").duration("0.4s");
        assert_eq!(step.duration.as_deref(), Some("0.4s"));
        assert_eq!(step.status, ReasoningStepStatus::Done);
    }
}
