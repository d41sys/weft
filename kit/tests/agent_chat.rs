//! The agent chat with no window: an answer that streams in rebuilds its own row and costs the
//! same in a long session as in a short one, a tool call opens on press, the approval answers to
//! its keys, `/` and `@` open their menus, and Enter while a turn runs queues the message.

#![forbid(unsafe_code)]

mod common;

use common::{has, key, node};
use weft::{Cx, El, Runtime, col};
use weft_kit::{
    AgentBody, AgentChat, AgentChatWords, AgentSession, Approval, ApprovalChoice, DiffLabels,
    Outgoing, Suggestion, ToolCall, ToolDetail, TurnStatus,
};

struct App {
    chat: AgentSession<App>,
    sent: Vec<String>,
    answers: Vec<(String, ApprovalChoice)>,
    stops: usize,
}

fn read(s: &App) -> &AgentSession<App> {
    &s.chat
}

fn write(s: &mut App) -> &mut AgentSession<App> {
    &mut s.chat
}

fn words() -> AgentChatWords {
    let w = |s: &str| s.to_string();
    AgentChatWords {
        transcript: w("Conversation"),
        composer: w("Message"),
        placeholder: w("Ask"),
        send: w("Send"),
        stop: w("Stop"),
        stop_key: w("esc"),
        queued: w("Queued"),
        remove: w("Remove"),
        suggestions: w("Suggestions"),
        no_match: w("None"),
        attach: w("Attach"),
        allow_once: w("Allow once"),
        always_allow: w("Always allow"),
        deny: w("Deny"),
        retry: w("Retry"),
        latest: w("Latest"),
        sessions: w("Sessions"),
        new_session: w("New"),
        plan: w("Plan"),
        exit: w("exit"),
        running: w("Running"),
        done: w("Done"),
        failed: w("Failed"),
        cancelled: w("Cancelled"),
        waiting: w("Waiting"),
        diff: DiffLabels::default(),
    }
}

fn view(s: &App, cx: &Cx) -> El<App> {
    col().w(900.0).h(700.0).child(
        AgentChat::new("chat", words(), read, write)
            .commands([
                Suggestion::new("/test").text("/test "),
                Suggestion::new("/review").text("/review "),
            ])
            .files([
                Suggestion::new("src/main.rs").mark("file", "src/main.rs"),
                Suggestion::new("src/lib.rs").mark("file", "src/lib.rs"),
            ])
            .on_send(|s: &mut App, _, m| s.sent.push(m.text))
            .on_stop(|s: &mut App, _| s.stops += 1)
            .on_approval(|s: &mut App, _, asked, choice| s.answers.push((asked.tool, choice)))
            .build(s, cx),
    )
}

fn app(chat: AgentSession<App>) -> Runtime<App> {
    let mut rt = Runtime::new(
        App {
            chat,
            sent: Vec::new(),
            answers: Vec::new(),
            stops: 0,
        },
        view,
        (900.0, 700.0),
        1.0,
        false,
    );
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<App>) {
    rt.frame();
    for _ in 0..90 {
        rt.advance(1.0 / 30.0);
        rt.frame();
    }
}

fn message(text: &str) -> Outgoing {
    Outgoing {
        text: text.into(),
        marks: Vec::new(),
        attachments: Vec::new(),
    }
}

/// A session of `turns` questions and answers, the last answer streaming.
fn session(turns: usize) -> AgentSession<App> {
    let mut chat = AgentSession::new();
    for i in 0..turns {
        chat.user(format!("q{i}"), &message("How does the layout pass work?"));
        chat.begin_reply(format!("a{i}"));
        chat.stream(
            &format!("a{i}"),
            "It measures every node, then places them.\n\nThe second pass is cheap.",
        );
        if i + 1 < turns {
            chat.finish_reply(&format!("a{i}"));
        }
    }
    chat
}

/// What streaming one token into the last answer costs: rows built (the rows in view, whose
/// elements are made again from the state) and texts shaped (only the text that changed).
fn token_cost(turns: usize) -> (u64, u64) {
    let mut rt = app(session(turns));
    let last = format!("a{}", turns - 1);
    let before = rt.stats();
    rt.update(|s, _| s.chat.stream(&last, " More"));
    rt.frame();
    let after = rt.stats();
    (
        after.rows_built - before.rows_built,
        after.texts_shaped - before.texts_shaped,
    )
}

#[test]
fn a_streamed_token_costs_the_rows_in_view_whatever_the_length_of_the_session() {
    let short = token_cost(20);
    let long = token_cost(2_000);
    assert!(
        short.0 < 40,
        "only the rows in view are built again, not {}",
        short.0
    );
    assert!(
        short.1 <= 4,
        "only the changed text is shaped, not {} texts",
        short.1
    );
    assert_eq!(
        short, long,
        "the cost of a token does not grow with the transcript"
    );
    // The rows are keyed by their place: the last answer is the last row.
    let mut rt = app(session(2_000));
    assert!(rt.rect_of("chat:row:3999").is_some(), "the end is in view");
    assert!(rt.rect_of("chat:row:0").is_none(), "the start is not built");
    assert!(
        rt.stats().elements_alive < 2_000,
        "only the rows in view are elements"
    );
}

#[test]
fn a_tool_row_opens_on_press_on_what_the_call_did() {
    let mut chat = session(1);
    chat.push(
        "t1",
        AgentBody::Tool(Box::new(ToolCall::new(
            "Ran",
            "make test",
            ToolDetail::Shell {
                command: "make test".into(),
                output: "ok".into(),
                exit: Some(0),
            },
        ))),
    );
    let mut rt = app(chat);
    assert!(
        rt.rect_of("chat:t1:out").is_none(),
        "closed, the output is not built"
    );
    assert!(!has(&node(&mut rt, "chat:t1"), "expanded"));
    assert!(rt.press_key("chat:t1"));
    settle(&mut rt);
    assert!(has(&node(&mut rt, "chat:t1"), "expanded"));
    assert!(rt.rect_of("chat:t1:out").is_some(), "the output shows");
    assert!(rt.rect_of("chat:t1:exit").is_some(), "with the exit code");
}

#[test]
fn the_approval_takes_its_number_keys_and_escape_denies() {
    let mut chat = session(1);
    chat.push(
        "t1",
        AgentBody::Tool(Box::new(ToolCall::new(
            "Ran",
            "rm -rf build",
            ToolDetail::Shell {
                command: "rm -rf build".into(),
                output: String::new(),
                exit: None,
            },
        ))),
    );
    chat.set_status(TurnStatus::new("Cleaning", "2s"));
    chat.ask(Approval::new("t1", "Run this command?", "rm -rf build"));
    let mut rt = app(chat);
    assert!(rt.rect_of("chat:approval").is_some());
    assert!(
        rt.rect_of("chat:composer").is_some(),
        "the composer stays under the prompt"
    );
    rt.focus("chat:approval");
    assert!(key(&mut rt, "2"));
    settle(&mut rt);
    assert_eq!(
        rt.state().answers,
        [("t1".to_string(), ApprovalChoice::Always)]
    );
    assert!(rt.state().chat.approval().is_none());
    assert!(
        rt.rect_of("chat:composer").is_some(),
        "the composer is back"
    );
    assert_eq!(common::focused(&rt), "chat:composer:field");

    rt.update(|s, _| s.chat.ask(Approval::new("t1", "Again?", "rm -rf build")));
    settle(&mut rt);
    rt.focus("chat:approval");
    assert!(key(&mut rt, "Escape"));
    rt.frame();
    assert_eq!(rt.state().answers[1].1, ApprovalChoice::Deny);
    assert_eq!(
        rt.state().stops,
        0,
        "Escape answered the prompt, not the turn"
    );
}

#[test]
fn slash_offers_commands_and_at_offers_files_as_marks() {
    let mut rt = app(session(1));
    rt.focus("chat:composer:field");
    rt.type_text("/");
    rt.frame();
    assert!(rt.rect_of("chat:composer:field:suggest:popup").is_some());
    assert!(
        rt.rect_of("chat:composer:field:suggest:1").is_some(),
        "both commands"
    );
    key(&mut rt, "Enter");
    rt.frame();
    assert_eq!(rt.state().chat.composer().text(), "/test ");

    rt.type_text("@lib");
    rt.frame();
    assert!(rt.rect_of("chat:composer:field:suggest:0").is_some());
    key(&mut rt, "Enter");
    rt.frame();
    let composer = rt.state().chat.composer();
    assert_eq!(composer.text(), "/test @src/lib.rs");
    assert_eq!(composer.marks().len(), 1);
    assert_eq!(composer.marks()[0].kind, "file");
}

#[test]
fn enter_while_a_turn_runs_queues_the_message_and_escape_stops() {
    let mut chat = session(1);
    chat.set_status(TurnStatus::new("Thinking", "1s"));
    let mut rt = app(chat);
    assert!(rt.rect_of("chat:status").is_some());
    rt.focus("chat:composer:field");
    rt.type_text("and the docs");
    key(&mut rt, "Enter");
    settle(&mut rt);
    let s = rt.state();
    assert!(s.sent.is_empty(), "nothing is sent while the turn runs");
    assert_eq!(s.chat.queued().len(), 1);
    assert_eq!(s.chat.queued()[0].text, "and the docs");
    assert_eq!(s.chat.composer().text(), "", "the composer empties");
    assert!(
        rt.rect_of("chat:queued:0").is_some(),
        "the queued chip shows"
    );

    key(&mut rt, "Escape");
    rt.frame();
    assert_eq!(rt.state().stops, 1);

    // The turn is over: the app takes the queued message to send it.
    rt.update(|s, _| {
        s.chat.end_turn();
        let next = s.chat.take_queued().unwrap();
        s.sent.push(next.text);
    });
    settle(&mut rt);
    assert_eq!(rt.state().sent, ["and the docs"]);
    assert!(rt.rect_of("chat:queued:0").is_none());
    assert!(rt.rect_of("chat:status").is_none());
}

#[test]
fn typing_digits_in_the_composer_while_a_prompt_arrives_does_not_answer_it() {
    let mut chat = session(1);
    chat.set_status(TurnStatus::new("Working", "1s"));
    let mut rt = app(chat);
    rt.focus("chat:composer:field");
    rt.type_text("fix ");
    rt.update(|s, _| s.chat.ask(Approval::new("t1", "Run this command?", "make")));
    rt.frame();
    rt.type_text("2 bugs");
    key(&mut rt, "3");
    settle(&mut rt);
    assert!(rt.state().answers.is_empty(), "the prompt was not answered");
    assert!(rt.state().chat.approval().is_some());
    assert_eq!(rt.state().chat.composer().text(), "fix 2 bugs3");
    assert_eq!(common::focused(&rt), "chat:composer:field");
}

#[test]
fn a_streamed_token_runs_the_view_once() {
    let mut rt = app(session(3));
    let views = rt.stats().views_run;
    rt.update(|s, _| s.chat.stream("a2", " more"));
    settle(&mut rt);
    let after = rt.stats().views_run;
    assert!(
        after - views <= 2,
        "one run for the token, not one more per scroll: {}",
        after - views
    );
}
