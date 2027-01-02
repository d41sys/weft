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
    Act, Align, Builtin, Color, CopySep, Cross, Cx, El, Family, Icon, Justify, Key, Placement,
    Popup, Role, ScrollState, Side, col, el, icon, list, overlay, row, text, wrap_row,
};
use weft_md::Markdown;

use crate::agent_ui::{
    ReasoningCard, ReasoningStep, ReasoningStepStatus, ToolCall, ToolCallCard, ToolCallWords,
    ToolDetail, ToolStatus, timeline,
};
use crate::ai_ops::{
    ContextAttachment, ContextMeter, ContextSegment, context_utilization_pct, fmt_tokens,
};
use crate::breakpoint::Layout;
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::chat_ui::{ConversationItem, ITEM_PAD_X, WorkingIndicator};
use crate::check::{Switch, SwitchSize};
use crate::choice::Tone;
use crate::composer::{Composer, ComposerModel, Outgoing};
use crate::context_menu::MenuOption;
use crate::diff::DiffModel;
use crate::disclosure::{disclosure_glyph_start, disclosure_gutter, disclosure_row_h};
use crate::divider::Divider;
use crate::dropdown::{Dropdown, DropdownModel};
use crate::kbd::{Kbd, KbdVariant};
use crate::look::{
    Action, Handler, Inset, collapse_exit, expand_along, held, hover, hover_selected, notice_enter,
    notice_exit, overlay_origin, overlay_surface, pop_spring, pressable, quick, reveal_slip,
    selected_fill, tone_color, tone_ink,
};
use crate::progress::ProgressCircle;
use crate::suggest::{Suggestion, Trigger};
use crate::tag::{Tag, TagSize};
use crate::telemetry::{CategoryBar, CategorySlice};
use crate::visually_hidden::VisuallyHidden;

/// The widest the transcript and the composer are: lines of prose stay readable.
const READABLE: f32 = 820.0;

/// The width of the session list.
const SESSIONS_W: f32 = 248.0;

/// The width of the context popover panel.
const CONTEXT_W: f32 = 320.0;

/// Maximum height of the floating context popover before its body scrolls.
const CONTEXT_MAX_H: f32 = 440.0;

/// The narrowest the transcript gets beside the session list before the list folds away.
const MAIN_MIN: f32 = 360.0;

/// What the composer's edges take of the width of its toolbar.
const TOOLBAR_EDGES: f32 = 16.0;

/// How long the approval's answers wait after it shows, s: a key pressed for something else as
/// it comes in, or the second click of two on the one before it, does not answer it.
const ARM_DELAY: f32 = 0.5;

/// The tallest the approval shows what a call would do before that scrolls.
const DETAIL_MAX_H: f32 = 220.0;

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
    /// The button in place of those that allow, while some of what the call would do was not in
    /// view yet ("Show the rest").
    pub rest: String,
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
    /// What the call would do. With nothing here the person can only deny it: nobody allows what
    /// they are not told.
    pub detail: String,
    /// What the answer that allows the calls after it says, when it is not
    /// [`AgentChatWords::always_allow`].
    pub always: Option<String>,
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
            always: None,
        }
    }

    /// Says what the answer that allows the calls after it allows ("Allow every command").
    pub fn always(mut self, words: impl Into<String>) -> Approval {
        self.always = Some(words.into());
        self
    }
}

/// The person's answer to an [`Approval`]. The keys `1`, `2` and `3` (and Escape for Deny)
/// answer while the prompt has the focus; nothing answers in the first moment it shows.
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
    /// The approval's answers are heard: it has shown for a moment.
    armed: bool,
    /// How many approvals were asked: the buttons of each are its own.
    asked: u64,
    /// What shows of what the approval's call would do; `None` before it is laid out.
    detail: Option<ScrollState>,
    /// The end of that was in view.
    read: bool,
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
            asked: 0,
            detail: None,
            read: false,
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

    /// Says which of the sessions of one chat this is, for an app that keeps several and shows
    /// one in the place of another: with a number of its own, its rows and its question are not
    /// taken for those at the same places in the session shown before it.
    pub fn numbered(mut self, n: u64) -> AgentSession<S> {
        self.generation = n;
        self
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
        let &i = self.index.get(id)?;
        let body = &mut self.entries[i].body;
        if let AgentBody::Tool(call) = body {
            call.recount();
        }
        Some(body)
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
        if let Some(AgentBody::Reply { text, streaming }) = self.get_mut(id)
            && std::mem::replace(streaming, false)
        {
            text.finish();
            self.notice = Some(Notice::Replied);
            self.told += 1;
        }
    }

    /// The tool call whose output was copied last, whose copy button shows the check.
    pub fn copied(&self) -> Option<&str> {
        self.copied.as_deref()
    }

    /// The tool call `id`, to change.
    pub fn tool_mut(&mut self, id: &str) -> Option<&mut ToolCall> {
        match self.get_mut(id) {
            Some(AgentBody::Tool(call)) => Some(call),
            _ => None,
        }
    }

    /// Opens a closed tool call or thinking, and closes an open one.
    pub fn toggle(&mut self, id: &str) {
        match self.get_mut(id) {
            Some(AgentBody::Tool(call)) => call.open = !call.open,
            Some(AgentBody::Thinking { open, .. }) => *open = !*open,
            _ => {}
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
                AgentBody::Reply { text, streaming } => {
                    text.finish();
                    *streaming = false;
                }
                AgentBody::Thinking { running, .. } => *running = false,
                _ => {}
            }
        }
    }

    /// Asks the person about a tool call. The prompt shows over the composer, which keeps the
    /// focus: tools announce it, and its keys answer only while it has the focus. Nothing answers
    /// it in the first moment it shows, or allows it before the end of what the call would do was
    /// in view.
    pub fn ask(&mut self, approval: Approval) {
        if let Some(call) = self.tool_mut(&approval.tool) {
            call.status = ToolStatus::Pending;
        }
        self.approval = Some(approval);
        self.armed = false;
        self.asked += 1;
        self.detail = None;
        self.read = false;
    }

    /// Which question waits, of those of every session of the chat.
    fn question(&self) -> (u64, u64) {
        (self.generation, self.asked)
    }

    /// Takes back what [`AgentSession::ask`] asked: the agent no longer waits for the answer.
    pub fn take_back(&mut self) -> Option<Approval> {
        self.approval.take()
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

    /// Queues a message, as the chat does with one sent while a turn runs.
    pub fn queue(&mut self, message: Outgoing) {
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
}

/// Finds the session in the state.
type Read<S> = fn(&S) -> &AgentSession<S>;
/// Finds the session in the state, to change it.
type Write<S> = fn(&mut S) -> &mut AgentSession<S>;
/// Hears an answer to an approval.
type OnApproval<S> = Rc<dyn Fn(&mut S, &mut Act, Approval, ApprovalChoice)>;

/// What runs with an id and an on or off: a tool's or a server's switch, a server's button.
type Toggle<S> = Rc<dyn Fn(&mut S, &mut Act, String, bool)>;

/// What the rows of the transcript share.
struct Rows<S> {
    key: String,
    words: Rc<AgentChatWords>,
    read: Read<S>,
    write: Write<S>,
    on_retry: Option<Handler<S, String>>,
    on_copy_reply: Option<(String, Handler<S, String>)>,
    on_regenerate: Option<(String, Handler<S, String>)>,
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
/// - `<key>:status` is the status line, `<key>:approval` the prompt (`:<s>:<n>:once`,
///   `:<s>:<n>:always`, `:<s>:<n>:deny` the answers to the `n`th asked, from 1, in the session
///   numbered `s`, and `:<s>:<n>:rest` the button that shows more of it), `<key>:queued:<n>` the
///   message queued `n`th (from 0), `<key>:composer` the composer (`:field` its text),
///   `<key>:model` and `<key>:effort` the pickers.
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
    on_attach: Option<Action<S>>,
    on_model: Option<Handler<S, String>>,
    on_effort: Option<Handler<S, String>>,
    on_session: Option<Handler<S, String>>,
    on_new_session: Option<Action<S>>,
    context: Option<Rc<AgentContext>>,
    on_tool: Option<Toggle<S>>,
    on_server: Option<Toggle<S>>,
    on_connect: Option<Toggle<S>>,
    on_remove_file: Option<Handler<S, String>>,
    on_compact: Option<(String, Action<S>)>,
    on_copy_reply: Option<(String, Handler<S, String>)>,
    on_regenerate: Option<(String, Handler<S, String>)>,
    greeting: Option<String>,
    starters: Vec<String>,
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
            on_attach: None,
            on_model: None,
            on_effort: None,
            on_session: None,
            on_new_session: None,
            context: None,
            on_tool: None,
            on_server: None,
            on_connect: None,
            on_remove_file: None,
            on_compact: None,
            on_copy_reply: None,
            on_regenerate: None,
            greeting: None,
            starters: Vec::new(),
            width_hint: None,
        }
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

    /// Runs with the id of a context file when its remove button is pressed in the context popover.
    pub fn on_remove_file(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_remove_file = Some(Rc::new(f));
        self
    }

    /// Adds a compact-context action button (`label`) inside the context popover's token header.
    pub fn on_compact(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.on_compact = Some((label.into(), Rc::new(f)));
        self
    }

    /// Adds a copy action button (`label`) beneath finished assistant replies, passing entry id.
    pub fn on_copy_reply(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act, String) + 'static,
    ) -> Self {
        self.on_copy_reply = Some((label.into(), Rc::new(f)));
        self
    }

    /// Adds a regenerate action button (`label`) beneath finished assistant replies, passing entry id.
    pub fn on_regenerate(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act, String) + 'static,
    ) -> Self {
        self.on_regenerate = Some((label.into(), Rc::new(f)));
        self
    }

    /// A heading over the [`AgentChat::starters`].
    pub fn greeting(mut self, words: impl Into<String>) -> Self {
        self.greeting = Some(words.into());
        self
    }

    /// Suggested prompt chips shown when the transcript is empty; clicking one triggers `on_send`.
    pub fn starters(mut self, prompts: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.starters = prompts.into_iter().map(Into::into).collect();
        self
    }

    /// The width the chat is laid out in, logical px. Without it the chat takes the window's
    /// width. When the session list and transcript do not both fit, the session list folds away;
    /// the context panel always opens as a floating popover anchored to the circular context meter
    /// so it never squeezes or shifts the transcript.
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

        // The context panel opens as a floating popover above the context circle, so it never
        // squeezes the transcript or folds the sessions list. The sessions list folds only when
        // the chat itself is narrower than `SESSIONS_W + MAIN_MIN`.
        let width = Layout::of_hint(cx, self.width_hint).width();
        let sessions_w = if self.sessions.is_empty() {
            0.0
        } else {
            SESSIONS_W + 1.0
        };
        let fold = !self.sessions.is_empty() && width < sessions_w + MAIN_MIN;
        let list_w = if fold { 0.0 } else { sessions_w };
        let main_w = width - list_w;
        let open = session.context_open && self.context.is_some();

        let main = col()
            .key(format!("{key}:main"))
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .child(self.transcript(session, cx))
            .child(self.dock(session, main_w, cx));

        let mut root = row()
            .key(key.clone())
            .w_full()
            .h_full()
            .min_h(0.0)
            .fill(c.page);
        if !self.sessions.is_empty() {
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

        if let Some(context) = &self.context
            && open
        {
            let write = self.write;
            let anchor = format!("{key}:context");
            let focus_back = anchor.clone();
            let shell = overlay_origin(cx, overlay_surface(t, overlay()), Side::Top, Cross::End);
            root = root.child(
                shell
                    .key(format!("{key}:context:overlay"))
                    .anchor(anchor)
                    .placement(
                        Placement::default()
                            .side(Side::Top)
                            .cross(Cross::End)
                            .gap(6.0),
                    )
                    .press_through(true)
                    .focus_scope(true)
                    .initial_focus(format!("{key}:context:panel:close"))
                    .radius(t.radii.large)
                    .clip()
                    .on_dismiss_with(move |s, a| {
                        write(s).context_open = false;
                        a.focus(focus_back.as_str());
                    })
                    .child(self.context_panel(context, cx)),
            );
        }
        // Escape stops the turn from anywhere in the chat; what is deeper (a menu, the
        // approval, the context popover) hears it first.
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
                .tooltip_when_cut()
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
        let mut window_row = row().w_full().align(Align::Center).gap(t.spacing.s2).child(
            text(format!("{} / {}", fmt_tokens(used), fmt_tokens(capacity)))
                .key(format!("{pk}:used"))
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_body)
                .wrap(false)
                .grow(1.0),
        );
        if let Some((compact_lbl, f)) = self.on_compact.clone() {
            window_row = window_row.child(
                Button::new(format!("{pk}:compact"), compact_lbl)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| f(s, a))
                    .build(cx),
            );
        }
        let window = section("window", &words.window).child(window_row).child(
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
            let mut file_row = row()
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
                );
            if let Some(rm) = self.on_remove_file.clone() {
                let id = file.id.clone();
                file_row = file_row.child(
                    IconButton::new(
                        format!("{pk}:file:{}:remove", file.id),
                        self.words.remove.clone(),
                        Builtin::Close,
                    )
                    .size(ButtonSize::XSmall)
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| rm(s, a, id.clone()))
                    .build(cx),
                );
            }
            files = files.child(file_row);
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
                        .tooltip_when_cut()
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
            .role(Role::Dialog)
            .label(words.title.clone())
            .w(CONTEXT_W)
            .max_h(CONTEXT_MAX_H)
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
            .child(Divider::horizontal().build(cx))
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll_y()
                    .pad_edges(weft::Edges {
                        top: t.spacing.s3,
                        right: t.spacing.s3,
                        bottom: t.spacing.s4,
                        left: t.spacing.s3,
                    })
                    .gap(t.spacing.s4)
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
            on_copy_reply: self.on_copy_reply.clone(),
            on_regenerate: self.on_regenerate.clone(),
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
        // The rows whose words can be selected, as `entry_row` has them.
        .row_text(
            move |s: &S, i| match read(s).entries.get(i).map(|e| &e.body) {
                Some(AgentBody::User { text, .. }) => text.clone(),
                Some(AgentBody::Reply { text, .. }) => text.plain_text(),
                Some(AgentBody::Tool(call)) => call.copied(),
                _ => String::new(),
            },
        )
        .w_full()
        .max_w(READABLE);
        let scroll_key = format!("{key}:scroll");
        let mut scroll = col()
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
        if count == 0 && !self.starters.is_empty() {
            let mut pills = wrap_row()
                .w_full()
                .max_w(READABLE)
                .gap(t.spacing.s2)
                .justify(Justify::Center);
            for (si, prompt) in self.starters.iter().enumerate() {
                let on_send = self.on_send.clone();
                let text_val = prompt.clone();
                let mut b = Button::new(format!("{key}:starter:{si}"), prompt.clone())
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Small);
                if let Some(send) = on_send {
                    b = b.on_press(move |s, a| {
                        send(
                            s,
                            a,
                            Outgoing {
                                text: text_val.clone(),
                                marks: Vec::new(),
                                attachments: Vec::new(),
                            },
                        );
                    });
                }
                pills = pills.child(b.build(cx));
            }
            let mut start = col().w_full().grow(1.0).center().gap(t.spacing.s4);
            if let Some(words) = &self.greeting {
                start = start.child(
                    text(words.clone())
                        .role(Role::Heading)
                        .font_size(t.text.xl.size)
                        .line_height(t.text.xl.line)
                        .weight(t.text.weight.semibold)
                        .color(t.colors.text_strong)
                        .text_align(weft::TextAlign::Center),
                );
            }
            scroll = scroll.child(start.child(pills));
        }
        // Keyed by the session too: the view that scrolls is another one for the next session,
        // which opens at its end and not where this one was left.
        let mut area = col()
            .key(format!("{key}:transcript:{}", session.generation))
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
    /// queued messages and the composer, whose toolbar carries the clickable context circle.
    fn dock(&self, session: &AgentSession<S>, width: f32, cx: &Cx) -> El<S> {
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
            dock = dock.child(self.approval(approval, session, cx));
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
        .child(self.composer(session, width, cx))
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
    /// answers with their keys, which are heard once it is `armed`: a moment after it shows.
    fn approval(&self, approval: &Approval, session: &AgentSession<S>, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = &self.key;
        let pk = format!("{key}:approval");
        let write = self.write;
        let on = self.on_approval.clone();
        let field = format!("{key}:composer:field");
        let (armed, which) = (session.armed, session.question());
        // The question's own key: another session's has a box, marks and buttons of its own.
        let qk = format!("{pk}:{}:{}", which.0, which.1);
        let told = !approval.detail.trim().is_empty();
        // Until it is laid out it is taken to be all in view, which most are.
        let more = told && !session.read && session.detail.is_some();
        let decide: Handler<S, ApprovalChoice> = Rc::new(move |s, a, choice| {
            let ses = write(s);
            // The answer is to the question that was read, and another may have come in its
            // place.
            if !ses.armed || ses.question() != which {
                return;
            }
            if choice != ApprovalChoice::Deny && !(told && ses.read) {
                return;
            }
            let Some(asked) = ses.approval.take() else {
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
            Button::new(format!("{qk}:{part}"), words.to_string())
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
        // Space and the button go a view further on, with the last lines of this one still there.
        // Each such view has a mark at its last px, where the text goes that far: the box glides
        // to one that stays where it is, and none makes what scrolls longer.
        let step = |now: &ScrollState| (now.viewport.h - 2.0 * t.spacing.s5).max(1.0);
        let next = session.detail.filter(|_| more);
        let next = next.map(|now| (now, ((now.offset.y + 1.0) / step(&now)) as u32 + 1));
        let page = {
            let mark = next.map(|(now, view)| {
                // With one line of this view still there it goes to the end at once.
                let left = now.content.h - now.offset.y - now.viewport.h;
                let last = left <= now.viewport.h - t.spacing.s4;
                (format!("{qk}:view:{view}"), last)
            });
            let (all, prompt) = (format!("{qk}:detail"), pk.clone());
            move |a: &mut Act| {
                match &mark {
                    Some((mark, false)) => a.glide_into_view(mark.as_str()),
                    _ => a.scroll_to_end(all.as_str()),
                }
                a.focus(prompt.as_str());
            }
        };
        let turn = page.clone();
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
                    " " | "Space" if more => {
                        turn(a);
                        return true;
                    }
                    "1" => ApprovalChoice::Once,
                    "2" => ApprovalChoice::Always,
                    "3" | "Escape" => ApprovalChoice::Deny,
                    _ => return false,
                };
                // A key that comes as the prompt shows was meant for something else: it is
                // dropped, and does not stop the turn either.
                keys(s, a, choice);
                true
            });
        let prompt = if armed {
            prompt
        } else {
            let write = self.write;
            prompt.child(
                // Another one once it is read: the buttons that allow come in then.
                el().key(format!("{qk}:arm:{}", session.read))
                    .absolute()
                    .on_interval(ARM_DELAY, move |s| write(s).armed = true),
            )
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
            .children(told.then(|| {
                col()
                    .key(format!("{qk}:detail"))
                    .w_full()
                    .max_h(DETAIL_MAX_H)
                    .scroll_y()
                    .pad_xy(t.spacing.s2, t.spacing.s2)
                    .fill(c.sunken)
                    .radius(Inset::at(pad.radius, 0.0).radius.max(t.radii.small))
                    .on_scroll(move |s, now| {
                        let ses = write(s);
                        if ses.question() != which {
                            return;
                        }
                        ses.detail = Some(now);
                        if now.at_end && !ses.read {
                            ses.read = true;
                            ses.armed = false;
                        }
                    })
                    .children(next.into_iter().flat_map(|(now, view)| {
                        let qk = &qk;
                        // It comes into view with a margin below it.
                        let low = now.viewport.h - t.spacing.s2 - 1.0;
                        [view - 1, view].into_iter().filter_map(move |view| {
                            let top = view as f32 * step(&now) + low;
                            (top + 1.0 < now.content.h).then(|| {
                                el().key(format!("{qk}:view:{view}"))
                                    .absolute()
                                    .top(top)
                                    .w(1.0)
                                    .h(1.0)
                            })
                        })
                    }))
                    .child(
                        text(approval.detail.clone())
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_body)
                            .w_full()
                            .selectable(),
                    )
            }))
            .child(
                wrap_row()
                    .gap(t.spacing.s2)
                    .children(more.then(|| {
                        Button::new(format!("{qk}:rest"), self.words.rest.clone())
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Small)
                            .icon(Builtin::ArrowDown)
                            .on_press(move |_, a| page(a))
                            .build(cx)
                    }))
                    .children((told && !more).then(|| {
                        answer(
                            "once",
                            &self.words.allow_once,
                            "1",
                            ButtonVariant::Primary,
                            ApprovalChoice::Once,
                        )
                    }))
                    .children((told && !more).then(|| {
                        answer(
                            "always",
                            approval.always.as_ref().unwrap_or(&self.words.always_allow),
                            "2",
                            ButtonVariant::Secondary,
                            ApprovalChoice::Always,
                        )
                    }))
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

    /// The figures of the context meter, when a chat `width` wide has room for them beside the
    /// other controls of the toolbar: the ring, and the context panel, say the same.
    fn readout(&self, session: &AgentSession<S>, width: f32, cx: &Cx) -> Option<String> {
        let t = cx.theme();
        let (_, used, capacity) = self.usage.as_ref()?;
        let readout = format!("{} / {}", fmt_tokens(*used), fmt_tokens(*capacity));
        let size = ButtonSize::Compact;
        let (gap, glyph) = (t.spacing.s2, size.glyph());
        let button = size.height();
        let picker = |options: &[AgentOption], chosen: &str| {
            let Some(o) = options.iter().find(|o| o.id == chosen).or(options.first()) else {
                return 0.0;
            };
            let weight = t.text.weight.medium;
            let label = cx.measure_text(&o.label, size.text(t), weight, Family::default(), None);
            let mark = if o.mark.is_some() { glyph + gap } else { 0.0 };
            2.0 * size.pad(t) + mark + label.width + gap + glyph + gap
        };
        let figures = cx.measure_text(
            &readout,
            t.text.xs.size,
            t.text.weight.regular,
            Family::Mono,
            None,
        );
        let needs = picker(&self.models, &session.model)
            + picker(&self.efforts, &session.effort)
            + if self.on_attach.is_some() { button + gap } else { 0.0 }
            // The ring and the room around it, as a button.
            + button + gap + figures.width
            // Send.
            + gap + button;
        let edges = 2.0 * t.spacing.s3 + TOOLBAR_EDGES;
        (needs <= width.min(READABLE + 2.0 * t.spacing.s3) - edges).then_some(readout)
    }

    /// The composer: the text with `/` and `@` menus, and under it the attach button, the
    /// pickers and the context meter, with send (or Stop while the turn runs) at the end.
    fn composer(&self, session: &AgentSession<S>, width: f32, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = &self.key;
        let write = self.write;
        let readout = self.readout(session, width, cx);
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
        if self.context.is_some() {
            let open = session.context_open;
            let t = cx.theme();
            let c = &t.colors;
            let (ring_label, pct, words_opt) = match &self.usage {
                Some((label, used, capacity)) => {
                    let p = context_utilization_pct(*used, (*capacity).max(1));
                    (label.clone(), p, readout)
                }
                None => (self.words.context.title.clone(), 0.0, None),
            };
            let status_tone = if pct >= 90.0 {
                Tone::Danger
            } else if pct >= 75.0 {
                Tone::Warning
            } else {
                Tone::Success
            };
            let nest = Inset::control(t, true);
            let mut circle_btn = row()
                .key(format!("{key}:context"))
                .role(Role::Button)
                .label(self.words.context.title.clone())
                .has_popup(Popup::Dialog)
                .expanded(open)
                .h(ButtonSize::Compact.height())
                .pad_xy(if words_opt.is_some() { 8.0 } else { 6.0 }, 0.0)
                .gap(6.0)
                .align(Align::Center)
                .shrink(0.0)
                .radius(nest.outer())
                .fill(if open {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if open { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(
                    ProgressCircle::new(format!("{key}:usage:ring"), ring_label)
                        .value(Some(f64::from(pct / 100.0)))
                        .size(15.0)
                        .stroke(2.2)
                        .tone(status_tone)
                        .build(cx),
                );
            if let Some(readout) = words_opt {
                circle_btn = circle_btn.child(
                    text(readout)
                        .key(format!("{key}:usage"))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(if open { c.text_strong } else { c.text_muted })
                        .wrap(false),
                );
            }
            let key_open = key.clone();
            circle_btn = circle_btn.on_press_with(move |s, a| {
                let ses = write(s);
                if ses.context_open {
                    ses.context_open = false;
                } else {
                    ses.open_context(a, &key_open);
                }
            });
            controls = controls.child(pressable(t, circle_btn, false));
        } else if let Some((label, used, capacity)) =
            self.usage.as_ref().filter(|_| readout.is_some())
        {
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
    // A copy has a blank line between two entries, whatever the last text of the first one asks.
    let wrap = col().w_full().copy_after(CopySep::Blank);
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
        } => {
            let mut block = col()
                .key(ek.clone())
                .role(Role::Article)
                .label(rows.words.reply.clone())
                .busy(*streaming)
                .w_full()
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .child(md.view(cx).selectable());
            if !*streaming && (rows.on_copy_reply.is_some() || rows.on_regenerate.is_some()) {
                // The first icon stands under the start of the words: the room around it in its
                // button hangs out.
                let hangs = (ButtonSize::XSmall.height() - ButtonSize::XSmall.glyph()) / 2.0;
                let mut bar = row()
                    .gap(t.spacing.s1)
                    .pad_edges(weft::Edges::top(t.spacing.s1))
                    .margin_start(-hangs);
                if let Some((lbl, f)) = &rows.on_copy_reply {
                    let f = Rc::clone(f);
                    let id = entry.id.clone();
                    bar = bar.child(
                        IconButton::new(format!("{ek}:copy"), lbl.clone(), Builtin::Copy)
                            .size(ButtonSize::XSmall)
                            .tone(Tone::Neutral)
                            .on_press(move |s, a| f(s, a, id.clone()))
                            .build(cx),
                    );
                }
                if let Some((lbl, f)) = &rows.on_regenerate {
                    let f = Rc::clone(f);
                    let id = entry.id.clone();
                    bar = bar.child(
                        IconButton::new(format!("{ek}:regen"), lbl.clone(), Builtin::Refresh)
                            .size(ButtonSize::XSmall)
                            .tone(Tone::Neutral)
                            .on_press(move |s, a| f(s, a, id.clone()))
                            .build(cx),
                    );
                }
                block = block.child(bar);
            }
            wrap.child(block)
        }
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
    }
}
