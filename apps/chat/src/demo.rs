//! What answers when there is no window: an agent whose every message is written here, in the
//! shapes `omp acp` has.

use std::collections::VecDeque;

use serde_json::{Value, json};

/// How often it says something, in seconds.
pub const BEAT: f32 = 0.05;

/// The folder it works in.
pub const FOLDER: &str = "/work";

/// The questions it asks, by their number: to change the file, and to run the test.
pub const EDIT: u64 = 0;
/// See [`EDIT`].
pub const TEST: u64 = 1;

const ANSWER: &str = "`total` skipped the last item: the range ended one short.\n\n- The loop now goes over **every** price.\n- The test passes.\n\n```rust\nfor price in prices {\n    sum += price;\n}\n```\n\n| Prices | Before | After |\n|---|---|---|\n| 1, 2, 3 | 3 | 6 |\n";

const KEPT: [(&str, &str, &str); 3] = [
    ("trip", "Plan three days in Hue", "2027-01-01T16:10:00Z"),
    ("letter", "A letter to the landlord", "2026-12-31T09:00:00Z"),
    ("sort", "Why merge sort is stable", "2026-12-28T09:00:00Z"),
];

/// The agent: what it heard, and what it is about to say.
#[derive(Default)]
pub struct Demo {
    /// Every message it was sent.
    pub heard: Vec<Value>,
    says: VecDeque<Value>,
    /// The seconds it has talked for.
    pub clock: f64,
    /// The turn that waits for the person's answer.
    turn: Option<Value>,
}

impl Demo {
    /// The day it is, in seconds since 1970: 2027-01-01, 18:00.
    pub const DATE: i64 = 1_798_826_400;

    /// An agent that has said nothing.
    pub fn new() -> Demo {
        Demo::default()
    }

    /// Whether it has more to say.
    pub fn goes_on(&self) -> bool {
        !self.says.is_empty()
    }

    /// What it says next.
    pub fn next(&mut self) -> Option<Value> {
        self.clock += f64::from(BEAT);
        self.says.pop_front()
    }

    /// It hangs: what it was about to say is not said.
    #[cfg(test)]
    pub fn forget(&mut self) {
        self.says.clear();
    }

    fn result(&mut self, id: &Value, result: Value) {
        self.says.push_back(json!({"id": id, "result": result}));
    }

    fn update(&mut self, session: &str, kind: &str, mut update: Value) {
        update["sessionUpdate"] = kind.into();
        self.says.push_back(json!({
            "method": "session/update",
            "params": {"sessionId": session, "update": update},
        }));
    }

    fn words(&mut self, session: &str, kind: &str, message: &str, words: &str) {
        self.update(
            session,
            kind,
            json!({"messageId": message, "content": {"type": "text", "text": words}}),
        );
    }

    /// Takes in a message and lines up what it says to it.
    pub fn hear(&mut self, message: Value) {
        let id = message["id"].clone();
        let params = &message["params"];
        let session = params["sessionId"].as_str().unwrap_or("fix").to_string();
        match message["method"].as_str().unwrap_or_default() {
            "initialize" => self.result(&id, json!({"protocolVersion": 1})),
            "session/list" => {
                let kept: Vec<Value> = KEPT
                    .iter()
                    .map(
                        |(id, title, at)| json!({"sessionId": id, "title": title, "updatedAt": at}),
                    )
                    .collect();
                self.result(&id, json!({"sessions": kept}));
            }
            "session/new" => {
                self.result(
                    &id,
                    json!({"sessionId": session, "configOptions": settings(OPUS)}),
                );
                self.update(
                    &session,
                    "available_commands_update",
                    json!({"availableCommands": [
                        {"name": "plan", "description": "Plan before doing"},
                        {"name": "compact", "description": "Shorten what the agent remembers"},
                    ]}),
                );
            }
            "session/set_config_option" => {
                let model = params["value"].as_str().unwrap_or(SONNET).to_string();
                self.result(&id, json!({"configOptions": settings(&model)}));
            }
            "session/resume" => self.result(&id, json!({"configOptions": settings(SONNET)})),
            "session/load" => {
                self.words(
                    &session,
                    "user_message_chunk",
                    "u1",
                    "Is merge sort stable?",
                );
                self.words(
                    &session,
                    "agent_thought_chunk",
                    "a1",
                    "Equal keys: who goes first?",
                );
                self.words(
                    &session,
                    "agent_message_chunk",
                    "a2",
                    "Yes. When two keys are equal it takes the one from the **left** half first.",
                );
                self.result(&id, json!({"configOptions": settings(OPUS)}));
            }
            "session/prompt" => self.work(&session, id),
            "session/cancel" => {
                self.says.clear();
                if let Some(turn) = self.turn.take() {
                    self.result(&turn, json!({"stopReason": "cancelled"}));
                }
            }
            // The answer to what it asked.
            "" if id == EDIT && self.turn.is_some() => self.test("fix"),
            "" => self.finish("fix"),
            _ => {}
        }
        self.heard.push(message);
    }

    /// A turn: it thinks, looks, and asks before it changes a file.
    fn work(&mut self, session: &str, turn: Value) {
        for words in [
            "The sum is too small ",
            "when there is more than one price. ",
            "Look at the loop first.",
        ] {
            self.words(session, "agent_thought_chunk", "t1", words);
        }
        self.update(session, "plan", steps("in_progress", "pending"));
        self.update(
            session,
            "tool_call",
            json!({"toolCallId": "read", "kind": "read", "title": "read: src/total.rs",
                "status": "pending", "rawInput": {"path": "src/total.rs"}}),
        );
        self.update(
            session,
            "tool_call_update",
            json!({"toolCallId": "read", "status": "completed", "rawOutput": {
                "content": [{"type": "text", "text": OLD}],
                "details": {"displayContent": {"text": OLD, "startLine": 1}}}}),
        );
        self.update(
            session,
            "tool_call",
            json!({"toolCallId": "edit", "kind": "edit", "title": "edit", "status": "pending",
                "rawInput": {"input": CHANGE}}),
        );
        self.asks(
            session,
            EDIT,
            json!({"toolCallId": "edit", "status": "pending", "rawInput": {"input": CHANGE},
                "locations": [{"path": "/work/src/total.rs"}]}),
        );
        self.turn = Some(turn);
    }

    /// It asks whether a call may run.
    fn asks(&mut self, session: &str, question: u64, call: Value) {
        self.says.push_back(json!({
            "id": question,
            "method": "session/request_permission",
            "params": {"sessionId": session, "toolCall": call, "options": [
                {"optionId": "once", "name": "Allow once", "kind": "allow_once"},
                {"optionId": "always", "name": "Always allow", "kind": "allow_always"},
                {"optionId": "no", "name": "Reject", "kind": "reject_once"},
            ]},
        }));
    }

    /// The file is changed, and it asks to run the test.
    fn test(&mut self, session: &str) {
        self.update(
            session,
            "tool_call_update",
            json!({"toolCallId": "edit", "status": "completed", "content": [
                {"type": "diff", "path": "/work/src/total.rs", "oldText": OLD, "newText": NEW}]}),
        );
        self.update(session, "plan", steps("completed", "in_progress"));
        let input = json!({"command": "cargo test total"});
        self.update(
            session,
            "tool_call",
            json!({"toolCallId": "test", "kind": "execute", "title": "$ cargo test total",
                "status": "pending", "rawInput": input}),
        );
        self.asks(
            session,
            TEST,
            json!({"toolCallId": "test", "kind": "execute", "title": "cargo test total",
                "status": "pending", "rawInput": input, "locations": [], "content": [
                    {"type": "content", "content": {"type": "text", "text": "$ cargo test total"}}]}),
        );
    }

    /// The rest of the turn.
    fn finish(&mut self, session: &str) {
        let Some(turn) = self.turn.take() else { return };
        self.update(
            session,
            "tool_call_update",
            json!({"toolCallId": "test", "status": "completed", "rawOutput": {
                "content": [{"type": "text",
                    "text": "running 1 test\ntest adds_every_price ... ok\n\n[exit code 0]"}],
                "details": {"exitCode": 0}}}),
        );
        self.update(session, "plan", steps("completed", "completed"));
        let mut rest = ANSWER;
        while !rest.is_empty() {
            let at = rest.char_indices().nth(12).map_or(rest.len(), |(i, _)| i);
            self.words(session, "agent_message_chunk", "m1", &rest[..at]);
            rest = &rest[at..];
        }
        self.update(
            session,
            "usage_update",
            json!({"used": 29_458, "size": 1_000_000}),
        );
        self.update(
            session,
            "session_info_update",
            json!({"title": "\u{f11e7} Fix the total of the prices"}),
        );
        self.result(&turn, json!({"stopReason": "end_turn"}));
    }
}

/// The plan, with how far its two steps are.
fn steps(first: &str, second: &str) -> Value {
    json!({"entries": [
        {"content": "Find why the sum is short", "status": first},
        {"content": "Fix it and run the test", "status": second},
    ]})
}

const SONNET: &str = "anthropic/claude-sonnet-5-6";
const OPUS: &str = "anthropic/claude-opus-5-6";

const OLD: &str = "pub fn total(prices: &[u32]) -> u32 {\n    let mut sum = 0;\n    for i in 0..prices.len() - 1 {\n        sum += prices[i];\n    }\n    sum\n}\n";
const NEW: &str = "pub fn total(prices: &[u32]) -> u32 {\n    let mut sum = 0;\n    for price in prices {\n        sum += price;\n    }\n    sum\n}\n";

const CHANGE: &str = "@@:open src/total.rs\n@@:find\n    for i in 0..prices.len() - 1 {\n        sum += prices[i];\n@@:rep\n    for price in prices {\n        sum += price;\n";

fn settings(model: &str) -> Value {
    json!([
        {"id": "model", "category": "model", "currentValue": model, "options": [
            {"value": OPUS, "name": "Claude Opus 5.6"},
            {"value": SONNET, "name": "Claude Sonnet 5.6"},
            {"value": "openai/gpt-6", "name": "GPT-6"},
        ]},
        {"id": "thinking", "category": "thought_level", "currentValue": "high", "options": [
            {"value": "low", "name": "low"},
            {"value": "high", "name": "high"},
        ]},
    ])
}
