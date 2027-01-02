//! Chat and AI: ChatMessage, Composer, ConversationItem, TypingIndicator, Workspace, AiMascot,
//! MascotPanel, WorkingIndicator and VoiceVisualizer.

use weft::{Align, Builtin, Color, ColorExt, Cx, El, col, row, wrap_row};
use weft_kit::{
    AiMascot, Attachment, Button, ButtonSize, ButtonVariant, Card, CardStyle, ChatMessage,
    Composer, ConversationItem, DescriptionList, DescriptionRow, IconButton, MascotLook,
    MascotPanel, MascotPanelStyle, MascotState, MessageRole, OptionRow, Presence, Segmented,
    Slider, SpinnerVariant, StatusBar, StatusBarItem, StippleShape, Suggestion, Switch, Text,
    TextInk, Tone, Trigger, TypingIndicator, VoiceState, VoiceVariant, VoiceVisualizer,
    WindowTitlebar, WorkingIndicator, Workspace, WorkspaceHost, WorkspaceLabels, WorkspaceModel,
    WorkspaceTab,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, captioned, demos, readout, stage_w};

/// The gallery's only `WorkspaceHost`: the trait hands one `WorkspaceModel` per state, so every
/// `Workspace` in the gallery binds this one.
impl WorkspaceHost for App {
    fn workspace(&mut self) -> &mut WorkspaceModel {
        &mut self.modules_blocks.modules_a.workspace
    }
}

fn message_actions(key: &str, cx: &Cx) -> El<App> {
    row()
        .gap(2.0)
        .child(
            IconButton::new(format!("{key}:copy"), "Copy message", Builtin::Copy)
                .size(ButtonSize::XSmall)
                .build(cx),
        )
        .child(
            IconButton::new(format!("{key}:like"), "Good answer", Builtin::ThumbsUp)
                .size(ButtonSize::XSmall)
                .build(cx),
        )
}

pub fn chat_message(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("chat-message")
        .example(
            Example::new(
                "chat-message-roles",
                "Roles",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        ChatMessage::new(
                            "chat-message-user",
                            "Ada Lovelace",
                            MessageRole::User,
                            "10:14",
                            "Can you check idle wakeups across the new indicators?",
                        )
                        .build(cx),
                    )
                    .child(
                        ChatMessage::new(
                            "chat-message-assistant",
                            "Weft Assistant",
                            MessageRole::Assistant,
                            "10:14",
                            "Verified: the typing, working and voice indicators draw no frames while idle or under reduced motion.",
                        )
                        .initials("WA")
                        .badge("Agent")
                        .build(cx),
                    )
                    .child(
                        ChatMessage::new(
                            "chat-message-system",
                            "System",
                            MessageRole::System,
                            "10:15",
                            "Ana joined the conversation.",
                        )
                        .build(cx),
                    ),
            )
            .description("User, Assistant and System rows; the role sets the avatar's tone and the badge.")
            .code(
                r#"ChatMessage::new("m1", "Ada Lovelace", MessageRole::User, "10:14", "Can you check…")
    .build(cx);
ChatMessage::new("m2", "Weft Assistant", MessageRole::Assistant, "10:14", "Verified…")
    .initials("WA")
    .badge("Agent")
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "chat-message-footer",
                "Actions on hover",
                ChatMessage::new(
                    "chat-message-actions",
                    "Weft Assistant",
                    MessageRole::Assistant,
                    "10:16",
                    "Here is the summary of the thread, with the three open questions at the end.",
                )
                .initials("WA")
                .show_badge(false)
                .actions(message_actions("chat-message-actions", cx))
                .build(cx),
            )
            .description("The app's actions (copy, rate, retry) float at the top end while the pointer is on the message or the focus is in it.")
            .code(
                r#"ChatMessage::new("m3", "Weft Assistant", MessageRole::Assistant, "10:16", BODY)
    .show_badge(false)
    .actions(row().child(IconButton::new("copy", "Copy message", Builtin::Copy).build(cx)))
    .build(cx)"#,
            )
            .note("footer still takes content that always shows under the body."),
        )
        .example(
            Example::new(
                "chat-message-streaming",
                "Streaming",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child({
                        let words = streamed(m.stream);
                        let mut reply = ChatMessage::new(
                            "chat-message-stream",
                            "Weft Assistant",
                            MessageRole::Assistant,
                            "10:17",
                            words,
                        )
                        .initials("WA")
                        .show_badge(false)
                        .streaming(m.stream < STREAM_END);
                        if words.is_empty() {
                            reply = reply.thinking("Thinking…");
                        }
                        reply.build(cx)
                    })
                    .child(
                        demos(cx).child(
                            Button::new("chat-message-replay", "Replay")
                                .icon(Builtin::Refresh)
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Small)
                                .disabled(m.stream < STREAM_END)
                                .on_press(|s: &mut App, _| st(s).stream = 0)
                                .build(cx),
                        ),
                    )
                    .children((m.stream < STREAM_END).then(|| {
                        // The words come in while there are more; the timer is there only then.
                        weft::el()
                            .key("chat-message-stream-clock")
                            .on_interval(0.09, |s: &mut App| st(s).stream += 1)
                    })),
            )
            .description("Before the first word the app's words shimmer; then a caret follows the last word and the bubble eases to each new height.")
            .code(
                r#"let mut reply = ChatMessage::new("m4", "Weft Assistant", MessageRole::Assistant, "10:17", &s.so_far)
    .streaming(!s.done);
if s.so_far.is_empty() {
    reply = reply.thinking("Thinking…");
}
reply.build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// The streamed reply of the chat message example.
const REPLY: &str = "Idle wakeups are down to zero: the typing, working and voice indicators draw no frames while they rest, and under reduced motion they hold still. The caret blinks on a coarse clock and stops with the stream.";

/// Ticks of thinking before the first word.
const THINK_TICKS: usize = 10;

/// Where the stream starts when the page opens: thinking.
pub const STREAM_START: usize = 0;

/// The tick the stream ends on.
const STREAM_END: usize = THINK_TICKS + 40;

/// The reply as written after `tick` ticks: nothing while thinking, then a word a tick.
fn streamed(tick: usize) -> &'static str {
    let words = tick.saturating_sub(THINK_TICKS);
    if tick >= STREAM_END {
        return REPLY;
    }
    REPLY
        .match_indices(' ')
        .nth(words.saturating_sub(1))
        .filter(|_| words > 0)
        .map_or("", |(i, _)| &REPLY[..i])
}

fn people() -> Vec<Suggestion> {
    [
        ("Ada Lovelace", "Engineering"),
        ("Abel Tasman", "Design"),
        ("Zed Shaw", "Guest"),
    ]
    .into_iter()
    .map(|(n, d)| {
        Suggestion::new(n)
            .detail(d)
            .icon(Builtin::User)
            .mark("mention", n.to_lowercase().replace(' ', "-"))
    })
    .collect()
}

fn commands() -> Vec<Suggestion> {
    [
        ("summarize", "Sum up the thread"),
        ("translate", "Into another language"),
    ]
    .into_iter()
    .map(|(c, d)| Suggestion::new(c).detail(d).text(format!("/{c} ")))
    .collect()
}

pub fn composer(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let last = m
        .sent
        .last()
        .map_or_else(|| "Nothing sent yet".to_string(), |w| format!("Sent: {w}"));
    DocPage::of("composer")
        .example(
            Example::new(
                "composer-basic",
                "Send, attach and suggest",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child({
                        let mut composer = Composer::new("composer-main", "Message", "Send")
                            .placeholder("Message the team: @ mentions, / commands")
                            .rows(1, 4)
                            .suggestions(
                                "Suggestions",
                                "No one matches",
                                [Trigger::new('@'), Trigger::new('/').at_line_start()],
                                |ch| if ch == '@' { people() } else { commands() },
                            )
                            .bind(&m.composer, |s: &mut App| &mut st(s).composer)
                            .on_send(|s: &mut App, _, out| {
                                let m = st(s);
                                m.sent.push(out.text.trim().to_string());
                                m.replying = true;
                            });
                        if m.replying {
                            composer = composer
                                .stop("Stop answering", |s: &mut App, _| st(s).replying = false);
                        }
                        composer.build(cx)
                    })
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s3)
                            .child(
                                Button::new("composer-attach", "Attach a file")
                                    .icon(Builtin::Paperclip)
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Small)
                                    .on_press(|s: &mut App, _| {
                                        let c = &mut st(s).composer;
                                        let n = c.attachments().len() + 1;
                                        c.attach(Attachment::new(
                                            format!("f{n}"),
                                            format!("notes-{n}.pdf"),
                                        ));
                                    })
                                    .build(cx),
                            )
                            .child(readout(cx, "composer-last", last)),
                    )
                    .children(m.replying.then(|| {
                        // The "answer" ends by itself after 3 s; the timer is there only then.
                        weft::el()
                            .key("composer-reply-clock")
                            .on_interval(3.0, |s: &mut App| st(s).replying = false)
                    })),
            )
            .description("Enter sends, Shift+Enter breaks the line; @ and / open suggestions. While the answer is written the send button turns into Stop; the box eases to its height as it grows.")
            .code(
                r#"let mut composer = Composer::new("composer", "Message", "Send")
    .placeholder("Message the team: @ mentions, / commands")
    .rows(1, 4)
    .suggestions("Suggestions", "No one matches",
        [Trigger::new('@'), Trigger::new('/').at_line_start()],
        |ch| if ch == '@' { people() } else { commands() })
    .bind(&s.composer, |s: &mut App| &mut s.composer)
    .on_send(|s: &mut App, _, out| { s.sent.push(out.text); s.replying = true; });
if s.replying {
    composer = composer.stop("Stop answering", |s: &mut App, _| s.replying = false);
}
composer.build(cx)"#,
            )
            .note("ComposerModel::attach adds a file chip; each chip has a remove button.")
            .note("before_send can refuse a message; paste_transform rewrites pasted text."),
        )
        .example(
            Example::new(
                "composer-disabled",
                "Disabled",
                Composer::new("composer-off", "Message", "Send")
                    .placeholder("The assistant is answering…")
                    .disabled(true)
                    .build(cx),
            )
            .code(
                r#"Composer::new("composer", "Message", "Send")
    .placeholder("The assistant is answering…")
    .disabled(true)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn conversation_item(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let item = |id: &'static str,
                title: &str,
                preview: &str,
                time: &str,
                presence: Presence,
                tone: Tone,
                unread: u32,
                pinned: bool| {
        ConversationItem::new(format!("conversation-item-{id}"), title, preview, time)
            .presence(presence)
            .tone(tone)
            .unread(unread)
            .pinned(pinned)
            .group("conversation-inbox")
            .selected(m.conversation == id)
            .on_press(move |s: &mut App, _| st(s).conversation = id.into())
            .build(cx)
    };
    DocPage::of("conversation-item")
        .example(
            Example::new(
                "conversation-item-inbox",
                "Inbox",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Card::new()
                            .style(CardStyle::Panel)
                            .pad(t.spacing.s1)
                            .child(item(
                                "design",
                                "Design review",
                                "Updated the treemap contrast for light mode.",
                                "2m",
                                Presence::Available,
                                Tone::Accent,
                                3,
                                true,
                            ))
                            .child(item(
                                "shaders",
                                "Shader pipeline",
                                "The pre-pass builds with no warnings.",
                                "18m",
                                Presence::Away,
                                Tone::Warning,
                                1,
                                false,
                            ))
                            .child(item(
                                "release",
                                "Release 2.4",
                                "Every snapshot script passed.",
                                "1h",
                                Presence::DoNotDisturb,
                                Tone::Success,
                                0,
                                false,
                            ))
                            .build(cx)
                            .hover_group()
                            .gap(t.spacing.s1)
                            .w_full()
                            .max_w(360.0),
                    )
                    .child(readout(
                        cx,
                        "conversation-item-open",
                        format!("Open: {}", m.conversation),
                    )),
            )
            .description("Presence, an unread count, a pin and the selected row; the selection slides to the row chosen.")
            .code(
                r#"ConversationItem::new("c-design", "Design review", "Updated the treemap…", "2m")
    .presence(Presence::Available)
    .tone(Tone::Accent)
    .unread(3)
    .pinned(true)
    .group("inbox")
    .selected(s.open == "design")
    .on_press(|s: &mut App, _| s.open = "design".into())
    .build(cx)"#,
            )
            .note("Items of one group share one selection mark that slides between them.")
            .note("Put the rows t.spacing.s1 apart, never more than their own side padding."),
        )
        .build(s, cx)
}

pub fn typing_indicator(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("typing-indicator")
        .example(
            Example::new(
                "typing-indicator-states",
                "Bubble and inline",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Switch::new("typing-indicator-active", "Someone is typing")
                            .on(m.typing)
                            .on_change(|s: &mut App, _, on| st(s).typing = on)
                            .build(cx),
                    )
                    .child(
                        TypingIndicator::new("typing-indicator-bubble", "Ana is typing")
                            .active(m.typing)
                            .bubble(true)
                            .build(cx),
                    )
                    .child(
                        TypingIndicator::new("typing-indicator-inline", "Two people are typing")
                            .active(m.typing)
                            .tone(Tone::Accent)
                            .build(cx),
                    ),
            )
            .description("Three dots that pulse while active; a status region names who is typing.")
            .code(
                r#"TypingIndicator::new("typing", "Ana is typing")
    .active(s.typing)
    .bubble(true)
    .build(cx)"#,
            )
            .note("Inactive or under reduced motion it draws no frames."),
        )
        .build(s, cx)
}

pub fn working_indicator(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("working-indicator")
        .example(
            Example::new(
                "working-indicator-verbs",
                "Cycling verbs",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Switch::new("working-indicator-active", "Working")
                            .on(m.working)
                            .on_change(|s: &mut App, _, on| st(s).working = on)
                            .build(cx),
                    )
                    .child(
                        WorkingIndicator::new("working-indicator-cycle", "Inspecting shaders…")
                            .verbs([
                                "Inspecting shaders…",
                                "Checking contrast…",
                                "Running the tests…",
                            ])
                            .idle_label("Done")
                            .active(m.working)
                            .build(cx),
                    )
                    .child(
                        WorkingIndicator::new("working-indicator-fixed", "Reading the file…")
                            .active(m.working)
                            .tone(Tone::Success)
                            .build(cx),
                    ),
            )
            .description(
                "A spinning arc and a verb, fixed or cycling; idle_label shows once it stops.",
            )
            .code(
                r#"WorkingIndicator::new("working", "Inspecting shaders…")
    .verbs(["Inspecting shaders…", "Checking contrast…", "Running the tests…"])
    .idle_label("Done")
    .active(s.working)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "working-indicator-glyphs",
                "A glyph for each kind of work",
                demos(cx).children(
                    [
                        ("think", "Thinking…", SpinnerVariant::PixelTwinkle, Tone::Accent),
                        ("translate", "Translating…", SpinnerVariant::PixelScan, Tone::Accent),
                        ("sync", "Syncing…", SpinnerVariant::PixelChase, Tone::Accent),
                        ("upload", "Uploading…", SpinnerVariant::PixelRise, Tone::Success),
                        ("search", "Searching…", SpinnerVariant::PixelRipple, Tone::Accent),
                        ("index", "Indexing…", SpinnerVariant::Swarm, Tone::Accent),
                        ("stream", "Streaming…", SpinnerVariant::Vortex, Tone::Accent),
                    ]
                    .map(|(id, verb, glyph, tone)| {
                        WorkingIndicator::new(format!("working-indicator-{id}"), verb)
                            .spinner(glyph)
                            .tone(tone)
                            .active(m.working)
                            .build(cx)
                    }),
                ),
            )
            .description("spinner takes any SpinnerVariant. The ones made of dots move in a way that says what is being done.")
            .code(
                r#"WorkingIndicator::new("upload", "Uploading…")
    .spinner(SpinnerVariant::PixelRise)
    .tone(Tone::Success)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn next_voice(v: VoiceState) -> VoiceState {
    match v {
        VoiceState::Idle => VoiceState::Listening,
        VoiceState::Listening => VoiceState::Thinking,
        VoiceState::Thinking => VoiceState::Speaking,
        VoiceState::Speaking => VoiceState::Idle,
    }
}

pub fn voice_visualizer(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let loudness = m.loudness.value() as f32;
    let states = [
        VoiceState::Idle,
        VoiceState::Listening,
        VoiceState::Thinking,
        VoiceState::Speaking,
    ];
    DocPage::of("voice-visualizer")
        .example(
            Example::new(
                "voice-visualizer-variants",
                "Orb and bars",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Segmented::new(
                            "voice-visualizer-state",
                            "Voice state",
                            states.iter().map(|v| v.label()),
                        )
                        .selected(states.iter().position(|v| *v == m.voice))
                        .on_select(move |s: &mut App, _, i| st(s).voice = states[i])
                        .build(cx),
                    )
                    .child(
                        row()
                            .gap(t.spacing.s5)
                            .align(Align::Center)
                            .child(
                                VoiceVisualizer::new(
                                    "voice-visualizer-orb",
                                    "Voice",
                                    m.voice,
                                    loudness,
                                )
                                .variant(VoiceVariant::Orb)
                                .size(96.0)
                                .on_press(|s: &mut App, _| {
                                    let m = st(s);
                                    m.voice = next_voice(m.voice);
                                })
                                .build(cx),
                            )
                            .child(
                                VoiceVisualizer::new(
                                    "voice-visualizer-bars",
                                    "Voice",
                                    m.voice,
                                    loudness,
                                )
                                .variant(VoiceVariant::Bars)
                                .size(96.0)
                                .bars(9)
                                .build(cx),
                            ),
                    )
                    .child(
                        Slider::new("voice-visualizer-level", "Loudness")
                            .range(0.0, 1.0)
                            .step(0.05)
                            .bind(&m.loudness, |s: &mut App| &mut st(s).loudness)
                            .build(cx)
                            .w(240.0),
                    )
                    .child(readout(
                        cx,
                        "voice-visualizer-now",
                        format!("State: {}", m.voice.label()),
                    )),
            )
            .description("Each state has its tone and motion; pressing the orb steps to the next.")
            .code(
                r#"VoiceVisualizer::new("voice", "Voice", s.voice, s.loudness)
    .variant(VoiceVariant::Orb)
    .size(96.0)
    .on_press(|s: &mut App, _| s.voice = next(s.voice))
    .build(cx);
VoiceVisualizer::new("bars", "Voice", s.voice, s.loudness)
    .variant(VoiceVariant::Bars)
    .bars(9)
    .build(cx)"#,
            )
            .note("loudness (0 to 1) is the audio level the app reads; Idle draws no frames."),
        )
        .example(
            Example::new(
                "voice-visualizer-bare",
                "Only the orb, in your colours",
                wrap_row()
                    .gap(t.spacing.s5)
                    .align(Align::Center)
                    .child(
                        VoiceVisualizer::<App>::new(
                            "voice-visualizer-tint",
                            "Voice",
                            m.voice,
                            loudness,
                        )
                        .size(160.0)
                        .bare(true)
                        .tint(Color::hex(0x6D5EF6), Color::hex(0x7FE3F2))
                        .build(cx),
                    )
                    .children(states.into_iter().enumerate().map(|(i, v)| {
                        VoiceVisualizer::<App>::new(
                            format!("voice-visualizer-all-{i}"),
                            "Voice",
                            v,
                            0.5,
                        )
                        .size(72.0)
                        .bare(true)
                        .build(cx)
                    })),
            )
            .description(
                "bare leaves the card and the words out; assistive tools still hear the state.",
            )
            .code(
                r#"VoiceVisualizer::new("voice", "Voice", s.voice, s.loudness)
    .size(160.0)
    .bare(true)
    .tint(Color::hex(0x6D5EF6), Color::hex(0x7FE3F2))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

const MASCOT_STATES: [(MascotState, &str); 5] = [
    (MascotState::Idle, "Idle"),
    (MascotState::Listening, "Listening"),
    (MascotState::Thinking, "Thinking"),
    (MascotState::Speaking, "Speaking"),
    (MascotState::Error, "Error"),
];

fn mascot_status(state: MascotState) -> &'static str {
    MASCOT_STATES
        .iter()
        .find(|(s, _)| *s == state)
        .map_or("Idle", |(_, w)| w)
}

pub fn ai_mascot(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("ai-mascot")
        .example(
            Example::new(
                "ai-mascot-states",
                "States",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Segmented::new(
                            "ai-mascot-state",
                            "Mascot state",
                            MASCOT_STATES.iter().map(|(_, w)| *w),
                        )
                        .selected(MASCOT_STATES.iter().position(|(v, _)| *v == m.mascot))
                        .on_select(|s: &mut App, _, i| st(s).mascot = MASCOT_STATES[i].0)
                        .build(cx),
                    )
                    .child(
                        AiMascot::new("ai-mascot-main", "Assistant")
                            .state(m.mascot)
                            .level(m.mascot_level)
                            .size(120.0)
                            .ambient(true)
                            .status(mascot_status(m.mascot))
                            .build(cx),
                    ),
            )
            .description(
                "Idle it rests, or with ambient(true) breathes, looks about and blinks; listening its halo beats; thinking it looks up under bobbing bubbles; speaking its mouth moves; in error it shakes once. Each state fades into the next.",
            )
            .code(
                r#"AiMascot::new("mascot", "Assistant")
    .state(MascotState::Thinking)
    .level(s.level)
    .size(120.0)
    .ambient(true)
    .status("Thinking")
    .build(cx)"#,
            )
            .note("status is a polite live region: a change of state is told to a screen reader.")
            .note("The motion runs on the renderer's clock from the first frame: the view does not run for it, and under reduced motion each state is a still pose.")
            .note("Idle is still by default, so a window that shows a resting mascot can sleep; ambient(true) keeps it drawing."),
        )
        .example(
            Example::new(
                "ai-mascot-sizes",
                "Sizes",
                wrap_row()
                    .w_full()
                    .gap(t.spacing.s5)
                    .align(Align::End)
                    .children([32.0, 56.0, 88.0].into_iter().map(|px| {
                        AiMascot::new(format!("ai-mascot-{px}"), "Assistant")
                            .state(MascotState::Idle)
                            .size(px)
                            .build(cx)
                    })),
            )
            .code(r#"AiMascot::new("mascot", "Assistant").size(56.0).build(cx)"#),
        )
        .example(
            Example::new(
                "ai-mascot-stipple",
                "Made of grains",
                demos(cx).children(
                    [
                        ("Cat", StippleShape::Cat),
                        ("Ghost", StippleShape::Ghost),
                        ("Sprout", StippleShape::Sprout),
                        ("Drop", StippleShape::Drop),
                    ]
                    .map(|(name, shape)| {
                        captioned(
                            cx,
                            name,
                            AiMascot::new(format!("ai-mascot-{}", name.to_lowercase()), name)
                                .look(MascotLook::Stipple(shape))
                                .state(m.mascot)
                                .level(m.mascot_level)
                                .size(144.0)
                                .ambient(true)
                                .build(cx),
                        )
                    }),
                ),
            )
            .description("They follow the state chosen above: rings of grains come in as it listens, a light runs round the outline as it thinks, a wave runs through it as it speaks.")
            .code(
                r#"AiMascot::new("mascot", "Assistant")
    .look(MascotLook::Stipple(StippleShape::Cat))
    .state(MascotState::Thinking)
    .size(144.0)
    .build(cx)"#,
            )
            .note("The grains keep about the same size in px, so a larger one has more of them."),
        )
        .build(s, cx)
}

pub fn mascot_panel(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let mascot = |key: &str, state| {
        AiMascot::new(key, "Assistant")
            .state(state)
            .size(64.0)
            .build(cx)
    };
    let panel: El<App> = if m.panel_dismissed {
        row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(readout(cx, "mascot-panel-state", "Dismissed"))
            .child(
                Button::new("mascot-panel-restore", "Show it again")
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Small)
                    .on_press(|s: &mut App, _| st(s).panel_dismissed = false)
                    .build(cx),
            )
    } else {
        MascotPanel::new(
            "mascot-panel-welcome",
            mascot("mascot-panel-welcome-mascot", MascotState::Speaking),
            "I can summarize this thread, draft a reply or find the files it mentions.",
        )
        .title("Hi, I'm your assistant")
        .action(
            Button::new("mascot-panel-summary", "Summarize")
                .size(ButtonSize::Small)
                .build(cx),
        )
        .action(
            Button::new("mascot-panel-later", "Later")
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small)
                .build(cx),
        )
        .dismiss("Dismiss", |s: &mut App, _| st(s).panel_dismissed = true)
        .build(cx)
    };
    DocPage::of("mascot-panel")
        .example(
            Example::new("mascot-panel-beside", "Beside the message", panel)
                .description("The mascot beside a title, the message and the app's actions.")
                .code(
                    r#"MascotPanel::new("welcome", AiMascot::new("m", "Assistant").build(cx), MESSAGE)
    .title("Hi, I'm your assistant")
    .action(Button::new("summary", "Summarize").build(cx))
    .dismiss("Dismiss", |s: &mut App, _| s.dismissed = true)
    .build(cx)"#,
                )
                .note("The message is a polite live region; the panel is a group named by its title."),
        )
        .example(
            Example::new(
                "mascot-panel-stacked",
                "Stacked, sunken",
                MascotPanel::new(
                    "mascot-panel-error",
                    mascot("mascot-panel-error-mascot", MascotState::Error),
                    "I couldn't reach the server. Check the connection and try again.",
                )
                .title("Something went wrong")
                .stacked(true)
                .style(CardStyle::Sunken)
                .action(
                    Button::new("mascot-panel-retry", "Try again")
                        .size(ButtonSize::Small)
                        .build(cx),
                )
                .build(cx)
                .w(stage_w(cx, 320.0)),
            )
            .code(
                r#"MascotPanel::new("error", mascot, "I couldn't reach the server…")
    .title("Something went wrong")
    .stacked(true)
    .style(CardStyle::Sunken)
    .action(Button::new("retry", "Try again").build(cx))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "mascot-panel-creative",
                "Creative personalities & mascot looks",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        MascotPanel::new(
                            "mascot-panel-bubble",
                            AiMascot::new("mascot-bot", "Bot")
                                .look(MascotLook::Bot)
                                .state(MascotState::Listening)
                                .size(52.0)
                                .build(cx),
                            "Drop a pull request URL and I will walk through every hunk.",
                        )
                        .panel_style(MascotPanelStyle::SpeechBubble)
                        .title("Code reviewer")
                        .badge("Bot")
                        .build(cx),
                    )
                    .child(
                        MascotPanel::new(
                            "mascot-panel-banner",
                            AiMascot::new("mascot-orb", "Orb")
                                .look(MascotLook::Orb)
                                .tone(Tone::Success)
                                .size(44.0)
                                .build(cx),
                            "All 22 design system invariants passed in 0.4 s.",
                        )
                        .panel_style(MascotPanelStyle::Banner)
                        .tone(Tone::Success)
                        .action(
                            Button::new("mascot-banner-open", "Inspect")
                                .size(ButtonSize::Small)
                                .build(cx),
                        )
                        .build(cx),
                    )
                    .child(
                        MascotPanel::new(
                            "mascot-panel-hero",
                            AiMascot::new("mascot-ring", "Ring")
                                .look(MascotLook::Ring)
                                .state(MascotState::Thinking)
                                .size(64.0)
                                .build(cx),
                            "Spotlight stage with radial aura for onboarding and empty states.",
                        )
                        .panel_style(MascotPanelStyle::HeroSpotlight)
                        .title("Meet your workspace guide")
                        .badge("New")
                        .build(cx),
                    )
                    .child(
                        MascotPanel::new(
                            "mascot-panel-dock",
                            AiMascot::new("mascot-dock-orb", "Copilot")
                                .look(MascotLook::Orb)
                                .size(36.0)
                                .build(cx),
                            "Standing by for voice or shortcut commands.",
                        )
                        .panel_style(MascotPanelStyle::FloatingDock)
                        .badge("Live")
                        .build(cx),
                    )
                    .child(
                        MascotPanel::new(
                            "mascot-panel-split",
                            AiMascot::new("mascot-split-bot", "Helper")
                                .look(MascotLook::Bot)
                                .tone(Tone::Warning)
                                .size(56.0)
                                .build(cx),
                            "Two-tone split stage with tinted header and raised action body.",
                        )
                        .panel_style(MascotPanelStyle::SplitHeader)
                        .tone(Tone::Warning)
                        .title("Scheduled check")
                        .build(cx)
                        .w(stage_w(cx, 340.0)),
                    ),
            )
            .description("MascotPanelStyle offers SpeechBubble, Banner, HeroSpotlight, FloatingDock and SplitHeader paired with AiMascot looks (Blob, Orb, Bot, Ring).")
            .code(r#"MascotPanel::new("guide", AiMascot::new("m", "Bot").look(MascotLook::Bot).build(cx), MSG).panel_style(MascotPanelStyle::SpeechBubble).build(cx)"#),
        )
        .build(s, cx)
}

pub fn workspace(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let labels = WorkspaceLabels::new("Toggle sidebar", "Toggle inspector", "Open files", |n| {
        format!("Close {n}")
    })
    .dividers("Resize sidebar", "Resize inspector");
    let active = m
        .workspace
        .active_tab()
        .map_or("No tab open".to_string(), |tab| tab.label.clone());
    let open_id = m.workspace.active.clone().unwrap_or_default();
    let files = col()
        .w_full()
        .gap(2.0)
        .children(FILES.iter().map(|&(id, name, glyph, _, _)| {
            OptionRow::new(format!("workspace-files:{id}"), name)
                .icon(glyph)
                .chosen(open_id == id)
                .highlighted(open_id == id)
                .standalone(true)
                .on_press(move |s: &mut App, _| {
                    st(s).workspace.open_tab(
                        WorkspaceTab::new(id, name)
                            .icon(glyph)
                            .closable(id != "plan"),
                    )
                })
                .build(cx)
        }));
    let (size, owner) = FILES
        .iter()
        .find(|f| f.0 == open_id)
        .map_or(("–", "–"), |f| (f.3, f.4));
    let tabs = m.workspace.tabs.len();
    DocPage::of("workspace")
        .example(
            Example::new(
                "workspace-shell",
                "Desktop shell",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        Card::new()
                            .style(CardStyle::Sunken)
                            .pad(0.0)
                            .child(
                                Workspace::new("workspace-main", labels, &m.workspace)
                                    .titlebar(WindowTitlebar::new("workspace-main:title", "Notes"))
                                    .sidebar(col().w_full().pad(t.spacing.s1).child(files))
                                    .content(
                                        col()
                                            .key("workspace-body")
                                            .w_full()
                                            .h_full()
                                            .gap(t.spacing.s2)
                                            .pad(t.spacing.s4)
                                            .child(Text::new(active.clone()).ink(TextInk::Strong).build(cx))
                                            .child(
                                                Text::new("The open tab's editor or preview goes here.")
                                                    .ink(TextInk::Muted)
                                                    .wrap(true)
                                                    .build(cx),
                                            ),
                                    )
                                    .inspector(
                                        col().w_full().gap(t.spacing.s2).pad(t.spacing.s3).child(
                                            DescriptionList::new([
                                                DescriptionRow::new("File", active.clone()).mono(true),
                                                DescriptionRow::new("Size", size),
                                                DescriptionRow::new("Owner", owner),
                                            ])
                                            .key("workspace-props")
                                            .label_width(56.0)
                                            .build(cx),
                                        ),
                                    )
                                    .status_bar(
                                        StatusBar::new()
                                            .leading(StatusBarItem::new("Ready").dot(Tone::Success))
                                            .trailing(
                                                StatusBarItem::new(format!("{tabs} tabs")).mono(true),
                                            ),
                                    )
                                    .build(cx),
                            )
                            .build(cx)
                            .h(420.0)
                            .clip(),
                    )
                    .child(readout(cx, "workspace-active", format!("Open: {active}"))),
            )
            .description(
                "A titlebar with the panel toggles, a file list that opens tabs, tabbed content, an inspector and a status bar. The panels ease open and shut; the content gives way.",
            )
            .code(
                r#"impl WorkspaceHost for App {
    fn workspace(&mut self) -> &mut WorkspaceModel { &mut self.ws }
}

let labels = WorkspaceLabels::new("Toggle sidebar", "Toggle inspector", "Open files",
    |n| format!("Close {n}"))
    .dividers("Resize sidebar", "Resize inspector");
Workspace::new("ws", labels, &s.ws)
    .titlebar(WindowTitlebar::new("ws:title", "Notes"))
    .sidebar(files)
    .content(editor)
    .inspector(properties)
    .status_bar(StatusBar::new().leading(StatusBarItem::new("Ready").dot(Tone::Success)))
    .build(cx)"#,
            )
            .note("The state keeps the WorkspaceModel and hands it out through WorkspaceHost.")
            .note("A file in the sidebar opens its tab with WorkspaceModel::open_tab.")
            .note("Drag a divider, or focus it and use the arrows, to resize a panel."),
        )
        .build(s, cx)
}

/// The files of the workspace example: id, name, icon, size and owner.
const FILES: [(&str, &str, Builtin, &str, &str); 4] = [
    ("plan", "plan.md", Builtin::File, "4.2 KB", "Ada"),
    ("main", "main.rs", Builtin::CodeXml, "11.8 KB", "Linus"),
    ("notes", "notes.txt", Builtin::File, "900 B", "Grace"),
    ("readme", "README.md", Builtin::BookOpen, "2.6 KB", "Ada"),
];
