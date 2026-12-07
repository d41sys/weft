//! A chat: a long conversation to read and find in, messages that end with their time, and a
//! composer with suggestions for `@` and `/`.

use weft::{
    Align, Cx, El, FindOptions, FindStatus, KeyEvent, Role, col, list, row, text, text_field,
};
use weft_kit::{Attachment, Composer, Suggestion, Trigger};

use super::{button, readout};
use crate::Kit;

/// One message of the conversation.
#[derive(Clone, Debug)]
pub struct Msg {
    pub who: &'static str,
    pub body: String,
    pub time: String,
}

const PEOPLE: [&str; 3] = ["Ada", "Abel", "Zed"];
const LINES: [&str; 8] = [
    "Can you send the résumé before Friday?",
    "Sure, I will attach the café report as well.",
    "The new build is green, ship it.",
    "Lunch at the Café on Main Street, or somewhere quieter that has room for the whole team?",
    "Reviewing the design notes now.",
    "Please check the ＣＡＦＥ sign in the header, it is set in full-width letters.",
    "Done.",
    "Thanks! I merged it and left a few comments about the spacing under the title.",
];

/// The conversation the page starts with: 80 messages that repeat these lines.
pub fn conversation() -> Vec<Msg> {
    (0..80)
        .map(|i| Msg {
            who: PEOPLE[i % 3],
            body: LINES[(i * 5 + i / 8) % LINES.len()].to_string(),
            time: format!("{}:{:02}", 9 + i / 12, (i * 7) % 60),
        })
        .collect()
}

/// What a message says, for the search of rows that are not built: its name, then its words.
fn said(m: &Msg) -> String {
    format!("{}\n{}", m.who, m.body)
}

fn people() -> Vec<Suggestion> {
    [
        ("Ada Lovelace", "Engineering"),
        ("Abel Tasman", "Design"),
        ("Zed Shaw", "Guest"),
        ("Anna Brown", "Design"),
        ("Cabal Ops", "Bot"),
    ]
    .into_iter()
    .map(|(n, d)| {
        Suggestion::new(n)
            .detail(d)
            .icon(weft::Builtin::File)
            .mark("mention", n.to_lowercase().replace(' ', "-"))
    })
    .collect()
}

fn commands() -> Vec<Suggestion> {
    [
        ("summarize", "Sum up the thread"),
        ("translate", "Into another language"),
        ("shorten", "Make it brief"),
    ]
    .into_iter()
    .map(|(c, d)| Suggestion::new(c).detail(d).text(format!("/{c} ")))
    .collect()
}

fn find_status_words(status: &Option<FindStatus>) -> String {
    match status {
        Some(st) if !st.query.is_empty() && st.count == 0 => "No matches".to_string(),
        Some(st) if !st.query.is_empty() => {
            format!("{} of {}", st.current.map_or(0, |c| c + 1), st.count)
        }
        _ => String::new(),
    }
}

fn find_bar(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let focused = cx.focus_within("chat-findbar");
    row()
        .key("chat-findbar")
        .align(Align::Center)
        .gap(t.spacing.s2)
        .pad(t.spacing.s2)
        .fill(c.raised)
        .border(1.0, if focused { c.accent } else { c.line })
        .radius(t.radii.medium)
        .child(
            text_field("chat-find")
                .label("Find in conversation")
                .value(&s.find_query)
                .placeholder("Find in conversation")
                .grow(1.0)
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .font_size(t.text.md.size)
                .color(c.text_strong)
                .fill(c.sunken)
                .focus_ring(weft::Color::TRANSPARENT)
                .radius(t.radii.small)
                .on_change(|s: &mut Kit, a, q: &str| {
                    s.find_query = q.to_string();
                    a.find(q, FindOptions::default());
                })
                .on_submit(|_: &mut Kit, a| a.find_next())
                .on_key_with(|s: &mut Kit, a, ev: &KeyEvent| match ev.key.as_str() {
                    "Escape" => {
                        close_find(s, a);
                        true
                    }
                    "Enter" if ev.mods.shift => {
                        a.find_prev();
                        true
                    }
                    _ => false,
                }),
        )
        .child(readout(
            t,
            "chat-find-count",
            find_status_words(&s.find_status),
        ))
        .child(
            button(cx, "chat-find-prev", "Previous", |_| {})
                .on_press_with(|_: &mut Kit, a| a.find_prev()),
        )
        .child(
            button(cx, "chat-find-next", "Next", |_| {})
                .on_press_with(|_: &mut Kit, a| a.find_next()),
        )
        .child(
            button(cx, "chat-find-close", "Close", |_| {})
                .on_press_with(|s: &mut Kit, a| close_find(s, a)),
        )
}

fn close_find(s: &mut Kit, a: &mut weft::Act) {
    s.find_open = false;
    s.find_query.clear();
    s.find_status = None;
    a.find_clear();
    a.focus("composer:field");
}

/// Cmd+F: the find field is there, and has the focus.
pub fn open_find(s: &mut Kit, a: &mut weft::Act) {
    if s.page == crate::Page::Chat {
        s.find_open = true;
        a.focus("chat-find");
    }
}

fn message_row(s: &Kit, cx: &Cx, i: usize) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let m = &s.chat[i];
    let time = text(m.time.clone())
        .font_size(t.text.sm.size)
        .color(c.text_muted)
        .margin_start(t.spacing.s2);
    col()
        .key(format!("msg-{i}"))
        .w_full()
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .child(
            text(m.who)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        )
        .child(
            text(m.body.clone())
                .key(format!("body-{i}"))
                .w_full()
                .font_size(t.text.md.size)
                .color(c.text_body)
                .trailing(time),
        )
}

pub fn chat(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let conversation = col()
        .w_full()
        .h(410.0)
        .selectable()
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .clip()
        .child(
            col()
                .key("chat-scroll")
                .w_full()
                .grow(1.0)
                .scroll_y()
                .pad_xy(0.0, t.spacing.s1)
                .child(
                    list(
                        "chat-list",
                        s.chat.len(),
                        |i| format!("m{i}"),
                        |s: &Kit, cx: &Cx, i| message_row(s, cx, i),
                    )
                    .w_full()
                    .role(Role::Feed)
                    .label("Conversation")
                    .a11y_items(s.chat.len(), Some)
                    .estimate(|_| 50.0)
                    .row_text(|s: &Kit, i| said(&s.chat[i])),
                ),
        );
    let composer = Composer::new("composer", "Message", "Send")
        .placeholder("Message the team: @ mentions, / commands")
        .rows(1, 4)
        .paste_transform(|t| t.replace('\t', "    "))
        .before_send(|m| m.text.chars().count() <= 500)
        .suggestions(
            "Suggestions",
            "No one matches",
            [Trigger::new('@'), Trigger::new('/').at_line_start()],
            |ch| if ch == '@' { people() } else { commands() },
        )
        .bind(&s.composer, |s: &mut Kit| &mut s.composer)
        .on_send(|s: &mut Kit, a, m| {
            let at = s.chat.len();
            s.chat.push(Msg {
                who: "You",
                body: m.text.trim().to_string(),
                time: "now".to_string(),
            });
            s.sent_files += m.attachments.len();
            a.scroll_to_row("chat-list", at, Align::End);
        })
        .build(cx);
    let mut page = col().gap(t.spacing.s3).w(760.0);
    if s.find_open {
        page = page.child(find_bar(s, cx));
    }
    page.child(conversation).child(composer).child(
        row()
            .gap(t.spacing.s3)
            .align(Align::Center)
            .child(button(cx, "chat-attach", "Attach a file", |s: &mut Kit| {
                let n = s.composer.attachments().len() + 1;
                s.composer
                    .attach(Attachment::new(format!("f{n}"), format!("notes-{n}.pdf")));
            }))
            .child(readout(
                t,
                "chat-readout",
                format!("{} messages, {} files sent", s.chat.len(), s.sent_files),
            )),
    )
}
