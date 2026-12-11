//! The agent chat with no window: an answer that streams in rebuilds its own row and costs the
//! same in a long session as in a short one, a tool call opens on press, the approval answers to
//! its keys, `/` and `@` open their menus, and Enter while a turn runs queues the message.

#![forbid(unsafe_code)]

mod common;

use std::rc::Rc;

use common::{has, key, node};
use weft::{Cx, El, KeyEvent, Runtime, col};
use weft_kit::{
    AgentBody, AgentChat, AgentChatWords, AgentContext, AgentOption, AgentSession, AgentTool,
    Approval, ApprovalChoice, ContextWords, Outgoing, ServerState, SessionSummary, Suggestion,
    ToolCall, ToolCallWords, ToolDetail, ToolServer, ToolStatus, TurnStatus,
};

struct App {
    chat: AgentSession<App>,
    sent: Vec<String>,
    answers: Vec<(String, ApprovalChoice)>,
    stops: usize,
    toggled: Vec<(String, bool)>,
    /// The chat's width; with a width, the session list shows too.
    width: Option<f32>,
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
        user: w("You said"),
        reply: w("Reply"),
        replied: w("Replied"),
        tool: ToolCallWords {
            waiting: w("Waiting"),
            running: w("Running"),
            done: w("Done"),
            failed: w("Failed"),
            cancelled: w("Cancelled"),
            exit: w("exit"),
            copy: w("Copy output"),
            earlier: Rc::new(|n| format!("{n} earlier lines")),
            ..ToolCallWords::default()
        },
        context: ContextWords {
            title: w("Context"),
            close: w("Close"),
            ..ContextWords::default()
        },
    }
}

fn view(s: &App, cx: &Cx) -> El<App> {
    let mut chat = AgentChat::new("chat", words(), read, write);
    if let Some(w) = s.width {
        chat = chat
            .width_hint(w)
            .sessions([SessionSummary::new("a", "Fold the sidebar", "now")], "a")
            .models([AgentOption::new("opus", "Opus")])
            .efforts([AgentOption::new("medium", "Medium effort")])
            .on_attach(|_: &mut App, _| {});
    }
    // The window's root fills the window; the chat is as wide as the box in it.
    col().child(
        col().w(s.width.unwrap_or(900.0)).h(700.0).child(
            chat.commands([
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
            .usage("Context", 40_000, 200_000)
            .context(AgentContext {
                tools: vec![AgentTool::new("read", "Read")],
                servers: vec![ToolServer::new("git", "Git", ServerState::Failed, 4)],
                notes: vec!["Prefers small commits".into()],
                ..AgentContext::default()
            })
            .on_tool(|s: &mut App, _, id, on| s.toggled.push((format!("tool:{id}"), on)))
            .on_server(|s: &mut App, _, id, on| s.toggled.push((format!("server:{id}"), on)))
            .on_connect(|s: &mut App, _, id, on| s.toggled.push((format!("connect:{id}"), on)))
            .build(s, cx),
        ),
    )
}

fn app(chat: AgentSession<App>) -> Runtime<App> {
    let mut rt = Runtime::new(
        App {
            chat,
            sent: Vec::new(),
            answers: Vec::new(),
            stops: 0,
            toggled: Vec::new(),
            width: None,
        },
        view,
        (1400.0, 700.0),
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

/// The composer's button opens the context panel, whose switches and connect button say which
/// tool or server and what the person asked, and its close button closes it.
#[test]
fn context_panel_opens_and_its_controls_answer() {
    let mut rt = app(AgentSession::new());
    assert!(
        rt.rect_of("chat:context:panel").is_none(),
        "closed at first"
    );
    assert!(rt.press_key("chat:context"));
    settle(&mut rt);
    assert!(rt.state().chat.context_open());
    assert!(
        rt.rect_of("chat:context:panel").is_some(),
        "the panel shows"
    );
    assert!(rt.press_key("chat:tool:read"));
    assert!(rt.press_key("chat:server:git"));
    assert!(rt.press_key("chat:server:git:connect"));
    settle(&mut rt);
    assert_eq!(
        rt.state().toggled,
        [
            ("tool:read".to_string(), false),
            ("server:git".to_string(), false),
            ("connect:git".to_string(), true),
        ]
    );
    assert!(rt.press_key("chat:context:panel:close"));
    settle(&mut rt);
    assert!(!rt.state().chat.context_open());
    assert!(
        rt.rect_of("chat:context:panel").is_none(),
        "the panel is gone"
    );
}

/// With the session list and the context panel open, nothing is cut. Where all three fit, the
/// panel stands beside the transcript; where they do not, the session list folds away while
/// the panel is open; where even that does not fit, the panel lies over the transcript. The
/// transcript and its composer keep their width, and their controls are all inside it.
#[test]
fn a_narrow_chat_folds_the_sessions_then_lays_the_panel_over() {
    // (width, the list shows, the panel is beside the transcript)
    for (width, list, beside) in [
        (1300.0, true, true),
        (760.0, false, true),
        (600.0, true, false),
    ] {
        let mut rt = app(AgentSession::new());
        rt.update(|s, _| s.width = Some(width));
        settle(&mut rt);
        assert!(rt.press_key("chat:context"));
        settle(&mut rt);
        let main = rt.rect_of("chat:main").expect("the transcript");
        let panel = rt.rect_of("chat:context:panel").expect("the panel");
        assert_eq!(
            rt.rect_of("chat:sessions").is_some(),
            list,
            "{width}: the session list shows: {list}"
        );
        assert!(
            panel.x + panel.w <= width + 0.5,
            "{width}: the panel is in the chat: {panel:?}"
        );
        if beside {
            assert!(
                main.w >= 360.0,
                "{width}: the transcript keeps its room: {main:?}"
            );
            assert!(
                main.x + main.w <= panel.x + 0.5,
                "{width}: the panel is beside the transcript"
            );
            for k in ["chat:composer:send", "chat:context", "chat:effort"] {
                let r = rt.rect_of(k).expect("the control");
                assert!(
                    r.x + r.w <= main.x + main.w + 0.5,
                    "{width}: {k} is not cut: {r:?} in {main:?}"
                );
            }
        } else {
            assert!(
                panel.x < main.x + main.w,
                "{width}: the panel lies over the transcript"
            );
        }
        assert!(rt.press_key("chat:context:panel:close"));
        settle(&mut rt);
        assert!(
            rt.rect_of("chat:sessions").is_some(),
            "{width}: the list is back once the panel closes"
        );
    }
}

/// An app that opens the panel itself, from a shortcut, takes the focus into it: over the
/// transcript, what had the focus is covered.
#[test]
fn a_panel_the_app_opens_over_the_transcript_takes_the_focus() {
    let mut rt = app(AgentSession::new());
    rt.update(|s, _| s.width = Some(600.0));
    settle(&mut rt);
    rt.focus("chat:composer:field");
    rt.update(|s, a| s.chat.open_context(a, "chat"));
    settle(&mut rt);
    assert!(rt.state().chat.context_open());
    assert_eq!(common::focused(&rt), "chat:context:panel:close");
    assert!(rt.key_down(&KeyEvent::new("Tab")));
    rt.frame();
    assert!(
        common::focused(&rt).starts_with("chat:"),
        "Tab stays in the chat: {}",
        common::focused(&rt)
    );
    assert_ne!(common::focused(&rt), "chat:composer:field");
}

/// Over the transcript the panel takes the focus from its button, which it covers; Tab stays
/// in it and never reaches what it covers; closed, the focus is on the button again.
#[test]
fn a_panel_over_the_transcript_holds_the_focus_and_gives_it_back() {
    let mut rt = app(AgentSession::new());
    rt.update(|s, _| s.width = Some(600.0));
    settle(&mut rt);
    rt.focus("chat:context");
    assert!(key(&mut rt, "Enter"));
    settle(&mut rt);
    assert!(rt.state().chat.context_open());
    assert_eq!(common::focused(&rt), "chat:context:panel:close");
    for _ in 0..12 {
        assert!(rt.key_down(&KeyEvent::new("Tab")));
        rt.frame();
        let at = common::focused(&rt);
        assert!(
            at.starts_with("chat:context:panel")
                || at.starts_with("chat:tool:")
                || at.starts_with("chat:server:"),
            "Tab stays in the panel, not on {at}"
        );
    }
    rt.focus("chat:composer:field");
    rt.frame();
    assert_ne!(
        common::focused(&rt),
        "chat:composer:field",
        "the covered composer takes no focus"
    );
    assert!(rt.press_key("chat:context:panel:close"));
    settle(&mut rt);
    assert!(!rt.state().chat.context_open());
    assert_eq!(
        common::focused(&rt),
        "chat:context",
        "the focus is back on the button"
    );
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
        rt.rect_of("chat:e:t1:out").is_none(),
        "closed, the output is not built"
    );
    assert!(!has(&node(&mut rt, "chat:e:t1"), "expanded"));
    assert!(rt.press_key("chat:e:t1"));
    settle(&mut rt);
    assert!(has(&node(&mut rt, "chat:e:t1"), "expanded"));
    assert!(rt.rect_of("chat:e:t1:out").is_some(), "the output shows");
    assert!(rt.rect_of("chat:e:t1:exit").is_some(), "with the exit code");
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

    // A key that comes the moment a prompt shows was meant for something else.
    rt.update(|s, _| s.chat.ask(Approval::new("t1", "Again?", "rm -rf build")));
    rt.frame();
    rt.focus("chat:approval");
    assert!(key(&mut rt, "1"), "it is taken");
    rt.frame();
    assert!(key(&mut rt, "Escape"));
    rt.frame();
    assert_eq!(rt.state().answers.len(), 1, "but answers nothing");
    assert_eq!(rt.state().stops, 0, "and stops nothing");
    settle(&mut rt);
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
    rt.update(|s, _| {
        s.chat
            .stream("a2", "\n\nA new paragraph that grows the transcript.")
    });
    settle(&mut rt);
    assert_eq!(
        rt.stats().views_run - views,
        1,
        "one run for the token: the scroll that follows it, the fade of its words and the frames \
         after run none"
    );
}

#[test]
fn a_queued_message_keeps_its_chip_when_one_before_it_goes() {
    let mut chat = session(1);
    chat.set_status(TurnStatus::new("Thinking", "1s"));
    let mut rt = app(chat);
    rt.focus("chat:composer:field");
    for words in ["first", "second"] {
        rt.type_text(words);
        key(&mut rt, "Enter");
        rt.frame();
    }
    assert!(rt.rect_of("chat:queued:1").is_some());
    rt.update(|s, _| {
        s.chat.take_queued();
    });
    settle(&mut rt);
    assert!(rt.rect_of("chat:queued:0").is_none(), "the first went");
    assert!(
        rt.rect_of("chat:queued:1").is_some(),
        "the second keeps its key, so its chip stays where it was"
    );
}

#[test]
fn the_status_region_says_an_error_and_a_finished_reply() {
    let mut rt = app(session(1));
    // Each telling is a new region, keyed by how many came before it.
    let said = |rt: &mut Runtime<App>, n: u32| {
        let n = node(rt, &format!("chat:announce:{n}"));
        assert_eq!(n["role"], "status");
        n["name"].as_str().unwrap_or_default().to_string()
    };
    assert_eq!(
        said(&mut rt, 0),
        "",
        "nothing to say while the answer streams"
    );
    rt.update(|s, _| s.chat.finish_reply("a0"));
    rt.frame();
    assert_eq!(said(&mut rt, 1), "Replied");
    rt.update(|s, _| {
        s.chat.push(
            "err",
            AgentBody::Error {
                message: "The model is overloaded".into(),
            },
        )
    });
    rt.frame();
    assert_eq!(said(&mut rt, 2), "The model is overloaded");
    assert_eq!(
        node(&mut rt, "chat:e:err")["role"],
        "group",
        "the row itself does not say it again each time it is built"
    );
}

#[test]
fn a_cleared_session_builds_its_transcript_anew() {
    let mut rt = app(session(2));
    assert!(rt.rect_of("chat:log:0").is_some());
    rt.update(|s, _| {
        s.chat.clear();
        s.chat.user("q", &message("A new question"));
    });
    rt.frame();
    assert!(rt.rect_of("chat:log:0").is_none());
    assert!(rt.rect_of("chat:log:1").is_some());
}

#[test]
fn a_running_status_costs_no_view_runs() {
    let mut chat = session(1);
    chat.finish_reply("a0");
    chat.set_status(TurnStatus::new("Thinking", "1s"));
    let mut rt = app(chat);
    assert!(rt.rect_of("chat:status").is_some());
    let views = rt.stats().views_run;
    for _ in 0..30 {
        rt.advance(1.0 / 30.0);
        rt.frame();
    }
    assert_eq!(
        rt.stats().views_run,
        views,
        "the arc turns on the renderer's clock, not the view's"
    );
}

#[test]
fn a_long_finished_output_says_what_it_leaves_out_and_copies_it_whole() {
    let output: String = (1..=450).map(|n| format!("line {n}\n")).collect();
    let mut chat = session(1);
    let mut call = ToolCall::new(
        "Ran",
        "make test",
        ToolDetail::Shell {
            command: "make test".into(),
            output: output.clone(),
            exit: Some(0),
        },
    );
    call.status = ToolStatus::Done;
    call.open = true;
    chat.push("t1", AgentBody::Tool(Box::new(call)));
    let mut rt = app(chat);
    assert_eq!(
        node(&mut rt, "chat:e:t1:earlier")["name"],
        "50 earlier lines",
        "the last 400 show, under the count of the rest"
    );
    assert_eq!(rt.state().chat.copied(), None);
    assert!(rt.press_key("chat:e:t1:out:copy"));
    settle(&mut rt);
    assert_eq!(rt.clipboard().as_deref(), Some(output.as_str()));
    assert_eq!(
        rt.state().chat.copied(),
        Some("t1"),
        "its button shows the check"
    );
}

#[test]
fn only_the_output_copied_last_shows_its_check() {
    let mut chat = session(1);
    for id in ["t1", "t2"] {
        let mut call = ToolCall::new(
            "Ran",
            "make",
            ToolDetail::Shell {
                command: "make".into(),
                output: format!("{id}\n"),
                exit: Some(0),
            },
        );
        call.status = ToolStatus::Done;
        call.open = true;
        chat.push(id, AgentBody::Tool(Box::new(call)));
    }
    let mut rt = app(chat);
    assert!(rt.press_key("chat:e:t1:out:copy"));
    settle(&mut rt);
    assert!(rt.press_key("chat:e:t2:out:copy"));
    settle(&mut rt);
    assert_eq!(rt.clipboard().as_deref(), Some("t2\n"));
    assert_eq!(
        rt.state().chat.copied(),
        Some("t2"),
        "the first one's check goes"
    );
}

#[test]
fn output_that_grows_after_the_call_ends_is_counted_again() {
    let output: String = (1..=450).map(|n| format!("line {n}\n")).collect();
    let mut chat = session(1);
    let mut call = ToolCall::new(
        "Ran",
        "make test",
        ToolDetail::Shell {
            command: "make test".into(),
            output,
            exit: Some(0),
        },
    );
    call.status = ToolStatus::Done;
    call.open = true;
    chat.push("t1", AgentBody::Tool(Box::new(call)));
    let mut rt = app(chat);
    assert_eq!(
        node(&mut rt, "chat:e:t1:earlier")["name"],
        "50 earlier lines"
    );
    rt.update(|s, _| {
        if let Some(ToolDetail::Shell { output, .. }) = s.chat.tool_mut("t1").map(|c| &mut c.detail)
        {
            output.push_str("line 451\nline 452\n");
        }
    });
    settle(&mut rt);
    assert_eq!(
        node(&mut rt, "chat:e:t1:earlier")["name"],
        "52 earlier lines"
    );
}

#[test]
fn an_output_that_shows_whole_says_nothing_is_left_out() {
    let mut chat = session(1);
    let mut call = ToolCall::new(
        "Ran",
        "make test",
        ToolDetail::Shell {
            command: "make test".into(),
            output: "ok\n".into(),
            exit: Some(0),
        },
    );
    call.status = ToolStatus::Done;
    call.open = true;
    chat.push("t1", AgentBody::Tool(Box::new(call)));
    let mut rt = app(chat);
    assert!(rt.rect_of("chat:e:t1:out").is_some());
    assert!(rt.rect_of("chat:e:t1:earlier").is_none());
}

#[test]
fn the_same_error_twice_is_said_twice() {
    let mut rt = app(session(1));
    let error = || AgentBody::Error {
        message: "The model is overloaded".into(),
    };
    rt.update(|s, _| s.chat.push("e1", error()));
    rt.frame();
    assert_eq!(
        node(&mut rt, "chat:announce:1")["name"],
        "The model is overloaded"
    );
    rt.update(|s, _| s.chat.push("e2", error()));
    rt.frame();
    assert!(
        rt.rect_of("chat:announce:1").is_none(),
        "the first telling's region is gone"
    );
    assert_eq!(
        node(&mut rt, "chat:announce:2")["name"],
        "The model is overloaded",
        "a new region says it again"
    );
}

#[test]
fn a_message_of_the_person_is_an_article_named_by_the_app() {
    let mut rt = app(session(1));
    let n = node(&mut rt, "chat:e:q0");
    assert_eq!(n["role"], "article");
    assert_eq!(n["name"], "You said");
}

#[test]
fn shift_tab_from_the_composer_reaches_the_prompt_which_answers_its_keys() {
    let mut chat = session(1);
    chat.set_status(TurnStatus::new("Working", "1s"));
    chat.ask(Approval::new("t1", "Run this command?", "make"));
    let mut rt = app(chat);
    rt.focus("chat:composer:field");
    assert!(rt.key_down(&KeyEvent::new("Tab").shift()));
    rt.frame();
    assert!(
        common::focused(&rt).starts_with("chat:approval"),
        "the focus is in the prompt, not {}",
        common::focused(&rt)
    );
    assert!(key(&mut rt, "1"));
    settle(&mut rt);
    assert_eq!(
        rt.state().answers,
        [("t1".to_string(), ApprovalChoice::Once)]
    );
}

#[test]
fn under_reduced_motion_a_running_status_holds_still() {
    let mut chat = session(1);
    chat.finish_reply("a0");
    chat.set_status(TurnStatus::new("Thinking", "1s"));
    let mut rt = app(chat);
    assert!(rt.is_animating(), "the arc turns");
    rt.set_reduced_motion(true);
    settle(&mut rt);
    assert!(rt.rect_of("chat:status:arc:still").is_some());
    assert!(!rt.is_animating(), "nothing turns or shimmers");
    rt.set_reduced_motion(false);
    settle(&mut rt);
    assert!(rt.rect_of("chat:status:arc").is_some());
    assert!(rt.is_animating(), "with motion back, the arc turns again");
}
