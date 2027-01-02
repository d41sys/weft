//! What the window shows.

use weft::kit::{AgentChat, AgentSession, Button, ButtonVariant, Dialog, TextInput};
use weft::{Cx, El, Justify, OpenOptions, col, el, row};

use crate::chat::{CHAT, Chat};
use crate::demo;
use crate::words;

fn session(s: &Chat) -> &AgentSession<Chat> {
    &s.talk().session
}

fn session_mut(s: &mut Chat) -> &mut AgentSession<Chat> {
    &mut s.talk_mut().session
}

/// The window: the conversations at the side, and the one shown.
pub fn view(s: &Chat, cx: &Cx) -> El<Chat> {
    let talk = s.talk();
    let mut chat = AgentChat::new(CHAT, words::chat(), session, session_mut)
        .models(s.models())
        .efforts(s.efforts.iter().cloned())
        .commands(s.commands.clone())
        .sessions(s.sessions.clone(), talk.id.clone().unwrap_or_default())
        .on_send(|s: &mut Chat, a, message| s.send(message, a))
        .on_stop(|s: &mut Chat, _| s.stop())
        .on_approval(|s: &mut Chat, _, asked, choice| s.decide(&asked, choice))
        .on_retry(|s: &mut Chat, _, _| s.retry())
        .on_attach(|_, a| a.open_panel(ATTACH, OpenOptions::new().multiple(true)))
        .on_model(|s: &mut Chat, _, id| s.choose_model(id))
        .on_effort(|s: &mut Chat, _, id| s.choose_effort(&id))
        .on_session(|s: &mut Chat, a, id| s.go(&id, a))
        .on_new_session(Chat::start)
        .on_copy_reply("Copy answer", |s: &mut Chat, a, id| {
            if let Some(text) = s.answer(&id) {
                a.copy(text);
            }
        });
    if let Some((used, size)) = talk.usage {
        chat = chat.usage("Context used", used, size);
    }
    if !talk.replaying {
        chat = chat.greeting("What are we working on?").starters([
            "Explain an idea to me",
            "Help me write a message",
            "Plan my week with me",
        ]);
    }
    let mut root = col().w_full().h_full().child(chat.build(s, cx));
    if s.busy() {
        root = root.child(
            el().key("clock")
                .absolute()
                .on_interval(1.0, |s: &mut Chat| s.tick()),
        );
    }
    if s.demo_goes_on() {
        root = root.child(
            el().key("demo")
                .absolute()
                .on_interval_with(demo::BEAT, |s: &mut Chat, a| s.demo_step(a)),
        );
    }
    match &s.rename {
        Some(name) => root.children(rename(name, cx)),
        None => root,
    }
}

/// The name of the file panel for attachments.
pub const ATTACH: &str = "attach";

/// The dialog that gives the conversation another name.
fn rename(name: &str, cx: &Cx) -> [El<Chat>; 2] {
    let t = cx.theme();
    Dialog::new("rename", "Rename chat")
        .close_label("Close")
        .size(400.0)
        .initial_focus("rename-name:input")
        .child(
            TextInput::new("rename-name", "Name", name)
                .on_change(|s: &mut Chat, _, name| s.rename = Some(name))
                .on_submit(|s: &mut Chat, a| s.renamed(a))
                .build(cx),
        )
        .child(
            row()
                .w_full()
                .gap(t.spacing.s2)
                .justify(Justify::End)
                .child(
                    Button::new("rename-cancel", "Cancel")
                        .variant(ButtonVariant::Secondary)
                        .on_press(|s: &mut Chat, _| s.rename = None)
                        .build(cx),
                )
                .child(
                    Button::new("rename-save", "Rename")
                        .on_press(|s: &mut Chat, a| s.renamed(a))
                        .build(cx),
                ),
        )
        .on_dismiss(|s: &mut Chat, _| s.rename = None)
        .build(cx)
}
