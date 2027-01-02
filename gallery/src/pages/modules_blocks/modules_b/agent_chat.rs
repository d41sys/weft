//! AgentChat: a coding agent's chat, playing a scripted session. The script is a list of beats
//! the page's clock steps through, a beat or a few characters at a time, while the page is in
//! view: the prompt, the thinking, a search, a read, an edit with its diff, the plan ticking
//! off, a command that asks first and streams its output, and the answer.

use std::rc::Rc;

use weft::{Builtin, Cx, El, el};
use weft_kit::{
    AgentBody, AgentChat, AgentChatWords, AgentContext, AgentOption, AgentSession, AgentTool,
    Approval, ApprovalChoice, Attachment, Brand, Button, ButtonSize, ButtonVariant,
    ContextAttachment, ContextSegment, ContextWords, DiffLabels, DiffModel, Outgoing,
    ReasoningStep, SearchHit, ServerState, SessionSummary, Suggestion, Tone, ToolCall,
    ToolCallWords, ToolDetail, ToolServer, ToolStatus, TurnStatus,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, demos, readout};

/// The chat's key.
const CHAT: &str = "chat";

/// What the gallery takes from the window's width around the chat's frame.
const CHROME: f32 = 342.0;

/// How often the script steps, in seconds.
const BEAT: f32 = 0.08;

/// How many characters of a streamed text a step adds.
const CHUNK: usize = 7;

const PROMPT: &str =
    "The sidebar should fold to icons below 720 px. Can you do that and keep the tests green?";

const THOUGHT: &str = "The width check lives in the layout pass. Folding means the labels go and the rail keeps its icons; the collapse should ease rather than jump. First find where the sidebar reads the window width, then change the threshold and add a test for the narrow case.";

const PLAN: [&str; 4] = [
    "Find where the sidebar reads the width",
    "Fold to icons under 720 px",
    "Add a test for the narrow window",
    "Run the sidebar tests",
];

const EXCERPT: &str = "pub fn sidebar(s: &State, cx: &Cx) -> El<State> {
    let wide = cx.viewport().w >= 960.0;
    let mut rail = col().w(if wide { 240.0 } else { 64.0 });
    for item in &s.nav {
        rail = rail.child(nav_item(item, wide));
    }
    rail
}";

const EDITED: &str = "pub fn sidebar(s: &State, cx: &Cx) -> El<State> {
    let wide = cx.viewport().w >= FOLD_AT;
    let mut rail = col().w(if wide { 240.0 } else { 64.0 }).animate(ease(cx));
    for item in &s.nav {
        rail = rail.child(nav_item(item, wide));
    }
    rail
}";

const OUTPUT: [&str; 9] = [
    "   Compiling app v0.4.2",
    "    Finished test profile in 3.81s",
    "     Running tests/sidebar.rs",
    "running 4 tests",
    "test folds_below_threshold ... ok",
    "test keeps_icons_when_folded ... ok",
    "test eases_between_widths ... ok",
    "test wide_window_shows_labels ... ok",
    "test result: ok. 4 passed; 0 failed",
];

const ANSWER: &str = "The sidebar now folds to its icons below **720 px**.\n\n- `FOLD_AT` holds the threshold, so it is set in one place.\n- The rail eases between its widths instead of jumping.\n- A new test, `folds_below_threshold`, covers the narrow window.\n\nAll four sidebar tests pass:\n\n```sh\ncargo test -p app sidebar\n```\n";

/// One step of the script.
#[derive(Clone, Copy)]
enum Beat {
    /// The person's prompt.
    User,
    /// The status line says this.
    Status(&'static str),
    /// The thinking streams in.
    Think,
    /// The thinking is done.
    Thought,
    /// The plan, with this many steps done.
    Plan(usize),
    /// A tool call starts.
    Tool(&'static str),
    /// Nothing, for this many steps.
    Pause(u32),
    /// The tool call is done, in this long.
    Done(&'static str, &'static str),
    /// The command asks first: the script waits for the answer.
    Ask,
    /// The command's output streams in, a line a step.
    Output,
    /// The answer streams in.
    Reply,
    /// The turn is over.
    End,
}

const SCRIPT: &[Beat] = &[
    Beat::User,
    Beat::Status("Thinking"),
    Beat::Think,
    Beat::Thought,
    Beat::Plan(0),
    Beat::Status("Searching"),
    Beat::Tool("search"),
    Beat::Pause(6),
    Beat::Done("search", "0.2s"),
    Beat::Status("Reading"),
    Beat::Tool("read"),
    Beat::Pause(5),
    Beat::Done("read", "0.1s"),
    Beat::Plan(1),
    Beat::Status("Editing"),
    Beat::Tool("edit"),
    Beat::Pause(8),
    Beat::Done("edit", "0.4s"),
    Beat::Plan(2),
    Beat::Status("Testing"),
    Beat::Tool("shell"),
    Beat::Ask,
    Beat::Output,
    Beat::Done("shell", "4.1s"),
    Beat::Plan(4),
    Beat::Status("Writing"),
    Beat::Reply,
    Beat::End,
];

/// What the page keeps: the session, where the script is, and the sessions in the list.
pub struct AgentChatState {
    pub chat: AgentSession<App>,
    /// The beat the script is on, and how far into it.
    beat: usize,
    at: usize,
    /// Steps the script has run, for the status line's clock.
    steps: u32,
    playing: bool,
    session: String,
    sent: usize,
    pub note: String,
    /// What the context panel lists; its switches and buttons change it.
    context: Rc<AgentContext>,
}

impl Default for AgentChatState {
    fn default() -> Self {
        // The page opens on the whole session, as the script leaves it: the replay plays it.
        let mut st = AgentChatState::fresh();
        while st.playing {
            if st.chat.approval().is_some() {
                answer(&mut st, ApprovalChoice::Once);
            }
            step(&mut st);
        }
        st.note = "Press Replay".into();
        st
    }
}

impl AgentChatState {
    /// The session before its first beat.
    fn fresh() -> AgentChatState {
        let mut chat = AgentSession::new();
        chat.set_model("opus");
        chat.set_effort("medium");
        AgentChatState {
            chat,
            beat: 0,
            at: 0,
            steps: 0,
            playing: true,
            session: "fold".into(),
            sent: 0,
            note: String::new(),
            context: Rc::new(context()),
        }
    }
}

fn ac(s: &mut App) -> &mut AgentChatState {
    &mut st(s).agent_chat
}

fn chat_of(s: &App) -> &AgentSession<App> {
    &s.modules_blocks.modules_b.agent_chat.chat
}

fn chat_mut(s: &mut App) -> &mut AgentSession<App> {
    &mut ac(s).chat
}

/// The first `n` characters of `words` and the rest, cut on a character.
fn cut(words: &str, n: usize) -> usize {
    words.char_indices().nth(n).map_or(words.len(), |(i, _)| i)
}

fn plan(done: usize) -> Vec<ReasoningStep> {
    PLAN.iter()
        .enumerate()
        .map(|(i, step)| match i {
            i if i < done => ReasoningStep::done(*step),
            i if i == done => ReasoningStep::active(*step),
            _ => ReasoningStep::pending(*step),
        })
        .collect()
}

fn tool(id: &str) -> ToolCall {
    match id {
        "search" => ToolCall::new(
            "Searched",
            "viewport().w",
            ToolDetail::Search {
                query: "viewport().w".into(),
                hits: vec![
                    SearchHit::new(
                        "src/sidebar.rs",
                        2,
                        "    let wide = cx.viewport().w >= 960.0;",
                    ),
                    SearchHit::new("src/toolbar.rs", 14, "    if cx.viewport().w < 600.0 {"),
                    SearchHit::new(
                        "src/editor/split.rs",
                        88,
                        "        let w = cx.viewport().w * ratio;",
                    ),
                ],
            },
        ),
        "read" => ToolCall::new(
            "Read",
            "src/sidebar.rs · 1–8",
            ToolDetail::Read {
                path: "src/sidebar.rs".into(),
                lang: "rust".into(),
                first_line: 1,
                excerpt: EXCERPT.into(),
            },
        ),
        "edit" => ToolCall::new(
            "Edited",
            "src/sidebar.rs",
            ToolDetail::Edit {
                path: "src/sidebar.rs".into(),
                diff: DiffModel::new(EXCERPT, EDITED).language("rust"),
            },
        ),
        _ => ToolCall::new(
            "Ran",
            "cargo test -p app sidebar",
            ToolDetail::Shell {
                command: "cargo test -p app sidebar".into(),
                output: String::new(),
                exit: None,
            },
        ),
    }
}

fn status(st: &mut AgentChatState, verb: &str) {
    let secs = st.steps as f32 * BEAT;
    st.chat
        .set_status(TurnStatus::new(verb, format!("{secs:.0}s")));
}

/// One step of the script.
fn step(st: &mut AgentChatState) {
    let Some(&beat) = SCRIPT.get(st.beat) else {
        st.playing = false;
        return;
    };
    st.steps += 1;
    let verb = st.chat.status().map(|s| s.verb.clone());
    if let Some(verb) = verb {
        status(st, &verb);
    }
    let mut next = true;
    match beat {
        Beat::User => {
            let msg = Outgoing {
                text: PROMPT.into(),
                marks: Vec::new(),
                attachments: vec![Attachment::new("a1", "sidebar.rs")],
            };
            st.chat.user("prompt", &msg);
        }
        Beat::Status(verb) => status(st, verb),
        Beat::Think => {
            let end = cut(THOUGHT, st.at + CHUNK);
            st.chat.push(
                "think",
                AgentBody::Thinking {
                    summary: "Thinking".into(),
                    text: THOUGHT[..end].into(),
                    running: true,
                    open: true,
                },
            );
            st.at = THOUGHT[..end].chars().count();
            next = end == THOUGHT.len();
        }
        Beat::Thought => {
            if let Some(AgentBody::Thinking {
                summary,
                running,
                open,
                ..
            }) = st.chat.get_mut("think")
            {
                *summary = "Thought for 2s".into();
                *running = false;
                *open = false;
            }
        }
        Beat::Plan(done) => st.chat.push("plan", AgentBody::Plan { steps: plan(done) }),
        Beat::Tool(id) => st.chat.push(id, AgentBody::Tool(Box::new(tool(id)))),
        Beat::Pause(n) => {
            st.at += 1;
            next = st.at >= n as usize;
        }
        Beat::Done(id, took) => {
            if let Some(call) = st.chat.tool_mut(id) {
                call.status = ToolStatus::Done;
                call.elapsed = Some(took.into());
                if let ToolDetail::Shell { exit, .. } = &mut call.detail {
                    *exit = Some(0);
                }
            }
        }
        Beat::Ask => {
            if let Some(call) = st.chat.tool_mut("shell") {
                call.open = true;
            }
            st.chat.ask(Approval::new(
                "shell",
                "Run this command?",
                "cargo test -p app sidebar",
            ));
        }
        Beat::Output => {
            if let Some(ToolCall {
                detail: ToolDetail::Shell { output, .. },
                ..
            }) = st.chat.tool_mut("shell")
            {
                if !output.is_empty() {
                    output.push('\n');
                }
                output.push_str(OUTPUT[st.at]);
            }
            st.at += 1;
            next = st.at == OUTPUT.len();
        }
        Beat::Reply => {
            if st.at == 0 {
                st.chat.begin_reply("answer");
            }
            let from = cut(ANSWER, st.at);
            let to = cut(ANSWER, st.at + CHUNK);
            st.chat.stream("answer", &ANSWER[from..to]);
            st.at += CHUNK;
            next = to == ANSWER.len();
        }
        Beat::End => {
            st.chat.finish_reply("answer");
            st.chat.end_turn();
            st.playing = false;
            if let Some(msg) = st.chat.take_queued() {
                reply_to(st, &msg);
            }
        }
    }
    if next {
        st.beat += 1;
        st.at = 0;
    }
}

/// The person answered the command's question.
fn answer(st: &mut AgentChatState, choice: ApprovalChoice) {
    match choice {
        ApprovalChoice::Once | ApprovalChoice::Always => {
            if let Some(call) = st.chat.tool_mut("shell") {
                call.status = ToolStatus::Running;
            }
            st.note = if choice == ApprovalChoice::Always {
                "Allowed from now on".into()
            } else {
                "Allowed once".into()
            };
        }
        ApprovalChoice::Deny => {
            st.chat.end_turn();
            st.chat.push(
                "denied",
                AgentBody::Error {
                    message: "The test run was denied, so the change is not checked.".into(),
                },
            );
            st.playing = false;
            st.note = "Denied".into();
        }
    }
}

/// A message sent after the turn: the demo answers it at once.
fn reply_to(st: &mut AgentChatState, msg: &Outgoing) {
    st.sent += 1;
    let n = st.sent;
    st.chat.user(format!("sent-{n}"), msg);
    answer_sent(st, &format!("reply-{n}"));
}

/// The demo's answer to any message, as the reply `id`.
fn answer_sent(st: &mut AgentChatState, id: &str) {
    st.chat.begin_reply(id);
    st.chat.stream(
        id,
        "This page plays a script, so it cannot act on that, but the message is in the transcript.",
    );
    st.chat.finish_reply(id);
}

fn words() -> AgentChatWords {
    AgentChatWords {
        transcript: "Conversation".into(),
        composer: "Message".into(),
        placeholder: "Ask, or type / for commands and @ for files".into(),
        send: "Send".into(),
        stop: "Stop".into(),
        stop_key: "esc".into(),
        queued: "Queued".into(),
        remove: "Remove".into(),
        suggestions: "Suggestions".into(),
        no_match: "Nothing matches".into(),
        attach: "Attach a file".into(),
        allow_once: "Allow once".into(),
        always_allow: "Always allow".into(),
        deny: "Deny".into(),
        rest: "Show the rest".into(),
        retry: "Retry".into(),
        latest: "Jump to latest".into(),
        sessions: "Sessions".into(),
        new_session: "New session".into(),
        plan: "Plan".into(),
        user: "You said".into(),
        reply: "Reply".into(),
        replied: "Reply finished".into(),
        tool: ToolCallWords {
            waiting: "Waiting".into(),
            running: "Running".into(),
            done: "Done".into(),
            failed: "Failed".into(),
            cancelled: "Cancelled".into(),
            exit: "exit".into(),
            copy: "Copy output".into(),
            earlier: Rc::new(|n| format!("{n} earlier lines")),
            diff: DiffLabels {
                added: "Added".into(),
                removed: "Removed".into(),
                unchanged: "Unchanged".into(),
                comment: Rc::new(|n| format!("{n} comments")),
                folded: Rc::new(|n| format!("{n} unchanged lines")),
            },
            ..ToolCallWords::default()
        },
        context: ContextWords {
            title: "Context".into(),
            close: "Close".into(),
            window: "Context window".into(),
            files: "Files".into(),
            tools: "Tools".into(),
            servers: "MCP servers".into(),
            memory: "Memory".into(),
            empty: "None yet".into(),
            connected: "Connected".into(),
            connecting: "Connecting".into(),
            disconnected: "Off".into(),
            failed: "Failed".into(),
            connect: "Connect".into(),
            disconnect: "Disconnect".into(),
            tool_count: Rc::new(|n| {
                if n == 1 {
                    "1 tool".into()
                } else {
                    format!("{n} tools")
                }
            }),
        },
    }
}

/// What the context panel lists in the demo.
fn context() -> AgentContext {
    AgentContext {
        parts: vec![
            ContextSegment::new("System", 6_200, Tone::Neutral),
            ContextSegment::new("Tools", 9_800, Tone::Accent),
            ContextSegment::new("Files", 14_600, Tone::Success),
            ContextSegment::new("Conversation", 17_600, Tone::Warning),
        ],
        files: vec![
            ContextAttachment::new("sidebar", "src/sidebar.rs", 8_400),
            ContextAttachment::new("tests", "tests/sidebar.rs", 6_200),
        ],
        tools: vec![
            AgentTool::new("read", "Read files").detail("Built in"),
            AgentTool::new("edit", "Edit files").detail("Built in"),
            AgentTool::new("shell", "Run commands").detail("Asks first"),
            AgentTool::new("web", "Fetch pages")
                .detail("Built in")
                .enabled(false),
        ],
        servers: vec![
            ToolServer::new("git", "git", ServerState::Connected, 12),
            ToolServer::new("issues", "issue-tracker", ServerState::Failed, 0),
            ToolServer::new("docs", "docs-search", ServerState::Disconnected, 3).enabled(false),
        ],
        notes: vec![
            "Run the sidebar tests before saying a change is done.".into(),
            "Keep thresholds in named constants.".into(),
        ],
    }
}

fn sessions() -> [SessionSummary; 4] {
    [
        SessionSummary::new("fold", "Fold the sidebar on narrow windows", "now"),
        SessionSummary::new("cache", "Cache the font atlas between runs", "2h"),
        SessionSummary::new("flaky", "Find the flaky resize test", "yesterday"),
        SessionSummary::new("docs", "Write the theming guide", "Mon"),
    ]
}

pub fn agent_chat(s: &App, cx: &Cx) -> El<App> {
    let a = &s.modules_blocks.modules_b.agent_chat;
    let commands = [
        ("test", "Run the tests", Builtin::FlaskConical),
        ("review", "Review the changes", Builtin::Eye),
        (
            "compact",
            "Summarize the session to free context",
            Builtin::Shrink,
        ),
        ("clear", "Start over", Builtin::Trash),
    ]
    .map(|(name, what, glyph)| {
        Suggestion::new(format!("/{name}"))
            .detail(what)
            .icon(glyph)
            .text(format!("/{name} "))
    });
    let files = [
        "src/sidebar.rs",
        "src/toolbar.rs",
        "src/editor/split.rs",
        "tests/sidebar.rs",
    ]
    .map(|path| Suggestion::new(path).icon(Builtin::File).mark("file", path));
    let chat = AgentChat::new(CHAT, words(), chat_of, chat_mut)
        .models([
            AgentOption::new("opus", "Opus")
                .detail("Best for hard changes")
                .mark(Brand::Anthropic),
            AgentOption::new("gpt", "GPT")
                .detail("Strong all-round")
                .mark(Brand::OpenAi),
            AgentOption::new("gemini", "Gemini Pro")
                .detail("Long context")
                .mark(Brand::GoogleGemini),
            AgentOption::new("mistral", "Mistral Large")
                .detail("Fast tools")
                .mark(Brand::MistralAi),
            AgentOption::new("grok", "Grok")
                .detail("Quick answers")
                .mark(Brand::XAi),
            AgentOption::new("deepseek", "DeepSeek")
                .detail("Open weights")
                .mark(Brand::DeepSeek),
            AgentOption::new("llama", "Llama")
                .detail("Open weights")
                .mark(Brand::Meta),
            AgentOption::new("local", "Local")
                .detail("On this machine")
                .mark(Brand::Ollama),
        ])
        .efforts([
            AgentOption::new("low", "Low effort"),
            AgentOption::new("medium", "Medium effort"),
            AgentOption::new("high", "High effort"),
        ])
        .commands(commands)
        .files(files)
        .usage("Context", 48_200, 200_000)
        .sessions(sessions(), a.session.clone())
        .on_send(|s: &mut App, _, msg| reply_to(ac(s), &msg))
        .on_stop(|s: &mut App, _| {
            let st = ac(s);
            st.chat.end_turn();
            st.playing = false;
            st.note = "Stopped".into();
        })
        .on_approval(|s: &mut App, _, _, choice| answer(ac(s), choice))
        .on_retry(|s: &mut App, _, _| {
            let st = ac(s);
            st.beat = SCRIPT
                .iter()
                .position(|b| matches!(b, Beat::Ask))
                .unwrap_or(0);
            st.at = 0;
            st.playing = true;
            st.chat.set_status(TurnStatus::new("Testing", "0s"));
            step(st);
        })
        .on_copy_reply("Copy reply", |s: &mut App, a, id| {
            if let Some(AgentBody::Reply { text, .. }) = chat_of(s).get(&id) {
                a.copy(text.plain_text());
                ac(s).note = "Copied the reply".into();
            }
        })
        .on_regenerate("Regenerate", |s: &mut App, _, id| {
            let st = ac(s);
            if st.playing {
                return;
            }
            if id == "answer" {
                // The script streams its answer again, in the same place.
                st.beat = SCRIPT
                    .iter()
                    .position(|b| matches!(b, Beat::Reply))
                    .unwrap_or(0);
                st.at = 0;
                st.playing = true;
                st.chat.set_status(TurnStatus::new("Writing", "0s"));
            } else {
                answer_sent(st, &id);
            }
            st.note = "Writing the reply again".into();
        })
        .on_attach(|s: &mut App, _| {
            let n = chat_of(s).composer().attachments().len() + 1;
            chat_mut(s)
                .composer_mut()
                .attach(Attachment::new(format!("f{n}"), format!("notes-{n}.md")));
        })
        .on_model(|s: &mut App, _, id| ac(s).note = format!("Model: {id}"))
        .on_effort(|s: &mut App, _, id| ac(s).note = format!("Effort: {id}"))
        .context(Rc::clone(&a.context))
        .on_tool(|s: &mut App, _, id, on| {
            let st = ac(s);
            let ctx = Rc::make_mut(&mut st.context);
            if let Some(tool) = ctx.tools.iter_mut().find(|t| t.id == id) {
                tool.enabled = on;
            }
            st.note = format!("Tool {id}: {}", if on { "on" } else { "off" });
        })
        .on_server(|s: &mut App, _, id, on| {
            let st = ac(s);
            let ctx = Rc::make_mut(&mut st.context);
            if let Some(server) = ctx.servers.iter_mut().find(|x| x.id == id) {
                server.enabled = on;
            }
            st.note = format!("Server {id}: {}", if on { "on" } else { "off" });
        })
        .on_connect(|s: &mut App, _, id, connect| {
            let st = ac(s);
            let ctx = Rc::make_mut(&mut st.context);
            if let Some(server) = ctx.servers.iter_mut().find(|x| x.id == id) {
                server.state = if connect {
                    ServerState::Connected
                } else {
                    ServerState::Disconnected
                };
            }
            st.note = format!(
                "Server {id}: {}",
                if connect { "connected" } else { "disconnected" }
            );
        })
        .on_session(|s: &mut App, _, id| {
            let st = ac(s);
            if id == "fold" {
                *st = AgentChatState::default();
            } else {
                st.chat.clear();
                st.playing = false;
                let title = sessions()
                    .into_iter()
                    .find(|x| x.id == id)
                    .map(|x| x.title)
                    .unwrap_or_default();
                reply_to(
                    st,
                    &Outgoing {
                        text: title,
                        marks: Vec::new(),
                        attachments: Vec::new(),
                    },
                );
                st.session = id;
            }
        })
        .on_new_session(|s: &mut App, _| {
            let st = ac(s);
            st.chat.clear();
            st.playing = false;
            st.session = String::new();
            st.note = "New session".into();
        })
        .on_remove_file(|s: &mut App, _, id| {
            let st = ac(s);
            let ctx = std::rc::Rc::make_mut(&mut st.context);
            ctx.files.retain(|f| f.id != id);
            st.note = format!("Removed {id} from context");
        })
        .on_compact("Compact", |s: &mut App, _| {
            let st = ac(s);
            let ctx = std::rc::Rc::make_mut(&mut st.context);
            for part in &mut ctx.parts {
                part.tokens = (part.tokens / 2).max(1_000);
            }
            st.note = "Compacted context window".into();
        })
        .starters([
            "Summarize this module",
            "Explain the layout pass",
            "Find unused exports",
        ])
        // The frame's width: the window less the gallery's sidebar, gaps and the example's
        // padding (a little more when the sidebar folds away, which only keeps the panel over).
        .width_hint(cx.size().0 - CHROME)
        .build(s, cx);
    let t = cx.theme();
    let mut frame = weft::col()
        .key("agent-chat-frame")
        .w_full()
        .h(600.0)
        .radius(t.radii.large)
        .border(1.0, t.colors.line)
        .clip()
        .child(chat);
    if a.playing && a.chat.approval().is_none() {
        // The clock runs only while the script plays and the page can be seen.
        frame = frame.child(
            el().key("agent-chat-clock")
                .on_visible_interval_with(BEAT, |s: &mut App, _| step(ac(s))),
        );
    }
    let live = weft::col()
        .w_full()
        .gap(t.spacing.s3)
        .child(
            demos(cx).children([
                Button::new("agent-chat-replay", "Replay")
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Small)
                    .icon(Builtin::RotateCcw)
                    .on_press(|s: &mut App, _| *ac(s) = AgentChatState::fresh())
                    .build(cx),
                readout(cx, "agent-chat-readout", a.note.clone()),
            ]),
        )
        .child(frame);
    DocPage::of("agent-chat")
        .example(
            Example::new("agent-chat-live", "A live session", live)
                .description("Replay plays a session: the prompt, the thinking, a search, a read, an edit with its diff, the plan ticking off, a command that asks first and streams its output, and the answer streaming in. Each tool call is one row that opens; Enter while a turn runs queues the message.")
                .code(
                    r#"AgentChat::new("chat", words, |s| &s.session, |s| &mut s.session)
    .models(models)
    .efforts(efforts)
    .commands(commands) // `/` at the start of a line
    .files(files)       // `@`
    .usage("Context", used, 200_000)
    .sessions(sessions, current)
    .on_send(|s, _, msg| s.agent.send(msg))
    .on_stop(|s, _| s.agent.stop())
    .on_approval(|s, _, asked, choice| s.agent.answer(asked, choice))
    .on_copy_reply("Copy reply", |s, a, id| a.copy(s.agent.words(&id)))
    .on_regenerate("Regenerate", |s, _, id| s.agent.again(&id))
    .build(s, cx)

// As the agent works:
s.session.begin_reply("r1");
s.session.stream("r1", token); // shapes only the text it changed
s.session.ask(Approval::new("t3", "Run this command?", command));"#,
                )
                .note("The approval shows over the composer, which keeps the focus; Shift+Tab from the composer goes back to the prompt, where 1, 2 and 3 answer it and Escape denies. A key in the prompt's first moment is dropped. Escape elsewhere in the chat stops the turn.")
                .note("The transcript is a virtual list of keyed rows: a long session costs what the rows in view cost."),
        )
        .build(s, cx)
}
