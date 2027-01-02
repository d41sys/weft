//! The whole way: what the person does goes to the agent, what it says comes to the window.

use super::*;
use weft::Runtime;
use weft::kit::{AgentBody, ToolStatus};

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

#[test]
fn a_turn_asks_runs_and_answers() {
    let mut rt = app();
    say(&mut rt, "Why is the total too small?");
    assert!(rt.state().talk().running());
    play(&mut rt);
    let asked = rt.state().talk().session.approval().cloned().expect("asks");
    assert_eq!(asked.detail, "cargo test total");
    assert_eq!(titles(&rt)[0].1, "Asks you");

    rt.update(|s, _| s.decide(&asked, ApprovalChoice::Always));
    play(&mut rt);
    let answer = demo(&rt).heard.last().expect("an answer");
    assert_eq!(answer["id"], 0);
    assert_eq!(answer["result"]["outcome"]["optionId"], "always");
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
