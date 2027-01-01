//! The Content pages made of words: Heading, Text, BlockQuote, InlineCode, Kbd, List,
//! DescriptionList, Timeline, Note and Spoiler.

use weft::{Align, Builtin, Cx, Direction, El, col, row, wrap_row};
use weft_kit::{
    BlockQuote, DescriptionList, DescriptionRow, Heading, InlineCode, Kbd, KbdVariant, List,
    ListItem, Note, NoteStepStatus, QuoteAlign, QuoteStyle, Spoiler, Text, TextInk, Timeline,
    TimelineItem, TimelineStyle, Tone, TypeSize, TypeWeight,
};

use crate::App;
use crate::doc::{DocPage, Example, readout, stage_w};

const SIZES: [(TypeSize, &str); 5] = [
    (TypeSize::Xl, "Xl"),
    (TypeSize::Lg, "Lg"),
    (TypeSize::Md, "Md"),
    (TypeSize::Sm, "Sm"),
    (TypeSize::Xs, "Xs"),
];

const WEIGHTS: [(TypeWeight, &str); 4] = [
    (TypeWeight::Regular, "Regular"),
    (TypeWeight::Medium, "Medium"),
    (TypeWeight::Semibold, "Semibold"),
    (TypeWeight::Bold, "Bold"),
];

const INKS: [(TextInk, &str); 4] = [
    (TextInk::Strong, "Strong"),
    (TextInk::Body, "Body"),
    (TextInk::Muted, "Muted"),
    (TextInk::Faint, "Faint"),
];

const TONES: [(Tone, &str); 5] = [
    (Tone::Neutral, "Neutral"),
    (Tone::Accent, "Accent"),
    (Tone::Success, "Success"),
    (Tone::Warning, "Warning"),
    (Tone::Danger, "Danger"),
];

/// A name in small mono type beside a specimen.
fn label(cx: &Cx, words: &str) -> El<App> {
    Text::new(words)
        .size(TypeSize::Xs)
        .ink(TextInk::Muted)
        .mono(true)
        .build(cx)
        .w(80.0)
        .shrink(0.0)
}

/// One specimen per row, named on its left.
fn specimens(cx: &Cx, rows: impl IntoIterator<Item = (&'static str, El<App>)>) -> El<App> {
    let t = cx.theme();
    col()
        .w_full()
        .gap(t.spacing.s3)
        .children(rows.into_iter().map(|(name, el)| {
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(label(cx, name))
                .child(el)
        }))
}

pub fn heading(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    DocPage::of("heading")
        .example(
            Example::new(
                "heading-sizes",
                "Sizes",
                specimens(
                    cx,
                    SIZES.map(|(size, name)| {
                        (
                            name,
                            Heading::new("Ship the release notes").size(size).build(cx),
                        )
                    }),
                ),
            )
            .description("Five steps of the theme's type scale; Md is the default.")
            .code(r#"Heading::new("Ship the release notes").size(TypeSize::Lg).build(cx)"#)
            .note("A page has one Xl or Lg title; sections step down from there."),
        )
        .example(
            Example::new(
                "heading-weights",
                "Weights",
                specimens(
                    cx,
                    WEIGHTS.map(|(weight, name)| {
                        (
                            name,
                            Heading::new("Quarterly review")
                                .size(TypeSize::Lg)
                                .weight(weight)
                                .build(cx),
                        )
                    }),
                ),
            )
            .description("Headings are semibold unless told otherwise.")
            .code(
                r#"Heading::new("Quarterly review")
    .size(TypeSize::Lg)
    .weight(TypeWeight::Bold)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "heading-color",
                "Ink and tone",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(specimens(
                        cx,
                        INKS.map(|(ink, name)| {
                            (name, Heading::new("Inbox zero").ink(ink).build(cx))
                        }),
                    ))
                    .child(specimens(
                        cx,
                        TONES.map(|(tone, name)| {
                            (name, Heading::new("Deploy finished").tone(tone).build(cx))
                        }),
                    )),
            )
            .description("An ink sets how loud a heading is; a tone says what it is about.")
            .code(
                r#"Heading::new("Inbox zero").ink(TextInk::Muted).build(cx);
Heading::new("Deploy finished").tone(Tone::Success).build(cx)"#,
            )
            .note("A tone wins over an ink when both are set."),
        )
        .build(s, cx)
}

pub fn text(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let words = "Weft lays out every frame from the state you hand it, so what you see is always \
                 what the app holds. Nothing is cached behind your back, and nothing drifts.";
    DocPage::of("text")
        .example(
            Example::new(
                "text-sizes",
                "Sizes",
                specimens(
                    cx,
                    SIZES.map(|(size, name)| {
                        (name, Text::new("The quick brown fox").size(size).build(cx))
                    }),
                ),
            )
            .description("The same scale as Heading; body text is Md.")
            .code(r#"Text::new("The quick brown fox").size(TypeSize::Sm).build(cx)"#),
        )
        .example(
            Example::new(
                "text-weights",
                "Weights",
                specimens(
                    cx,
                    WEIGHTS.map(|(weight, name)| {
                        (
                            name,
                            Text::new("Saved two minutes ago").weight(weight).build(cx),
                        )
                    }),
                ),
            )
            .code(
                r#"Text::new("Saved two minutes ago")
    .weight(TypeWeight::Medium)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "text-color",
                "Ink and tone",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(specimens(
                        cx,
                        INKS.map(|(ink, name)| {
                            (name, Text::new("Last edited by Mara").ink(ink).build(cx))
                        }),
                    ))
                    .child(specimens(
                        cx,
                        TONES.map(|(tone, name)| {
                            (
                                name,
                                Text::new("3 checks need attention").tone(tone).build(cx),
                            )
                        }),
                    )),
            )
            .description("Body is the default ink; Muted and Faint step back from it.")
            .code(
                r#"Text::new("Last edited by Mara").ink(TextInk::Muted).build(cx);
Text::new("3 checks need attention").tone(Tone::Warning).build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "text-mono",
                "Mono",
                specimens(
                    cx,
                    [
                        ("Sans", Text::new("build 4f2a9c1 · 12.4 MB").build(cx)),
                        (
                            "Mono",
                            Text::new("build 4f2a9c1 · 12.4 MB").mono(true).build(cx),
                        ),
                    ],
                ),
            )
            .description("For ids, hashes and figures that should line up.")
            .code(r#"Text::new("build 4f2a9c1").mono(true).build(cx)"#),
        )
        .example(
            Example::new(
                "text-wrap",
                "Wrapping and clamping",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(Text::new(words).wrap(true).build(cx))
                    .child(Text::new(words).wrap(true).max_lines(1).build(cx))
                    .child(Text::new(words).build(cx)),
            )
            .description("Text wraps to its width when asked, and can stop at a number of lines.")
            .code(
                r#"Text::new(words).wrap(true).build(cx);
Text::new(words).wrap(true).max_lines(1).build(cx)"#,
            )
            .note("A clamped line ends in an ellipsis.")
            .note("Without wrap a line stays one line and is cut at the edge of its box."),
        )
        .build(s, cx)
}

pub fn block_quote(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    DocPage::of("block-quote")
        .example(
            Example::new(
                "block-quote-basic",
                "Bar",
                BlockQuote::new(
                    "block-quote-basic-quote",
                    "Simple tools are the ones people come back to.",
                )
                .author("Ines Okafor")
                .source("Notes on calm software")
                .build(cx),
            )
            .description("A bar at the start edge, for a quote in running text.")
            .code(
                r#"BlockQuote::new("quote", "Simple tools are the ones people come back to.")
    .author("Ines Okafor")
    .source("Notes on calm software")
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "block-quote-pull",
                "Pull quote",
                col()
                    .w_full()
                    .gap(t.spacing.s5)
                    .child(
                        BlockQuote::new(
                            "block-quote-pull-quote",
                            "Every detail is a promise about how the rest was made.",
                        )
                        .style(QuoteStyle::Pull)
                        .author("Mara Lindqvist")
                        .author_role("Type designer")
                        .source_link("Read the interview", |s: &mut App, _| {
                            s.foundation_layout.content.quote_note = "Opened the interview".into();
                        })
                        .build(cx),
                    )
                    // A hung mark sits in the margin before the quote: room for it here.
                    .child(
                        col().w_full().pad_start(48.0).child(
                            BlockQuote::new(
                                "block-quote-hung-quote",
                                "Good defaults are a kindness to everyone who comes later.",
                            )
                            .style(QuoteStyle::Pull)
                            .hang(true)
                            .author("Ines Okafor")
                            .build(cx),
                        ),
                    ),
            )
            .description("A large quote mark before the quote, the quote in the serif face at a display size; hung in the margin, the second.")
            .code(
                r#"BlockQuote::new("quote", "Every detail is a promise about how the rest was made.")
    .style(QuoteStyle::Pull)
    .author("Mara Lindqvist")
    .author_role("Type designer")
    .source_link("Read the interview", |s: &mut App, _| s.open_interview())
    .build(cx);
BlockQuote::new("hung", "Good defaults are a kindness to everyone who comes later.")
    .style(QuoteStyle::Pull)
    .hang(true)
    .author("Ines Okafor")
    .build(cx)"#,
            )
            .note("With hang the mark sits in the margin before the first line, so the words keep to the column of the text around them; leave the margin room for it. Without it the mark sits in the box, before the words."),
        )
        .example(
            Example::new(
                "block-quote-centered",
                "Centered, with a citation link",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        BlockQuote::new(
                            "block-quote-centered-quote",
                            "Make it work, then make it clear, then make it quick.",
                        )
                        .style(QuoteStyle::Pull)
                        .author("Theo Varga")
                        .source_link("Read the essay", |s: &mut App, _| {
                            s.foundation_layout.content.quote_note = "Opened the essay".into();
                        })
                        .align(QuoteAlign::Center)
                        .build(cx),
                    )
                    .child(readout(cx, "block-quote-note", st.quote_note.clone())),
            )
            .code(
                r#"BlockQuote::new("quote", "Make it work, then make it clear, then make it quick.")
    .style(QuoteStyle::Pull)
    .author("Theo Varga")
    .source_link("Read the essay", |s: &mut App, _| s.open_essay())
    .align(QuoteAlign::Center)
    .build(cx)"#,
            )
            .note("The source link is keyed `<key>:source`; a hairline parts it from the author."),
        )
        .example(
            Example::new(
                "block-quote-accent",
                "Accent, with a role",
                BlockQuote::new(
                    "block-quote-accent-quote",
                    "We moved the whole design system over in a week, and the app got faster.",
                )
                .style(QuoteStyle::Accent)
                .author_picture("Ana Ruiz", st.mark.clone())
                .author_role("Design lead, Harbor & Pine")
                .build(cx),
            )
            .description("A frame on a faint wash of the accent, an accent edge at its start: a testimonial.")
            .code(
                r#"BlockQuote::new("quote", "We moved the whole design system over in a week…")
    .style(QuoteStyle::Accent)
    .author_picture("Ana Ruiz", picture)
    .author_role("Design lead, Harbor & Pine")
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "block-quote-framed",
                "Preline and subline",
                BlockQuote::new(
                    "block-quote-framed-quote",
                    "Ship the smallest thing that teaches you something.",
                )
                .preline("Customer story")
                .subline("From the launch notes, spring edition")
                .author("Ana Ruiz")
                .build(cx),
            )
            .description("A line above the quote and a line under it.")
            .code(
                r#"BlockQuote::new("quote", "Ship the smallest thing that teaches you something.")
    .preline("Customer story")
    .subline("From the launch notes, spring edition")
    .author("Ana Ruiz")
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "block-quote-rtl",
                "Right to left",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .dir(Direction::Rtl)
                    .child(
                        BlockQuote::new("block-quote-rtl-bar", "Simple tools are the ones people come back to")
                            .author("Ines Okafor")
                            .build(cx),
                    )
                    .child(
                        col().w_full().pad_start(48.0).child(
                            BlockQuote::new(
                                "block-quote-rtl-pull",
                                "Make it work, then make it clear, then make it quick",
                            )
                            .style(QuoteStyle::Pull)
                            .hang(true)
                            .author("Theo Varga")
                            .build(cx),
                        ),
                    )
                    .child(
                        BlockQuote::new(
                            "block-quote-rtl-accent",
                            "Every detail is a promise about how the rest was made",
                        )
                        .style(QuoteStyle::Accent)
                        .author("Mara Lindqvist")
                        .author_role("Type designer")
                        .build(cx),
                    ),
            )
            .description("In a layout that runs right to left, the bar, the mark and the accent edge go to the right.")
            .code(r#"col().dir(Direction::Rtl).child(BlockQuote::new("quote", words).style(QuoteStyle::Accent).build(cx))"#)
            .note("The quote mark is turned about, and hangs in the margin on the right.")
            .note("The words here are in English so every font draws them; Arabic or Hebrew words line up the same way."),
        )
        .build(s, cx)
}

pub fn inline_code(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let sentence = |before: &str, code: &str, after: &str, size: Option<f32>| {
        let mut chip = InlineCode::new(code);
        if let Some(px) = size {
            chip = chip.size(px);
        }
        wrap_row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s1)
            .child(Text::new(before).build(cx))
            .child(chip.build(cx))
            .child(Text::new(after).build(cx))
    };
    DocPage::of("inline-code")
        .example(
            Example::new(
                "inline-code-sentence",
                "In a sentence",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(sentence(
                        "Run",
                        "cargo test -p weft-kit",
                        "before you push.",
                        None,
                    ))
                    .child(sentence(
                        "Set",
                        "WEFT_NO_GPU=1",
                        "to draw on the CPU.",
                        None,
                    )),
            )
            .code(
                r#"wrap_row()
    .gap(t.spacing.s1)
    .child(Text::new("Run").build(cx))
    .child(InlineCode::new("cargo test -p weft-kit").build(cx))
    .child(Text::new("before you push.").build(cx))"#,
            )
            .note("For a short name in a table or a label, Text with mono(true) is lighter."),
        )
        .example(
            Example::new(
                "inline-code-sizes",
                "Sizes",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(sentence("Small:", "theme.radii.small", "", Some(11.0)))
                    .child(sentence("Default:", "theme.radii.small", "", None))
                    .child(sentence("Large:", "theme.radii.small", "", Some(16.0))),
            )
            .description("The font size in px; the theme's small text size by default.")
            .code(r#"InlineCode::new("theme.radii.small").size(16.0).build(cx)"#),
        )
        .build(s, cx)
}

pub fn kbd(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let line = |items: Vec<El<App>>| {
        wrap_row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .children(items)
    };
    DocPage::of("kbd")
        .example(
            Example::new(
                "kbd-variants",
                "Variants",
                specimens(
                    cx,
                    [
                        (
                            "Boxed",
                            Kbd::new(["⌘", "K"]).variant(KbdVariant::Boxed).build(cx),
                        ),
                        (
                            "Subtle",
                            Kbd::new(["⌘", "K"]).variant(KbdVariant::Subtle).build(cx),
                        ),
                        (
                            "Inline",
                            Kbd::new(["⌘", "K"]).variant(KbdVariant::Inline).build(cx),
                        ),
                    ],
                ),
            )
            .description("Boxed keycaps by default; Subtle for menus, Inline for running text.")
            .code(r#"Kbd::new(["⌘", "K"]).variant(KbdVariant::Subtle).build(cx)"#),
        )
        .example(
            Example::new(
                "kbd-chords",
                "Keys and chords",
                line(vec![
                    Kbd::new(["Esc"]).build(cx),
                    Kbd::new(["Enter"]).build(cx),
                    Kbd::new(["⇧", "⌘", "P"]).build(cx),
                    Kbd::new(["Ctrl", "Alt", "Del"]).build(cx),
                    Kbd::new(["↑", "↓"]).build(cx),
                ]),
            )
            .description("Each key of a chord is its own cap.")
            .code(r#"Kbd::new(["⇧", "⌘", "P"]).build(cx)"#),
        )
        .example(
            Example::new(
                "kbd-sentence",
                "In a sentence",
                line(vec![
                    Text::new("Press").build(cx),
                    Kbd::new(["Ctrl", "K"])
                        .variant(KbdVariant::Inline)
                        .label("Control K")
                        .build(cx),
                    Text::new("to search, or").build(cx),
                    Kbd::new(["?"]).variant(KbdVariant::Inline).build(cx),
                    Text::new("for every shortcut.").build(cx),
                ]),
            )
            .code(
                r#"Kbd::new(["Ctrl", "K"])
    .variant(KbdVariant::Inline)
    .label("Control K")
    .build(cx)"#,
            )
            .note("label is what a screen reader says in place of the symbols."),
        )
        .build(s, cx)
}

pub fn list(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    let rows = [
        (
            Builtin::Bot,
            "Assistant",
            "Cloud and local models",
            Some(("Active", Tone::Success)),
            Some(["⌘", "1"]),
        ),
        (
            Builtin::SquareTerminal,
            "Terminal",
            "Zero-latency shell",
            None,
            Some(["⌘", "2"]),
        ),
        (
            Builtin::GitFork,
            "Branches",
            "feat/kit-gallery",
            Some(("Clean", Tone::Accent)),
            None,
        ),
    ];
    let mut picker = List::new("list-pick-list", "Quick actions");
    for (i, (glyph, title, sub, badge, keys)) in rows.into_iter().enumerate() {
        let mut item = ListItem::new(format!("p{i}"), title)
            .icon(glyph)
            .subtitle(sub)
            .selected(st.list_pick == i)
            .chevron()
            .on_press(move |s: &mut App, _| s.foundation_layout.content.list_pick = i);
        if let Some((words, tone)) = badge {
            item = item.badge(words, tone);
        }
        if let Some(keys) = keys {
            item = item.shortcut(keys);
        }
        picker = picker.item(item);
    }
    DocPage::of("list")
        .example(
            Example::new(
                "list-basic",
                "Basic",
                List::new("list-basic-list", "Fruit")
                    .item(ListItem::new("apple", "Apples"))
                    .item(ListItem::new("pear", "Pears"))
                    .item(ListItem::new("plum", "Plums"))
                    .build(cx)
                    .w(stage_w(cx, 360.0)),
            )
            .code(
                r#"List::new("fruit", "Fruit")
    .item(ListItem::new("apple", "Apples"))
    .item(ListItem::new("pear", "Pears"))
    .item(ListItem::new("plum", "Plums"))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "list-pick",
                "Rich and selectable rows",
                col()
                    .gap(t.spacing.s3)
                    .child(picker.build(cx).w(stage_w(cx, 380.0)))
                    .child(readout(
                        cx,
                        "list-pick-note",
                        format!("Picked: {}", rows_title(st.list_pick)),
                    )),
            )
            .description("Icons, subtitles, badges, shortcuts and a chevron; a press picks a row.")
            .code(
                r#"ListItem::new("assistant", "Assistant")
    .icon(Builtin::Bot)
    .subtitle("Cloud and local models")
    .badge("Active", Tone::Success)
    .shortcut(["⌘", "1"])
    .chevron()
    .selected(s.pick == 0)
    .on_press(|s: &mut App, _| s.pick = 0)"#,
            )
            .note("Up and Down move between rows; Enter presses the one in focus."),
        )
        .example(
            Example::new(
                "list-divided",
                "Divided, with a disabled row",
                List::new("list-divided-list", "Settings")
                    .divided(true)
                    .item(
                        ListItem::new("account", "Account")
                            .icon(Builtin::User)
                            .chevron(),
                    )
                    .item(
                        ListItem::new("alerts", "Notifications")
                            .icon(Builtin::Bell)
                            .chevron(),
                    )
                    .item(
                        ListItem::new("billing", "Billing")
                            .icon(Builtin::CreditCard)
                            .subtitle("Ask an owner for access")
                            .disabled(true),
                    )
                    .build(cx)
                    .w(stage_w(cx, 380.0)),
            )
            .code(
                r#"List::new("settings", "Settings")
    .divided(true)
    .item(ListItem::new("account", "Account").icon(Builtin::User).chevron())
    .item(ListItem::new("billing", "Billing").disabled(true))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn rows_title(i: usize) -> &'static str {
    ["Assistant", "Terminal", "Branches"]
        .get(i)
        .copied()
        .unwrap_or("")
}

pub fn description_list(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("description-list")
        .example(
            Example::new(
                "description-list-basic",
                "Basic",
                DescriptionList::new([
                    DescriptionRow::new("Name", "weft-kit"),
                    DescriptionRow::new("Version", "0.4.0"),
                    DescriptionRow::new("License", "MIT or Apache-2.0"),
                    DescriptionRow::new("Owner", "Design systems"),
                ])
                .key("description-list-basic-list")
                .build(cx),
            )
            .description("Labels on the left, values on the right, one pair per row.")
            .code(
                r#"DescriptionList::new([
    DescriptionRow::new("Name", "weft-kit"),
    DescriptionRow::new("Version", "0.4.0"),
    DescriptionRow::new("License", "MIT or Apache-2.0"),
])
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "description-list-rich",
                "Mono values and badges",
                DescriptionList::new([
                    DescriptionRow::new("Commit", "4f2a9c1e").mono(true),
                    DescriptionRow::new("Checksum", "sha256:9b1d…e07a").mono(true),
                    DescriptionRow::new("Status", "Deployed").badge(Tone::Success),
                    DescriptionRow::new("Review", "Changes asked").badge(Tone::Warning),
                ])
                .key("description-list-rich-list")
                .label_width(140.0)
                .build(cx),
            )
            .description("Ids in mono type, states as tagged values, and a wider label column.")
            .code(
                r#"DescriptionList::new([
    DescriptionRow::new("Commit", "4f2a9c1e").mono(true),
    DescriptionRow::new("Status", "Deployed").badge(Tone::Success),
])
.label_width(140.0)
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn timeline(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("timeline")
        .example(
            Example::new(
                "timeline-basic",
                "Basic",
                Timeline::new([
                    TimelineItem::new("Order placed"),
                    TimelineItem::new("Packed"),
                    TimelineItem::new("Shipped"),
                ])
                .key("timeline-basic-list")
                .build(cx),
            )
            .code(
                r#"Timeline::new([
    TimelineItem::new("Order placed"),
    TimelineItem::new("Packed"),
    TimelineItem::new("Shipped"),
])
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "timeline-rich",
                "Details, times, tones and icons",
                Timeline::new([
                    TimelineItem::new("Release 0.4 published")
                        .id("release")
                        .detail("Tagged and uploaded to crates.io")
                        .time("just now")
                        .tone(Tone::Success)
                        .icon(Builtin::CircleCheck),
                    TimelineItem::new("Visual checks passed")
                        .id("checks")
                        .detail("212 pictures compared on three systems")
                        .time("12 min ago")
                        .tone(Tone::Accent)
                        .icon(Builtin::Rocket),
                    TimelineItem::new("A flaky test was retried")
                        .id("retry")
                        .detail("scripts::gallery_shell, passed the second time")
                        .time("40 min ago")
                        .tone(Tone::Warning),
                    TimelineItem::new("Branch opened")
                        .id("branch")
                        .detail("feat/kit-gallery")
                        .time("2 h ago"),
                ])
                .key("timeline-rich-list")
                .build(cx),
            )
            .description("A tone colours the dot; an icon takes its place. Each entry has an id for its key, so one added at the top is the one that comes in.")
            .code(
                r#"TimelineItem::new("Release 0.4 published")
    .detail("Tagged and uploaded to crates.io")
    .time("just now")
    .id("release")
    .tone(Tone::Success)
    .icon(Builtin::CircleCheck)"#,
            )
            .note("Newest first reads best for activity; oldest first for a process."),
        )
        .example(
            Example::new(
                "timeline-numbered",
                "Numbered steps",
                Timeline::new([
                    TimelineItem::new("Create the project")
                        .detail("Pick a name and a template")
                        .tone(Tone::Success),
                    TimelineItem::new("Connect the repository")
                        .detail("Every push builds a preview")
                        .tone(Tone::Success),
                    TimelineItem::new("Add a domain")
                        .detail("Point it at the project")
                        .tone(Tone::Accent),
                    TimelineItem::new("Go live").detail("Ship it to everyone"),
                ])
                .key("timeline-numbered-list")
                .style(TimelineStyle::Numbered)
                .build(cx),
            )
            .description("Steps of a process: a step with a status colour is filled in it, and so is the line on from it.")
            .code(
                r#"Timeline::new([
    TimelineItem::new("Create the project").tone(Tone::Success),
    TimelineItem::new("Add a domain").tone(Tone::Accent),
    TimelineItem::new("Go live"),
])
.style(TimelineStyle::Numbered)
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "timeline-gutter",
                "Times in a gutter",
                Timeline::new([
                    TimelineItem::new("Stand-up")
                        .detail("Fifteen minutes, cameras optional")
                        .time("09:00"),
                    TimelineItem::new("Design review")
                        .detail("The new settings screens")
                        .time("10:30")
                        .tone(Tone::Accent),
                    TimelineItem::new("Lunch").time("12:15"),
                    TimelineItem::new("Release")
                        .detail("Version 0.4 to everyone")
                        .time("16:00")
                        .tone(Tone::Success),
                ])
                .key("timeline-gutter-list")
                .gutter(48.0)
                .build(cx),
            )
            .description("The times line up on their end edge before the rail, each on the line of its title.")
            .code(r#"Timeline::new(items).gutter(48.0).build(cx)"#),
        )
        .example(
            Example::new(
                "timeline-cards",
                "Cards",
                Timeline::new([
                    TimelineItem::new("Payment received")
                        .detail("Paid by card, ending 4242")
                        .time("10:42")
                        .tone(Tone::Success)
                        .icon(Builtin::CircleCheck),
                    TimelineItem::new("Invoice sent")
                        .detail("Emailed to the billing contact")
                        .time("09:15")
                        .icon(Builtin::Mail),
                    TimelineItem::new("Order created")
                        .detail("Three items, delivery on Friday")
                        .time("Yesterday"),
                ])
                .key("timeline-cards-list")
                .style(TimelineStyle::Cards)
                .build(cx),
            )
            .description("Each entry on a card of its own beside the rail, its marker on the line of its title.")
            .code(r#"Timeline::new(items).style(TimelineStyle::Cards).build(cx)"#),
        )
        .example(
            Example::new(
                "timeline-alternating",
                "Alternating",
                Timeline::new([
                    TimelineItem::new("Founded")
                        .detail("Two people and a spare room")
                        .time("2019")
                        .tone(Tone::Accent),
                    TimelineItem::new("First release")
                        .detail("Open to everyone")
                        .time("2021"),
                    TimelineItem::new("A team of twenty")
                        .detail("Offices in two cities")
                        .time("2023"),
                    TimelineItem::new("Version 1.0")
                        .detail("Stable, and here to stay")
                        .time("2025")
                        .tone(Tone::Success),
                ])
                .key("timeline-alternating-list")
                .style(TimelineStyle::Alternating)
                .build(cx),
            )
            .description("A line down the middle, the entries on either side in turn, each year across from its entry.")
            .code(r#"Timeline::new(items).style(TimelineStyle::Alternating).build(cx)"#),
        )
        .example(
            Example::new(
                "timeline-horizontal",
                "Horizontal",
                Timeline::new([
                    TimelineItem::new("Ordered").time("Mon").tone(Tone::Success),
                    TimelineItem::new("Packed").time("Tue").tone(Tone::Success),
                    TimelineItem::new("Shipped").time("Wed").tone(Tone::Accent),
                    TimelineItem::new("Delivered").time("Fri"),
                ])
                .key("timeline-horizontal-list")
                .style(TimelineStyle::Horizontal)
                .build(cx),
            )
            .description("A line across, the words under each marker; it runs from the end edge in a right-to-left layout.")
            .code(r#"Timeline::new(items).style(TimelineStyle::Horizontal).build(cx)"#)
            .note("The entries come in one after another when a timeline is first shown; under reduced motion they only fade."),
        )
        .build(s, cx)
}

pub fn note(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("note")
        .example(
            Example::new(
                "note-markdown",
                "Markdown",
                Note::new("note-markdown-note")
                    .markdown(
                        "**Heads up:** the `main` branch is frozen until Friday.\n\n\
                         Open pull requests against `release/0.4` instead.",
                    )
                    .build(cx),
            )
            .description("A note is a stack of blocks; Markdown is the plainest one.")
            .code(
                r#"Note::new("freeze")
    .markdown("**Heads up:** the `main` branch is frozen until Friday.")
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "note-facts",
                "Facts",
                Note::new("note-facts-note")
                    .facts([
                        ("Region", "eu-west-1"),
                        ("Instances", "12"),
                        ("Uptime", "99.98 %"),
                    ])
                    .build(cx),
            )
            .code(r#"Note::new("facts").facts([("Region", "eu-west-1"), ("Instances", "12")]).build(cx)"#),
        )
        .example(
            Example::new(
                "note-steps",
                "Steps and a diff size",
                Note::new("note-steps-note")
                    .markdown("Migrating the settings screen")
                    .steps([
                        (NoteStepStatus::Done, "Read the old screen", Some("14 fields".to_string())),
                        (NoteStepStatus::Done, "Port the fields", None),
                        (NoteStepStatus::Active, "Check the pictures", Some("3 of 8".to_string())),
                        (NoteStepStatus::Pending, "Open the pull request", None),
                        (NoteStepStatus::Error, "Run the old tests", Some("2 fail".to_string())),
                    ])
                    .size("gallery/settings.rs", 384, 112)
                    .build(cx),
            )
            .description("Steps show where a job is; a size bar shows how much it changed.")
            .code(
                r#"Note::new("migration")
    .markdown("Migrating the settings screen")
    .steps([
        (NoteStepStatus::Done, "Port the fields", None),
        (NoteStepStatus::Active, "Check the pictures", Some("3 of 8".into())),
        (NoteStepStatus::Error, "Run the old tests", Some("2 fail".into())),
    ])
    .size("gallery/settings.rs", 384, 112)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn spoiler(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.foundation_layout.content;
    DocPage::of("spoiler")
        .example(
            Example::new(
                "spoiler-key",
                "A secret key",
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(Text::new("API key").ink(TextInk::Muted).build(cx))
                    .child(
                        Spoiler::new(
                            "spoiler-key-pill",
                            "API key",
                            "sk_live_weft_0c963c05",
                            st.spoiler_key,
                        )
                        .on_toggle(|s: &mut App, _| {
                            let st = &mut s.foundation_layout.content;
                            st.spoiler_key = !st.spoiler_key;
                        })
                        .build(cx),
                    ),
            )
            .description("Hidden until pressed; pressed again it hides.")
            .code(
                r#"Spoiler::new("key", "API key", "sk_live_weft_0c963c05", s.shown)
    .on_toggle(|s: &mut App, _| s.shown = !s.shown)
    .build(cx)"#,
            )
            .note("The app keeps whether it shows, so it can hide it again on its own."),
        )
        .example(
            Example::new(
                "spoiler-words",
                "Words",
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(
                        Text::new("The butler did it:")
                            .ink(TextInk::Muted)
                            .build(cx),
                    )
                    .child(
                        Spoiler::new(
                            "spoiler-words-pill",
                            "Who did it",
                            "it was the gardener",
                            st.spoiler_words,
                        )
                        .mono(false)
                        .on_toggle(|s: &mut App, _| {
                            let st = &mut s.foundation_layout.content;
                            st.spoiler_words = !st.spoiler_words;
                        })
                        .build(cx),
                    ),
            )
            .description("mono(false) sets the secret in the body font.")
            .code(
                r#"Spoiler::new("ending", "Who did it", "it was the gardener", s.shown)
    .mono(false)
    .on_toggle(|s: &mut App, _| s.shown = !s.shown)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
