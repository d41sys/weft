//! The app's state: the conversations, and the talk with the agent over the Agent Client
//! Protocol that keeps them up to date. It opens no window and reads no pipe: a message of the
//! agent comes in through [`Chat::heard`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use weft::kit::{
    AgentOption, Approval, ApprovalChoice, Attachment, Outgoing, SessionSummary, Suggestion,
};
use weft::{Act, Proxy};

use crate::agent::{Agent, Heard};
use crate::demo::Demo;
use crate::talk::Talk;
use crate::{models, words};

/// The key of the chat in the window.
pub const CHAT: &str = "chat";

/// How long the agent has to stop what the person stopped, in seconds, before it is ended.
const PATIENCE: f64 = 10.0;

/// The most pages of the agent's list of conversations that are read.
const PAGES: u32 = 20;

/// Who answers.
pub enum Link {
    /// Nobody yet, or no longer.
    Off,
    /// The agent's process.
    On(Agent),
    /// What answers in a test and in a picture, with no process.
    Demo(Demo),
}

/// What was asked of the agent, for when it answers.
enum Call {
    /// What it can do.
    Hello,
    /// The conversations it keeps, this page of them.
    List(u32),
    /// To open the conversation with this number: it is new, as it was, or its words come too.
    Open(u64),
    /// To change a setting of it: which, and to what.
    Setting(u64, String, String),
    /// A turn of it.
    Turn(u64),
    /// To give it a name: what it was called before, and the name.
    Name(u64, String, String),
}

/// A conversation the agent keeps.
struct Kept {
    id: String,
    title: String,
    updated: Option<i64>,
}

/// The app.
pub struct Chat {
    link: Link,
    /// The agent said what it can do, and may be asked.
    ready: bool,
    /// The folder the agent works in.
    folder: PathBuf,
    /// How the agent's threads reach the state; none in a test.
    proxy: Option<Proxy<Chat>>,
    /// Which of the agent's processes is the one, by number: one before it may have its last
    /// words still to say.
    process: u64,
    born: Instant,
    calls: HashMap<u64, Call>,
    sent: u64,
    talks: Vec<Talk>,
    shown: usize,
    opened: u64,
    kept: Vec<Kept>,
    /// The conversations, as the list at the side shows them.
    pub sessions: Rc<[SessionSummary]>,
    /// Every model the agent has; the picker shows some.
    every_model: Vec<AgentOption>,
    models: Vec<AgentOption>,
    /// How much the agent may think, when the model lets one choose.
    pub efforts: Vec<AgentOption>,
    /// The agent's ids of the two settings.
    model_setting: String,
    effort_setting: String,
    /// What `/` offers.
    pub commands: Rc<[Suggestion]>,
    /// The model the person chose, kept in `choice` between launches.
    prefer: Option<String>,
    choice: Option<PathBuf>,
    /// The name being written for the conversation shown.
    pub rename: Option<String>,
}

impl Chat {
    /// The app over `link`, with the agent at work in `folder`.
    pub fn new(link: Link, folder: PathBuf) -> Chat {
        Chat {
            link,
            ready: false,
            folder,
            proxy: None,
            process: 0,
            born: Instant::now(),
            calls: HashMap::new(),
            sent: 0,
            talks: vec![Talk::new(0)],
            shown: 0,
            opened: 1,
            kept: Vec::new(),
            sessions: Rc::from([]),
            every_model: Vec::new(),
            models: Vec::new(),
            efforts: Vec::new(),
            model_setting: String::new(),
            effort_setting: String::new(),
            commands: Rc::from([]),
            prefer: None,
            choice: None,
            rename: None,
        }
    }

    /// Keeps the model the person chooses in `file`, and begins with the one that is there.
    pub fn remember_in(&mut self, file: PathBuf) {
        self.prefer = std::fs::read_to_string(&file)
            .ok()
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty());
        self.choice = Some(file);
    }

    /// Lets the agent's threads reach the state.
    pub fn reached_by(&mut self, proxy: Proxy<Chat>) {
        self.proxy = Some(proxy);
    }

    /// The conversation shown.
    pub fn talk(&self) -> &Talk {
        &self.talks[self.shown]
    }

    /// See [`Chat::talk`].
    pub fn talk_mut(&mut self) -> &mut Talk {
        &mut self.talks[self.shown]
    }

    /// The models the picker shows: those the app offers, and the one this conversation has
    /// when it is another.
    pub fn models(&self) -> Vec<AgentOption> {
        let mut shown = self.models.clone();
        let now = self.talk().session.model();
        if !shown.iter().any(|m| m.id == now) {
            shown.extend(self.every_model.iter().find(|m| m.id == now).cloned());
        }
        shown
    }

    /// Seconds since the app started.
    fn now(&self) -> f64 {
        match &self.link {
            Link::Demo(demo) => demo.clock,
            _ => self.born.elapsed().as_secs_f64(),
        }
    }

    /// The time, in seconds since 1970.
    fn date(&self) -> i64 {
        match &self.link {
            Link::Demo(_) => Demo::DATE,
            _ => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64),
        }
    }

    // ---- What is asked of the agent ----

    /// Begins to talk with the agent, starting its process when there is none.
    pub fn connect(&mut self) {
        if matches!(self.link, Link::Off)
            && let Some(proxy) = self.proxy.clone()
        {
            self.process += 1;
            let process = self.process;
            let started = Agent::start(&self.folder, move |heard| {
                proxy.send(move |s: &mut Chat, a| match heard {
                    _ if s.process != process => a.view_unchanged(),
                    Heard::Message(message) => s.heard(&message, a),
                    Heard::Ended(why) => s.ended(&why),
                });
            });
            match started {
                Ok(agent) => self.link = Link::On(agent),
                Err(e) => return self.ended(&format!("The agent did not start: {e}.")),
            }
        }
        self.ask(
            Call::Hello,
            "initialize",
            json!({
                "protocolVersion": 1,
                "clientCapabilities": {
                    "fs": {"readTextFile": false, "writeTextFile": false},
                    "terminal": false,
                },
                "clientInfo": {"name": "weft-chat", "version": env!("CARGO_PKG_VERSION")},
            }),
        );
    }

    fn post(&mut self, mut message: Value) {
        message["jsonrpc"] = "2.0".into();
        match &mut self.link {
            Link::Off => {}
            Link::On(agent) => agent.send(message),
            Link::Demo(demo) => demo.hear(message),
        }
    }

    fn ask(&mut self, call: Call, method: &str, params: Value) {
        self.sent += 1;
        self.calls.insert(self.sent, call);
        self.post(json!({"id": self.sent, "method": method, "params": params}));
    }

    fn list(&mut self, page: u32, cursor: Option<&str>) {
        let mut params = json!({"cwd": self.folder});
        if let Some(cursor) = cursor {
            params["cursor"] = cursor.into();
        }
        self.ask(Call::List(page), "session/list", params);
    }

    /// Has the agent open the conversation at `i`, if it has not.
    fn open(&mut self, i: usize) {
        if !self.ready || self.talks[i].open || self.talks[i].opening {
            return;
        }
        let now = self.now();
        let talk = &mut self.talks[i];
        talk.opening = true;
        let mut params = json!({"cwd": self.folder, "mcpServers": []});
        let method = match &talk.id {
            None => "session/new",
            Some(id) => {
                params["sessionId"] = id.as_str().into();
                // Its words are asked for only when they are not here.
                if talk.kept {
                    talk.replay(now);
                    "session/load"
                } else {
                    "session/resume"
                }
            }
        };
        self.ask(Call::Open(self.talks[i].no), method, params);
    }

    /// Asks for a setting of the conversation at `i`. What is sent next waits for the answer:
    /// the agent does not say that it does one before the other.
    fn set(&mut self, i: usize, setting: &str, value: &str) {
        let talk = &mut self.talks[i];
        let Some(id) = &talk.id else { return };
        let params = json!({"sessionId": id, "configId": setting, "value": value});
        talk.open = false;
        talk.opening = true;
        let no = talk.no;
        let call = Call::Setting(no, setting.to_string(), value.to_string());
        self.ask(call, "session/set_config_option", params);
    }

    /// Asks for the next setting that was chosen while the conversation at `i` could not be told.
    /// Returns whether there was one.
    fn set_next(&mut self, i: usize) -> bool {
        let talk = &mut self.talks[i];
        let (setting, value, now) = if let Some(model) = talk.wants.0.take() {
            (&self.model_setting, model, &talk.has.0)
        } else if let Some(effort) = talk.wants.1.take() {
            (&self.effort_setting, effort, &talk.has.1)
        } else {
            return false;
        };
        if value == *now {
            return self.set_next(i);
        }
        let setting = setting.clone();
        self.set(i, &setting, &value);
        true
    }

    /// Sends `message` in the conversation at `i`, as soon as it is open.
    fn turn(&mut self, i: usize, message: Outgoing) {
        if !self.talks[i].open {
            self.talks[i].waiting = Some(message);
            if matches!(self.link, Link::Off) {
                self.connect();
            } else {
                self.open(i);
            }
            return;
        }
        let talk = &self.talks[i];
        let mut prompt = vec![json!({"type": "text", "text": message.text})];
        prompt.extend(message.attachments.iter().map(
            |file| json!({"type": "resource_link", "name": file.name, "uri": address(&file.id)}),
        ));
        let params = json!({"sessionId": talk.id, "prompt": prompt});
        self.ask(Call::Turn(talk.no), "session/prompt", params);
    }

    // ---- What the person does ----

    /// The person sent a message.
    pub fn send(&mut self, message: Outgoing, a: &mut Act) {
        self.say(self.shown, message);
        self.name_window(a);
    }

    fn say(&mut self, i: usize, message: Outgoing) {
        let (now, date) = (self.now(), self.date());
        let talk = &mut self.talks[i];
        // Its words come first.
        if talk.kept {
            talk.session.queue(message);
            return if matches!(self.link, Link::Off) {
                self.connect();
            } else {
                self.open(i);
            };
        }
        if talk.title.is_empty() {
            talk.title = words::first_words(&message.text);
        }
        talk.updated = Some(date);
        talk.begin(&message, now);
        self.turn(i, message);
        self.show_sessions();
    }

    /// The person wants the last turn tried again, or the agent started again.
    pub fn retry(&mut self) {
        let now = self.now();
        let i = self.shown;
        if self.talks[i].running() {
            return;
        }
        match self.talks[i].prompt.clone() {
            Some(message) => {
                self.talks[i].retry(&message, now);
                self.turn(i, message);
            }
            None if matches!(self.link, Link::Off) => self.connect(),
            None => match self.talks[i].failed.take().filter(|_| self.talks[i].open) {
                Some((setting, value)) => self.set(i, &setting, &value),
                None => self.open(i),
            },
        }
    }

    /// The person stopped the turn.
    pub fn stop(&mut self) {
        let now = self.now();
        let talk = self.talk_mut();
        // It was not sent yet: there is nothing to stop.
        if talk.waiting.take().is_some() {
            talk.end(None, now);
            return;
        }
        if talk.replaying {
            talk.stop(now);
            return;
        }
        let asks: Vec<Value> = talk.asks.iter().map(|ask| ask.request.clone()).collect();
        talk.stop(now);
        let id = talk.id.clone();
        self.post(json!({"method": "session/cancel", "params": {"sessionId": id}}));
        for request in asks {
            self.post(json!({"id": request, "result": {"outcome": {"outcome": "cancelled"}}}));
        }
    }

    /// The person answered whether a call may run.
    pub fn decide(&mut self, asked: &Approval, choice: ApprovalChoice) {
        let now = self.now();
        let talk = self.talk_mut();
        let Some(ask) = talk.answered(asked, choice != ApprovalChoice::Deny) else {
            return talk.ask_next(now);
        };
        talk.ask_next(now);
        let wanted: &[&str] = match choice {
            ApprovalChoice::Once => &["allow_once"],
            ApprovalChoice::Always => &["allow_always", "allow_once"],
            ApprovalChoice::Deny => &["reject_once", "reject_always"],
        };
        let option = wanted
            .iter()
            .find_map(|kind| ask.options.iter().find(|(_, k)| k == kind));
        // An answer that cannot be given is none: the call does not run.
        let outcome = match option {
            Some((id, _)) => json!({"outcome": "selected", "optionId": id}),
            None => json!({"outcome": "cancelled"}),
        };
        self.post(json!({"id": ask.request, "result": {"outcome": outcome}}));
        self.show_sessions();
    }

    /// The person wants a new conversation. One with nothing in it is new already.
    pub fn start(&mut self, a: &mut Act) {
        let empty = |t: &Talk| t.id.is_none() || (t.session.is_empty() && !t.kept);
        self.shown = match self.talks.iter().position(|t| empty(t) && !t.running()) {
            Some(i) => i,
            None => {
                self.add(None);
                self.talks.len() - 1
            }
        };
        self.open(self.shown);
        self.arrive(a);
    }

    fn add(&mut self, id: Option<String>) -> &mut Talk {
        let mut talk = Talk::new(self.opened);
        talk.id = id;
        self.opened += 1;
        self.talks.push(talk);
        let last = self.talks.len() - 1;
        &mut self.talks[last]
    }

    /// The person chose a conversation in the list.
    pub fn go(&mut self, id: &str, a: &mut Act) {
        self.shown = match self.talks.iter().position(|t| t.id.as_deref() == Some(id)) {
            Some(i) => i,
            None => {
                let kept = self.kept.iter().find(|k| k.id == id);
                let (title, updated) =
                    kept.map_or((String::new(), None), |k| (k.title.clone(), k.updated));
                let talk = self.add(Some(id.to_string()));
                talk.title = title;
                talk.updated = updated;
                talk.kept = true;
                self.talks.len() - 1
            }
        };
        self.open(self.shown);
        self.arrive(a);
    }

    fn arrive(&mut self, a: &mut Act) {
        self.rename = None;
        self.name_window(a);
        a.focus(format!("{CHAT}:composer:field"));
    }

    /// The window is named after what it shows.
    fn name_window(&self, a: &mut Act) {
        let title = &self.talk().title;
        a.set_title(if title.is_empty() { "New chat" } else { title });
    }

    /// The person chose a model: this conversation has it from now on, and new ones too.
    pub fn choose_model(&mut self, id: String) {
        if let Some(file) = &self.choice
            && let Err(e) = std::fs::write(file, &id)
        {
            eprintln!("weft-chat: cannot write {}: {e}", file.display());
        }
        self.prefer = Some(id.clone());
        self.talk_mut().wants.0 = Some(id);
        if self.talk().open {
            self.set_next(self.shown);
        }
    }

    /// The person chose how much the agent thinks in this conversation.
    pub fn choose_effort(&mut self, id: &str) {
        self.talk_mut().wants.1 = Some(id.to_string());
        if self.talk().open {
            self.set_next(self.shown);
        }
    }

    /// Files were chosen for the message being written.
    pub fn attach(&mut self, files: &[PathBuf]) {
        let composer = self.talk_mut().session.composer_mut();
        for file in files {
            let name = file.file_name().unwrap_or(file.as_os_str());
            composer.attach(Attachment::new(
                file.to_string_lossy(),
                name.to_string_lossy(),
            ));
        }
    }

    /// Whether the conversation shown can be given a name.
    pub fn can_rename(&self) -> bool {
        self.talk().id.is_some() && !self.talk().session.is_empty()
    }

    /// The person gave the conversation the name they were writing.
    pub fn renamed(&mut self, a: &mut Act) {
        let Some(name) = self.rename.take() else {
            return;
        };
        let name = words::title(&name);
        if name.is_empty() || name == self.talk().title {
            return;
        }
        let before = std::mem::replace(&mut self.talk_mut().title, name.clone());
        let params = json!({"sessionId": self.talk().id, "title": name});
        let call = Call::Name(self.talk().no, before, name);
        self.ask(call, "session/set_title", params);
        self.show_sessions();
        self.name_window(a);
    }

    /// The text of the answer `id`, as the agent wrote it.
    pub fn answer(&self, id: &str) -> Option<String> {
        match self.talk().session.get(id)? {
            weft::kit::AgentBody::Reply { text, .. } => Some(text.source().to_string()),
            _ => None,
        }
    }

    // ---- What the agent says ----

    fn place(&self, no: u64) -> Option<usize> {
        self.talks.iter().position(|t| t.no == no)
    }

    /// Takes in a message of the agent.
    pub fn heard(&mut self, message: &Value, a: &mut Act) {
        let params = &message["params"];
        let request = message.get("id");
        match (message["method"].as_str(), request) {
            (Some("session/update"), None) => self.updated(params),
            (Some("session/request_permission"), Some(request)) => {
                self.asked(request.clone(), params);
            }
            (Some("$/cancel_request"), None) => self.withdrawn(&params["requestId"]),
            // The app said that it does nothing else for the agent.
            (Some(_), Some(request)) => self.post(json!({
                "id": request,
                "error": {"code": -32601, "message": "Method not found"},
            })),
            (Some(_), None) => {}
            (None, _) => {
                let call = request
                    .and_then(Value::as_u64)
                    .and_then(|id| self.calls.remove(&id));
                if let Some(call) = call {
                    let error = message.get("error").map(trouble);
                    self.answered(call, &message["result"], error);
                }
            }
        }
        self.name_window(a);
    }

    fn find(&self, params: &Value) -> Option<usize> {
        let id = params["sessionId"].as_str()?;
        self.talks.iter().position(|t| t.id.as_deref() == Some(id))
    }

    fn updated(&mut self, params: &Value) {
        let Some(i) = self.find(params) else { return };
        let now = self.now();
        let update = &params["update"];
        match update["sessionUpdate"].as_str().unwrap_or_default() {
            "available_commands_update" => self.commands = commands(&update["availableCommands"]),
            "config_option_update" => self.configured(i, &update["configOptions"]),
            kind => {
                self.talks[i].update(update, &self.folder, now);
                if kind == "session_info_update" {
                    self.show_sessions();
                }
            }
        }
    }

    fn asked(&mut self, request: Value, params: &Value) {
        let now = self.now();
        let asks = |i: &usize| self.talks[*i].running() && self.talks[*i].stopped.is_none();
        match self.find(params).filter(asks) {
            Some(i) => {
                self.talks[i].ask(request, params, &self.folder, now);
                self.show_sessions();
            }
            // No turn of this app asks, or the person stopped it: there is nobody to answer.
            None => {
                self.post(json!({"id": request, "result": {"outcome": {"outcome": "cancelled"}}}))
            }
        }
    }

    /// The agent no longer waits for the answer to `request`.
    fn withdrawn(&mut self, request: &Value) {
        let now = self.now();
        if self.talks.iter_mut().any(|t| t.withdraw(request, now)) {
            self.post(json!({"id": request, "result": {"outcome": {"outcome": "cancelled"}}}));
            self.show_sessions();
        }
    }

    fn answered(&mut self, call: Call, result: &Value, error: Option<String>) {
        let now = self.now();
        match call {
            Call::Hello => {
                if let Some(error) = error {
                    // It cannot be asked anything: to try again is to start another.
                    return self.let_go(&error);
                }
                self.ready = true;
                self.list(1, None);
                self.open(self.shown);
                // Those that wait in the background go on as well.
                for i in 0..self.talks.len() {
                    let talk = &self.talks[i];
                    if talk.waiting.is_some() || !talk.session.queued().is_empty() {
                        self.open(i);
                    }
                }
            }
            Call::List(page) => {
                if page == 1 {
                    self.kept.clear();
                }
                let found = result["sessions"].as_array().into_iter().flatten();
                self.kept.extend(found.filter_map(|s| {
                    Some(Kept {
                        id: s["sessionId"].as_str()?.to_string(),
                        title: words::title(s["title"].as_str().unwrap_or_default()),
                        updated: s["updatedAt"].as_str().and_then(words::seconds),
                    })
                }));
                self.show_sessions();
                if let Some(next) = result["nextCursor"].as_str().filter(|_| page < PAGES) {
                    self.list(page + 1, Some(next));
                }
            }
            Call::Open(no) => {
                let Some(i) = self.place(no) else { return };
                let talk = &mut self.talks[i];
                talk.opening = false;
                if talk.replaying {
                    // What came in is whole, or is asked for again.
                    talk.end(None, now);
                    talk.replaying = false;
                    talk.kept = error.is_some();
                }
                if let Some(error) = error {
                    talk.waiting = None;
                    talk.end(Some(&error), now);
                    return;
                }
                let new = talk.id.is_none();
                if let Some(id) = result["sessionId"].as_str() {
                    talk.id = Some(id.to_string());
                }
                talk.open = true;
                self.configured(i, &result["configOptions"]);
                let want = self
                    .prefer
                    .as_ref()
                    .filter(|id| self.every_model.iter().any(|m| m.id == **id))
                    .or(self.models.first().map(|m| &m.id))
                    .cloned();
                if new && self.talks[i].wants.0.is_none() {
                    self.talks[i].wants.0 = want;
                }
                self.go_on(i);
            }
            Call::Setting(no, setting, value) => {
                let Some(i) = self.place(no) else { return };
                self.talks[i].opening = false;
                self.talks[i].open = true;
                match error {
                    Some(error) => {
                        let talk = &mut self.talks[i];
                        talk.failed = Some((setting, value));
                        talk.session.set_model(talk.has.0.as_str());
                        talk.session.set_effort(talk.has.1.as_str());
                        talk.fault(&error);
                    }
                    None => self.configured(i, &result["configOptions"]),
                }
                self.go_on(i);
            }
            Call::Name(no, before, name) => {
                let Some(i) = self.place(no) else { return };
                let Some(error) = error else { return };
                let talk = &mut self.talks[i];
                // It may have another name by now.
                if talk.title == name {
                    talk.title = before;
                }
                talk.fault(&error);
                self.show_sessions();
            }
            Call::Turn(no) => {
                let Some(i) = self.place(no) else { return };
                let why = error.or_else(|| cut_short(result["stopReason"].as_str()));
                self.talks[i].end(why.as_deref(), now);
                if why.is_none() {
                    // It is done: nothing of it is to be tried again.
                    self.talks[i].prompt = None;
                }
                self.talks[i].updated = Some(self.date());
                if let Some(next) = self.talks[i].session.take_queued() {
                    self.say(i, next);
                }
                self.show_sessions();
            }
        }
    }

    /// The conversation at `i` is open: it gets the settings that were chosen meanwhile, then
    /// what waited for it is sent.
    fn go_on(&mut self, i: usize) {
        if self.set_next(i) {
            return;
        }
        if let Some(message) = self.talks[i].waiting.take() {
            self.turn(i, message);
        } else if !self.talks[i].running()
            && let Some(message) = self.talks[i].session.take_queued()
        {
            self.say(i, message);
        }
        self.show_sessions();
    }

    /// The settings of the conversation at `i` are these.
    fn configured(&mut self, i: usize, settings: &Value) {
        for setting in settings.as_array().into_iter().flatten() {
            let id = setting["id"].as_str().unwrap_or_default();
            let now = setting["currentValue"].as_str().unwrap_or_default();
            let options = &setting["options"];
            match setting["category"].as_str() {
                Some("model") => {
                    self.model_setting = id.to_string();
                    self.every_model = every(options);
                    self.models = models::offered(options);
                    self.talks[i].has.0 = now.to_string();
                    self.talks[i].session.set_model(now);
                }
                Some("thought_level") => {
                    self.effort_setting = id.to_string();
                    self.efforts = every(options);
                    for effort in &mut self.efforts {
                        effort.label = format!("{} effort", capital(&effort.label));
                    }
                    self.talks[i].has.1 = now.to_string();
                    self.talks[i].session.set_effort(now);
                }
                _ => {}
            }
        }
    }

    /// The agent's process is gone.
    pub fn ended(&mut self, why: &str) {
        let now = self.now();
        self.link = Link::Off;
        self.ready = false;
        self.calls.clear();
        let shown = self.shown;
        for (i, talk) in self.talks.iter_mut().enumerate() {
            talk.open = false;
            talk.opening = false;
            talk.waiting = None;
            if talk.running() || talk.replaying || i == shown {
                talk.end(Some(why), now);
                talk.replaying = false;
            }
        }
        self.show_sessions();
    }

    /// A second passed: the turns that run say how long they have.
    pub fn tick(&mut self) {
        let now = self.now();
        for talk in &mut self.talks {
            talk.tick(now);
        }
        let late = |t: &Talk| t.stopped.is_some_and(|at| now - at > PATIENCE);
        // One process has all the chats: what another one is at is not lost for it.
        let others = |t: &Talk| (t.running() || t.replaying) && t.stopped.is_none();
        if self.talks.iter().any(others) {
            for talk in self.talks.iter_mut().filter(|t| late(t)) {
                talk.says("Does not stop: waits to end it with your other chats", now);
            }
        } else if self.talks.iter().any(late) {
            self.let_go("The agent did not stop, so it was ended.");
        }
    }

    /// Ends the agent's process, for what `why` says.
    fn let_go(&mut self, why: &str) {
        self.process += 1;
        // It may take a moment to go, and the window does not wait for it.
        let agent = std::mem::replace(&mut self.link, Link::Off);
        std::thread::spawn(move || drop(agent));
        self.ended(why);
    }

    /// Ends the agent, with all it runs: the app is about to quit.
    pub fn leave(&mut self) {
        for i in 0..self.talks.len() {
            if self.talks[i].running()
                && let Some(id) = self.talks[i].id.clone()
            {
                self.post(json!({"method": "session/cancel", "params": {"sessionId": id}}));
            }
        }
        self.process += 1;
        self.link = Link::Off;
    }

    /// Whether any conversation has a turn that runs, or is being opened with its words.
    pub fn busy(&self) -> bool {
        self.talks.iter().any(|t| t.running() || t.replaying)
    }

    /// Whether what answers in a test has more to say.
    pub fn demo_goes_on(&self) -> bool {
        matches!(&self.link, Link::Demo(demo) if demo.goes_on())
    }

    /// The next thing it says.
    pub fn demo_step(&mut self, a: &mut Act) {
        if let Link::Demo(demo) = &mut self.link
            && let Some(message) = demo.next()
        {
            self.heard(&message, a);
            self.tick();
        }
    }

    /// Makes the list at the side: the conversations the agent keeps and those begun here, the
    /// newest first.
    fn show_sessions(&mut self) {
        let date = self.date();
        let mut all: Vec<(i64, SessionSummary)> = self
            .kept
            .iter()
            .filter(|kept| self.talks.iter().all(|t| t.id.as_ref() != Some(&kept.id)))
            .map(|kept| (kept.updated, &kept.id, &kept.title, None))
            .chain(self.talks.iter().filter_map(|t| {
                let id = t.id.as_ref()?;
                if t.session.is_empty() && !t.kept {
                    return None;
                }
                let state = match (t.asks.is_empty(), t.running()) {
                    (false, _) => Some("Asks you"),
                    (true, true) => Some("Working"),
                    (true, false) => None,
                };
                Some((t.updated, id, &t.title, state))
            }))
            .map(|(updated, id, title, state)| {
                let when = match (state, updated) {
                    (Some(state), _) => state.to_string(),
                    (None, Some(at)) => words::ago(date - at),
                    (None, None) => String::new(),
                };
                let title = if title.is_empty() {
                    "Untitled chat"
                } else {
                    title
                };
                (
                    updated.unwrap_or(0),
                    SessionSummary::new(id.as_str(), title, when),
                )
            })
            .collect();
        all.sort_by(|a, b| b.0.cmp(&a.0));
        self.sessions = all.into_iter().map(|(_, s)| s).collect();
    }
}

/// Why a turn ended before it was done, if it did.
fn cut_short(reason: Option<&str>) -> Option<String> {
    let words = match reason? {
        "max_tokens" => "The answer reached the longest it may be.",
        "max_turn_requests" => "The agent took as many steps as it may.",
        "refusal" => "The model refused to go on.",
        _ => return None,
    };
    Some(words.to_string())
}

/// What an error of the agent says: what it is about, before what kind it is.
fn trouble(error: &Value) -> String {
    let details = &error["data"]["details"];
    details
        .as_str()
        .or(error["message"].as_str())
        .unwrap_or("The agent answered with an error.")
        .to_string()
}

fn every(options: &Value) -> Vec<AgentOption> {
    options
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(models::option)
        .collect()
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

fn commands(all: &Value) -> Rc<[Suggestion]> {
    all.as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let name = c["name"].as_str()?;
            let about = c["description"].as_str().unwrap_or_default();
            Some(
                Suggestion::new(format!("/{name}"))
                    .detail(about)
                    .text(format!("/{name} ")),
            )
        })
        .collect()
}

/// The address of a file, with what an address may not hold written as its bytes.
fn address(path: &str) -> String {
    let mut out = String::from("file://");
    for byte in Path::new(path).as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            out.push(char::from(*byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests;
