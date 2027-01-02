//! One conversation: its transcript, as the agent's updates make it.

use std::collections::{HashMap, VecDeque};
use std::path::Path;

use serde_json::Value;
use weft::kit::{
    AgentBody, AgentSession, Approval, Outgoing, ReasoningStep, ToolStatus, TurnStatus,
};
use weft::md::Markdown;

use crate::chat::Chat;
use crate::{tool, words};

/// A question the agent waits on: what to answer it with, and how it is asked here.
pub struct Ask {
    /// The id of the request the answer goes to.
    pub request: Value,
    /// What may be answered: the id of each, and its kind (`allow_once`).
    pub options: Vec<(String, String)>,
    shown: Approval,
}

/// What the words that stream in now are part of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    User,
    Thought,
    Reply,
}

/// A conversation.
pub struct Talk {
    /// Its number among those opened since the app started.
    pub no: u64,
    /// What the agent calls it; `None` until the agent has made it.
    pub id: Option<String>,
    /// What it is about.
    pub title: String,
    /// When it last changed, in seconds since 1970.
    pub updated: Option<i64>,
    /// What the chat shows.
    pub session: AgentSession<Chat>,
    /// The agent's process has it open and can be asked something in it.
    pub open: bool,
    /// The process was asked to open it.
    pub opening: bool,
    /// What it holds comes in again, as it was: nothing of it is news.
    pub replaying: bool,
    /// A message that waits for the conversation to be open.
    pub waiting: Option<Outgoing>,
    /// The message of the last turn, for trying again.
    pub prompt: Option<Outgoing>,
    /// The questions that wait, the one shown first.
    pub asks: VecDeque<Ask>,
    /// The tokens of the context window in use, of how many.
    pub usage: Option<(u32, u32)>,
    /// When the turn that runs began.
    turn: Option<f64>,
    verb: &'static str,
    /// What streams in: the part, the agent's id of its message, the entry and when it began.
    stream: Option<(Part, String, String, f64)>,
    /// When each call that runs began.
    calls: HashMap<String, f64>,
    /// The entry of this turn's plan.
    plan: Option<String>,
    entries: u64,
}

impl Talk {
    /// An empty conversation.
    pub fn new(no: u64) -> Talk {
        Talk {
            no,
            id: None,
            title: String::new(),
            updated: None,
            session: AgentSession::new().numbered(no),
            open: false,
            opening: false,
            replaying: false,
            waiting: None,
            prompt: None,
            asks: VecDeque::new(),
            usage: None,
            turn: None,
            verb: "",
            stream: None,
            calls: HashMap::new(),
            plan: None,
            entries: 0,
        }
    }

    /// Whether a turn runs.
    pub fn running(&self) -> bool {
        self.turn.is_some()
    }

    fn entry(&mut self) -> String {
        self.entries += 1;
        format!("e{}", self.entries)
    }

    /// The person said `message`: a turn begins.
    pub fn begin(&mut self, message: &Outgoing, now: f64) {
        let id = self.entry();
        self.session.user(id, message);
        self.retry(message, now);
    }

    /// A turn begins with `message`, which is in the transcript already.
    pub fn retry(&mut self, message: &Outgoing, now: f64) {
        self.prompt = Some(message.clone());
        self.plan = None;
        self.turn = Some(now);
        self.says("Thinking", now);
    }

    /// The turn is over. `trouble` is what went wrong, if something did.
    pub fn end(&mut self, trouble: Option<&str>, now: f64) {
        self.settle(now);
        self.session.end_turn();
        self.turn = None;
        self.asks.clear();
        self.calls.clear();
        if let Some(message) = trouble {
            self.fault(message);
        }
    }

    /// Something went wrong.
    pub fn fault(&mut self, message: &str) {
        let id = self.entry();
        self.session.push(
            id,
            AgentBody::Error {
                message: message.to_string(),
            },
        );
    }

    /// The person stopped the turn. It is over when the agent says so.
    pub fn stop(&mut self, now: f64) {
        self.settle(now);
        self.session.end_turn();
        self.asks.clear();
        self.says("Stopping", now);
    }

    /// What the turn does now.
    fn says(&mut self, verb: &'static str, now: f64) {
        self.verb = verb;
        self.tick(now);
    }

    /// Brings the status of the turn up to the time.
    pub fn tick(&mut self, now: f64) {
        if let Some(began) = self.turn {
            let verb = if self.asks.is_empty() {
                self.verb
            } else {
                "Waiting for you"
            };
            self.session
                .set_status(TurnStatus::new(verb, words::lasted(now - began)));
        }
    }

    /// What streamed in is whole.
    fn settle(&mut self, now: f64) {
        let Some((part, _, entry, began)) = self.stream.take() else {
            return;
        };
        if part == Part::Reply {
            self.session.finish_reply(&entry);
        }
        if let Some(AgentBody::Thinking {
            summary, running, ..
        }) = self.session.get_mut(&entry)
        {
            *running = false;
            *summary = if self.replaying {
                "Thought".to_string()
            } else {
                format!("Thought for {}", words::lasted((now - began).max(1.0)))
            };
        }
    }

    /// More of a message of the agent, or of the person when the conversation is replayed.
    fn streams(&mut self, part: Part, update: &Value, now: f64) {
        let Some(more) = update["content"]["text"].as_str() else {
            return;
        };
        let message = update["messageId"].as_str().unwrap_or_default();
        let goes_on = self
            .stream
            .as_ref()
            .is_some_and(|(p, m, ..)| *p == part && m == message);
        if !goes_on {
            if more.trim().is_empty() {
                return;
            }
            self.settle(now);
            let id = self.entry();
            let body = match part {
                Part::User => AgentBody::User {
                    text: String::new(),
                    attachments: Vec::new(),
                },
                Part::Thought => AgentBody::Thinking {
                    summary: "Thinking".to_string(),
                    text: String::new(),
                    running: !self.replaying,
                    open: false,
                },
                Part::Reply => AgentBody::Reply {
                    text: Box::new(
                        Markdown::new()
                            .key(format!("{id}:md"))
                            .reveal(!self.replaying)
                            .open_links(),
                    ),
                    streaming: !self.replaying,
                },
            };
            self.session.push(id.clone(), body);
            self.stream = Some((part, message.to_string(), id, now));
        }
        let Some((.., entry, _)) = &self.stream else {
            return;
        };
        match self.session.get_mut(entry) {
            Some(AgentBody::User { text, .. } | AgentBody::Thinking { text, .. }) => {
                text.push_str(more);
            }
            Some(AgentBody::Reply { text, .. }) => text.push_str(more),
            _ => {}
        }
    }

    /// Takes in an update of the agent about this conversation.
    pub fn update(&mut self, update: &Value, folder: &Path, now: f64) {
        match update["sessionUpdate"].as_str().unwrap_or_default() {
            // The person's own words are in the transcript from when they were sent.
            "user_message_chunk" if self.replaying => self.streams(Part::User, update, now),
            "agent_thought_chunk" => {
                self.says("Thinking", now);
                self.streams(Part::Thought, update, now);
            }
            "agent_message_chunk" => {
                self.says("Writing", now);
                self.streams(Part::Reply, update, now);
            }
            "tool_call" => self.called(update, folder, now),
            "tool_call_update" => self.call_changed(update, folder, now),
            "plan" => self.planned(update),
            "usage_update" => {
                let tokens = |key: &str| {
                    u32::try_from(update[key].as_u64().unwrap_or(0)).unwrap_or(u32::MAX)
                };
                self.usage = Some((tokens("used"), tokens("size")));
            }
            "session_info_update" => {
                if let Some(title) = update["title"].as_str() {
                    self.title = words::title(title);
                }
                if let Some(at) = update["updatedAt"].as_str().and_then(words::seconds) {
                    self.updated = Some(at);
                }
            }
            _ => {}
        }
    }

    fn called(&mut self, call: &Value, folder: &Path, now: f64) {
        // What keeps the plan is seen as the plan.
        let Some(id) = call["toolCallId"]
            .as_str()
            .filter(|_| call["kind"] != "think")
        else {
            return;
        };
        self.settle(now);
        self.says(
            tool::verbs(call["kind"].as_str().unwrap_or_default()).0,
            now,
        );
        self.calls.insert(id.to_string(), now);
        let row = tool::started(call, folder);
        self.session.push(id, AgentBody::Tool(Box::new(row)));
    }

    fn call_changed(&mut self, call: &Value, folder: &Path, now: f64) {
        let id = call["toolCallId"].as_str().unwrap_or_default();
        let Some(row) = self.session.tool_mut(id) else {
            return;
        };
        if !tool::update(row, call, folder) {
            return;
        }
        if let Some(began) = self.calls.remove(id).filter(|_| !self.replaying) {
            row.elapsed = Some(words::took(now - began));
        }
        self.says("Thinking", now);
    }

    fn planned(&mut self, update: &Value) {
        let steps = update["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|step| {
                let words = step["content"].as_str().unwrap_or_default();
                match step["status"].as_str() {
                    Some("completed") => ReasoningStep::done(words),
                    Some("in_progress") => ReasoningStep::active(words),
                    _ => ReasoningStep::pending(words),
                }
            })
            .collect::<Vec<_>>();
        if steps.is_empty() {
            return;
        }
        let id = match self.plan.take() {
            Some(id) => id,
            None => self.entry(),
        };
        self.session.push(id.clone(), AgentBody::Plan { steps });
        self.plan = Some(id);
    }

    /// The agent asks before it runs a call.
    pub fn ask(&mut self, request: Value, params: &Value, folder: &Path, now: f64) {
        let call = &params["toolCall"];
        let id = call["toolCallId"].as_str().unwrap_or_default();
        if self.session.get(id).is_none() {
            self.called(call, folder, now);
        }
        let options = params["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|o| {
                Some((
                    o["optionId"].as_str()?.to_string(),
                    o["kind"].as_str()?.to_string(),
                ))
            })
            .collect();
        let shown = Approval::new(
            id,
            tool::question(call["kind"].as_str().unwrap_or_default()),
            tool::target(call, folder),
        );
        self.asks.push_back(Ask {
            request,
            options,
            shown,
        });
        if self.asks.len() == 1 {
            self.ask_next(now);
        }
    }

    /// Shows the question that waits first, if one does.
    pub fn ask_next(&mut self, now: f64) {
        if let Some(ask) = self.asks.front() {
            self.session.ask(ask.shown.clone());
        }
        self.tick(now);
    }

    /// Takes back the question of `request`, if it is one of this conversation's.
    pub fn withdraw(&mut self, request: &Value, now: f64) -> bool {
        let Some(i) = self.asks.iter().position(|ask| ask.request == *request) else {
            return false;
        };
        let Some(ask) = self.asks.remove(i) else {
            return false;
        };
        if let Some(row) = self.session.tool_mut(&ask.shown.tool) {
            row.status = ToolStatus::Cancelled;
        }
        if i == 0 {
            self.session.take_back();
            self.ask_next(now);
        }
        true
    }

    /// The person answered the question about the call `id`.
    pub fn answered(&mut self, id: &str, allowed: bool) -> Option<Ask> {
        if let Some(row) = self.session.tool_mut(id) {
            row.status = if allowed {
                ToolStatus::Running
            } else {
                ToolStatus::Cancelled
            };
        }
        self.asks.pop_front()
    }
}
