//! [`AgentChat`]: the chat of a coding agent, whole. The transcript of a session (what the
//! person asked, what the agent thought, the tools it called, its plan and its answer streaming
//! in), the status of the turn that runs with a Stop, the approval a risky call waits for, and
//! the composer with its pickers, its `/` and `@` menus and the messages queued while a turn
//! runs; beside them the sessions to switch between.
//!
//! It is made of the kit's parts: the transcript is a [`list`] of keyed rows, so only the rows
//! in view are built, whatever the length of the session, and a token that streams in shapes
//! only the text it changed; the answer is a [`Markdown`] that keeps its finished blocks; the
//! thinking is a bare [`ReasoningCard`]; a tool call is the row form of a [`ToolCallCard`],
//! opened with the kit's one expand motion; the plan is the reasoning timeline; the composer is
//! the [`Composer`] with [`Dropdown`] pickers and a compact [`ContextMeter`]; the sessions are
//! a [`list`] of [`ConversationItem`]s.
//!
//! The app keeps an [`AgentSession`] in its state and gives the chat a way to it, both ways;
//! it passes every word ([`AgentChatWords`]): the kit has none of its own.

use std::collections::HashMap;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cross, Cx, El, Family, Icon, Justify, Key, Role, Side, col, el, icon,
    list, row, text, wrap_row,
};
use weft_md::Markdown;

use crate::agent_trace::{TraceStep, TraceTimeline, TraceTimelineLabels};
use crate::agent_ui::{
    ReasoningCard, ReasoningStep, ReasoningStepStatus, ToolCall, ToolCallCard, ToolCallWords,
    ToolDetail, ToolStatus, timeline,
};
use crate::ai_ops::{
    ContextAttachment, ContextMeter, ContextSegment, SubagentLabels, SubagentRow, SubagentStats,
    SubagentStatus, fmt_tokens,
};
use crate::breakpoint::Layout;
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::chat_ui::{ConversationItem, ITEM_PAD_X, WorkingIndicator};
use crate::check::{Switch, SwitchSize};
use crate::checklist::{
    ChecklistLabels, ChecklistMode, ChecklistPhase, ChecklistState, PhasedChecklist,
};
use crate::choice::Tone;
use crate::composer::{Composer, ComposerModel, Outgoing};
use crate::context_menu::MenuOption;
use crate::diff::DiffModel;
use crate::disclosure::{disclosure_glyph_start, disclosure_gutter, disclosure_row_h};
use crate::divider::Divider;
use crate::dropdown::{Dropdown, DropdownModel};
use crate::genui::{GenUiActionEvent, GenUiLabels, GenUiSession, GenUiView};
use crate::kbd::{Kbd, KbdVariant};
use crate::look::{
    Action, Handler, Inset, collapse_exit, expand_along, notice_enter, notice_exit, pop_spring,
    quick, reveal_slip, tone_color, tone_ink,
};
use crate::question_wizard::{QuestionWizard, QuestionWizardLabels, WizardMode, WizardQuestion};
use crate::stacktrace::{StacktraceLabels, StacktraceView, TraceFrame};
use crate::suggest::{Suggestion, Trigger};
use crate::suggestions::{SuggestionChip, SuggestionChips, SuggestionLayout};
use crate::tag::{Tag, TagSize};
use crate::telemetry::{CategoryBar, CategorySlice};
use crate::visually_hidden::VisuallyHidden;

/// The widest the transcript and the composer are: lines of prose stay readable.
const READABLE: f32 = 820.0;

/// The width of the session list.
const SESSIONS_W: f32 = 248.0;

/// The width of the context panel.
const CONTEXT_W: f32 = 300.0;

/// The narrowest the transcript and the composer get beside the panels: where there is less
/// room the context panel lies over the transcript instead of beside it.
const MAIN_MIN: f32 = 360.0;

/// The width under which the composer's toolbar leaves out the context meter, which the
/// context panel shows in full.
const TOOLBAR_FULL: f32 = 480.0;

/// How long the approval's keys wait after it shows, s: a key pressed for something else as
/// it comes in does not answer it.
const ARM_DELAY: f32 = 0.3;

/// Every word an [`AgentChat`] shows or tells tools. The app passes all of them.
#[derive(Clone)]
pub struct AgentChatWords {
    /// The name of the transcript, for tools ("Conversation").
    pub transcript: String,
    /// The name of the text area ("Message").
    pub composer: String,
    /// What the empty text area says.
    pub placeholder: String,
    /// The send button's name.
    pub send: String,
    /// The stop control's name ("Stop").
    pub stop: String,
    /// The key that stops, as written on its keycap ("esc").
    pub stop_key: String,
    /// What a message queued while a turn runs is called ("Queued").
    pub queued: String,
    /// The name of the button that takes away an attachment or a queued message.
    pub remove: String,
    /// The name of the `/` and `@` menu.
    pub suggestions: String,
    /// What the menu says when nothing fits.
    pub no_match: String,
    /// The attach button's name.
    pub attach: String,
    /// The approval's three answers.
    pub allow_once: String,
    /// See [`AgentChatWords::allow_once`].
    pub always_allow: String,
    /// See [`AgentChatWords::allow_once`].
    pub deny: String,
    /// The retry button of an error.
    pub retry: String,
    /// The button that goes back to the newest message ("Jump to latest").
    pub latest: String,
    /// The heading of the session list.
    pub sessions: String,
    /// The button that starts a session.
    pub new_session: String,
    /// The heading of a plan.
    pub plan: String,
    /// What a message of the person is called, for tools ("You said").
    pub user: String,
    /// What an answer of the agent is called, for tools ("Answer").
    pub reply: String,
    /// What tools are told when an answer is whole ("Answer ready").
    pub replied: String,
    /// What a tool call says: its statuses, its exit code, its diff.
    pub tool: ToolCallWords,
    /// What the context panel says.
    pub context: ContextWords,
}

/// Every word of the context panel of an [`AgentChat`]. The app passes all of them.
#[derive(Clone)]
pub struct ContextWords {
    /// The name of the composer's button that opens and closes the panel, and the panel's
    /// heading ("Context").
    pub title: String,
    /// The name of the button that closes the panel ("Close").
    pub close: String,
    /// The heading of the context window's breakdown ("Context window").
    pub window: String,
    /// The heading of the attached files.
    pub files: String,
    /// The heading of the tools.
    pub tools: String,
    /// The heading of the servers.
    pub servers: String,
    /// The heading of the memory notes.
    pub memory: String,
    /// What a section with nothing in it says ("None yet").
    pub empty: String,
    /// A server's states.
    pub connected: String,
    /// See [`ContextWords::connected`].
    pub connecting: String,
    /// See [`ContextWords::connected`].
    pub disconnected: String,
    /// See [`ContextWords::connected`].
    pub failed: String,
    /// The button that connects a server that is off or failed.
    pub connect: String,
    /// The button that disconnects a server that is on.
    pub disconnect: String,
    /// How many tools a server offers ("12 tools").
    pub tool_count: Rc<dyn Fn(u32) -> String>,
}

impl Default for ContextWords {
    fn default() -> ContextWords {
        ContextWords {
            title: String::new(),
            close: String::new(),
            window: String::new(),
            files: String::new(),
            tools: String::new(),
            servers: String::new(),
            memory: String::new(),
            empty: String::new(),
            connected: String::new(),
            connecting: String::new(),
            disconnected: String::new(),
            failed: String::new(),
            connect: String::new(),
            disconnect: String::new(),
            tool_count: Rc::new(|n| n.to_string()),
        }
    }
}

/// What an entry of the transcript is.
pub enum AgentBody<S> {
    /// What the person wrote, and the names of the files they attached.
    User {
        /// The message.
        text: String,
        /// The files attached to it.
        attachments: Vec<String>,
    },
    /// The agent's answer, in Markdown, as it streams in.
    Reply {
        /// The answer so far.
        text: Box<Markdown<S>>,
        /// More is coming.
        streaming: bool,
    },
    /// The agent thinking: one line ("Thinking…", then "Thought for 4s") that opens on what
    /// it thought.
    Thinking {
        /// The line.
        summary: String,
        /// What it thought.
        text: String,
        /// It is still thinking: the line shimmers.
        running: bool,
        /// The line is open.
        open: bool,
    },
    /// A tool call.
    Tool(Box<ToolCall>),
    /// A plan of steps, ticked off as they are done.
    Plan {
        /// The steps.
        steps: Vec<ReasoningStep>,
    },
    /// Something went wrong; the person may try again.
    Error {
        /// What went wrong.
        message: String,
    },
    /// A collapsible agent execution trace timeline.
    Trace {
        /// Ordered trace steps.
        steps: Vec<TraceStep>,
        /// Caller-supplied timeline labels.
        labels: TraceTimelineLabels,
    },
    /// A structured stacktrace block with selectable frames.
    Stacktrace {
        /// Error or exception type heading.
        error_type: String,
        /// Error summary message.
        message: String,
        /// Ordered stack frames.
        frames: Vec<TraceFrame>,
        /// Currently selected frame index.
        selected: Option<usize>,
        /// Caller-supplied stacktrace labels.
        labels: StacktraceLabels,
    },
    /// An embedded multi-step clarification wizard.
    Questions {
        /// Ordered clarification questions.
        questions: Vec<WizardQuestion>,
        /// Active step index.
        step: usize,
        /// Caller-supplied wizard labels.
        labels: QuestionWizardLabels,
    },
    /// Follow-up prompt suggestion chips.
    Suggestions {
        /// Accessible label for the suggestion strip.
        label: String,
        /// Clickable suggestion chips.
        chips: Vec<SuggestionChip>,
        /// Wrap or horizontal scroll layout.
        layout: SuggestionLayout,
    },
    /// A multi-phase task checklist.
    Checklist {
        /// Ordered checklist phases.
        phases: Vec<ChecklistPhase>,
        /// Compact or Full display mode.
        mode: ChecklistMode,
        /// Caller-supplied checklist labels.
        labels: ChecklistLabels,
    },
    /// A delegated subagent status row.
    Subagent {
        /// Subagent display name.
        name: String,
        /// Optional role or model badge.
        role: Option<String>,
        /// Current lifecycle state.
        status: SubagentStatus,
        /// Indentation depth (`0..=6`).
        depth: u8,
        /// Optional live thinking line.
        thinking: Option<String>,
        /// Optional active tool badge.
        active_tool: Option<String>,
        /// Optional retry countdown string.
        retry_in: Option<String>,
        /// Optional runtime stats.
        stats: SubagentStats,
        /// Whether the row is expanded.
        open: bool,
        /// Caller-supplied subagent labels.
        labels: SubagentLabels,
    },
    /// A streaming generative UI surface rendered inline in the transcript.
    GenUi {
        /// Streaming generative UI session owning the materialized tree and reactive state.
        session: Box<GenUiSession>,
        /// Caller-supplied localized labels for controls, validation, and fallbacks.
        labels: Box<GenUiLabels>,
    },
}

/// One entry of the transcript: an id the app knows it by (unique in the session), and what it
/// is.
pub struct AgentEntry<S> {
    /// The app's id of the entry.
    pub id: String,
    /// What it is.
    pub body: AgentBody<S>,
}

/// The status of the turn that runs: a verb ("Editing") and the time since it began ("12s").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnStatus {
    /// What the agent is doing.
    pub verb: String,
    /// How long the turn has run.
    pub elapsed: String,
}

impl TurnStatus {
    /// A turn doing `verb` for `elapsed`.
    pub fn new(verb: impl Into<String>, elapsed: impl Into<String>) -> TurnStatus {
        TurnStatus {
            verb: verb.into(),
            elapsed: elapsed.into(),
        }
    }
}

/// A tool call that waits for the person: the call's id in the transcript, what is asked, and
/// what the call would do (a command).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval {
    /// The id of the tool call's entry.
    pub tool: String,
    /// The question.
    pub title: String,
    /// What the call would do.
    pub detail: String,
}

impl Approval {
    /// A question about the call `tool`.
    pub fn new(
        tool: impl Into<String>,
        title: impl Into<String>,
        detail: impl Into<String>,
    ) -> Approval {
        Approval {
            tool: tool.into(),
            title: title.into(),
            detail: detail.into(),
        }
    }
}

/// The person's answer to an [`Approval`]. The keys `1`, `2` and `3` (and Escape for Deny)
/// answer while the prompt has the focus, from a moment after it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalChoice {
    /// Run this call.
    Once,
    /// Run this call, and calls like it from now on.
    Always,
    /// Do not run it.
    Deny,
}

/// A past session in the list: its id, title and when it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionSummary {
    /// The app's id of the session.
    pub id: String,
    /// What it was about.
    pub title: String,
    /// When it was ("2h").
    pub time: String,
}

impl SessionSummary {
    /// A session `id` called `title`, from `time`.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        time: impl Into<String>,
    ) -> SessionSummary {
        SessionSummary {
            id: id.into(),
            title: title.into(),
            time: time.into(),
        }
    }
}

/// What the context panel of an [`AgentChat`] lists: what the context window is made of, the
/// files in it, the tools the agent may call, the servers that offer more, and what it keeps in
/// memory. An app that keeps it in an `Rc` passes it without a copy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentContext {
    /// What the used tokens are made of, in the order the bar shows them. With none, the bar
    /// is the one figure of [`AgentChat::usage`].
    pub parts: Vec<ContextSegment>,
    /// The files in the context, with what each costs.
    pub files: Vec<ContextAttachment>,
    /// The tools, each on or off.
    pub tools: Vec<AgentTool>,
    /// The servers that offer tools, each with its state.
    pub servers: Vec<ToolServer>,
    /// What the agent keeps from one session to the next, a note a line.
    pub notes: Vec<String>,
}

/// A tool of the agent in the context panel, which the person turns on or off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentTool {
    /// The app's id of the tool.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// What it does, or where it comes from, under its name.
    pub detail: Option<String>,
    /// Whether the agent may call it.
    pub enabled: bool,
}

impl AgentTool {
    /// A tool `id` called `name`, on.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> AgentTool {
        AgentTool {
            id: id.into(),
            name: name.into(),
            detail: None,
            enabled: true,
        }
    }

    /// What it does, under its name.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// Whether the agent may call it.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

/// Where a [`ToolServer`]'s connection is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ServerState {
    /// Connected: its tools can be called.
    Connected,
    /// On its way.
    Connecting,
    /// Not connected, as asked.
    #[default]
    Disconnected,
    /// The connection failed.
    Failed,
}

/// A server that offers the agent tools (a model context protocol server), in the context
/// panel: its state, how many tools it offers, a button that connects or disconnects it, and a
/// switch that turns it on or off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolServer {
    /// The app's id of the server.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// Where its connection is.
    pub state: ServerState,
    /// How many tools it offers.
    pub tools: u32,
    /// Whether the agent may use it.
    pub enabled: bool,
}

impl ToolServer {
    /// A server `id` called `name`, on, in `state`, with `tools` tools.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        state: ServerState,
        tools: u32,
    ) -> ToolServer {
        ToolServer {
            id: id.into(),
            name: name.into(),
            state,
            tools,
            enabled: true,
        }
    }

    /// Whether the agent may use it.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

/// A choice of a picker of the composer (a model, an effort).
#[derive(Clone, Debug, PartialEq)]
pub struct AgentOption {
    /// The app's id of the choice.
    pub id: String,
    /// What it is called.
    pub label: String,
    /// A word after it in the menu.
    pub detail: Option<String>,
    /// The maker's mark before it, in the menu and on the picker: a model's provider.
    pub mark: Option<Icon>,
}

impl AgentOption {
    /// A choice `id` called `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> AgentOption {
        AgentOption {
            id: id.into(),
            label: label.into(),
            detail: None,
            mark: None,
        }
    }

    /// A word after the choice in the menu.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// The maker's mark before the choice, drawn in the text's colour: a [`crate::Brand`], or any
    /// picture the app may show.
    pub fn mark(mut self, mark: impl Into<Icon>) -> Self {
        self.mark = Some(mark.into());
        self
    }
}

/// What the chat last told tools, once, through its status region: an answer that is whole,
/// or what went wrong.
enum Notice {
    Replied,
    Error(String),
}

/// What an [`AgentChat`] shows and keeps: the transcript, the turn that runs, the approval that
/// waits, the messages queued, the composer, the pickers' choices and whether the transcript
/// is at its end. Keep one in the state; the app changes it as the agent works, and the chat
/// changes it as the person does.
pub struct AgentSession<S> {
    entries: Vec<AgentEntry<S>>,
    index: HashMap<String, usize>,
    status: Option<TurnStatus>,
    approval: Option<Approval>,
    /// The approval's keys answer: it has shown for a moment.
    armed: bool,
    queued: Vec<Outgoing>,
    /// The id of each queued message, which its chip is keyed by.
    queued_ids: Vec<u64>,
    next_queued: u64,
    /// Which session this is, moved on by `clear`: the transcript is keyed by it, so the rows
    /// of another session are new rows.
    generation: u64,
    /// What the status region says now, and how many times it has been given something to
    /// say: the same words said again are told again.
    notice: Option<Notice>,
    told: u64,
    /// The tool call whose output was copied last: only its copy button shows the check.
    copied: Option<String>,
    composer: ComposerModel,
    model: String,
    effort: String,
    model_menu: DropdownModel,
    effort_menu: DropdownModel,
    at_end: bool,
    /// What a fold of a diff that is no longer in the transcript opens: nothing.
    spare: DiffModel,
    context_open: bool,
}

impl<S> Default for AgentSession<S> {
    fn default() -> Self {
        AgentSession::new()
    }
}

impl<S> AgentSession<S> {
    /// An empty session.
    pub fn new() -> AgentSession<S> {
        AgentSession {
            entries: Vec::new(),
            index: HashMap::new(),
            status: None,
            approval: None,
            armed: false,
            queued: Vec::new(),
            queued_ids: Vec::new(),
            next_queued: 0,
            generation: 0,
            notice: None,
            told: 0,
            copied: None,
            composer: ComposerModel::new(),
            model: String::new(),
            effort: String::new(),
            model_menu: DropdownModel::new(),
            effort_menu: DropdownModel::new(),
            at_end: true,
            spare: DiffModel::new("", ""),
            context_open: false,
        }
    }

    /// The entries, oldest first.
    pub fn entries(&self) -> &[AgentEntry<S>] {
        &self.entries
    }

    /// How many entries there are.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entry `id`.
    pub fn get(&self, id: &str) -> Option<&AgentBody<S>> {
        self.index.get(id).map(|&i| &self.entries[i].body)
    }

    /// The entry `id`, to change.
    pub fn get_mut(&mut self, id: &str) -> Option<&mut AgentBody<S>> {
        self.index.get(id).map(|&i| &mut self.entries[i].body)
    }

    /// Adds an entry at the end; an entry with the same id is put in its place instead. An
    /// entry keeps its place for as long as the session lasts, so its row keeps its key. An
    /// error is told to tools once, as it comes.
    pub fn push(&mut self, id: impl Into<String>, body: AgentBody<S>) {
        if let AgentBody::Error { message } = &body {
            self.notice = Some(Notice::Error(message.clone()));
            self.told += 1;
        }
        let id = id.into();
        match self.index.get(&id) {
            Some(&i) => self.entries[i].body = body,
            None => {
                self.index.insert(id.clone(), self.entries.len());
                self.entries.push(AgentEntry { id, body });
            }
        }
    }

    /// Adds what the person wrote.
    pub fn user(&mut self, id: impl Into<String>, message: &Outgoing) {
        self.push(
            id,
            AgentBody::User {
                text: message.text.clone(),
                attachments: message.attachments.iter().map(|a| a.name.clone()).collect(),
            },
        );
    }

    /// Starts an answer that streams in: its words step in as they arrive.
    pub fn begin_reply(&mut self, id: impl Into<String>) {
        // The region empties, so that this reply's end is news again when it comes.
        self.notice = None;
        let id = id.into();
        let text = Box::new(Markdown::new().key(format!("{id}:md")).reveal(true));
        self.push(
            id,
            AgentBody::Reply {
                text,
                streaming: true,
            },
        );
    }

    /// Adds `more` to the end of the answer `id`: only its last block is read again and shaped
    /// again.
    pub fn stream(&mut self, id: &str, more: &str) {
        if let Some(AgentBody::Reply { text, .. }) = self.get_mut(id) {
            text.push_str(more);
        }
    }

    /// The answer `id` is whole: tools are told so.
    pub fn finish_reply(&mut self, id: &str) {
        if let Some(AgentBody::Reply { streaming, .. }) = self.get_mut(id)
            && std::mem::replace(streaming, false)
        {
            self.notice = Some(Notice::Replied);
            self.told += 1;
        }
    }

    /// The tool call whose output was copied last, whose copy button shows the check.
    pub fn copied(&self) -> Option<&str> {
        self.copied.as_deref()
    }

    /// Appends or replaces an inline generative UI entry keyed by `id`.
    pub fn push_genui(
        &mut self,
        id: impl Into<String>,
        session: GenUiSession,
        labels: GenUiLabels,
    ) {
        self.push(
            id,
            AgentBody::GenUi {
                session: Box::new(session),
                labels: Box::new(labels),
            },
        );
    }

    /// Returns mutable access to the [`GenUiSession`] of entry `id`, if present.
    pub fn genui_mut(&mut self, id: &str) -> Option<&mut GenUiSession> {
        match self.get_mut(id) {
            Some(AgentBody::GenUi { session, .. }) => Some(session),
            _ => None,
        }
    }

    /// The tool call `id`, to change.
    pub fn tool_mut(&mut self, id: &str) -> Option<&mut ToolCall> {
        match self.get_mut(id) {
            Some(AgentBody::Tool(call)) => Some(call),
            _ => None,
        }
    }

    /// Opens a closed tool call, thinking, or subagent row, and closes an open one.
    pub fn toggle(&mut self, id: &str) {
        match self.get_mut(id) {
            Some(AgentBody::Tool(call)) => call.open = !call.open,
            Some(AgentBody::Thinking { open, .. }) | Some(AgentBody::Subagent { open, .. }) => {
                *open = !*open;
            }
            _ => {}
        }
    }

    /// Toggles the expanded state of `step_id` inside an [`AgentBody::Trace`] entry.
    pub fn toggle_trace_step(&mut self, entry_id: &str, step_id: &str) {
        if let Some(AgentBody::Trace { steps, .. }) = self.get_mut(entry_id)
            && let Some(step) = steps.iter_mut().find(|s| s.id == step_id)
        {
            step.expanded = !step.expanded;
        }
    }

    /// Selects stack frame `index` inside an [`AgentBody::Stacktrace`] entry.
    pub fn select_stack_frame(&mut self, entry_id: &str, index: usize) {
        if let Some(AgentBody::Stacktrace {
            frames, selected, ..
        }) = self.get_mut(entry_id)
            && index < frames.len()
        {
            *selected = Some(index);
        }
    }

    /// Toggles `item_id` between Done and Pending inside an [`AgentBody::Checklist`] entry.
    pub fn toggle_checklist_item(&mut self, entry_id: &str, item_id: &str) {
        if let Some(AgentBody::Checklist { phases, .. }) = self.get_mut(entry_id) {
            for phase in phases {
                if let Some(item) = phase.items.iter_mut().find(|it| it.id == item_id) {
                    item.state = if item.state == ChecklistState::Done {
                        ChecklistState::Pending
                    } else {
                        ChecklistState::Done
                    };
                    break;
                }
            }
        }
    }

    /// Updates the display mode of an [`AgentBody::Checklist`] entry.
    pub fn set_checklist_mode(&mut self, entry_id: &str, new_mode: ChecklistMode) {
        if let Some(AgentBody::Checklist { mode, .. }) = self.get_mut(entry_id) {
            *mode = new_mode;
        }
    }

    /// Applies an option selection to a [`WizardQuestion`] inside an [`AgentBody::Questions`] entry.
    pub fn select_wizard_option(&mut self, entry_id: &str, question_id: &str, option_id: &str) {
        if let Some(AgentBody::Questions { questions, .. }) = self.get_mut(entry_id)
            && let Some(q) = questions.iter_mut().find(|q| q.id == question_id)
        {
            match q.mode {
                WizardMode::Single => {
                    q.selected.clear();
                    q.selected.push(option_id.to_string());
                }
                WizardMode::Multi => {
                    if let Some(pos) = q.selected.iter().position(|id| id == option_id) {
                        q.selected.remove(pos);
                    } else {
                        q.selected.push(option_id.to_string());
                    }
                }
                WizardMode::FreeText => {}
            }
        }
    }

    /// Updates the free-text value of a [`WizardQuestion`] inside an [`AgentBody::Questions`] entry.
    pub fn set_wizard_text(&mut self, entry_id: &str, question_id: &str, value: String) {
        if let Some(AgentBody::Questions { questions, .. }) = self.get_mut(entry_id)
            && let Some(q) = questions.iter_mut().find(|q| q.id == question_id)
        {
            q.free_text = value;
        }
    }

    /// Navigates an [`AgentBody::Questions`] entry to `target_step`.
    pub fn set_wizard_step(&mut self, entry_id: &str, target_step: usize) {
        if let Some(AgentBody::Questions {
            questions, step, ..
        }) = self.get_mut(entry_id)
            && !questions.is_empty()
        {
            *step = target_step.min(questions.len() - 1);
        }
    }

    /// A turn begins, or its status changes.
    pub fn set_status(&mut self, status: TurnStatus) {
        self.status = Some(status);
    }

    /// The turn that runs, if one does.
    pub fn status(&self) -> Option<&TurnStatus> {
        self.status.as_ref()
    }

    /// The turn is over: the status line goes, and a call still running or waiting is
    /// cancelled.
    pub fn end_turn(&mut self) {
        self.status = None;
        self.approval = None;
        for e in &mut self.entries {
            match &mut e.body {
                AgentBody::Tool(call)
                    if matches!(call.status, ToolStatus::Running | ToolStatus::Pending) =>
                {
                    call.status = ToolStatus::Cancelled;
                }
                AgentBody::Reply { streaming, .. } => *streaming = false,
                AgentBody::Thinking { running, .. } => *running = false,
                AgentBody::GenUi { session, .. } => {
                    session.finish();
                }
                _ => {}
            }
        }
    }

    /// Asks the person about a tool call. The prompt shows over the composer, which keeps the
    /// focus: tools announce it, and its keys answer only while it has the focus, and not in
    /// the first moment it shows.
    pub fn ask(&mut self, approval: Approval) {
        if let Some(call) = self.tool_mut(&approval.tool) {
            call.status = ToolStatus::Pending;
        }
        self.approval = Some(approval);
        self.armed = false;
    }

    /// The approval that waits, if one does.
    pub fn approval(&self) -> Option<&Approval> {
        self.approval.as_ref()
    }

    /// The messages queued while the turn runs, oldest first.
    pub fn queued(&self) -> &[Outgoing] {
        &self.queued
    }

    /// Takes the oldest queued message, to send it now that the turn is over.
    pub fn take_queued(&mut self) -> Option<Outgoing> {
        if self.queued.is_empty() {
            return None;
        }
        self.queued_ids.remove(0);
        Some(self.queued.remove(0))
    }

    /// Queues a message, under an id of its own.
    fn queue(&mut self, message: Outgoing) {
        self.queued.push(message);
        self.queued_ids.push(self.next_queued);
        self.next_queued += 1;
    }

    /// Takes away the queued message `id`.
    fn unqueue(&mut self, id: u64) {
        if let Some(i) = self.queued_ids.iter().position(|&q| q == id) {
            self.queued_ids.remove(i);
            self.queued.remove(i);
        }
    }

    /// The composer's text, marks and attachments.
    pub fn composer(&self) -> &ComposerModel {
        &self.composer
    }

    /// The composer, to attach a file to it.
    pub fn composer_mut(&mut self) -> &mut ComposerModel {
        &mut self.composer
    }

    /// The id of the model chosen.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Chooses the model `id`.
    pub fn set_model(&mut self, id: impl Into<String>) {
        self.model = id.into();
    }

    /// The id of the effort chosen.
    pub fn effort(&self) -> &str {
        &self.effort
    }

    /// Chooses the effort `id`.
    pub fn set_effort(&mut self, id: impl Into<String>) {
        self.effort = id.into();
    }

    /// Whether the context panel is open.
    pub fn context_open(&self) -> bool {
        self.context_open
    }

    /// Opens or closes the context panel, leaving the focus where it is. From a handler,
    /// [`AgentSession::open_context`] opens it and also takes the focus into it.
    pub fn set_context_open(&mut self, open: bool) {
        self.context_open = open;
    }

    /// Opens the context panel of the chat keyed `chat` and moves the focus to its close button:
    /// where the panel lies over the transcript, what had the focus is covered.
    pub fn open_context(&mut self, a: &mut Act, chat: &str) {
        self.context_open = true;
        a.focus(format!("{chat}:context:panel:close"));
    }

    /// Whether the transcript shows its end (it then follows what streams in).
    pub fn at_end(&self) -> bool {
        self.at_end
    }

    /// Forgets the transcript, the turn, the approval and the queue (another session is shown):
    /// its rows are new rows. The composer and the choices stay.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.index.clear();
        self.status = None;
        self.approval = None;
        self.queued.clear();
        self.queued_ids.clear();
        self.notice = None;
        self.copied = None;
        self.generation += 1;
        self.at_end = true;
    }

    /// The diff of the edit at entry `i`, for its folds.
    fn diff_at(&mut self, i: usize) -> &mut DiffModel {
        let call = match self.entries.get_mut(i).map(|e| &mut e.body) {
            Some(AgentBody::Tool(call)) => call,
            _ => return &mut self.spare,
        };
        match &mut call.detail {
            ToolDetail::Edit { diff, .. } => diff,
            _ => &mut self.spare,
        }
    }

    /// The whole output of the command at entry `i`, for its copy button.
    fn output_at(&self, i: usize) -> String {
        match self.entries.get(i).map(|e| &e.body) {
            Some(AgentBody::Tool(call)) => match &call.detail {
                ToolDetail::Shell { output, .. } => output.clone(),
                _ => String::new(),
            },
            _ => String::new(),
        }
    }

    /// Mutable access to the generative UI session at entry `i`, if any.
    fn genui_at(&mut self, i: usize) -> Option<&mut GenUiSession> {
        match self.entries.get_mut(i).map(|e| &mut e.body) {
            Some(AgentBody::GenUi { session, .. }) => Some(session),
            _ => None,
        }
    }
}

/// Finds the session in the state.
type Read<S> = fn(&S) -> &AgentSession<S>;
/// Finds the session in the state, to change it.
type Write<S> = fn(&mut S) -> &mut AgentSession<S>;
/// Hears an answer to an approval.
type OnApproval<S> = Rc<dyn Fn(&mut S, &mut Act, Approval, ApprovalChoice)>;

/// What runs with an id and an on or off: a tool's or a server's switch, a server's button.
type Toggle<S> = Rc<dyn Fn(&mut S, &mut Act, String, bool)>;

/// What runs with two ids: an entry id and a chip/item id.
type PairId<S> = Rc<dyn Fn(&mut S, &mut Act, String, String)>;
/// Hears an interactive event from an inline [`AgentBody::GenUi`] entry `(entry_id, event)`.
type OnGenUiEvent<S> = Rc<dyn Fn(&mut S, &mut Act, String, GenUiActionEvent)>;

/// What the rows of the transcript share.
struct Rows<S> {
    key: String,
    words: Rc<AgentChatWords>,
    read: Read<S>,
    write: Write<S>,
    on_retry: Option<Handler<S, String>>,
    on_suggestion: Option<PairId<S>>,
    on_wizard_submit: Option<Handler<S, String>>,
    on_genui_event: Option<OnGenUiEvent<S>>,
}

/// The chat of a coding agent: the transcript of an [`AgentSession`] with its turn's status,
/// approval and composer, and the list of sessions. See the module's description.
///
/// Keys, from the chat's `key`:
/// - `<key>:log:<n>` is the transcript (`n` counts the sessions [`AgentSession::clear`] has
///   started) and `<key>:row:<i>` its row `i`; `<key>:scroll` is its scroll view and
///   `<key>:latest` the button back to its end.
/// - An entry `id` is keyed `<key>:e:<id>`: a tool call's header (pressed to open it) is that
///   key and what opens `<key>:e:<id>:body`; a thinking is that key, its header
///   `<key>:e:<id>:toggle` and what opens `<key>:e:<id>:body`; an error's retry is
///   `<key>:e:<id>:retry`.
/// - `<key>:status` is the status line, `<key>:approval` the prompt (`:once`, `:always`,
///   `:deny`), `<key>:queued:<n>` the message queued `n`th (from 0), `<key>:composer` the
///   composer (`:field` its text), `<key>:model` and `<key>:effort` the pickers.
/// - `<key>:context` is the composer's button that opens the context panel `<key>:context:panel`
///   (`:close` its close button); in it a tool `id` is `<key>:tool:<id>`, a server's switch
///   `<key>:server:<id>` and its connect button `<key>:server:<id>:connect`.
/// - `<key>:new-session` and `<key>:session:<id>` are the session list's.
/// - `<key>:announce:<n>` is the status region that tells tools, once, of an answer that is
///   whole and of an error; `n` counts the tellings, so each is a new region.
pub struct AgentChat<S> {
    key: String,
    words: Rc<AgentChatWords>,
    read: Read<S>,
    write: Write<S>,
    models: Vec<AgentOption>,
    efforts: Vec<AgentOption>,
    commands: Rc<[Suggestion]>,
    files: Rc<[Suggestion]>,
    usage: Option<(String, u32, u32)>,
    sessions: Rc<[SessionSummary]>,
    session: Option<String>,
    on_send: Option<Handler<S, Outgoing>>,
    on_stop: Option<Action<S>>,
    on_approval: Option<OnApproval<S>>,
    on_retry: Option<Handler<S, String>>,
    on_suggestion: Option<PairId<S>>,
    on_wizard_submit: Option<Handler<S, String>>,
    on_attach: Option<Action<S>>,
    on_model: Option<Handler<S, String>>,
    on_effort: Option<Handler<S, String>>,
    on_session: Option<Handler<S, String>>,
    on_new_session: Option<Action<S>>,
    context: Option<Rc<AgentContext>>,
    on_tool: Option<Toggle<S>>,
    on_server: Option<Toggle<S>>,
    on_connect: Option<Toggle<S>>,
    on_genui_event: Option<OnGenUiEvent<S>>,
    width_hint: Option<f32>,
}

impl<S: 'static> AgentChat<S> {
    /// A chat keyed `key` that says `words`, of the session `read` finds in the state (and
    /// `write` changes).
    pub fn new(
        key: impl Into<Key>,
        words: AgentChatWords,
        read: fn(&S) -> &AgentSession<S>,
        write: fn(&mut S) -> &mut AgentSession<S>,
    ) -> AgentChat<S> {
        AgentChat {
            key: key.into().as_str().to_string(),
            words: Rc::new(words),
            read,
            write,
            models: Vec::new(),
            efforts: Vec::new(),
            commands: Rc::from([]),
            files: Rc::from([]),
            usage: None,
            sessions: Rc::from([]),
            session: None,
            on_send: None,
            on_stop: None,
            on_approval: None,
            on_retry: None,
            on_suggestion: None,
            on_wizard_submit: None,
            on_attach: None,
            on_model: None,
            on_effort: None,
            on_session: None,
            on_new_session: None,
            context: None,
            on_tool: None,
            on_server: None,
            on_connect: None,
            on_genui_event: None,
            width_hint: None,
        }
    }

    /// Called when an inline [`AgentBody::GenUi`] entry dispatches a [`GenUiActionEvent`].
    pub fn on_genui_event(
        mut self,
        f: impl Fn(&mut S, &mut Act, String, GenUiActionEvent) + 'static,
    ) -> Self {
        self.on_genui_event = Some(Rc::new(f));
        self
    }

    /// The models the composer's first picker offers; the session's [`AgentSession::model`]
    /// is the one chosen.
    pub fn models(mut self, options: impl IntoIterator<Item = AgentOption>) -> Self {
        self.models = options.into_iter().collect();
        self
    }

    /// The efforts the second picker offers; the session's [`AgentSession::effort`] is the one
    /// chosen.
    pub fn efforts(mut self, options: impl IntoIterator<Item = AgentOption>) -> Self {
        self.efforts = options.into_iter().collect();
        self
    }

    /// What `/` at the start of a line offers: commands, put in as words. An app that keeps
    /// them in an `Rc` passes them without a copy.
    pub fn commands(mut self, commands: impl Into<Rc<[Suggestion]>>) -> Self {
        self.commands = commands.into();
        self
    }

    /// What `@` offers: files, put in as marks. An app that keeps them in an `Rc` passes them
    /// without a copy.
    pub fn files(mut self, files: impl Into<Rc<[Suggestion]>>) -> Self {
        self.files = files.into();
        self
    }

    /// How much of the context window is used: `used` tokens of `capacity`, named `label` for
    /// tools.
    pub fn usage(mut self, label: impl Into<String>, used: u32, capacity: u32) -> Self {
        self.usage = Some((label.into(), used, capacity));
        self
    }

    /// The past sessions, and the id of the one shown. With none there is no list. The list
    /// builds only the sessions in view.
    pub fn sessions(
        mut self,
        sessions: impl Into<Rc<[SessionSummary]>>,
        current: impl Into<String>,
    ) -> Self {
        self.sessions = sessions.into();
        self.session = Some(current.into());
        self
    }

    /// Runs with a message the person sent (not one queued while a turn runs).
    pub fn on_send(mut self, f: impl Fn(&mut S, &mut Act, Outgoing) + 'static) -> Self {
        self.on_send = Some(Rc::new(f));
        self
    }

    /// Runs when the person stops the turn (Stop, or Escape in the chat).
    pub fn on_stop(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_stop = Some(Rc::new(f));
        self
    }

    /// Runs with the answer to the approval that waited (it is gone from the session then).
    pub fn on_approval(
        mut self,
        f: impl Fn(&mut S, &mut Act, Approval, ApprovalChoice) + 'static,
    ) -> Self {
        self.on_approval = Some(Rc::new(f));
        self
    }

    /// Runs with the id of an error whose retry was pressed.
    pub fn on_retry(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_retry = Some(Rc::new(f));
        self
    }

    /// Runs with `(entry_id, chip_id)` when a chip in an [`AgentBody::Suggestions`] row is activated.
    pub fn on_suggestion(mut self, f: impl Fn(&mut S, &mut Act, String, String) + 'static) -> Self {
        self.on_suggestion = Some(Rc::new(f));
        self
    }

    /// Runs with `entry_id` when the Submit button in an [`AgentBody::Questions`] row is pressed.
    pub fn on_wizard_submit(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_wizard_submit = Some(Rc::new(f));
        self
    }

    /// Shows an attach button in the composer that runs `f`.
    pub fn on_attach(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_attach = Some(Rc::new(f));
        self
    }

    /// Runs with the id of a model chosen (the session has it already).
    pub fn on_model(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_model = Some(Rc::new(f));
        self
    }

    /// Runs with the id of an effort chosen (the session has it already).
    pub fn on_effort(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_effort = Some(Rc::new(f));
        self
    }

    /// Runs with the id of a session chosen in the list.
    pub fn on_session(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_session = Some(Rc::new(f));
        self
    }

    /// Runs when the new-session button is pressed.
    pub fn on_new_session(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_new_session = Some(Rc::new(f));
        self
    }

    /// What the context panel lists. With it, the composer has a button that opens the panel
    /// at the chat's end.
    pub fn context(mut self, context: impl Into<Rc<AgentContext>>) -> Self {
        self.context = Some(context.into());
        self
    }

    /// Runs with the id of a tool the person turned on (`true`) or off in the context panel.
    /// Without it the tools' switches are shown but cannot be changed.
    pub fn on_tool(mut self, f: impl Fn(&mut S, &mut Act, String, bool) + 'static) -> Self {
        self.on_tool = Some(Rc::new(f));
        self
    }

    /// Runs with the id of a server the person turned on (`true`) or off in the context panel.
    pub fn on_server(mut self, f: impl Fn(&mut S, &mut Act, String, bool) + 'static) -> Self {
        self.on_server = Some(Rc::new(f));
        self
    }

    /// Runs with the id of a server whose button was pressed: `true` to connect it (it was off
    /// or failed), `false` to disconnect it. Without it the servers have no button.
    pub fn on_connect(mut self, f: impl Fn(&mut S, &mut Act, String, bool) + 'static) -> Self {
        self.on_connect = Some(Rc::new(f));
        self
    }

    /// The width the chat is laid out in, logical px. Without it the chat takes the window's
    /// width, so a chat in a pane narrower than the window must pass the pane's, or the context
    /// panel can squeeze its transcript. Where the session list, the transcript and the panel
    /// do not all fit, the session list folds away while the panel is open; where even that
    /// does not fit, the panel lies over the transcript. A narrow composer leaves out the
    /// context meter.
    pub fn width_hint(mut self, px: f32) -> Self {
        self.width_hint = Some(px);
        self
    }

    /// Builds the chat from the session in `s`.
    pub fn build(self, s: &S, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let session = (self.read)(s);
        let key = self.key.clone();
        let running = session.status.is_some();

        // What fits beside what: the session list and the context panel take their widths,
        // and the transcript keeps at least `MAIN_MIN`. Where the panel does not fit beside
        // the list and the transcript, the list folds away while the panel is open; where it
        // does not fit beside the transcript alone, it lies over the transcript, which then
        // takes no press and no focus until the panel closes.
        let width = Layout::of_hint(cx, self.width_hint).width();
        let sessions_w = if self.sessions.is_empty() {
            0.0
        } else {
            SESSIONS_W + 1.0
        };
        let fits = |beside: f32| width - beside - (CONTEXT_W + 1.0) >= MAIN_MIN;
        let over = self.context.is_some() && !fits(0.0);
        let open = session.context_open && self.context.is_some();
        let fold = open && !over && !fits(sessions_w);
        let list_w = if fold { 0.0 } else { sessions_w };
        let main_w = width - list_w - if open && !over { CONTEXT_W + 1.0 } else { 0.0 };
        let covered = open && over;

        let mut main = col()
            .key(format!("{key}:main"))
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .child(self.transcript(session, cx))
            .child(self.dock(session, main_w >= TOOLBAR_FULL, over, cx));
        if covered {
            main = main.disabled(true).a11y_hidden(true);
        }

        let mut root = row()
            .key(key.clone())
            .w_full()
            .h_full()
            .min_h(0.0)
            .fill(c.page);
        if !self.sessions.is_empty() {
            // The list folds its width away while the panel needs the room, and comes back as
            // the panel closes.
            let list = (!fold).then(|| {
                row()
                    .h_full()
                    .child(self.session_list(cx))
                    .child(Divider::vertical().build(cx))
            });
            root = root.child(expand_along(
                row()
                    .key(format!("{key}:sessions:wrap"))
                    .h_full()
                    .shrink(0.0),
                list,
                t,
            ));
        }
        root = root.child(main);
        match &self.context {
            Some(context) if over => {
                // Over the transcript, from the top to the bottom of the chat, with a line at
                // its start; it fades in place, and Tab goes round what is in it.
                if open {
                    root = root.child(
                        row()
                            .key(format!("{key}:context:over"))
                            .absolute()
                            .top(0.0)
                            .bottom(0.0)
                            .end(0.0)
                            .fill(c.page)
                            .focus_scope(true)
                            .child(Divider::vertical().build(cx))
                            .child(self.context_panel(context, cx))
                            .enter(weft::motion::Transition::fade(quick(t)))
                            .exit(weft::motion::Transition::fade(quick(t))),
                    );
                }
            }
            Some(context) => {
                // The panel eases its width in at the end, pushing the transcript over; what
                // is in it is laid out at its own width, so nothing in it reflows on the way.
                let panel = open.then(|| {
                    row()
                        .h_full()
                        .child(Divider::vertical().build(cx))
                        .child(self.context_panel(context, cx))
                });
                root = root.child(expand_along(
                    row()
                        .key(format!("{key}:context:wrap"))
                        .h_full()
                        .shrink(0.0),
                    panel,
                    t,
                ));
            }
            None => {}
        }
        // Escape stops the turn from anywhere in the chat; what is deeper (a menu, the
        // approval) hears it first.
        match self.on_stop.clone().filter(|_| running) {
            Some(stop) => root.on_key_with(move |s, a, ev| {
                if ev.key == "Escape" {
                    stop(s, a);
                    return true;
                }
                false
            }),
            None => root,
        }
    }

    /// The context panel: the context window's breakdown, the files in it, the tools with their
    /// switches, the servers with their state, button and switch, and the memory notes.
    fn context_panel(&self, ctx: &AgentContext, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = &self.key;
        let words = &self.words.context;
        let write = self.write;
        let pk = format!("{key}:context:panel");
        let heading = |words: &str| {
            text(words.to_string())
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_muted)
                .role(Role::Heading)
        };
        let empty = || {
            text(words.empty.clone())
                .font_size(t.text.sm.size)
                .color(c.text_muted)
        };
        let section = |part: &str, title: &str| {
            col()
                .key(format!("{pk}:{part}"))
                .role(Role::Group)
                .label(title.to_string())
                .w_full()
                .gap(t.spacing.s2)
                .child(heading(title))
        };
        // One row shape for every item: what it is, grown, then its controls at the end.
        let item = |name: String, muted: bool| {
            text(name)
                .font_size(t.text.sm.size)
                .color(if muted { c.text_muted } else { c.text_body })
                .max_lines(1)
                .min_w(0.0)
        };

        // The window: what is used of it, then what that is made of.
        let (used, capacity) = self
            .usage
            .as_ref()
            .map_or((0, 0), |(_, used, capacity)| (*used, *capacity));
        let slices: Vec<CategorySlice> = if ctx.parts.is_empty() {
            let label = self.usage.as_ref().map_or("", |(l, _, _)| l.as_str());
            vec![CategorySlice::new(label, f64::from(used)).detail(fmt_tokens(used))]
        } else {
            ctx.parts
                .iter()
                .map(|part| {
                    let slice = CategorySlice::new(part.label.clone(), f64::from(part.tokens))
                        .detail(fmt_tokens(part.tokens));
                    if part.tone == Tone::Neutral {
                        slice.color(c.text_muted.with_alpha(0.55))
                    } else {
                        slice.tone(part.tone)
                    }
                })
                .collect()
        };
        let window = section("window", &words.window)
            .child(
                text(format!("{} / {}", fmt_tokens(used), fmt_tokens(capacity)))
                    .key(format!("{pk}:used"))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_body)
                    .wrap(false),
            )
            .child(
                CategoryBar::new(format!("{pk}:bar"), words.window.clone(), slices)
                    .height(6.0)
                    .total(f64::from(capacity.max(1)))
                    .build(cx),
            );

        let mut files = section("files", &words.files);
        if ctx.files.is_empty() {
            files = files.child(empty());
        }
        for file in &ctx.files {
            files = files.child(
                row()
                    .key(format!("{pk}:file:{}", file.id))
                    .w_full()
                    .min_h(24.0)
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(
                        icon(Builtin::File)
                            .size(14.0)
                            .color(c.text_muted)
                            .el()
                            .shrink(0.0),
                    )
                    .child(item(file.name.clone(), false).grow(1.0))
                    .child(
                        text(fmt_tokens(file.tokens))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .wrap(false),
                    ),
            );
        }

        let mut tools = section("tools", &words.tools);
        if ctx.tools.is_empty() {
            tools = tools.child(empty());
        }
        for tool in &ctx.tools {
            let mut about = col()
                .grow(1.0)
                .min_w(0.0)
                .child(item(tool.name.clone(), !tool.enabled));
            if let Some(detail) = &tool.detail {
                about = about.child(
                    text(detail.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .max_lines(1)
                        .min_w(0.0),
                );
            }
            let mut switch = Switch::new(format!("{key}:tool:{}", tool.id), tool.name.clone())
                .size(SwitchSize::Small)
                .hide_label()
                .on(tool.enabled)
                .disabled(self.on_tool.is_none());
            if let Some(f) = self.on_tool.clone() {
                let id = tool.id.clone();
                switch = switch.on_change(move |s, a, on| f(s, a, id.clone(), on));
            }
            tools = tools.child(
                row()
                    .w_full()
                    .min_h(32.0)
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(about)
                    .child(switch.build(cx)),
            );
        }

        let mut servers = section("servers", &words.servers);
        if ctx.servers.is_empty() {
            servers = servers.child(empty());
        }
        for server in &ctx.servers {
            let (tone, state) = match server.state {
                ServerState::Connected => (Tone::Success, &words.connected),
                ServerState::Connecting => (Tone::Warning, &words.connecting),
                ServerState::Disconnected => (Tone::Neutral, &words.disconnected),
                ServerState::Failed => (Tone::Danger, &words.failed),
            };
            let sk = format!("{key}:server:{}", server.id);
            // The state is said in words, in its tone; the dot beside them is for the eye
            // that scans the list.
            let status = row()
                .key(format!("{sk}:state"))
                .gap(t.spacing.s1)
                .align(Align::Center)
                .child(
                    el().size(6.0, 6.0)
                        .radius(3.0)
                        .fill(tone_color(t, tone))
                        .animate(quick(t)),
                )
                .child(
                    text(state.clone())
                        .font_size(t.text.xs.size)
                        .color(tone_ink(t, tone))
                        .wrap(false),
                )
                .child(
                    text((words.tool_count)(server.tools))
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false)
                        .pad_start(t.spacing.s1),
                );
            let about = col()
                .grow(1.0)
                .min_w(0.0)
                .child(item(server.name.clone(), !server.enabled))
                .child(status);
            let mut line = row()
                .key(format!("{sk}:row"))
                .role(Role::Group)
                .label(server.name.clone())
                .value_text(state.clone())
                .w_full()
                .min_h(40.0)
                .gap(t.spacing.s2)
                .align(Align::Center)
                .child(about);
            if let Some(f) = self.on_connect.clone() {
                let connect = matches!(
                    server.state,
                    ServerState::Disconnected | ServerState::Failed
                );
                let id = server.id.clone();
                line = line.child(
                    Button::new(
                        format!("{sk}:connect"),
                        if connect {
                            words.connect.clone()
                        } else {
                            words.disconnect.clone()
                        },
                    )
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .disabled(!server.enabled)
                    .on_press(move |s, a| f(s, a, id.clone(), connect))
                    .build(cx),
                );
            }
            let mut switch = Switch::new(sk, server.name.clone())
                .size(SwitchSize::Small)
                .hide_label()
                .on(server.enabled)
                .disabled(self.on_server.is_none());
            if let Some(f) = self.on_server.clone() {
                let id = server.id.clone();
                switch = switch.on_change(move |s, a, on| f(s, a, id.clone(), on));
            }
            servers = servers.child(line.child(switch.build(cx)));
        }

        let mut memory = section("memory", &words.memory);
        if ctx.notes.is_empty() {
            memory = memory.child(empty());
        }
        for (i, note) in ctx.notes.iter().enumerate() {
            memory = memory.child(
                text(note.clone())
                    .key(format!("{pk}:note:{i}"))
                    .font_size(t.text.sm.size)
                    .color(c.text_body)
                    .w_full()
                    .pad_start(t.spacing.s2),
            );
        }

        let button = ButtonSize::XSmall;
        let glyph_inset = (button.height() - button.glyph()) / 2.0;
        let toggle = format!("{key}:context");
        let head = row()
            .w_full()
            .h(32.0)
            .align(Align::Center)
            .pad_start(t.spacing.s3)
            .pad_end((t.spacing.s3 - glyph_inset).max(0.0))
            .gap(t.spacing.s2)
            .child(
                text(words.title.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .role(Role::Heading)
                    .grow(1.0),
            )
            .child(
                IconButton::new(format!("{pk}:close"), words.close.clone(), Builtin::Close)
                    .size(button)
                    .tone(Tone::Neutral)
                    .on_press({
                        let toggle = toggle.clone();
                        move |s, a| {
                            write(s).context_open = false;
                            a.focus(toggle.as_str());
                        }
                    })
                    .build(cx),
            );
        col()
            .key(pk)
            .role(Role::Complementary)
            .label(words.title.clone())
            .w(CONTEXT_W)
            .h_full()
            .pad_edges(weft::Edges {
                top: t.spacing.s2,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .on_key_with(move |s, a, ev| {
                if ev.key != "Escape" {
                    return false;
                }
                write(s).context_open = false;
                a.focus(toggle.as_str());
                true
            })
            .child(head)
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll_y()
                    .pad_edges(weft::Edges {
                        top: t.spacing.s2,
                        right: t.spacing.s3,
                        bottom: t.spacing.s4,
                        left: t.spacing.s3,
                    })
                    .gap(t.spacing.s5)
                    .child(window)
                    .child(files)
                    .child(tools)
                    .child(servers)
                    .child(memory),
            )
    }

    /// The transcript: a list of keyed rows in a view that follows its end, and the button
    /// back to the end once the person has scrolled up.
    fn transcript(&self, session: &AgentSession<S>, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = &self.key;
        let read = self.read;
        let write = self.write;
        let rows = Rc::new(Rows {
            key: key.clone(),
            words: Rc::clone(&self.words),
            read,
            write,
            on_retry: self.on_retry.clone(),
            on_suggestion: self.on_suggestion.clone(),
            on_wizard_submit: self.on_wizard_submit.clone(),
            on_genui_event: self.on_genui_event.clone(),
        });
        let count = session.entries.len();
        let row_key = key.clone();
        // Keyed by the session: the rows of the next one are new rows, with no height, scroll
        // or motion left from these.
        let log = list(
            format!("{key}:log:{}", session.generation),
            count,
            move |i| format!("{row_key}:row:{i}"),
            move |s: &S, cx: &Cx, i| entry_row(&rows, read(s), cx, i),
        )
        .role(Role::Feed)
        .label(self.words.transcript.clone())
        .busy(session.status.is_some())
        .a11y_items(count, Some)
        .estimate(|_| 44.0)
        .w_full()
        .max_w(READABLE);
        let scroll_key = format!("{key}:scroll");
        let scroll = col()
            .key(scroll_key.clone())
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .stick_to_end()
            .align(Align::Center)
            .pad_xy(t.spacing.s3, t.spacing.s3)
            .on_scroll_with(move |s, a, st| {
                let ses = write(s);
                if ses.at_end == st.at_end {
                    a.view_unchanged();
                } else {
                    ses.at_end = st.at_end;
                }
            })
            .child(log);
        let mut area = col()
            .key(format!("{key}:transcript"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(scroll);
        if !session.at_end && count > 0 {
            area = area.child(
                row()
                    .key(format!("{key}:latest:bar"))
                    .absolute()
                    .start(0.0)
                    .end(0.0)
                    .bottom(t.spacing.s3)
                    .justify(Justify::Center)
                    .child(
                        IconButton::new(
                            format!("{key}:latest"),
                            self.words.latest.clone(),
                            Builtin::ArrowDown,
                        )
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Compact)
                        .on_press(move |_, a| a.scroll_to_end(scroll_key.as_str()))
                        .build(cx)
                        .radius(t.radii.pill)
                        .enter(
                            weft::motion::Transition::fade(pop_spring())
                                .scale(0.8)
                                .offset(0.0, 6.0),
                        )
                        .exit(weft::motion::Transition::fade(quick(t)).scale(0.8)),
                    ),
            );
        }
        area
    }

    /// Under the transcript: the status line of the turn, then the approval that waits or the
    /// queued messages and the composer, whose toolbar has the context meter when `roomy`;
    /// `over` says the context panel opens over the transcript.
    fn dock(&self, session: &AgentSession<S>, roomy: bool, over: bool, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = &self.key;
        let mut dock = col()
            .key(format!("{key}:dock"))
            .w_full()
            .max_w(READABLE + 2.0 * t.spacing.s3)
            .align_self(Align::Center)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: t.spacing.s3,
                bottom: t.spacing.s3,
                left: t.spacing.s3,
            })
            .gap(t.spacing.s2);
        if let Some(status) = &session.status {
            dock = dock.child(self.status_line(status, cx));
        }
        // The prompt goes over the composer, which stays where it is with the focus it has:
        // what the person was typing goes on into it, and never answers the prompt.
        if let Some(approval) = &session.approval {
            dock = dock.child(self.approval(approval, session.armed, cx));
        }
        if !session.queued.is_empty() {
            dock = dock.child(self.queue(session, cx));
        }
        // What tools are told once: the region says it when it comes, and what is in the
        // transcript, built again as it scrolls, says nothing of its own. Each telling is a new
        // region, keyed by its count, so the same error twice is said twice.
        let notice = match &session.notice {
            Some(Notice::Replied) => self.words.replied.as_str(),
            Some(Notice::Error(message)) => message.as_str(),
            None => "",
        };
        dock.child(
            VisuallyHidden::new(format!("{key}:announce:{}", session.told), el())
                .build(cx)
                .role(Role::Status)
                .label(notice),
        )
        .child(self.composer(session, roomy, over, cx))
    }

    /// The status of the turn: the kit's working indicator as a quiet line, its verb
    /// shimmering, the time after it, and the key that stops (the composer has the Stop).
    fn status_line(&self, status: &TurnStatus, cx: &Cx) -> El<S> {
        let t = cx.theme();
        WorkingIndicator::new(format!("{}:status", self.key), status.verb.clone())
            .quiet(true)
            .elapsed(status.elapsed.clone())
            .hint(self.words.stop_key.clone(), self.words.stop.clone())
            .build(cx)
            .enter(reveal_slip(4.0))
            .exit(collapse_exit(t))
    }

    /// The prompt of a call that waits: the question, what the call would do, and the three
    /// answers with their keys, which answer once it is `armed`: a moment after it shows.
    fn approval(&self, approval: &Approval, armed: bool, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = &self.key;
        let pk = format!("{key}:approval");
        let write = self.write;
        let on = self.on_approval.clone();
        let field = format!("{key}:composer:field");
        let decide: Handler<S, ApprovalChoice> = Rc::new(move |s, a, choice| {
            let Some(asked) = write(s).approval.take() else {
                return;
            };
            if let Some(f) = &on {
                f(s, a, asked, choice);
            }
            a.focus(field.as_str());
        });
        let pad = Inset::at(t.radii.medium, t.spacing.s3);
        let answer = |part: &str, words: &str, keycap: &str, variant, choice| {
            let decide = Rc::clone(&decide);
            Button::new(format!("{pk}:{part}"), words.to_string())
                .variant(variant)
                .size(ButtonSize::Small)
                .lead(
                    Kbd::new([keycap.to_string()])
                        .variant(KbdVariant::Subtle)
                        .build(cx),
                )
                .on_press(move |s, a| decide(s, a, choice))
                .build(cx)
        };
        let keys = Rc::clone(&decide);
        let prompt = card_frame(t, CardStyle::Panel, col())
            .key(pk.clone())
            .role(Role::Alert)
            .label(approval.title.clone())
            .w_full()
            .focusable()
            .focus_ring(c.focus_ring)
            .border(
                1.0,
                c.warning
                    .with_alpha(if t.scheme.is_dark() { 0.5 } else { 0.45 }),
            )
            .pad(pad.pad(1.0))
            .gap(t.spacing.s2)
            .enter(notice_enter(t, 6.0))
            .exit(notice_exit(t, 6.0))
            .on_key_with(move |s, a, ev| {
                // Only a bare digit answers: a chord is the app's or the system's.
                let m = ev.mods;
                if m.cmd || m.ctrl || m.alt || m.shift {
                    return false;
                }
                let choice = match ev.key.as_str() {
                    "1" => ApprovalChoice::Once,
                    "2" => ApprovalChoice::Always,
                    "3" | "Escape" => ApprovalChoice::Deny,
                    _ => return false,
                };
                // A key that comes as the prompt shows was meant for something else: it is
                // dropped, and does not stop the turn either.
                if armed {
                    keys(s, a, choice);
                }
                true
            });
        let prompt = if armed {
            prompt
        } else {
            let write = self.write;
            prompt.on_interval(ARM_DELAY, move |s| write(s).armed = true)
        };
        prompt
            .child(
                row()
                    .w_full()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(icon(Builtin::Shield).size(14.0).color(c.warning).el())
                    .child(
                        text(approval.title.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .grow(1.0),
                    ),
            )
            .child(
                text(approval.detail.clone())
                    .key(format!("{pk}:detail"))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_body)
                    .w_full()
                    .pad_xy(t.spacing.s2, t.spacing.s2)
                    .fill(c.sunken)
                    .radius(Inset::at(pad.radius, 0.0).radius.max(t.radii.small)),
            )
            .child(
                wrap_row()
                    .gap(t.spacing.s2)
                    .child(answer(
                        "once",
                        &self.words.allow_once,
                        "1",
                        ButtonVariant::Primary,
                        ApprovalChoice::Once,
                    ))
                    .child(answer(
                        "always",
                        &self.words.always_allow,
                        "2",
                        ButtonVariant::Secondary,
                        ApprovalChoice::Always,
                    ))
                    .child(answer(
                        "deny",
                        &self.words.deny,
                        "3",
                        ButtonVariant::Ghost,
                        ApprovalChoice::Deny,
                    )),
            )
    }

    /// The messages queued while the turn runs, as chips over the composer.
    fn queue(&self, session: &AgentSession<S>, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = &self.key;
        let write = self.write;
        let mut chips = wrap_row()
            .key(format!("{key}:queued"))
            .w_full()
            .gap(t.spacing.s2)
            .align(Align::Center)
            .pad_xy(t.spacing.s3, 0.0)
            .child(
                text(self.words.queued.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted),
            );
        for (msg, &id) in session.queued.iter().zip(&session.queued_ids) {
            chips = chips.child(
                Tag::new(msg.text.clone())
                    .key(format!("{key}:queued:{id}"))
                    .size(TagSize::Medium)
                    .icon(Builtin::Clock)
                    .on_remove(move |s, _| write(s).unqueue(id))
                    .build(cx)
                    .enter(weft::motion::Transition::fade(pop_spring()).scale(0.85))
                    .exit(weft::motion::Transition::fade(quick(t)).scale(0.85)),
            );
        }
        chips
    }

    /// The composer: the text with `/` and `@` menus, and under it the attach button, the
    /// pickers and the context meter, with send (or Stop while the turn runs) at the end.
    fn composer(&self, session: &AgentSession<S>, roomy: bool, over: bool, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = &self.key;
        let write = self.write;
        let mut controls = row().gap(t.spacing.s1).align(Align::Center);
        if let Some(attach) = self.on_attach.clone() {
            controls = controls.child(
                IconButton::new(
                    format!("{key}:attach"),
                    self.words.attach.clone(),
                    Builtin::Paperclip,
                )
                .size(ButtonSize::Compact)
                .on_press(move |s, a| attach(s, a))
                .build(cx),
            );
        }
        let picker = |part: &'static str,
                      options: &[AgentOption],
                      chosen: &str,
                      menu: &DropdownModel,
                      get: fn(&mut AgentSession<S>) -> &mut DropdownModel,
                      set: fn(&mut AgentSession<S>, String),
                      heard: Option<Handler<S, String>>| {
            let chosen_option = options.iter().find(|o| o.id == chosen).or(options.first());
            let current = chosen_option.map(|o| o.label.clone()).unwrap_or_default();
            let items = options
                .iter()
                .map(|o| {
                    let (id, heard) = (o.id.clone(), heard.clone());
                    let mut item = MenuOption::new(o.label.clone())
                        .checked(o.id == chosen)
                        .on_press(move |s: &mut S, a| {
                            set(write(s), id.clone());
                            if let Some(f) = &heard {
                                f(s, a, id.clone());
                            }
                        });
                    if let Some(d) = &o.detail {
                        item = item.hint(d.clone());
                    }
                    if let Some(mark) = &o.mark {
                        item = item.icon(mark.clone());
                    }
                    item
                })
                .collect();
            let mut trigger = Dropdown::new(format!("{key}:{part}"), current)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Compact);
            if let Some(mark) = chosen_option.and_then(|o| o.mark.clone()) {
                trigger = trigger.leading_icon(mark);
            }
            trigger
                .items(items)
                .placement(Side::Top, Cross::Start)
                .bind(menu, move |s: &mut S| get(write(s)))
                .build(cx)
        };
        if !self.models.is_empty() {
            controls = controls.child(picker(
                "model",
                &self.models,
                &session.model,
                &session.model_menu,
                |ses| &mut ses.model_menu,
                |ses, id| ses.model = id,
                self.on_model.clone(),
            ));
        }
        if !self.efforts.is_empty() {
            controls = controls.child(picker(
                "effort",
                &self.efforts,
                &session.effort,
                &session.effort_menu,
                |ses| &mut ses.effort_menu,
                |ses, id| ses.effort = id,
                self.on_effort.clone(),
            ));
        }
        controls = controls.child(el().grow(1.0));
        if let Some((label, used, capacity)) = self.usage.as_ref().filter(|_| roomy) {
            controls = controls.child(
                ContextMeter::new(
                    format!("{key}:usage"),
                    label.clone(),
                    *capacity,
                    [ContextSegment::new(label.clone(), *used, Tone::Neutral)],
                )
                .compact(true)
                .build(cx),
            );
        }
        if self.context.is_some() {
            let open = session.context_open;
            controls = controls.child(
                IconButton::new(
                    format!("{key}:context"),
                    self.words.context.title.clone(),
                    Builtin::Sidebar,
                )
                .size(ButtonSize::Compact)
                .selected(open)
                .on_press({
                    // A panel over the transcript covers this button: the focus goes into the
                    // panel, and comes back here as the panel closes.
                    let key = key.clone();
                    move |s, a| {
                        let ses = write(s);
                        if ses.context_open {
                            ses.context_open = false;
                        } else if over {
                            ses.open_context(a, &key);
                        } else {
                            ses.context_open = true;
                        }
                    }
                })
                .build(cx),
            );
        }

        // The menus are built only while open, and only then copy what they offer.
        let (commands, files) = (Rc::clone(&self.commands), Rc::clone(&self.files));
        let mut composer = Composer::new(
            format!("{key}:composer"),
            self.words.composer.clone(),
            self.words.send.clone(),
        )
        .placeholder(self.words.placeholder.clone())
        .remove_label(self.words.remove.clone())
        .rows(1, 8)
        .suggestions(
            self.words.suggestions.clone(),
            self.words.no_match.clone(),
            [Trigger::new('/').at_line_start(), Trigger::new('@')],
            move |ch| {
                if ch == '/' {
                    commands.to_vec()
                } else {
                    files.to_vec()
                }
            },
        )
        // Docked at the foot of the chat: the menus open over the transcript, not over the
        // composer's own controls.
        .suggest_side(Side::Top)
        .bind(&session.composer, move |s: &mut S| &mut write(s).composer)
        .on_queue(move |s, _, msg| write(s).queue(msg))
        .toolbar(controls);
        if let Some(send) = self.on_send.clone() {
            composer = composer.on_send(move |s, a, msg| send(s, a, msg));
        }
        if session.status.is_some() {
            let stop = self.on_stop.clone();
            composer = composer.stop(self.words.stop.clone(), move |s, a| {
                if let Some(f) = &stop {
                    f(s, a);
                }
            });
        }
        composer.build(cx)
    }

    /// The sessions: a heading with the new-session button, and a list of the sessions that
    /// builds only those in view. The heading, the titles and the times line up with the
    /// items' text, and the new-session picture with the times' end.
    fn session_list(&self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = &self.key;
        let button = ButtonSize::XSmall;
        // The picture sits inside its button: the head's end padding takes that inset off, so
        // the picture's edge, not the button's, meets the items' text.
        let glyph_inset = (button.height() - button.glyph()) / 2.0;
        let mut head = row()
            .w_full()
            .h(32.0)
            .align(Align::Center)
            .pad_start(ITEM_PAD_X)
            .pad_end((ITEM_PAD_X - glyph_inset).max(0.0))
            .gap(t.spacing.s2)
            .child(
                text(self.words.sessions.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted)
                    .role(Role::Heading)
                    .grow(1.0),
            );
        if let Some(new) = self.on_new_session.clone() {
            head = head.child(
                IconButton::new(
                    format!("{key}:new-session"),
                    self.words.new_session.clone(),
                    Builtin::SquarePen,
                )
                .size(button)
                .on_press(move |s, a| new(s, a))
                .build(cx),
            );
        }
        let group = format!("{key}:sessions");
        let count = self.sessions.len();
        let (keys, sessions) = (Rc::clone(&self.sessions), Rc::clone(&self.sessions));
        let (item_key, row_key) = (key.clone(), key.clone());
        let (current, on_session, mark) =
            (self.session.clone(), self.on_session.clone(), group.clone());
        let items = list(
            format!("{key}:sessions:list"),
            count,
            move |i| format!("{row_key}:session:{}", keys[i].id),
            move |_: &S, cx: &Cx, i| {
                let ses = &sessions[i];
                let mut item = ConversationItem::new(
                    format!("{item_key}:session:{}", ses.id),
                    ses.title.clone(),
                    "",
                    ses.time.clone(),
                )
                .avatar(false)
                .group(mark.clone())
                .selected(current.as_deref() == Some(ses.id.as_str()));
                if let Some(f) = on_session.clone() {
                    let id = ses.id.clone();
                    item = item.on_press(move |s, a| f(s, a, id.clone()));
                }
                item.build(cx)
            },
        )
        .role(Role::List)
        .label(self.words.sessions.clone())
        .a11y_items(count, Some)
        .estimate(|_| 40.0)
        .gap(t.spacing.s1)
        .w_full();
        col()
            .key(group)
            .w(SESSIONS_W)
            .shrink(0.0)
            .h_full()
            .fill(c.sunken)
            .pad(t.spacing.s2)
            .gap(t.spacing.s1)
            .child(head)
            .child(col().w_full().grow(1.0).min_h(0.0).scroll_y().child(items))
    }
}

/// Row `i` of the transcript. Built only for the rows in and near the view, so what a frame
/// costs does not grow with the session.
fn entry_row<S: 'static>(rows: &Rows<S>, session: &AgentSession<S>, cx: &Cx, i: usize) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let Some(entry) = session.entries.get(i) else {
        return el();
    };
    // `:e:` keeps the app's ids apart from the chat's own keys (`:status`, `:log`, …).
    let ek = format!("{}:e:{}", rows.key, entry.id);
    let write = rows.write;
    let wrap = col().w_full();
    match &entry.body {
        AgentBody::User {
            text: words,
            attachments,
        } => {
            let mut bubble = col()
                .key(ek.clone())
                .role(Role::Article)
                .label(rows.words.user.clone())
                .w_full()
                .gap(t.spacing.s2)
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .fill(c.sunken)
                .radius(t.radii.medium)
                .child(
                    // The body size of a reply, so the two sides of the talk read as one.
                    text(words.clone())
                        .font_size(t.text.md.size)
                        .line_height(t.text.md.line)
                        .color(c.text_strong)
                        .selectable(),
                );
            if !attachments.is_empty() {
                let mut chips = wrap_row().gap(t.spacing.s1);
                for name in attachments {
                    chips = chips.child(
                        Tag::new(name.clone())
                            .icon(Builtin::File)
                            .size(TagSize::Small)
                            .build(cx),
                    );
                }
                bubble = bubble.child(chips);
            }
            wrap.pad_edges(weft::Edges {
                top: if i == 0 { 0.0 } else { t.spacing.s4 },
                right: 0.0,
                bottom: t.spacing.s2,
                left: 0.0,
            })
            .child(bubble.enter(reveal_slip(6.0)))
        }
        AgentBody::Reply {
            text: md,
            streaming,
        } => wrap.child(
            col()
                .key(ek)
                .role(Role::Article)
                .label(rows.words.reply.clone())
                .busy(*streaming)
                .w_full()
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .child(md.view(cx)),
        ),
        AgentBody::Thinking {
            summary,
            text: thought,
            running,
            open,
        } => {
            let id = entry.id.clone();
            let mut card = ReasoningCard::new(ek, summary.clone(), thought.clone())
                .bare(true)
                .open(*open)
                .on_toggle(move |s, _| write(s).toggle(&id));
            if *running {
                card = card.thinking(summary.clone());
            }
            wrap.child(card.build(cx))
        }
        AgentBody::Tool(call) => {
            let id = entry.id.clone();
            let copied_id = entry.id.clone();
            let read = rows.read;
            wrap.child(
                ToolCallCard::row(ek, call, &rows.words.tool, move |s| write(s).diff_at(i))
                    .copy_output(
                        session.copied.as_deref() == Some(id.as_str()),
                        move |s| read(s).output_at(i),
                        move |s, _| write(s).copied = Some(copied_id.clone()),
                    )
                    .on_toggle(move |s, _| write(s).toggle(&id))
                    .build(cx),
            )
        }
        AgentBody::Plan { steps } => {
            let done = steps
                .iter()
                .filter(|s| s.status == ReasoningStepStatus::Done)
                .count();
            // The icon and the title in the columns of the tool rows' icons and titles, the
            // steps under the title as under a thinking's.
            wrap.child(
                col()
                    .key(ek.clone())
                    .w_full()
                    .child(
                        row()
                            .w_full()
                            .min_h(disclosure_row_h(t))
                            .pad_start(disclosure_glyph_start(t))
                            .pad_end(t.spacing.s3)
                            .gap(t.spacing.s2)
                            .align(Align::Center)
                            .child(
                                icon(Builtin::ListChecks)
                                    .size(14.0)
                                    .color(c.text_muted)
                                    .el(),
                            )
                            .child(
                                text(rows.words.plan.clone())
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong),
                            )
                            .child(
                                text(format!("{done}/{}", steps.len()))
                                    .key(format!("{ek}:count"))
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted)
                                    .wrap(false),
                            ),
                    )
                    .child(
                        col()
                            .w_full()
                            .pad_edges(weft::Edges {
                                top: t.spacing.s1,
                                right: 0.0,
                                bottom: t.spacing.s2,
                                left: 0.0,
                            })
                            .pad_start(disclosure_gutter(t))
                            .pad_end(t.spacing.s3)
                            .child(timeline(cx, &ek, steps.clone())),
                    ),
            )
        }
        AgentBody::Error { message } => {
            // An ordinary group: the chat's status region told tools of it once, as it came,
            // and the row says nothing again when it is built again.
            let mut line = row()
                .key(ek.clone())
                .role(Role::Group)
                .w_full()
                .min_h(disclosure_row_h(t))
                .gap(t.spacing.s2)
                .align(Align::Center)
                .pad_xy(0.0, t.spacing.s1)
                .pad_start(disclosure_glyph_start(t))
                .pad_end(t.spacing.s3)
                .child(
                    icon(Builtin::CircleAlert)
                        .size(14.0)
                        .color(c.danger)
                        .el()
                        .shrink(0.0),
                )
                .child(
                    text(message.clone())
                        .font_size(t.text.sm.size)
                        .color(crate::look::tone_ink(t, Tone::Danger))
                        .grow(1.0)
                        .min_w(0.0),
                );
            if let Some(retry) = rows.on_retry.clone() {
                let id = entry.id.clone();
                line = line.child(
                    Button::new(format!("{ek}:retry"), rows.words.retry.clone())
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::XSmall)
                        .icon(Builtin::RotateCcw)
                        .on_press(move |s, a| retry(s, a, id.clone()))
                        .build(cx),
                );
            }
            wrap.child(line.enter(reveal_slip(4.0)))
        }
        AgentBody::Trace { steps, labels } => {
            let id = entry.id.clone();
            wrap.pad_xy(0.0, t.spacing.s1).child(
                TraceTimeline::new(ek, steps.clone(), labels.clone())
                    .on_toggle_step(move |s, _, step_id| write(s).toggle_trace_step(&id, &step_id))
                    .build(cx),
            )
        }
        AgentBody::Stacktrace {
            error_type,
            message,
            frames,
            selected,
            labels,
        } => {
            let id = entry.id.clone();
            wrap.pad_xy(0.0, t.spacing.s1).child(
                StacktraceView::new(
                    ek,
                    error_type.clone(),
                    message.clone(),
                    frames.clone(),
                    labels.clone(),
                )
                .selected(*selected)
                .on_select_frame(move |s, _, idx| write(s).select_stack_frame(&id, idx))
                .build(cx),
            )
        }
        AgentBody::Questions {
            questions,
            step,
            labels,
        } => {
            let id_sel = entry.id.clone();
            let id_txt = entry.id.clone();
            let id_step = entry.id.clone();
            let mut wizard = QuestionWizard::new(ek, questions.clone(), *step, labels.clone())
                .on_select(move |s, _, qid, oid| {
                    write(s).select_wizard_option(&id_sel, &qid, &oid);
                })
                .on_text(move |s, _, qid, val| {
                    write(s).set_wizard_text(&id_txt, &qid, val);
                })
                .on_step(move |s, _, target| {
                    write(s).set_wizard_step(&id_step, target);
                });
            if let Some(cb) = rows.on_wizard_submit.clone() {
                let id_sub = entry.id.clone();
                wizard = wizard.on_submit(move |s, a| cb(s, a, id_sub.clone()));
            }
            wrap.pad_xy(0.0, t.spacing.s1).child(wizard.build(cx))
        }
        AgentBody::Suggestions {
            label,
            chips,
            layout,
        } => {
            let mut strip = SuggestionChips::new(ek, label.clone(), chips.clone()).layout(*layout);
            if let Some(cb) = rows.on_suggestion.clone() {
                let id_sug = entry.id.clone();
                strip = strip.on_activate(move |s, a, chip_id| cb(s, a, id_sug.clone(), chip_id));
            }
            wrap.pad_xy(0.0, t.spacing.s1).child(strip.build(cx))
        }
        AgentBody::Checklist {
            phases,
            mode,
            labels,
        } => {
            let id_item = entry.id.clone();
            let id_mode = entry.id.clone();
            wrap.pad_xy(0.0, t.spacing.s1).child(
                PhasedChecklist::new(ek, phases.clone(), labels.clone())
                    .mode(*mode)
                    .on_toggle_item(move |s, _, item_id| {
                        write(s).toggle_checklist_item(&id_item, &item_id);
                    })
                    .on_mode(move |s, _, new_mode| {
                        write(s).set_checklist_mode(&id_mode, new_mode);
                    })
                    .build(cx),
            )
        }
        AgentBody::Subagent {
            name,
            role,
            status,
            depth,
            thinking,
            active_tool,
            retry_in,
            stats,
            open,
            labels,
        } => {
            let id = entry.id.clone();
            let mut sub = SubagentRow::new(ek, name.clone(), *status, labels.clone())
                .depth(*depth)
                .stats(stats.clone())
                .open(*open)
                .on_toggle(move |s, _| write(s).toggle(&id));
            if let Some(r) = role {
                sub = sub.role(r.clone());
            }
            if let Some(th) = thinking {
                sub = sub.thinking(th.clone());
            }
            if let Some(tool) = active_tool {
                sub = sub.active_tool(tool.clone());
            }
            if let Some(retry) = retry_in {
                sub = sub.retry_in(retry.clone());
            }
            wrap.pad_xy(0.0, t.spacing.s1).child(sub.build(cx))
        }
        AgentBody::GenUi { session, labels } => {
            let entry_id = entry.id.clone();
            let mut view = GenUiView::new(ek.clone(), session, (**labels).clone())
                .bind_opt(move |s| write(s).genui_at(i));
            if let Some(cb) = rows.on_genui_event.clone() {
                view = view.on_event(move |s, a, ev| cb(s, a, entry_id.clone(), ev));
            }
            wrap.child(
                col()
                    .key(format!("{ek}:wrap"))
                    .role(Role::Article)
                    .label(rows.words.reply.clone())
                    .busy(!session.is_finished() && session.tree().incomplete)
                    .w_full()
                    .pad_xy(t.spacing.s3, t.spacing.s2)
                    .child(view.build(cx)),
            )
        }
    }
}
