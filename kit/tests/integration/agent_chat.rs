//! The agent chat with no window: an answer that streams in rebuilds its own row and costs the
//! same in a long session as in a short one, a tool call opens on press, the approval answers to
//! its keys, `/` and `@` open their menus, and Enter while a turn runs queues the message.

use crate::common;

use std::rc::Rc;

use common::{has, key, node};
use weft::{Cx, El, KeyEvent, Mods, Runtime, col};
use weft_kit::{
    AgentBody, AgentChat, AgentChatWords, AgentContext, AgentOption, AgentSession, AgentTool,
    Approval, ApprovalChoice, ContextWords, DiffModel, Outgoing, ServerState, SessionSummary,
    Suggestion, ToolCall, ToolCallWords, ToolDetail, ToolServer, ToolStatus, TurnStatus,
};
use weft_md::Markdown;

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
        rest: w("Show the rest"),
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

/// Clicking the context circle opens a floating popover anchored above it without folding the
/// session list or squeezing the transcript. At genuinely narrow widths (< 609 px) the session
/// list folds independently of the popover; at every width the popover stays inside the chat.
#[test]
fn context_circle_opens_floating_popover_without_squeezing_transcript() {
    // (width, the session list shows)
    for (width, list) in [(1300.0, true), (760.0, true), (520.0, false)] {
        let mut rt = app(AgentSession::new());
        rt.update(|s, _| s.width = Some(width));
        settle(&mut rt);
        let main_before = rt.rect_of("chat:main").expect("the transcript");
        let trigger = rt
            .rect_of("chat:context")
            .expect("the context circle trigger");
        assert!(rt.press_key("chat:context"));
        settle(&mut rt);
        let main_after = rt.rect_of("chat:main").expect("the transcript");
        let panel = rt.rect_of("chat:context:panel").expect("the popover panel");
        assert_eq!(
            rt.rect_of("chat:sessions").is_some(),
            list,
            "{width}: the session list shows: {list}"
        );
        assert!(
            (main_before.w - main_after.w).abs() < 1.0,
            "{width}: opening the floating popover never squeezes the transcript: {main_before:?} -> {main_after:?}"
        );
        assert!(
            panel.y + panel.h <= trigger.y + 1.0,
            "{width}: the popover opens above the context circle: panel={panel:?} trigger={trigger:?}"
        );
        assert!(
            panel.x + panel.w <= width + 0.5,
            "{width}: the popover stays inside the chat: {panel:?}"
        );
        assert!(rt.press_key("chat:context:panel:close"));
        settle(&mut rt);
        assert!(rt.rect_of("chat:context:panel").is_none());
    }
}

/// An app that opens the popover itself, from a shortcut, takes the focus into it.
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

/// The floating context popover holds Tab focus inside itself and returns focus to the context
/// circle button when closed.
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
            "Tab stays in the popover, not on {at}"
        );
    }
    assert!(rt.press_key("chat:context:panel:close"));
    settle(&mut rt);
    assert!(!rt.state().chat.context_open());
    assert_eq!(
        common::focused(&rt),
        "chat:context",
        "the focus is back on the context circle button"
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

fn tap(rt: &mut Runtime<App>, x: f32, y: f32) {
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
}

/// Two questions in a row: what answers the first, twice, does not answer the second.
#[test]
fn a_second_click_does_not_answer_the_question_that_comes_next() {
    let mut chat = session(1);
    chat.ask(Approval::new("t1", "Run this command?", "ls"));
    let mut rt = app(chat);
    settle(&mut rt);
    let click = |rt: &mut Runtime<App>, key: &str| {
        let r = rt.rect_of(key).expect(key);
        let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        tap(rt, x, y);
        (x, y)
    };
    let (x, y) = click(&mut rt, "chat:approval:0:1:once");
    assert_eq!(rt.state().answers.len(), 1);
    rt.update(|s, _| {
        s.chat
            .ask(Approval::new("t2", "Run this command?", "rm -rf build"))
    });
    rt.frame();
    tap(&mut rt, x, y);
    rt.frame();
    assert_eq!(rt.state().answers.len(), 1, "the second is still asked");
    assert!(rt.state().chat.approval().is_some());
    settle(&mut rt);
    click(&mut rt, "chat:approval:0:2:once");
    assert_eq!(rt.state().answers[1].0, "t2");
}

#[test]
fn what_a_question_does_not_say_cannot_be_allowed() {
    let mut chat = session(1);
    chat.ask(Approval::new("t1", "Use this tool?", " \n"));
    let mut rt = app(chat);
    settle(&mut rt);
    assert!(rt.rect_of("chat:approval:0:1:once").is_none());
    assert!(rt.rect_of("chat:approval:0:1:always").is_none());
    rt.focus("chat:approval");
    assert!(key(&mut rt, "1"));
    assert!(rt.state().answers.is_empty());
    assert!(key(&mut rt, "3"));
    assert_eq!(rt.state().answers[0].1, ApprovalChoice::Deny);
}

/// A command that looks like `ls` and is not: what comes after it has to be seen first.
#[test]
fn a_question_is_not_allowed_before_its_end_was_in_view() {
    let mut chat = session(1);
    let command = format!("ls{}rm -rf build", "\n".repeat(60));
    chat.ask(Approval::new("t1", "Run this command?", command));
    let mut rt = app(chat);
    assert!(rt.rect_of("chat:approval:0:1:once").is_none());
    rt.focus("chat:approval");
    assert!(key(&mut rt, "1") && key(&mut rt, "2"));
    settle(&mut rt);
    assert!(rt.state().answers.is_empty());
    // A view at a time, with no line between two of them left out.
    let detail = "chat:approval:0:1:detail";
    let mut seen = rt.scroll_state(detail).unwrap();
    for pages in 1.. {
        assert!(pages < 9, "the end never comes");
        let r = rt.rect_of("chat:approval:0:1:rest").unwrap();
        let at = (r.x + 9.0, r.y + r.h / 2.0);
        tap(&mut rt, at.0, at.1);
        rt.frame();
        assert_eq!(common::focused(&rt), "chat:approval");
        for _ in 0..240 {
            rt.advance(1.0 / 120.0);
            rt.frame();
            if rt.rect_of("chat:approval:0:1:rest").is_none() {
                break;
            }
        }
        let now = rt.scroll_state(detail).unwrap();
        assert!(now.offset.y > seen.offset.y);
        assert!(now.offset.y < seen.offset.y + seen.viewport.h);
        seen = now;
        if now.at_end {
            break;
        }
    }
    // The buttons that allow are there now: a click meant for the one before them.
    let r = rt.rect_of("chat:approval:0:1:once").unwrap();
    tap(&mut rt, r.x + 9.0, r.y + r.h / 2.0);
    assert!(rt.state().answers.is_empty());
    settle(&mut rt);
    tap(&mut rt, r.x + 9.0, r.y + r.h / 2.0);
    assert_eq!(rt.state().answers.len(), 1);
}

/// Two sessions of one chat, each at its first question, shown one in the place of the other.
#[test]
fn a_question_is_read_in_its_own_session() {
    let asks = |no: u64, command: &str| {
        let mut chat = session(1).numbered(no);
        chat.ask(Approval::new("t1", "Run this command?", command));
        chat
    };
    // Short ones: the second is all in view too, and is allowed.
    let mut rt = app(asks(1, "ls"));
    settle(&mut rt);
    rt.update(|s, _| s.chat = asks(2, "pwd"));
    settle(&mut rt);
    let r = rt.rect_of("chat:approval:2:1:once").unwrap();
    tap(&mut rt, r.x + 9.0, r.y + r.h / 2.0);
    assert_eq!(rt.state().answers.len(), 1);

    // Long ones: that the end of the first was seen says nothing of the second.
    let long = |first: &str| format!("{first}{}", "\nls".repeat(60));
    let mut rt = app(asks(1, &long("cd /tmp")));
    settle(&mut rt);
    rt.update(|_, a| a.scroll_to_end("chat:approval:1:1:detail"));
    settle(&mut rt);
    assert!(rt.rect_of("chat:approval:1:1:once").is_some());
    rt.update(|s, _| s.chat = asks(2, &long("cd /")));
    settle(&mut rt);
    let now = rt.scroll_state("chat:approval:2:1:detail").unwrap();
    assert_eq!(now.offset.y, 0.0);
    assert!(rt.rect_of("chat:approval:2:1:once").is_none());
    rt.focus("chat:approval");
    assert!(key(&mut rt, "1") && key(&mut rt, "2"));
    assert!(rt.state().answers.is_empty());
}

#[test]
fn a_long_question_scrolls_over_its_answers() {
    let mut chat = session(1);
    let change = "a line of the file\n".repeat(400);
    chat.ask(Approval::new("t1", "Make this change?", change).always("Allow every edit"));
    let mut rt = app(chat);
    settle(&mut rt);
    let (detail, deny) = (
        rt.rect_of("chat:approval:0:1:detail").unwrap(),
        rt.rect_of("chat:approval:0:1:deny").unwrap(),
    );
    assert!(detail.h <= 220.0, "{detail:?}");
    assert!(deny.y >= detail.y + detail.h && deny.h > 0.0);
    assert!(rt.rect_of("chat:composer").is_some());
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
fn output_changed_to_one_as_long_is_counted_again() {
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
            output.replace_range(6..7, " ");
        }
    });
    settle(&mut rt);
    assert_eq!(
        node(&mut rt, "chat:e:t1:earlier")["name"],
        "49 earlier lines",
        "two lines are one"
    );
}

/// Scrolled up in one session, the person opens another: it shows its end, and no button back
/// to it.
#[test]
fn another_session_opens_at_its_end() {
    let mut rt = app(session(30).numbered(1));
    let (_, end) = rt.scroll_offset("chat:scroll").unwrap();
    assert!(end > 100.0, "the session is longer than the view: {end}");
    rt.scroll_by("chat:scroll", 0.0, -1e6);
    settle(&mut rt);
    assert!(rt.scroll_offset("chat:scroll").unwrap().1 < 1.0);

    rt.update(|s, _| s.chat = session(30).numbered(2));
    settle(&mut rt);
    // At its end: there is no further to go. The height of the session is known better by now
    // than it was at first, so the offset of the end is not compared with that one.
    let (_, at) = rt.scroll_offset("chat:scroll").unwrap();
    assert!(at > 100.0, "{at}");
    rt.scroll_by("chat:scroll", 0.0, 1e6);
    settle(&mut rt);
    let (_, further) = rt.scroll_offset("chat:scroll").unwrap();
    assert!((further - at).abs() < 1.0, "{at} of {further}");
    assert!(rt.rect_of("chat:latest:bar").is_none());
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

/// Presses on the start of the text `from` (or its end), moves to that of `to` and lets go.
fn drag(rt: &mut Runtime<App>, from: (&str, bool), to: (&str, bool)) {
    let mut at = |(key, end): (&str, bool)| {
        let r = common::rect(rt, key);
        // The middle of the first line of the text, or of its last.
        if end {
            (r.right() - 0.5, r.bottom() - 8.0)
        } else {
            (r.x + 0.5, r.y + 8.0)
        }
    };
    let (a, b) = (at(from), at(to));
    rt.pointer_down(a.0, a.1);
    rt.pointer_move(b.0, b.1);
    rt.pointer_up(b.0, b.1);
    rt.frame();
}

/// An answer is selected as a message of the person is, while it streams in too, and what can be
/// pressed in it still answers.
#[test]
fn an_answer_is_selected_and_copied_and_its_link_and_code_still_answer() {
    let mut chat = AgentSession::new();
    chat.user("q", &message("How?"));
    chat.push(
        "a",
        AgentBody::Reply {
            text: Box::new(Markdown::new().key("a:md").open_links()),
            streaming: true,
        },
    );
    chat.stream(
        "a",
        "The **first** paragraph.\n\nThe second one.\n\n[docs](https://example.org/a)\n\n```sh\ncargo test\n```\n\nIt goes",
    );
    let mut rt = app(chat);
    drag(&mut rt, ("a:md/b1", false), ("a:md/b2", true));
    assert!(rt.key_down(&KeyEvent::new("c").cmd()));
    let both = "The first paragraph.\n\nThe second one.";
    assert_eq!(rt.clipboard().as_deref(), Some(both));

    // More of the answer comes: the selection stays on its words, and the new ones join one.
    rt.update(|s, _| s.chat.stream("a", " on and on."));
    settle(&mut rt);
    assert_eq!(rt.selected_text().as_deref(), Some(both));
    drag(&mut rt, ("a:md/b4/code", false), ("a:md/b5", true));
    assert_eq!(
        rt.selected_text().as_deref(),
        Some("cargo test\n\nIt goes on and on.")
    );

    assert!(rt.press_key("a:md/b4/copy"));
    assert_eq!(rt.clipboard().as_deref(), Some("cargo test"));
    let link = common::rect(&mut rt, "a:md/b3");
    rt.press_at(link.x + 8.0, link.y + 8.0);
    assert_eq!(rt.opened_urls(), ["https://example.org/a"]);
}

/// A selection over messages that have scrolled away has all of their words, as they show.
#[test]
fn a_selection_over_messages_that_are_not_built_copies_all_of_them() {
    let answer = "Intro **words**.\n\nThen a list:\n\n- one\n- two";
    let said = "Intro words.\n\nThen a list:\n\n- one\n- two";
    let mut chat = AgentSession::new();
    for i in 0..40 {
        chat.user(format!("q{i}"), &message(&format!("Question {i}")));
        chat.push(
            format!("t{i}"),
            AgentBody::Thinking {
                summary: "Thought".into(),
                text: "Aside".into(),
                running: false,
                open: false,
            },
        );
        chat.begin_reply(format!("a{i}"));
        chat.stream(&format!("a{i}"), answer);
        chat.finish_reply(&format!("a{i}"));
    }
    let mut rt = app(chat);
    let all: Vec<String> = (0..40).map(|i| format!("Question {i}\n\n{said}")).collect();

    // Everything, with the first messages not built.
    assert!(rt.rect_of("chat:e:q0").is_none());
    assert!(rt.select_all_content());
    assert_eq!(rt.selected_text(), Some(all.join("\n\n")));

    // From the second paragraph of the first answer, which then leaves the view.
    rt.scroll_by("chat:scroll", 0.0, -1e6);
    settle(&mut rt);
    let from = common::rect(&mut rt, "a0:md/b2");
    rt.press_at(from.x + 0.5, from.y + 8.0);
    rt.scroll_by("chat:scroll", 0.0, 1e6);
    settle(&mut rt);
    assert!(rt.rect_of("a0:md").is_none());
    let to = common::rect(&mut rt, "a39:md/b1");
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    rt.press_at_with(to.right() - 0.5, to.y + 8.0, 1, shift);
    let want = format!(
        "Then a list:\n\n- one\n- two\n\n{}\n\nQuestion 39\n\nIntro words.",
        all[1..39].join("\n\n")
    );
    assert_eq!(rt.selected_text(), Some(want));
}

/// Cmd+A takes all of the messages whatever is around them: an agent at work has a tool call, a
/// thought or an answer with no words yet at the end, and its tool calls may fill the view.
#[test]
fn all_of_a_chat_is_selected_with_entries_of_no_words_at_its_ends_and_in_all_of_the_view() {
    type Body = fn() -> AgentBody<App>;
    let thinking: Body = || AgentBody::Thinking {
        summary: "Thinking".into(),
        text: "Aside".into(),
        running: true,
        open: true,
    };
    let tool: Body = || {
        AgentBody::Tool(Box::new(ToolCall::new(
            "Ran",
            "make test",
            ToolDetail::Shell {
                command: "make test".into(),
                output: "ok".into(),
                exit: Some(0),
            },
        )))
    };
    let error: Body = || AgentBody::Error {
        message: "Lost the connection".into(),
    };
    let plan: Body = || AgentBody::Plan { steps: Vec::new() };
    let answer: Body = || AgentBody::Reply {
        text: Box::new(Markdown::new()),
        streaming: true,
    };
    for turns in [1, 20] {
        for (k, body) in [thinking, tool, error, plan, answer].iter().enumerate() {
            for around in [1, 60] {
                let mut chat = AgentSession::new();
                for i in 0..around {
                    chat.push(format!("before{i}"), body());
                }
                let mut want = Vec::new();
                for i in 0..turns {
                    chat.user(format!("q{i}"), &message(&format!("Question {i}")));
                    chat.begin_reply(format!("a{i}"));
                    chat.stream(&format!("a{i}"), "Some **words**.");
                    chat.finish_reply(&format!("a{i}"));
                    want.push(format!("Question {i}\n\nSome words."));
                }
                for i in 0..around {
                    chat.push(format!("after{i}"), body());
                }
                let mut rt = app(chat);
                let case = format!("body {k}, {turns} turns, {around} around");
                assert!(rt.select_all_content(), "{case}");
                assert_eq!(rt.selected_text(), Some(want.join("\n\n")), "{case}");
            }
        }
    }
}

/// An edit that is open when its session is first shown has its diff, and a selection over it has
/// the diff's lines whether the edit is in the view or has scrolled away.
#[test]
fn an_open_diff_is_copied_with_the_messages_around_it_in_and_out_of_view() {
    let old: String = (0..60).map(|i| format!("line {i}\n")).collect();
    let new = old.replace("line 30\n", "line thirty\n\n");
    let lines = "line 27\nline 28\nline 29\nline 30\nline thirty\n \nline 31\nline 32\nline 33";
    for (before, after) in [(1, 0), (1, 40), (30, 0), (30, 40)] {
        let mut chat = AgentSession::new();
        let mut want = Vec::new();
        for i in 0..before {
            chat.user(format!("b{i}"), &message(&format!("Before {i}")));
            want.push(format!("Before {i}"));
        }
        for (id, open) in [("open", true), ("closed", false)] {
            let mut call = ToolCall::new(
                "Edited",
                "a.txt",
                ToolDetail::Edit {
                    path: "a.txt".into(),
                    diff: DiffModel::new(&old, &new),
                },
            );
            call.open = open;
            chat.push(id, AgentBody::Tool(Box::new(call)));
        }
        want.push(lines.into());
        for i in 0..after {
            chat.user(format!("a{i}"), &message(&format!("After {i}")));
            want.push(format!("After {i}"));
        }
        let mut rt = app(chat);
        let case = format!("{before} before, {after} after");
        assert!(rt.select_all_content(), "{case}");
        assert_eq!(rt.selected_text(), Some(want.join("\n\n")), "{case}");
        for to in [-1e6, 700.0, 1e6] {
            rt.scroll_by("chat:scroll", 0.0, to);
            settle(&mut rt);
            assert_eq!(rt.selected_text(), Some(want.join("\n\n")), "{case} {to}");
        }
        // At once after a long way, while the rows there wait to be built.
        rt.clear_selection();
        rt.set_row_budget(1);
        rt.scroll_by("chat:scroll", 0.0, -1e6);
        assert!(rt.select_all_content(), "{case}");
        assert_eq!(
            rt.selected_text(),
            Some(want.join("\n\n")),
            "{case} at once"
        );
    }
}

/// Wherever in a message a selection begins, its copy is the same once the message has scrolled
/// away: the line breaks that are selected stay, and the break before a paragraph is not one.
#[test]
fn a_copy_is_the_same_after_the_message_it_begins_in_has_left_the_view() {
    let mut chat = AgentSession::new();
    chat.user("q", &message("first line\nsecond line\n\nfourth line"));
    chat.begin_reply("a");
    chat.stream("a", "Intro **words**.\n\n- one\n- two\n\nLast.");
    chat.finish_reply("a");
    for i in 0..40 {
        chat.user(format!("q{i}"), &message(&format!("Question {i}")));
    }
    let mut rt = app(chat);
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    let mut starts = std::collections::BTreeSet::new();
    for row in ["chat:e:q", "chat:e:a"] {
        rt.scroll_by("chat:scroll", 0.0, -1e6);
        settle(&mut rt);
        let r = common::rect(&mut rt, row);
        let mut y = r.y + 2.0;
        while y < r.bottom() {
            for x in [12.5, 20.0, 40.0, 60.0, r.w - 14.0] {
                rt.scroll_by("chat:scroll", 0.0, -1e6);
                settle(&mut rt);
                rt.clear_selection();
                rt.press_at(r.x + x, y);
                let to = common::rect(&mut rt, "chat:e:q0");
                rt.press_at_with(to.x + 40.0, to.y + to.h / 2.0, 1, shift);
                let Some(built) = rt.selected_text() else {
                    continue;
                };
                rt.scroll_by("chat:scroll", 0.0, 1e6);
                settle(&mut rt);
                assert!(rt.rect_of(row).is_none());
                assert_eq!(rt.selected_text().as_ref(), Some(&built), "{row} {x} {y}");
                starts.insert(built);
            }
            y += 7.0;
        }
    }
    let begins = |s: &str| starts.iter().any(|t| t.starts_with(s));
    assert!(begins("\nsecond line"), "{starts:?}");
    assert!(begins("- one\n- two\n\nLast."), "{starts:?}");
    assert!(begins("Last."), "{starts:?}");
}
