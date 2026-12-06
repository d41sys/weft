//! Once: Data & Chat gallery page: Treemap, LineBarChart, DivergingBars, FormErrorSummary,
//! EmojiPicker, ChatMessage, ConversationItem, TypingIndicator, WorkingIndicator, and
//! VoiceVisualizer.

use weft::{Align, Cx, El, Role, col, row, text, text_field};
use weft_kit::{
    Badge, ChatMessage, ConversationItem, DivergingBars, DivergingItem, EmojiPicker, FormErrorItem,
    FormErrorSummary, LineBarChart, LineBarPoint, MessageRole, Presence, Tone, Treemap,
    TreemapTile, TypingIndicator, VoiceState, VoiceVariant, VoiceVisualizer, WorkingIndicator,
};

use super::{input, readout};
use crate::Kit;

/// Builds the Once: Data & Chat gallery page showcasing Tier 1 DataViz, WCAG forms, and Chat/AI
/// components.
pub fn data_chat(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let section = |title: &str, blurb: &str, body: El<Kit>| {
        col()
            .w_full()
            .gap(8.0)
            .child(
                col()
                    .gap(2.0)
                    .child(
                        text(title)
                            .role(Role::Heading)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(text(blurb).font_size(t.text.xs.size).color(c.text_muted)),
            )
            .child(body)
    };

    // 1. Treemap (full width)
    let treemap_sec = section(
        "Treemap",
        "Squarified area-proportional tile map colored by signed delta with keyboard and click selection.",
        Treemap::new(
            "oc-treemap",
            "Runtime subsystem budget",
            [
                TreemapTile::new("gpu", "GPU Core", 42_800.0, 6.4).category("Renderer"),
                TreemapTile::new("layout", "Layout", 28_500.0, 3.1).category("Taffy"),
                TreemapTile::new("shaders", "Shaders", 19_200.0, -2.4).category("WGSL"),
                TreemapTile::new("text", "Text Shaping", 14_600.0, 1.8).category("Glyphs"),
                TreemapTile::new("media", "Media", 9_400.0, -4.6).category("AV"),
                TreemapTile::new("a11y", "AccessKit", 7_100.0, 0.0).category("Assistive"),
                TreemapTile::new("audio", "Audio", 5_200.0, 2.9).category("DSP"),
            ],
        )
        .size(790.0, 212.0)
        .value_prefix("$")
        .selected(s.oc_treemap_sel.clone())
        .on_select(|k: &mut Kit, _, id| {
            k.oc_treemap_sel = Some(id.clone());
            k.oc_note = format!("Selected treemap tile {id}");
        })
        .build(cx),
    );

    // 2. LineBarChart + DivergingBars
    let linebar_sec = section(
        "LineBarChart",
        "Volume bars paired with an overlaid GPU vector latency curve.",
        LineBarChart::new(
            "oc-linebar",
            "Requests and p95 latency",
            [
                LineBarPoint::new("Jan", 2_400.0, 48.0),
                LineBarPoint::new("Feb", 3_100.0, 44.0),
                LineBarPoint::new("Mar", 4_800.0, 52.0),
                LineBarPoint::new("Apr", 4_200.0, 39.0),
                LineBarPoint::new("May", 5_600.0, 34.0),
                LineBarPoint::new("Jun", 6_100.0, 31.0),
            ],
        )
        .series_names("Requests", "p95 Latency")
        .units("", "ms")
        .tones(Tone::Accent, Tone::Warning)
        .size(372.0, 168.0)
        .active(s.oc_linebar_idx)
        .on_select(|k: &mut Kit, _, idx| {
            k.oc_linebar_idx = Some(idx);
            k.oc_note = format!("Selected line-bar column {idx}");
        })
        .build(cx),
    );

    let diverging_sec = section(
        "DivergingBars",
        "Signed horizontal gain/loss bars around a shared zero axis.",
        DivergingBars::new(
            "oc-diverging",
            "Frame time delta vs baseline",
            [
                DivergingItem::new("atlas", "Glyph Atlas", 18.4).detail("Cache hit gain"),
                DivergingItem::new("batch", "Draw Batching", 11.2).detail("Fewer submits"),
                DivergingItem::new("blur", "Backdrop Blur", -8.6).detail("Extra pass"),
                DivergingItem::new("clip", "Clip Stack", 5.4).detail("Tighter scissor"),
                DivergingItem::new("shader", "Shader Cache", 8.9).detail("Warm PSO hit"),
                DivergingItem::new("video", "Video Decode", -14.2).detail("4K frame copy"),
            ],
        )
        .unit("%")
        .side_labels("Regression", "Improvement")
        .selected(s.oc_div_sel.clone())
        .on_select(|k: &mut Kit, _, id| {
            k.oc_div_sel = Some(id.clone());
            k.oc_note = format!("Selected diverging row {id}");
        })
        .build(cx),
    );

    // 3. FormErrorSummary + EmojiPicker
    let form_card = col()
        .w_full()
        .pad(t.spacing.s3)
        .gap(10.0)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            FormErrorSummary::new(
                "oc-errors",
                [
                    FormErrorItem::new("oc-field-email", "Enter a valid work email address")
                        .field_label("Work email"),
                    FormErrorItem::new("oc-field-budget", "Monthly cap must be at least $100")
                        .field_label("Budget cap"),
                ],
            )
            .on_focus(|k: &mut Kit, _, fid| {
                k.oc_note = format!("Focused invalid field {fid}");
            })
            .build(cx),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text("Work email")
                        .font_size(12.0)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                )
                .child(input(
                    cx,
                    "oc-field-email",
                    text_field("oc-field-email")
                        .label("Work email")
                        .value(&s.oc_email)
                        .placeholder("ada@studio.dev")
                        .on_change(|k: &mut Kit, _, next| k.oc_email = next.to_string()),
                )),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text("Budget cap (USD)")
                        .font_size(12.0)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                )
                .child(input(
                    cx,
                    "oc-field-budget",
                    text_field("oc-field-budget")
                        .label("Budget cap")
                        .value(&s.oc_budget)
                        .placeholder("250")
                        .on_change(|k: &mut Kit, _, next| k.oc_budget = next.to_string()),
                )),
        );

    let form_sec = section(
        "FormErrorSummary",
        "WCAG 2.2 alert card with focus-jump links to invalid fields.",
        form_card,
    );

    let emoji_sec = section(
        "EmojiPicker",
        "Categorized Unicode picker with search, recents, and preview.",
        EmojiPicker::new("oc-emoji", s.oc_emoji_cat, s.oc_emoji_query.clone())
            .recent(["🚀", "✨", "👍", "⚡"])
            .selected(s.oc_emoji_sel.clone())
            .on_query(|k: &mut Kit, _, q| {
                k.oc_emoji_query = q;
            })
            .on_category(|k: &mut Kit, _, cat| {
                k.oc_emoji_cat = cat;
                k.oc_note = format!("Emoji category: {}", cat.label());
            })
            .on_select(|k: &mut Kit, _, glyph| {
                k.oc_emoji_sel = Some(glyph.clone());
                k.oc_note = format!("Picked emoji {glyph}");
            })
            .build(cx),
    );

    // 4. ConversationItem + ChatMessage + TypingIndicator + WorkingIndicator
    let conv_list = col()
        .w_full()
        .pad(t.spacing.s2)
        .gap(4.0)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            ConversationItem::new(
                "oc-conv-design",
                "Design Review",
                "Updated the treemap contrast ratios for light mode.",
                "2m",
            )
            .presence(Presence::Available)
            .tone(Tone::Accent)
            .unread(3)
            .pinned(true)
            .selected(s.oc_conv_id == "design")
            .on_press(|k: &mut Kit, _| {
                k.oc_conv_id = "design".into();
                k.oc_note = "Opened conversation design".into();
            })
            .build(cx),
        )
        .child(
            ConversationItem::new(
                "oc-conv-shaders",
                "Shader Pipeline",
                "WGSL pre-pass builds cleanly with zero warnings.",
                "18m",
            )
            .presence(Presence::Away)
            .tone(Tone::Warning)
            .unread(1)
            .selected(s.oc_conv_id == "shaders")
            .on_press(|k: &mut Kit, _| {
                k.oc_conv_id = "shaders".into();
                k.oc_note = "Opened conversation shaders".into();
            })
            .build(cx),
        )
        .child(
            ConversationItem::new(
                "oc-conv-release",
                "Release 2.4",
                "All 35 gallery snapshot scripts passed on Metal.",
                "1h",
            )
            .presence(Presence::DoNotDisturb)
            .tone(Tone::Success)
            .selected(s.oc_conv_id == "release")
            .on_press(|k: &mut Kit, _| {
                k.oc_conv_id = "release".into();
                k.oc_note = "Opened conversation release".into();
            })
            .build(cx),
        );

    let conv_sec = section(
        "ConversationItem",
        "Sidebar rows with Avatar, presence dot, pin, and unread pill.",
        conv_list,
    );

    let chat_stack = col()
        .w_full()
        .gap(8.0)
        .child(
            ChatMessage::new(
                "oc-msg-user",
                "Ada Lovelace",
                MessageRole::User,
                "10:14",
                "Can you audit idle wakeups across the new Tier 1 indicators?",
            )
            .build(cx),
        )
        .child(
            ChatMessage::new(
                "oc-msg-ai",
                "Weft Assistant",
                MessageRole::Assistant,
                "10:14",
                "Verified: TypingIndicator, WorkingIndicator, and VoiceVisualizer skip cx.phase completely when idle or under reduced motion.",
            )
            .initials("WA")
            .badge("Agent")
            .footer(
                row()
                    .align(Align::Center)
                    .gap(6.0)
                    .child(Badge::new("0 Hz idle").tone(Tone::Success).compact(true).build(cx))
                    .child(Badge::new("WCAG AA").tone(Tone::Neutral).compact(true).build(cx)),
            )
            .build(cx),
        )
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .gap(8.0)
                .child(
                    TypingIndicator::new("oc-typing", "Ana is typing")
                        .active(s.oc_typing_active)
                        .bubble(true)
                        .build(cx),
                )
                .child(
                    WorkingIndicator::new("oc-working", "Inspecting shaders…")
                        .verbs(["Inspecting shaders…", "Checking contrast…", "Verifying tests…"])
                        .active(s.oc_working_active)
                        .build(cx),
                ),
        );

    let chat_sec = section(
        "ChatMessage & Live Status",
        "Reusable bubbles with 0 Hz idle TypingIndicator and WorkingIndicator.",
        chat_stack,
    );

    // 5. VoiceVisualizer (Orb + Bars + Idle reference)
    let next_voice = |st: VoiceState| match st {
        VoiceState::Idle => VoiceState::Listening,
        VoiceState::Listening => VoiceState::Thinking,
        VoiceState::Thinking => VoiceState::Speaking,
        VoiceState::Speaking => VoiceState::Idle,
    };

    let voice_sec = section(
        "VoiceVisualizer",
        "Audio-reactive Orb (GPU Path concentric rings) and Bars variants with strict 0 Hz Idle state.",
        row()
            .w_full()
            .gap(t.spacing.s4)
            .child(
                col().w(0.0).grow(1.0).child(
                    VoiceVisualizer::new("oc-voice-orb", s.oc_voice_state, 0.65)
                        .variant(VoiceVariant::Orb)
                        .size(88.0)
                        .on_press(move |k: &mut Kit, _| {
                            let next = next_voice(k.oc_voice_state);
                            k.oc_voice_state = next;
                            k.oc_note = format!("Voice state: {}", next.label());
                        })
                        .build(cx),
                ),
            )
            .child(
                col().w(0.0).grow(1.0).child(
                    VoiceVisualizer::new("oc-voice-bars", s.oc_voice_state, 0.65)
                        .variant(VoiceVariant::Bars)
                        .size(88.0)
                        .bars(9)
                        .on_press(move |k: &mut Kit, _| {
                            let next = next_voice(k.oc_voice_state);
                            k.oc_voice_state = next;
                            k.oc_note = format!("Voice state: {}", next.label());
                        })
                        .build(cx),
                ),
            )
            .child(
                col().w(0.0).grow(1.0).child(
                    VoiceVisualizer::new("oc-voice-idle", VoiceState::Idle, 0.0)
                        .variant(VoiceVariant::Orb)
                        .size(88.0)
                        .label("Idle (0 Hz)")
                        .build(cx),
                ),
            ),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s5)
        .child(treemap_sec)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(linebar_sec))
                .child(col().w(0.0).grow(1.0).child(diverging_sec)),
        )
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(0.86).child(form_sec))
                .child(col().w(0.0).grow(1.14).child(emoji_sec)),
        )
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(0.86).child(conv_sec))
                .child(col().w(0.0).grow(1.14).child(chat_sec)),
        )
        .child(voice_sec)
        .child(readout(
            t,
            "oc-note",
            if s.oc_note.is_empty() {
                "Select a treemap tile, click a chart point, jump to a form error, pick an emoji, or cycle voice state."
                    .into()
            } else {
                s.oc_note.clone()
            },
        ))
}
