//! [`AgentChat`]: the chat of a coding agent, whole. The transcript of a session (what the
//! person asked, what the agent thought, the tools it called, its plan and its answer streaming
//! in), the status of the turn that runs with a Stop, the approval a risky call waits for, and
//! the composer with its pickers, its `/` and `@` menus and the messages queued while a turn
//! runs; beside them the sessions to switch between.
//!
//! It is made of the kit's parts: the transcript is a [`list`] of keyed rows, so only the rows
//! in view are built, whatever the length of the session, and a token that streams in shapes
//! only the text it changed; the answer is a
//! [`Markdown`] that keeps its finished blocks; the thinking is a bare [`ReasoningCard`]; a tool
//! call is a [`Disclosure`] row over a [`CodeBlock`], a [`Diff`] or its hits, opened with the
//! kit's one expand motion; the plan is the reasoning timeline; the composer is the
//! [`Composer`] with [`Dropdown`] pickers and a compact [`ContextMeter`]; a session is a
//! [`ConversationItem`].
//!
//! The app keeps an [`AgentSession`] in its state and gives the chat a way to it, both ways;
//! it passes every word ([`AgentChatWords`]): the kit has none of its own.

use std::collections::HashMap;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cross, Cx, El, Family, Justify, Key, Role, Side, col, el, icon, list, row,
    text, wrap_row,
};
use weft_md::Markdown;

use crate::agent_ui::{ReasoningCard, ReasoningStep, ToolStatus, timeline, tool_status_mark};
use crate::ai_ops::{ContextMeter, ContextSegment};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::chat_ui::ConversationItem;
use crate::choice::Tone;
use crate::code_block::CodeBlock;
use crate::composer::{Composer, ComposerModel, Outgoing};
use crate::context_menu::MenuOption;
use crate::diff::DiffModel;
use crate::diff_view::{Diff, DiffLabels};
use crate::disclosure::{Disclosure, disclosure_gutter};
use crate::divider::Divider;
use crate::dropdown::{Dropdown, DropdownModel};
use crate::kbd::{Kbd, KbdVariant};
use crate::look::{
    Action, Handler, Inset, collapse_exit, disclosure_body, notice_enter, notice_exit, pop_spring,
    quick, reveal_slip, shimmer_text,
};
use crate::progress::Spinner;
use crate::suggest::{Suggestion, Trigger};
use crate::tag::{Tag, TagSize};

/// How many lines of a command's output show while it runs: the newest.
const LIVE_TAIL: usize = 12;

/// The tallest a tool's output, file or diff is drawn before it scrolls.
const DETAIL_MAX: f32 = 240.0;

/// The height of a row of a [`Diff`], for the height the diff of an edit is given.
const DIFF_ROW: f32 = 20.0;

/// The widest the transcript and the composer are: lines of prose stay readable.
const READABLE: f32 = 820.0;

/// The width of the session list.
const SESSIONS_W: f32 = 248.0;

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
    /// The name of the `/` and `@` menu, and what it says when nothing fits.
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
    /// Before the exit code of a command ("exit").
    pub exit: String,
    /// The names of a tool call's statuses.
    pub running: String,
    /// See [`AgentChatWords::running`].
    pub done: String,
    /// See [`AgentChatWords::running`].
    pub failed: String,
    /// See [`AgentChatWords::running`].
    pub cancelled: String,
    /// See [`AgentChatWords::running`].
    pub waiting: String,
    /// What the diff of an edit tells tools.
    pub diff: DiffLabels,
}

impl AgentChatWords {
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
/// the time it took or has taken, and what it did. It shows as one row that opens.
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
/// answer while the prompt has the focus.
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

/// A choice of a picker of the composer (a model, an effort).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentOption {
    /// The app's id of the choice.
    pub id: String,
    /// What it is called.
    pub label: String,
    /// A word after it in the menu.
    pub detail: Option<String>,
}

impl AgentOption {
    /// A choice `id` called `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> AgentOption {
        AgentOption {
            id: id.into(),
            label: label.into(),
            detail: None,
        }
    }

    /// A word after the choice in the menu.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }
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
    queued: Vec<Outgoing>,
    composer: ComposerModel,
    model: String,
    effort: String,
    model_menu: DropdownModel,
    effort_menu: DropdownModel,
    at_end: bool,
    /// What a fold of a diff that is no longer in the transcript opens: nothing.
    spare: DiffModel,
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
            queued: Vec::new(),
            composer: ComposerModel::new(),
            model: String::new(),
            effort: String::new(),
            model_menu: DropdownModel::new(),
            effort_menu: DropdownModel::new(),
            at_end: true,
            spare: DiffModel::new("", ""),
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
    /// entry keeps its place for as long as the session lasts, so its row keeps its key.
    pub fn push(&mut self, id: impl Into<String>, body: AgentBody<S>) {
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

    /// Starts an answer that streams in. Its words show as they arrive, whole: a row of the
    /// transcript is built in a list, whose rows do not wake the window at the steps of a word
    /// reveal, so the words would stay faint.
    pub fn begin_reply(&mut self, id: impl Into<String>) {
        let id = id.into();
        let text = Box::new(Markdown::new().key(format!("{id}:md")));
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

    /// The answer `id` is whole.
    pub fn finish_reply(&mut self, id: &str) {
        if let Some(AgentBody::Reply { streaming, .. }) = self.get_mut(id) {
            *streaming = false;
        }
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
                AgentBody::Reply { streaming, .. } => *streaming = false,
                AgentBody::Thinking { running, .. } => *running = false,
                _ => {}
            }
        }
    }

    /// Asks the person about a tool call. Give the prompt the focus (it is keyed
    /// `<chat key>:approval`) so its keys answer at once.
    pub fn ask(&mut self, approval: Approval) {
        if let Some(call) = self.tool_mut(&approval.tool) {
            call.status = ToolStatus::Pending;
        }
        self.approval = Some(approval);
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
        (!self.queued.is_empty()).then(|| self.queued.remove(0))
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

    /// Whether the transcript shows its end (it then follows what streams in).
    pub fn at_end(&self) -> bool {
        self.at_end
    }

    /// Forgets the transcript, the turn, the approval and the queue (another session is shown).
    /// The composer and the choices stay.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.index.clear();
        self.status = None;
        self.approval = None;
        self.queued.clear();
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
}

/// Finds the session in the state.
type Read<S> = fn(&S) -> &AgentSession<S>;
/// Finds the session in the state, to change it.
type Write<S> = fn(&mut S) -> &mut AgentSession<S>;
/// Hears an answer to an approval.
type OnApproval<S> = Rc<dyn Fn(&mut S, &mut Act, Approval, ApprovalChoice)>;

/// What the rows of the transcript share.
struct Rows<S> {
    key: String,
    words: Rc<AgentChatWords>,
    write: Write<S>,
    on_retry: Option<Handler<S, String>>,
}

/// The chat of a coding agent: the transcript of an [`AgentSession`] with its turn's status,
/// approval and composer, and the list of sessions. See the module's description.
///
/// Keys, from the chat's `key`: `<key>:row:<n>` is the transcript's row `n`, and an entry's
/// parts are keyed from `<key>:<id>`: a tool call's or a thinking's header (pressed to open it)
/// `<key>:<id>`, and what opens `<key>:<id>:body`. `<key>:scroll` is the transcript's scroll
/// view, `<key>:latest` the button back to its end, `<key>:status` the status line and
/// `<key>:stop` its Stop, `<key>:approval` the prompt (`:once`, `:always`, `:deny`),
/// `<key>:queued:<n>` a queued message, `<key>:composer` the composer (`:field` its text),
/// `<key>:model` and `<key>:effort` the pickers, `<key>:new-session` and `<key>:session:<id>`
/// the session list.
pub struct AgentChat<S> {
    key: String,
    words: Rc<AgentChatWords>,
    read: Read<S>,
    write: Write<S>,
    models: Vec<AgentOption>,
    efforts: Vec<AgentOption>,
    commands: Vec<Suggestion>,
    files: Vec<Suggestion>,
    usage: Option<(String, u32, u32)>,
    sessions: Vec<SessionSummary>,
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
            commands: Vec::new(),
            files: Vec::new(),
            usage: None,
            sessions: Vec::new(),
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

    /// What `/` at the start of a line offers: commands, put in as words.
    pub fn commands(mut self, commands: impl IntoIterator<Item = Suggestion>) -> Self {
        self.commands = commands.into_iter().collect();
        self
    }

    /// What `@` offers: files, put in as marks.
    pub fn files(mut self, files: impl IntoIterator<Item = Suggestion>) -> Self {
        self.files = files.into_iter().collect();
        self
    }

    /// How much of the context window is used: `used` tokens of `capacity`, named `label` for
    /// tools.
    pub fn usage(mut self, label: impl Into<String>, used: u32, capacity: u32) -> Self {
        self.usage = Some((label.into(), used, capacity));
        self
    }

    /// The past sessions, and the id of the one shown. With none there is no list.
    pub fn sessions(
        mut self,
        sessions: impl IntoIterator<Item = SessionSummary>,
        current: impl Into<String>,
    ) -> Self {
        self.sessions = sessions.into_iter().collect();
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

    /// Builds the chat from the session in `s`.
    pub fn build(self, s: &S, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let session = (self.read)(s);
        let key = self.key.clone();
        let running = session.status.is_some();

        let mut main = col()
            .key(format!("{key}:main"))
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .child(self.transcript(session, cx));
        main = main.child(self.dock(session, cx));

        let mut root = row()
            .key(key.clone())
            .w_full()
            .h_full()
            .min_h(0.0)
            .fill(c.page);
        if !self.sessions.is_empty() {
            root = root
                .child(self.session_list(cx))
                .child(Divider::vertical().build(cx));
        }
        root = root.child(main);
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
            write,
            on_retry: self.on_retry.clone(),
        });
        let count = session.entries.len();
        let row_key = key.clone();
        let log = list(
            format!("{key}:log"),
            count,
            move |i| format!("{row_key}:row:{i}"),
            move |s: &S, cx: &Cx, i| entry_row(&rows, read(s), cx, i),
        )
        .role(Role::Feed)
        .label(self.words.transcript.clone())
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
            .on_scroll(move |s, st| {
                let ses = write(s);
                if ses.at_end != st.at_end {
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
    /// queued messages and the composer.
    fn dock(&self, session: &AgentSession<S>, cx: &Cx) -> El<S> {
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
        match &session.approval {
            Some(approval) => dock.child(self.approval(approval, cx)),
            None => {
                if !session.queued.is_empty() {
                    dock = dock.child(self.queue(session, cx));
                }
                dock.child(self.composer(session, cx))
            }
        }
    }

    /// The status of the turn: a spinner, the verb shimmering, the time, and Stop.
    fn status_line(&self, status: &TurnStatus, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = &self.key;
        let mut line = row()
            .key(format!("{key}:status"))
            .role(Role::Status)
            .label(format!("{} {}", status.verb, status.elapsed))
            .w_full()
            .h(32.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .enter(reveal_slip(4.0))
            .exit(collapse_exit(t))
            .child(
                Spinner::new(format!("{key}:status:spin"), status.verb.clone())
                    .size(14.0)
                    .tone(Tone::Accent)
                    .build(cx),
            )
            .child(
                shimmer_text(
                    cx,
                    Key::from(format!("{key}:status:verb")),
                    &status.verb,
                    Family::Text,
                    t.text.sm.size,
                    t.text.weight.medium,
                    c.text_muted,
                    c.text_strong,
                )
                .shrink(0.0)
                .a11y_hidden(true),
            )
            .child(
                text(status.elapsed.clone())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false)
                    .a11y_hidden(true),
            )
            .child(el().grow(1.0));
        if let Some(stop) = self.on_stop.clone() {
            line = line.child(
                Button::new(format!("{key}:stop"), self.words.stop.clone())
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .lead(
                        Kbd::new([self.words.stop_key.clone()])
                            .variant(KbdVariant::Subtle)
                            .build(cx),
                    )
                    .on_press(move |s, a| stop(s, a))
                    .build(cx),
            );
        }
        line
    }

    /// The prompt of a call that waits: the question, what the call would do, and the three
    /// answers with their keys.
    fn approval(&self, approval: &Approval, cx: &Cx) -> El<S> {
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
        card_frame(t, CardStyle::Panel, col())
            .key(pk.clone())
            .role(Role::Group)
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
                let choice = match ev.key.as_str() {
                    "1" => ApprovalChoice::Once,
                    "2" => ApprovalChoice::Always,
                    "3" | "Escape" => ApprovalChoice::Deny,
                    _ => return false,
                };
                keys(s, a, choice);
                true
            })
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
            .gap(t.spacing.s1 + 2.0)
            .align(Align::Center)
            .pad_xy(t.spacing.s1, 0.0)
            .child(
                text(self.words.queued.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted),
            );
        for (i, msg) in session.queued.iter().enumerate() {
            chips = chips.child(
                Tag::new(msg.text.clone())
                    .key(format!("{key}:queued:{i}"))
                    .size(TagSize::Medium)
                    .icon(Builtin::Clock)
                    .on_remove(move |s, _| {
                        let q = &mut write(s).queued;
                        if i < q.len() {
                            q.remove(i);
                        }
                    })
                    .build(cx)
                    .enter(weft::motion::Transition::fade(pop_spring()).scale(0.85))
                    .exit(weft::motion::Transition::fade(quick(t)).scale(0.85)),
            );
        }
        chips
    }

    /// The composer: the text with `/` and `@` menus, and under it the attach button, the
    /// pickers and the context meter, with send (or Stop while the turn runs) at the end.
    fn composer(&self, session: &AgentSession<S>, cx: &Cx) -> El<S> {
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
            let current = options
                .iter()
                .find(|o| o.id == chosen)
                .or(options.first())
                .map(|o| o.label.clone())
                .unwrap_or_default();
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
                    item
                })
                .collect();
            Dropdown::new(format!("{key}:{part}"), current)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Compact)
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
        if let Some((label, used, capacity)) = &self.usage {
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

        let (commands, files) = (self.commands.clone(), self.files.clone());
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
                    commands.clone()
                } else {
                    files.clone()
                }
            },
        )
        .bind(&session.composer, move |s: &mut S| &mut write(s).composer)
        .on_queue(move |s, _, msg| write(s).queued.push(msg))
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

    /// The sessions: a heading with the new-session button, and one item per session.
    fn session_list(&self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = &self.key;
        let mut head = row()
            .w_full()
            .h(32.0)
            .align(Align::Center)
            .pad_xy(t.spacing.s2, 0.0)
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
                .size(ButtonSize::XSmall)
                .on_press(move |s, a| new(s, a))
                .build(cx),
            );
        }
        let group = format!("{key}:sessions");
        let mut items = col().w_full().gap(t.spacing.s1).role(Role::List);
        for ses in &self.sessions {
            let mut item = ConversationItem::new(
                format!("{key}:session:{}", ses.id),
                ses.title.clone(),
                "",
                ses.time.clone(),
            )
            .avatar(false)
            .group(group.clone())
            .selected(self.session.as_deref() == Some(ses.id.as_str()));
            if let Some(f) = self.on_session.clone() {
                let id = ses.id.clone();
                item = item.on_press(move |s, a| f(s, a, id.clone()));
            }
            items = items.child(item.build(cx));
        }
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
    let ek = format!("{}:{}", rows.key, entry.id);
    let write = rows.write;
    let wrap = col().w_full();
    match &entry.body {
        AgentBody::User {
            text: words,
            attachments,
        } => {
            let mut bubble = col()
                .key(ek.clone())
                .w_full()
                .gap(t.spacing.s2)
                .pad_xy(t.spacing.s3, t.spacing.s2 + 2.0)
                .fill(c.sunken)
                .radius(t.radii.medium)
                .child(
                    text(words.clone())
                        .font_size(t.text.sm.size)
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
        AgentBody::Reply { text: md, .. } => wrap.child(
            col()
                .key(ek)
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
        AgentBody::Tool(call) => wrap.child(tool_row(rows, call, &entry.id, &ek, cx, i)),
        AgentBody::Plan { steps } => {
            let done = steps
                .iter()
                .filter(|s| s.status == crate::agent_ui::ReasoningStepStatus::Done)
                .count();
            wrap.child(
                col()
                    .key(ek.clone())
                    .w_full()
                    .gap(t.spacing.s2)
                    .pad_xy(t.spacing.s3, t.spacing.s2)
                    .child(
                        row()
                            .w_full()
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
                            .pad_start(1.0)
                            .child(timeline(cx, &ek, steps.clone())),
                    ),
            )
        }
        AgentBody::Error { message } => {
            let mut line = row()
                .key(ek.clone())
                .role(Role::Alert)
                .w_full()
                .min_h(32.0)
                .gap(t.spacing.s2)
                .align(Align::Center)
                .pad_xy(t.spacing.s3, t.spacing.s1)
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

/// A tool call: one row (the kind, the verb, what it was on, the time and the status) that
/// opens on what it did.
fn tool_row<S: 'static>(
    rows: &Rows<S>,
    call: &ToolCall,
    id: &str,
    ek: &str,
    cx: &Cx,
    i: usize,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let write = rows.write;
    let mut head = Disclosure::new(ek.to_string(), call.verb.clone(), call.open)
        .icon(call.detail.glyph())
        .detail(call.target.clone())
        .live(call.status == ToolStatus::Running);
    if let Some(time) = &call.elapsed {
        head = head.trailing(
            text(time.clone())
                .key(format!("{ek}:elapsed"))
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(false),
        );
    }
    let words = rows.words.status(call.status).to_string();
    head = head.trailing(tool_status_mark(cx, ek, call.status, &words));
    let toggle_id = id.to_string();
    let head = head
        .on_press(move |s, _| write(s).toggle(&toggle_id))
        .build(cx)
        .value_text(words)
        .min_h(32.0)
        .radius(t.radii.medium);
    let body = call.open.then(|| {
        col()
            .w_full()
            .gap(t.spacing.s2)
            .pad_edges(weft::Edges {
                top: t.spacing.s1,
                right: 0.0,
                bottom: t.spacing.s2,
                left: 0.0,
            })
            .pad_start(disclosure_gutter(t))
            .pad_end(t.spacing.s3)
            .child(tool_detail(rows, call, ek, cx, i))
    });
    col()
        .w_full()
        .child(head)
        .child(disclosure_body(ek.to_string(), t, body))
}

/// What a tool call did: a command's output and exit code, a file's lines, an edit's diff, a
/// search's hits.
fn tool_detail<S: 'static>(rows: &Rows<S>, call: &ToolCall, ek: &str, cx: &Cx, i: usize) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    match &call.detail {
        ToolDetail::Shell {
            command,
            output,
            exit,
        } => {
            let running = call.status == ToolStatus::Running;
            // The command, then what it wrote: while it runs the newest lines, once it is done
            // all of it, held in height.
            let lines: Vec<&str> = output.lines().collect();
            let from = if running {
                lines.len().saturating_sub(LIVE_TAIL)
            } else {
                0
            };
            let mut shown = format!("$ {command}");
            for line in &lines[from..] {
                shown.push('\n');
                shown.push_str(line);
            }
            let mut out = col().w_full().gap(t.spacing.s2).child(
                CodeBlock::new(format!("{ek}:out"), "", shown)
                    .label(call.target.clone())
                    .max_height(DETAIL_MAX)
                    .build(cx),
            );
            if let Some(code) = exit {
                out = out.child(
                    row().child(
                        Tag::new(format!("{} {code}", rows.words.exit))
                            .key(format!("{ek}:exit"))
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
        } => CodeBlock::new(format!("{ek}:code"), lang.clone(), excerpt.clone())
            .filename(path.clone())
            .line_numbers(true)
            .first_line(*first_line)
            .max_height(DETAIL_MAX)
            .build(cx),
        ToolDetail::Edit { path, diff } => {
            let write = rows.write;
            let shown = diff.aligned(diff.mode()).len().max(1) as f32;
            Diff::new(format!("{ek}:diff"), path.clone(), diff, move |s| {
                write(s).diff_at(i)
            })
            .labels(rows.words.diff.clone())
            .height((shown * DIFF_ROW + t.spacing.s2).min(DETAIL_MAX))
            .build(cx)
        }
        ToolDetail::Search { hits, .. } => {
            let mut list = col()
                .key(format!("{ek}:hits"))
                .role(Role::List)
                .w_full()
                .gap(2.0)
                .pad(t.spacing.s2)
                .fill(c.sunken)
                .radius(t.radii.medium);
            for (n, hit) in hits.iter().enumerate() {
                list = list.child(
                    row()
                        .key(format!("{ek}:hit:{n}"))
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
