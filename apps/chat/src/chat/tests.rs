//! The whole way: what the person does goes to the agent, what it says comes to the window.

use super::*;
use weft::Runtime;
use weft::kit::{AgentBody, ToolStatus};

use crate::demo;
use crate::view::view;

fn app() -> Runtime<Chat> {
    let state = Chat::new(Link::Demo(Demo::new()), PathBuf::from(crate::demo::FOLDER));
    let mut rt = Runtime::new(state, view, (1100.0, 760.0), 1.0, false);
    rt.update(|s, _| s.connect());
    play(&mut rt);
    rt
}

/// Lets the agent say all it has to say.
fn play(rt: &mut Runtime<Chat>) {
    while rt.state().demo_goes_on() {
        rt.update(|s, a| s.demo_step(a));
    }
    rt.frame();
}

fn demo(rt: &Runtime<Chat>) -> &Demo {
    match &rt.state().link {
        Link::Demo(demo) => demo,
        _ => panic!("no demo"),
    }
}

/// The messages the agent was sent with this method.
fn sent(rt: &Runtime<Chat>, method: &str) -> Vec<Value> {
    let all = demo(rt).heard.iter();
    all.filter(|m| m["method"] == method)
        .map(|m| m["params"].clone())
        .collect()
}

fn message(text: &str) -> Outgoing {
    Outgoing {
        text: text.into(),
        marks: Vec::new(),
        attachments: Vec::new(),
    }
}

fn say(rt: &mut Runtime<Chat>, text: &str) {
    rt.update(|s, a| s.send(message(text), a));
}

fn faults(rt: &Runtime<Chat>) -> Vec<String> {
    let entries = rt.state().talk().session.entries();
    entries
        .iter()
        .filter_map(|e| match &e.body {
            AgentBody::Error { message } => Some(message.clone()),
            _ => None,
        })
        .collect()
}

fn titles(rt: &Runtime<Chat>) -> Vec<(String, String)> {
    let all = rt.state().sessions.iter();
    all.map(|s| (s.title.clone(), s.time.clone())).collect()
}

#[test]
fn a_new_chat_has_sonnet_and_no_place_in_the_list() {
    let rt = app();
    let s = rt.state();
    assert_eq!(s.talk().session.model(), "anthropic/claude-sonnet-5-6");
    let set = sent(&rt, "session/set_config_option");
    assert_eq!(set.len(), 1);
    assert_eq!(set[0]["value"], "anthropic/claude-sonnet-5-6");
    let offered: Vec<String> = s.models().into_iter().map(|m| m.label).collect();
    assert_eq!(offered, ["Claude Sonnet 5.6", "Claude Opus 5.6"]);
    assert_eq!(titles(&rt).len(), 3);
    assert_eq!(
        titles(&rt)[0],
        ("Plan three days in Hue".into(), "1h".into())
    );
}

/// Answers the question that waits, and lets the agent go on.
fn allow(rt: &mut Runtime<Chat>, choice: ApprovalChoice) {
    let asked = rt.state().talk().session.approval().cloned().expect("asks");
    rt.update(|s, _| s.decide(&asked, choice));
    play(rt);
}

#[test]
fn a_turn_asks_runs_and_answers() {
    let mut rt = app();
    say(&mut rt, "Why is the total too small?");
    assert!(rt.state().talk().running());
    play(&mut rt);
    let asked = rt.state().talk().session.approval().cloned().expect("asks");
    assert!(
        asked.detail.starts_with("src/total.rs\n"),
        "{}",
        asked.detail
    );
    assert!(
        asked.detail.contains("for price in prices"),
        "{}",
        asked.detail
    );
    assert_eq!(titles(&rt)[0].1, "Asks you");
    allow(&mut rt, ApprovalChoice::Once);
    let asked = rt.state().talk().session.approval().cloned().expect("asks");
    assert_eq!(asked.detail, "cargo test total");
    allow(&mut rt, ApprovalChoice::Always);
    let expected = [(demo::EDIT, "once".into()), (demo::TEST, "always".into())];
    assert_eq!(answers(&rt), expected);
    let s = rt.state();
    assert!(!s.talk().running());
    assert!(!s.busy());
    assert_eq!(s.talk().usage, Some((29_458, 1_000_000)));
    assert_eq!(
        titles(&rt)[0],
        ("Fix the total of the prices".into(), "now".into())
    );
    let kinds: Vec<&str> = (s.talk().session.entries().iter())
        .map(|e| match &e.body {
            AgentBody::User { .. } => "user",
            AgentBody::Thinking { .. } => "thinking",
            AgentBody::Plan { .. } => "plan",
            AgentBody::Tool(call) => {
                assert_eq!(call.status, ToolStatus::Done, "{}", call.target);
                "tool"
            }
            AgentBody::Reply { text, streaming } => {
                assert!(!streaming);
                assert!(text.source().contains("every** price"), "{}", text.source());
                "reply"
            }
            AgentBody::Error { message } => panic!("{message}"),
        })
        .collect();
    assert_eq!(
        kinds,
        ["user", "thinking", "plan", "tool", "tool", "tool", "reply"]
    );
}

#[test]
fn what_is_sent_before_the_agent_is_ready_waits_for_the_model() {
    let state = Chat::new(Link::Demo(Demo::new()), PathBuf::from("/work"));
    let mut rt = Runtime::new(state, view, (1100.0, 760.0), 1.0, false);
    rt.update(|s, _| s.connect());
    say(&mut rt, "Hello");
    assert!(sent(&rt, "session/prompt").is_empty());
    play(&mut rt);
    let methods: Vec<&str> = (demo(&rt).heard.iter())
        .filter_map(|m| m["method"].as_str())
        .collect();
    let at = |method| methods.iter().position(|m| *m == method).expect(method);
    assert!(at("session/set_config_option") < at("session/prompt"));
    assert_eq!(sent(&rt, "session/prompt")[0]["prompt"][0]["text"], "Hello");
}

#[test]
fn stopping_ends_the_turn_and_the_question() {
    let mut rt = app();
    say(&mut rt, "Go");
    play(&mut rt);
    assert!(rt.state().talk().session.approval().is_some());
    rt.update(|s, _| s.stop());
    assert!(rt.state().talk().session.approval().is_none());
    assert_eq!(sent(&rt, "session/cancel").len(), 1);
    let answer = demo(&rt).heard.last().expect("an answer");
    assert_eq!(answer["result"]["outcome"]["outcome"], "cancelled");
    play(&mut rt);
    assert!(!rt.state().talk().running());
    assert!(faults(&rt).is_empty());
}

#[test]
fn a_question_the_agent_takes_back_goes() {
    let mut rt = app();
    say(&mut rt, "Go");
    play(&mut rt);
    let back = json!({"method": "$/cancel_request", "params": {"requestId": 0}});
    rt.update(|s, a| s.heard(&back, a));
    assert!(rt.state().talk().session.approval().is_none());
    assert!(rt.state().talk().running());
    let answer = demo(&rt).heard.last().expect("an answer");
    assert_eq!(answer["id"], 0);
    assert_eq!(answer["result"]["outcome"]["outcome"], "cancelled");
}

#[test]
fn a_kept_chat_comes_back_with_its_words_and_its_model() {
    let mut rt = app();
    rt.update(|s, a| s.go("sort", a));
    play(&mut rt);
    let s = rt.state();
    assert_eq!(s.talk().title, "Why merge sort is stable");
    assert_eq!(s.talk().session.len(), 3);
    assert_eq!(s.talk().session.model(), "anthropic/claude-opus-5-6");
    assert!(!s.talk().running());
    // Back and here again asks for nothing.
    let asked = demo(&rt).heard.len();
    rt.update(|s, a| {
        s.start(a);
        assert!(s.talk().session.is_empty());
        s.go("sort", a);
    });
    assert_eq!(demo(&rt).heard.len(), asked);
}

#[test]
fn a_turn_goes_on_while_another_chat_is_shown() {
    let mut rt = app();
    say(&mut rt, "Go");
    rt.update(|s, a| s.go("sort", a));
    play(&mut rt);
    assert!(rt.state().talk().session.approval().is_none());
    assert_eq!(rt.state().talk().session.len(), 3);
    assert_eq!(titles(&rt)[0], ("Go".into(), "Asks you".into()));
    rt.update(|s, a| s.go("fix", a));
    assert!(rt.state().talk().session.approval().is_some());
}

#[test]
fn an_agent_that_ends_says_so_and_is_tried_again() {
    let mut rt = app();
    say(&mut rt, "Go");
    rt.update(|s, _| s.ended("The agent stopped."));
    assert!(!rt.state().busy());
    assert_eq!(faults(&rt), ["The agent stopped."]);
    // Started again, it opens the same chat without its words, and has the message again.
    rt.update(|s, _| {
        s.link = Link::Demo(Demo::new());
        s.connect();
        s.retry();
    });
    play(&mut rt);
    assert_eq!(sent(&rt, "session/resume")[0]["sessionId"], "fix");
    assert_eq!(sent(&rt, "session/prompt")[0]["prompt"][0]["text"], "Go");
    assert!(rt.state().talk().session.approval().is_some());
}

#[test]
fn an_agent_that_does_not_greet_is_let_go_and_another_is_tried() {
    let state = Chat::new(Link::Demo(Demo::new()), PathBuf::from(crate::demo::FOLDER));
    let mut rt = Runtime::new(state, view, (1100.0, 760.0), 1.0, false);
    rt.update(|s, _| s.connect());
    let hello = demo(&rt).heard.last().expect("a greeting")["id"].clone();
    say(&mut rt, "Go");
    rt.update(|s, a| s.heard(&json!({"id": hello, "error": {"message": "Too old"}}), a));
    assert!(!rt.state().busy());
    assert_eq!(faults(&rt), ["Too old"]);
    assert!(matches!(rt.state().link, Link::Off));
    rt.update(|s, _| {
        s.link = Link::Demo(Demo::new());
        s.connect();
        s.retry();
    });
    play(&mut rt);
    assert_eq!(sent(&rt, "session/prompt")[0]["prompt"][0]["text"], "Go");
}

#[test]
fn an_error_of_a_turn_is_shown_with_its_details() {
    let mut rt = app();
    say(&mut rt, "Go");
    let turn = demo(&rt).heard.last().expect("the prompt")["id"].clone();
    rt.update(|s, a| {
        s.heard(
            &json!({"id": turn, "error": {"message": "Internal error",
                "data": {"details": "No key for this provider"}}}),
            a,
        );
    });
    assert_eq!(faults(&rt), ["No key for this provider"]);
    assert!(!rt.state().busy());
}

#[test]
fn attached_files_go_as_links() {
    let mut rt = app();
    rt.update(|s, a| {
        s.attach(&[PathBuf::from("/a b/é.txt")]);
        let attachments = s.talk().session.composer().attachments().to_vec();
        s.send(
            Outgoing {
                attachments,
                ..message("Read it")
            },
            a,
        );
    });
    let link = &sent(&rt, "session/prompt")[0]["prompt"][1];
    assert_eq!(link["type"], "resource_link");
    assert_eq!(link["name"], "é.txt");
    assert_eq!(link["uri"], "file:///a%20b/%C3%A9.txt");
}

#[test]
fn a_new_name_goes_to_the_agent_and_the_list() {
    let mut rt = app();
    rt.update(|s, a| s.go("sort", a));
    play(&mut rt);
    rt.update(|s, a| {
        s.rename = Some("  Stable sorts ".into());
        s.renamed(a);
    });
    assert_eq!(sent(&rt, "session/set_title")[0]["title"], "Stable sorts");
    assert!(titles(&rt).iter().any(|(title, _)| title == "Stable sorts"));
}

#[test]
fn a_name_the_agent_does_not_take_is_taken_back() {
    let mut rt = app();
    rt.update(|s, a| s.go("sort", a));
    play(&mut rt);
    rt.update(|s, a| {
        s.rename = Some("Stable sorts".into());
        s.renamed(a);
    });
    let asked = demo(&rt).heard.last().expect("a name")["id"].clone();
    rt.update(|s, a| s.heard(&json!({"id": asked, "error": {"message": "Read only"}}), a));
    assert_eq!(rt.state().talk().title, "Why merge sort is stable");
    assert_eq!(faults(&rt), ["Read only"]);
    let named = |name: &str| titles(&rt).iter().any(|(title, _)| title == name);
    assert!(named("Why merge sort is stable") && !named("Stable sorts"));
}

/// The agent asks about the call `id`, as omp 19.9 does for an edit: it says no kind.
fn asks(rt: &mut Runtime<Chat>, request: u64, id: &str) {
    let call = json!({"toolCallId": id, "kind": "edit", "title": "edit", "status": "pending",
        "rawInput": {"input": format!("change {id}")}});
    let params = |update: Value| json!({"sessionId": "fix", "update": update});
    let mut told = call.clone();
    told["sessionUpdate"] = "tool_call".into();
    let request = json!({"id": request, "method": "session/request_permission", "params": {
        "sessionId": "fix",
        "toolCall": {"toolCallId": id, "status": "pending", "rawInput": call["rawInput"],
            "locations": [{"path": format!("/work/{id}.rs")}]},
        "options": [{"optionId": "allow_once", "kind": "allow_once"},
            {"optionId": "reject_once", "kind": "reject_once"}]}});
    rt.update(|s, a| {
        s.heard(
            &json!({"method": "session/update", "params": params(told)}),
            a,
        );
        s.heard(&request, a);
    });
}

fn answers(rt: &Runtime<Chat>) -> Vec<(u64, String)> {
    let all = demo(rt).heard.iter().filter(|m| m["method"].is_null());
    all.map(|m| {
        let outcome = &m["result"]["outcome"];
        let said = outcome["optionId"].as_str().or(outcome["outcome"].as_str());
        (
            m["id"].as_u64().expect("an id"),
            said.expect("an answer").to_string(),
        )
    })
    .collect()
}

#[test]
fn each_question_says_what_it_allows_and_has_its_own_answer() {
    let mut rt = app();
    say(&mut rt, "Go");
    asks(&mut rt, 7, "a");
    asks(&mut rt, 8, "b");
    let first = rt.state().talk().session.approval().cloned().expect("asks");
    assert_eq!(first.title, "Make this change?");
    assert_eq!(first.detail, "a.rs\nchange a");
    rt.update(|s, _| {
        s.decide(&first, ApprovalChoice::Once);
        // The same answer again is not one to the question that came in its place.
        s.decide(&first, ApprovalChoice::Once);
    });
    assert_eq!(answers(&rt), [(7, "allow_once".into())]);
    let second = rt.state().talk().session.approval().cloned().expect("asks");
    assert_eq!(second.detail, "b.rs\nchange b");
    rt.update(|s, _| s.decide(&second, ApprovalChoice::Deny));
    assert_eq!(answers(&rt)[1], (8, "reject_once".into()));
}

#[test]
fn what_is_sent_while_a_chat_opens_goes_after_its_words() {
    let mut rt = app();
    rt.update(|s, a| {
        s.go("sort", a);
        s.send(message("And quick sort?"), a);
    });
    assert!(sent(&rt, "session/prompt").is_empty());
    assert_eq!(rt.state().talk().session.queued().len(), 1);
    while sent(&rt, "session/prompt").is_empty() {
        assert!(rt.state().demo_goes_on(), "it is never sent");
        rt.update(|s, a| s.demo_step(a));
    }
    let s = rt.state();
    assert!(s.talk().running(), "and can be stopped");
    assert!(s.talk().session.status().is_some());
    let entries = s.talk().session.entries();
    let said = |i: usize| match &entries[i].body {
        AgentBody::User { text, .. } => text.clone(),
        _ => String::new(),
    };
    assert_eq!(said(0), "Is merge sort stable?");
    assert_eq!(said(entries.len() - 1), "And quick sort?");
}

#[test]
fn a_chat_that_did_not_open_is_opened_again_with_its_words() {
    let mut rt = app();
    rt.update(|s, a| s.go("sort", a));
    let load = demo(&rt).heard.last().expect("a load")["id"].clone();
    rt.update(|s, a| {
        if let Link::Demo(demo) = &mut s.link {
            demo.forget();
        }
        s.heard(&json!({"id": load, "error": {"message": "Busy"}}), a);
    });
    assert_eq!(faults(&rt), ["Busy"]);
    assert!(!rt.state().busy());
    rt.update(|s, _| s.retry());
    play(&mut rt);
    assert_eq!(sent(&rt, "session/load").len(), 2);
    assert!(faults(&rt).is_empty());
    assert_eq!(rt.state().talk().session.len(), 3);
}

#[test]
fn a_model_chosen_while_a_chat_opens_is_told_once_it_is_open() {
    let mut rt = app();
    let before = sent(&rt, "session/set_config_option").len();
    rt.update(|s, a| {
        s.go("sort", a);
        s.choose_model("anthropic/claude-sonnet-5-6".into());
    });
    play(&mut rt);
    let set = sent(&rt, "session/set_config_option");
    assert_eq!(set.len(), before + 1);
    assert_eq!(set[before]["sessionId"], "sort");
    let s = rt.state();
    assert_eq!(s.talk().session.model(), "anthropic/claude-sonnet-5-6");
}

#[test]
fn a_turn_that_is_done_is_not_tried_again() {
    let mut rt = app();
    say(&mut rt, "Go");
    play(&mut rt);
    allow(&mut rt, ApprovalChoice::Once);
    allow(&mut rt, ApprovalChoice::Once);
    assert!(!rt.state().busy());
    rt.update(|s, _| {
        s.ended("The agent stopped.");
        s.link = Link::Demo(Demo::new());
        s.retry();
        s.connect();
    });
    play(&mut rt);
    assert!(sent(&rt, "session/prompt").is_empty());
}

#[test]
fn an_agent_that_does_not_stop_is_ended() {
    let mut rt = app();
    say(&mut rt, "Go");
    rt.update(|s, _| {
        s.stop();
        if let Link::Demo(demo) = &mut s.link {
            demo.forget();
        }
        s.tick();
    });
    assert!(rt.state().talk().running());
    rt.update(|s, _| {
        if let Link::Demo(demo) = &mut s.link {
            demo.clock += PATIENCE + 1.0;
        }
        s.tick();
    });
    assert!(!rt.state().busy());
    assert_eq!(faults(&rt), ["The agent did not stop, so it was ended."]);
    assert!(matches!(rt.state().link, Link::Off));
}

#[test]
fn what_another_chat_is_at_outlives_an_agent_that_does_not_stop_one() {
    let mut rt = app();
    say(&mut rt, "Go");
    rt.update(|s, a| {
        s.go("sort", a);
        while s.demo_goes_on() {
            s.demo_step(a);
        }
        s.send(message("And quick sort?"), a);
        s.go("fix", a);
        s.stop();
        if let Link::Demo(demo) = &mut s.link {
            demo.forget();
            demo.clock += PATIENCE + 1.0;
        }
        s.tick();
    });
    let s = rt.state();
    assert!(matches!(s.link, Link::Demo(_)));
    let verb = &s.talk().session.status().expect("it still runs").verb;
    assert!(verb.contains("your other chats"), "{verb}");
    rt.update(|s, a| {
        s.go("sort", a);
        s.stop();
        s.tick();
    });
    assert!(matches!(rt.state().link, Link::Off));
    assert!(!rt.state().busy());
}

#[test]
fn a_question_that_comes_after_stop_is_not_asked() {
    let mut rt = app();
    say(&mut rt, "Go");
    rt.update(|s, _| {
        if let Link::Demo(demo) = &mut s.link {
            demo.forget();
        }
        s.stop();
    });
    asks(&mut rt, 7, "a");
    assert!(rt.state().talk().session.approval().is_none());
    assert_eq!(answers(&rt), [(7, "cancelled".into())]);
}
