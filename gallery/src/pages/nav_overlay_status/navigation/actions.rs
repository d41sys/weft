//! The buttons and links: SmartLink, Button, IconButton, ToggleButton, ButtonGroup, ToggleGroup,
//! SplitButton, CopyButton, ConfirmButton, HoldToConfirm, DownloadButton and Arrow.

use weft::{Align, Builtin, Cx, El, col, row};
use weft_kit::{
    Arrow, ArrowMotion, Button, ButtonGroup, ButtonSize, ButtonVariant, Card, CardStyle,
    ConfirmButton, CopyButton, DownloadButton, DownloadState, HoldToConfirm, IconButton, Link,
    LinkUnderline, LinkVariant, MenuOption, SplitButton, Text, TextInk, Toggle, ToggleGroup,
    ToggleGroupItem, ToggleStyle, Tone, TypeSize,
};

use super::{model, st};
use crate::App;
use crate::doc::{DocPage, Example, caption, captioned, demos, note, say, stage_w};

const VARIANTS: [(&str, ButtonVariant); 4] = [
    ("Primary", ButtonVariant::Primary),
    ("Secondary", ButtonVariant::Secondary),
    ("Outline", ButtonVariant::Outline),
    ("Ghost", ButtonVariant::Ghost),
];

const SIZES: [(&str, ButtonSize); 5] = [
    ("XSmall", ButtonSize::XSmall),
    ("Compact", ButtonSize::Compact),
    ("Small", ButtonSize::Small),
    ("Medium", ButtonSize::Medium),
    ("Large", ButtonSize::Large),
];

pub fn smart_link(s: &App, cx: &Cx) -> El<App> {
    let variants = [
        ("accent", "Accent", LinkVariant::Accent),
        ("default", "Default", LinkVariant::Default),
        ("muted", "Muted", LinkVariant::Muted),
        ("danger", "Danger", LinkVariant::Danger),
    ];
    let underlines = [
        ("always", "Always underlined", LinkUnderline::Always),
        ("hover", "Underlined on hover", LinkUnderline::Hover),
        ("none", "Never underlined", LinkUnderline::None),
    ];
    DocPage::of("smart-link")
        .example(
            Example::new(
                "smart-link-variants",
                "Variants",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(demos(cx).children(variants.iter().map(|(id, words, v)| {
                        let words = *words;
                        Link::new(format!("smart-link-{id}"), words)
                            .variant(*v)
                            .on_press(move |s: &mut App, _| {
                                say(s, "smart-link", format!("Followed the {words} link"))
                            })
                            .build(cx)
                    })))
                    .child(note(s, cx, "smart-link", "Press a link.")),
            )
            .description("The accent for a link in running text; the others for quieter or riskier places.")
            .code(
                r#"Link::new("docs", "Read the docs")
    .variant(LinkVariant::Muted)
    .on_press(|s: &mut App, _| s.route = "/docs".into())
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "smart-link-underline",
                "Underline",
                demos(cx).children(underlines.iter().map(|(id, words, u)| {
                    Link::new(format!("smart-link-u-{id}"), *words)
                        .underline(*u)
                        .build(cx)
                })),
            )
            .code(r#"Link::new("terms", "Terms").underline(LinkUnderline::Always).build(cx)"#)
            .note("Hover is the default: the line comes in under the pointer and the focus ring."),
        )
        .example(
            Example::new(
                "smart-link-icons",
                "Icon, external and disabled",
                demos(cx)
                    .child(
                        Link::new("smart-link-guide", "Getting started")
                            .icon(Builtin::BookOpen)
                            .build(cx),
                    )
                    .child(
                        Link::new("smart-link-external", "Source on GitHub")
                            .external(true)
                            .on_press(|s: &mut App, _| {
                                say(s, "smart-link", "Opened the external link")
                            })
                            .build(cx),
                    )
                    .child(
                        Link::new("smart-link-disabled", "Archived page")
                            .disabled(true)
                            .build(cx),
                    ),
            )
            .code(
                r#"Link::new("guide", "Getting started").icon(Builtin::BookOpen).build(cx)
Link::new("source", "Source on GitHub")
    .external(true)
    .on_press(|_, a| a.open_url("https://github.com/…"))
    .build(cx)"#,
            )
            .note("An external link draws an arrow after its words and tells tools it leaves the app."),
        )
        .build(s, cx)
}

pub fn button(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    DocPage::of("button")
        .example(
            Example::new(
                "button-variants",
                "Variants",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(demos(cx).children(VARIANTS.iter().map(|(name, v)| {
                        let name = *name;
                        Button::new(format!("button-{}", name.to_lowercase()), name)
                            .variant(*v)
                            .on_press(move |s: &mut App, _| {
                                say(s, "button", format!("Pressed {name}"))
                            })
                            .build(cx)
                    })))
                    .child(note(s, cx, "button", "Press a button.")),
            )
            .description("From the one that asks most to the one that asks least: one primary per view.")
            .code(
                r#"Button::new("save", "Save")
    .variant(ButtonVariant::Secondary)
    .on_press(|s: &mut App, _| s.save())
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "button-sizes",
                "Sizes",
                demos(cx).children(SIZES.iter().map(|(name, size)| {
                    let name = *name;
                    Button::new(format!("button-size-{}", name.to_lowercase()), name)
                        .size(*size)
                        .on_press(move |s: &mut App, _| say(s, "button", format!("Pressed {name}")))
                        .build(cx)
                })),
            )
            .code(r#"Button::new("go", "Large").size(ButtonSize::Large).build(cx)"#)
            .note("24 to 40 px high; Medium (36 px) matches a field."),
        )
        .example(
            Example::new(
                "button-icons",
                "Icons",
                demos(cx)
                    .child(
                        Button::new("button-new", "New file")
                            .icon(Builtin::Plus)
                            .on_press(|s: &mut App, _| say(s, "button", "Pressed New file"))
                            .build(cx),
                    )
                    .child(
                        Button::new("button-next", "Continue")
                            .variant(ButtonVariant::Secondary)
                            .trailing_icon(Builtin::ArrowRight)
                            .on_press(|s: &mut App, _| say(s, "button", "Pressed Continue"))
                            .build(cx),
                    )
                    .child(
                        Button::new("button-upload", "Upload")
                            .variant(ButtonVariant::Ghost)
                            .icon(Builtin::Upload)
                            .stacked(true)
                            .on_press(|s: &mut App, _| say(s, "button", "Pressed Upload"))
                            .build(cx),
                    ),
            )
            .code(
                r#"Button::new("new", "New file").icon(Builtin::Plus).build(cx)
Button::new("next", "Continue").trailing_icon(Builtin::ArrowRight).build(cx)
Button::new("upload", "Upload").icon(Builtin::Upload).stacked(true).build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "button-states",
                "States",
                demos(cx)
                    .child(
                        Button::new("button-save", if m.saving { "Saving" } else { "Save" })
                            .icon(Builtin::Save)
                            .loading(m.saving)
                            .on_press(|s: &mut App, _| {
                                st(s).saving = true;
                                say(s, "button", "Saving…");
                            })
                            .build(cx),
                    )
                    .child(
                        Button::new("button-done", "Finish saving")
                            .variant(ButtonVariant::Outline)
                            .disabled(!m.saving)
                            .on_press(|s: &mut App, _| {
                                st(s).saving = false;
                                say(s, "button", "Saved");
                            })
                            .build(cx),
                    )
                    .child(
                        Button::new("button-delete", "Delete")
                            .danger(true)
                            .icon(Builtin::Trash)
                            .on_press(|s: &mut App, _| say(s, "button", "Pressed Delete"))
                            .build(cx),
                    )
                    .child(
                        Button::new("button-star", "Starred")
                            .variant(ButtonVariant::Secondary)
                            .icon(Builtin::Star)
                            .selected(m.starred)
                            .on_press(|s: &mut App, _| st(s).starred = !st(s).starred)
                            .build(cx),
                    )
                    .child(
                        Button::new("button-off", "Disabled")
                            .disabled(true)
                            .build(cx),
                    ),
            )
            .description("Loading, danger, a toggle that stays lit, and disabled.")
            .code(
                r#"Button::new("save", "Save").loading(s.saving).build(cx)
Button::new("delete", "Delete").danger(true).build(cx)
Button::new("star", "Starred").selected(s.starred).build(cx)"#,
            )
            .note("A loading button shows a spinner keyed <key>:busy, says it is busy and takes no press."),
        )
        .example(
            Example::new(
                "button-tones",
                "Tones",
                demos(cx).children(
                    [
                        ("Neutral", Tone::Neutral),
                        ("Success", Tone::Success),
                        ("Warning", Tone::Warning),
                        ("Danger", Tone::Danger),
                    ]
                    .iter()
                    .map(|(name, tone)| {
                        let name = *name;
                        Button::new(format!("button-tone-{}", name.to_lowercase()), name)
                            .variant(ButtonVariant::Ghost)
                            .tone(*tone)
                            .on_press(move |s: &mut App, _| {
                                say(s, "button", format!("Pressed {name}"))
                            })
                            .build(cx)
                    }),
                ),
            )
            .code(r#"Button::new("close", "Close").variant(ButtonVariant::Ghost).tone(Tone::Neutral).build(cx)"#)
            .note("A tone colours the words and the icon; it has no effect on a primary button."),
        )
        .build(s, cx)
}

pub fn icon_button(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let glyphs = [
        Builtin::Pencil,
        Builtin::Copy,
        Builtin::Share,
        Builtin::Trash,
    ];
    DocPage::of("icon-button")
        .example(
            Example::new(
                "icon-button-variants",
                "Variants",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(demos(cx).children(VARIANTS.iter().zip(glyphs).map(
                        |((name, v), glyph)| {
                            let name = *name;
                            IconButton::new(format!("icon-button-{}", name.to_lowercase()), name, glyph)
                                .variant(*v)
                                .on_press(move |s: &mut App, _| {
                                    say(s, "icon-button", format!("Pressed {name}"))
                                })
                                .build(cx)
                        },
                    )))
                    .child(note(s, cx, "icon-button", "Press an icon button.")),
            )
            .description("Ghost unless told otherwise; the label is its name for tools and tooltips.")
            .code(
                r#"IconButton::new("edit", "Edit", Builtin::Pencil)
    .variant(ButtonVariant::Secondary)
    .on_press(|s: &mut App, _| s.edit())
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "icon-button-sizes",
                "Sizes",
                demos(cx).children(SIZES.iter().map(|(name, size)| {
                    let name = *name;
                    IconButton::new(
                        format!("icon-button-size-{}", name.to_lowercase()),
                        name,
                        Builtin::Settings,
                    )
                    .variant(ButtonVariant::Secondary)
                    .size(*size)
                    .on_press(move |s: &mut App, _| {
                        say(s, "icon-button", format!("Pressed {name}"))
                    })
                    .build(cx)
                })),
            )
            .code(r#"IconButton::new("prefs", "Settings", Builtin::Settings).size(ButtonSize::Small).build(cx)"#)
            .note("As wide as it is high, from 24 to 40 px."),
        )
        .example(
            Example::new(
                "icon-button-states",
                "States",
                demos(cx)
                    .child(
                        IconButton::new("icon-button-star", "Star", Builtin::Star)
                            .selected(m.starred)
                            .on_press(|s: &mut App, _| {
                                st(s).starred = !st(s).starred;
                                let on = st(s).starred;
                                say(s, "icon-button", if on { "Starred" } else { "Unstarred" });
                            })
                            .build(cx),
                    )
                    .child(
                        IconButton::new("icon-button-delete", "Delete", Builtin::Trash)
                            .danger(true)
                            .on_press(|s: &mut App, _| say(s, "icon-button", "Pressed Delete"))
                            .build(cx),
                    )
                    .child(
                        IconButton::new("icon-button-close", "Close", Builtin::Close)
                            .tone(Tone::Neutral)
                            .on_press(|s: &mut App, _| say(s, "icon-button", "Pressed Close"))
                            .build(cx),
                    )
                    .child(
                        IconButton::new("icon-button-sync", "Syncing", Builtin::Refresh)
                            .variant(ButtonVariant::Secondary)
                            .loading(true)
                            .build(cx),
                    )
                    .child(
                        IconButton::new("icon-button-off", "Locked", Builtin::Lock)
                            .disabled(true)
                            .build(cx),
                    ),
            )
            .description("A toggle, danger, a neutral tone, loading and disabled.")
            .code(
                r#"IconButton::new("star", "Star", Builtin::Star)
    .selected(s.starred)
    .on_press(|s: &mut App, _| s.starred = !s.starred)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn toggle_button(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    // A sample that starts on and flips as a real one does.
    let sample = |key: &'static str, words: &'static str| {
        Toggle::new(key, words, !m.toggled_off.contains(&key)).on_change(
            move |s: &mut App, _, on| {
                let off = &mut st(s).toggled_off;
                off.retain(|k| *k != key);
                if !on {
                    off.push(key);
                }
            },
        )
    };
    let size_keys = [
        "toggle-button-size-xsmall",
        "toggle-button-size-compact",
        "toggle-button-size-small",
        "toggle-button-size-medium",
        "toggle-button-size-large",
    ];
    let marks = [
        ("bold", "Bold", Builtin::Bold, m.bold),
        ("italic", "Italic", Builtin::Italic, m.italic),
        ("underline", "Underline", Builtin::Underline, m.underline),
    ];
    DocPage::of("toggle-button")
        .example(
            Example::new(
                "toggle-button-icons",
                "Icon toggles",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(demos(cx).children(marks.iter().map(|(id, name, glyph, on)| {
                        let (id, name) = (*id, *name);
                        Toggle::new(format!("toggle-button-{id}"), name, *on)
                            .icon(*glyph)
                            .show_label(false)
                            .on_change(move |s: &mut App, _, on| {
                                let m = st(s);
                                match id {
                                    "bold" => m.bold = on,
                                    "italic" => m.italic = on,
                                    _ => m.underline = on,
                                }
                                say(s, "toggle-button", format!("{name} {}", if on { "on" } else { "off" }));
                            })
                            .build(cx)
                    })))
                    .child(note(s, cx, "toggle-button", "Bold is on.")),
            )
            .description("Each stays pressed until pressed again; tools hear it as pressed or not.")
            .code(
                r#"Toggle::new("bold", "Bold", s.bold)
    .icon(Builtin::Bold)
    .show_label(false)
    .on_change(|s: &mut App, _, on| s.bold = on)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "toggle-button-label",
                "With a label",
                demos(cx)
                    .child(
                        Toggle::new("toggle-button-mute", "Mute", m.muted)
                            .icon(if m.muted { Builtin::VolumeOff } else { Builtin::Volume })
                            .variant(ButtonVariant::Secondary)
                            .on_change(|s: &mut App, _, on| st(s).muted = on)
                            .build(cx),
                    )
                    .child(
                        sample("toggle-button-grid", "Grid view")
                            .icon(Builtin::Grid)
                            .variant(ButtonVariant::Outline)
                            .build(cx),
                    )
                    .child(
                        Toggle::new("toggle-button-off", "Locked", false)
                            .icon(Builtin::Lock)
                            .disabled(true)
                            .build(cx),
                    ),
            )
            .code(
                r#"Toggle::new("mute", "Mute", s.muted)
    .icon(Builtin::Volume)
    .variant(ButtonVariant::Secondary)
    .on_change(|s: &mut App, _, on| s.muted = on)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "toggle-button-sizes",
                "Sizes",
                demos(cx).children(SIZES.iter().zip(size_keys).map(|((name, size), key)| {
                    sample(key, name)
                        .icon(Builtin::Pin)
                        .size(*size)
                        .build(cx)
                })),
            )
            .code(r#"Toggle::new("pin", "Pin", true).icon(Builtin::Pin).size(ButtonSize::Small).build(cx)"#),
        )
        .example(
            Example::new(
                "toggle-button-styles",
                "Soft, pill & outline styles",
                demos(cx)
                    .child(
                        sample("toggle-soft", "Soft")
                            .icon(Builtin::Sparkle)
                            .style(ToggleStyle::Soft)
                            .tone(Tone::Accent)
                            .build(cx),
                    )
                    .child(
                        sample("toggle-pill", "Pinned")
                            .icon(Builtin::Pin)
                            .style(ToggleStyle::Pill)
                            .tone(Tone::Success)
                            .build(cx),
                    )
                    .child(
                        sample("toggle-outline", "Alert")
                            .icon(Builtin::Bell)
                            .style(ToggleStyle::Outline)
                            .tone(Tone::Warning)
                            .build(cx),
                    ),
            )
            .description("ToggleStyle adds Soft tinted fills, capsule Pill toggles, and tone-aware Outline frames.")
            .code(r#"Toggle::new("pin", "Pinned", true).style(ToggleStyle::Pill).tone(Tone::Success).build(cx)"#),
        )
        .build(s, cx)
}

pub fn button_group(s: &App, cx: &Cx) -> El<App> {
    let group = |key: &str, size: ButtonSize| {
        ButtonGroup::new(key, "History")
            .size(size)
            .button(
                cx,
                format!("{key}-undo"),
                "Undo",
                Some(Builtin::Undo),
                |s: &mut App, _| say(s, "button-group", "Undo"),
            )
            .button(
                cx,
                format!("{key}-redo"),
                "Redo",
                Some(Builtin::Redo),
                |s: &mut App, _| say(s, "button-group", "Redo"),
            )
            .button(
                cx,
                format!("{key}-history"),
                "History",
                None,
                |s: &mut App, _| say(s, "button-group", "History"),
            )
            .build(cx)
    };
    DocPage::of("button-group")
        .example(
            Example::new(
                "button-group-basic",
                "Basic",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .align(Align::Start)
                    .child(group("button-group-history", ButtonSize::Medium))
                    .child(note(s, cx, "button-group", "Press a button of the group.")),
            )
            .description("Related actions in one framed strip, with a hairline between them.")
            .code(
                r#"ButtonGroup::new("history", "History")
    .button(cx, "undo", "Undo", Some(Builtin::Undo), |s: &mut App, _| s.undo())
    .button(cx, "redo", "Redo", Some(Builtin::Redo), |s: &mut App, _| s.redo())
    .button(cx, "log", "History", None, |s: &mut App, _| s.show_log())
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "button-group-sizes",
                "Sizes",
                col()
                    .gap(cx.theme().spacing.s3)
                    .child(group("button-group-small", ButtonSize::Small))
                    .child(group("button-group-compact", ButtonSize::Compact)),
            )
            .code(r#"ButtonGroup::new("history", "History").size(ButtonSize::Compact)"#),
        )
        .example(
            Example::new(
                "button-group-icons",
                "Icon buttons",
                ButtonGroup::new("button-group-zoom", "Zoom")
                    .icon_button(
                        cx,
                        "button-group-zoom-out",
                        "Zoom out",
                        Builtin::ZoomOut,
                        |s: &mut App, _| say(s, "button-group", "Zoom out"),
                    )
                    .icon_button(
                        cx,
                        "button-group-zoom-fit",
                        "Fit",
                        Builtin::Expand,
                        |s: &mut App, _| say(s, "button-group", "Fit"),
                    )
                    .icon_button(
                        cx,
                        "button-group-zoom-in",
                        "Zoom in",
                        Builtin::ZoomIn,
                        |s: &mut App, _| say(s, "button-group", "Zoom in"),
                    )
                    .build(cx),
            )
            .code(
                r#"ButtonGroup::new("zoom", "Zoom")
    .icon_button(cx, "out", "Zoom out", Builtin::ZoomOut, |s: &mut App, _| s.zoom(-1))
    .icon_button(cx, "in", "Zoom in", Builtin::ZoomIn, |s: &mut App, _| s.zoom(1))
    .build(cx)"#,
            )
            .note("Each button sits inset in the frame, so its fill under the pointer is rounded and clear of the frame's line."),
        )
        .build(s, cx)
}

pub fn toggle_group(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    DocPage::of("toggle-group")
        .example(
            Example::new(
                "toggle-group-single",
                "One at a time",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .align(Align::Start)
                    .child(
                        ToggleGroup::new("toggle-group-align", "Alignment", [m.align.clone()])
                            .item(
                                ToggleGroupItem::new("left", "Left")
                                    .icon(Builtin::AlignLeft)
                                    .icon_only(),
                            )
                            .item(
                                ToggleGroupItem::new("center", "Center")
                                    .icon(Builtin::AlignCenter)
                                    .icon_only(),
                            )
                            .item(
                                ToggleGroupItem::new("right", "Right")
                                    .icon(Builtin::AlignRight)
                                    .icon_only(),
                            )
                            .on_toggle(|s: &mut App, _, id| {
                                say(s, "toggle-group", format!("Aligned {id}"));
                                st(s).align = id;
                            })
                            .build(cx),
                    )
                    .child(note(s, cx, "toggle-group", "Aligned left.")),
            )
            .description(
                "The app keeps the active ids; replacing them makes the group a single choice.",
            )
            .code(
                r#"ToggleGroup::new("align", "Alignment", [s.align.clone()])
    .item(ToggleGroupItem::new("left", "Left").icon(Builtin::AlignLeft).icon_only())
    .item(ToggleGroupItem::new("center", "Center").icon(Builtin::AlignCenter).icon_only())
    .on_toggle(|s: &mut App, _, id| s.align = id)
    .build(cx)"#,
            )
            .note("The arrow keys walk the items; Space and Enter press them."),
        )
        .example(
            Example::new(
                "toggle-group-many",
                "Many at once",
                ToggleGroup::new("toggle-group-marks", "Text style", m.marks.clone())
                    .item(ToggleGroupItem::new("bold", "Bold").icon(Builtin::Bold))
                    .item(ToggleGroupItem::new("italic", "Italic").icon(Builtin::Italic))
                    .item(ToggleGroupItem::new("strike", "Strike").icon(Builtin::Strikethrough))
                    .item(ToggleGroupItem::new("code", "Code").disabled(true))
                    .variant(ButtonVariant::Secondary)
                    .on_toggle(|s: &mut App, _, id| {
                        let marks = &mut st(s).marks;
                        match marks.iter().position(|m| *m == id) {
                            Some(i) => {
                                marks.remove(i);
                            }
                            None => marks.push(id),
                        }
                        let words = format!("Marks: {}", st(s).marks.join(", "));
                        say(s, "toggle-group", words);
                    })
                    .build(cx),
            )
            .code(
                r#"ToggleGroup::new("marks", "Text style", s.marks.clone())
    .item(ToggleGroupItem::new("bold", "Bold").icon(Builtin::Bold))
    .item(ToggleGroupItem::new("code", "Code").disabled(true))
    .variant(ButtonVariant::Secondary)
    .on_toggle(|s: &mut App, _, id| toggle(&mut s.marks, id))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "toggle-group-sizes",
                "Sizes",
                col().gap(cx.theme().spacing.s3).children(
                    [
                        ("small", ButtonSize::Small),
                        ("compact", ButtonSize::Compact),
                    ]
                    .map(|(name, size)| {
                        ToggleGroup::new(format!("toggle-group-{name}"), "View", [m.view.clone()])
                            .item(ToggleGroupItem::new("list", "List").icon(Builtin::List))
                            .item(ToggleGroupItem::new("grid", "Grid").icon(Builtin::Grid))
                            .size(size)
                            .on_toggle(|s: &mut App, _, id| st(s).view = id)
                            .build(cx)
                    }),
                ),
            )
            .code(
                r#"ToggleGroup::new("view", "View", [s.view.clone()]).size(ButtonSize::Compact)"#,
            ),
        )
        .build(s, cx)
}

pub fn split_button(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let merges = || {
        vec![
            MenuOption::new("Squash and merge")
                .icon(Builtin::Layers)
                .on_press(|s: &mut App, _| say(s, "split-button", "Squash and merge")),
            MenuOption::new("Rebase and merge")
                .icon(Builtin::GitFork)
                .on_press(|s: &mut App, _| say(s, "split-button", "Rebase and merge")),
            MenuOption::separator(),
            MenuOption::new("Merge when ready")
                .icon(Builtin::Clock)
                .on_press(|s: &mut App, _| say(s, "split-button", "Merge when ready")),
        ]
    };
    DocPage::of("split-button")
        .example(
            Example::new(
                "split-button-basic",
                "Basic",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(
                        SplitButton::new("split-button-merge", "Merge")
                            .icon(Builtin::GitFork)
                            .menu_label("More ways to merge")
                            .items(merges())
                            .open(m.split_open)
                            .on_open(|s: &mut App, open| st(s).split_open = open)
                            .on_press(|s: &mut App, _| say(s, "split-button", "Merged"))
                            .build(cx),
                    )
                    .child(note(
                        s,
                        cx,
                        "split-button",
                        "Press Merge, or open the menu.",
                    )),
            )
            .description("The main action on the left, the others in the menu of the chevron.")
            .code(
                r#"SplitButton::new("merge", "Merge")
    .icon(Builtin::GitFork)
    .menu_label("More ways to merge")
    .items(vec![MenuOption::new("Squash and merge").on_press(|s: &mut App, _| s.squash())])
    .open(s.open)
    .on_open(|s: &mut App, open| s.open = open)
    .on_press(|s: &mut App, _| s.merge())
    .build(cx)"#,
            )
            .note("The chevron is keyed <key>:trigger and its menu <key>:menu."),
        )
        .example(
            Example::new(
                "split-button-variants",
                "Variants and states",
                demos(cx)
                    .child(
                        SplitButton::new("split-button-secondary", "Export")
                            .variant(ButtonVariant::Secondary)
                            .icon(Builtin::Download)
                            .size(ButtonSize::Small)
                            .items(vec![
                                MenuOption::new("Export as PDF").on_press(|s: &mut App, _| {
                                    say(s, "split-button", "Exported as PDF")
                                }),
                                MenuOption::new("Export as CSV").on_press(|s: &mut App, _| {
                                    say(s, "split-button", "Exported as CSV")
                                }),
                            ])
                            .open(m.split_export_open)
                            .on_open(|s: &mut App, open| st(s).split_export_open = open)
                            .on_press(|s: &mut App, _| say(s, "split-button", "Exported"))
                            .build(cx),
                    )
                    .child(
                        SplitButton::new("split-button-danger", "Delete")
                            .danger(true)
                            .icon(Builtin::Trash)
                            .items(vec![
                                MenuOption::new("Delete and keep a copy").on_press(
                                    |s: &mut App, _| say(s, "split-button", "Deleted, a copy kept"),
                                ),
                                MenuOption::new("Delete forever").danger(true).on_press(
                                    |s: &mut App, _| say(s, "split-button", "Deleted for good"),
                                ),
                            ])
                            .on_press(|s: &mut App, _| say(s, "split-button", "Deleted"))
                            .open(m.split_danger_open)
                            .on_open(|s: &mut App, open| st(s).split_danger_open = open)
                            .build(cx),
                    )
                    .child(
                        SplitButton::new("split-button-off", "Publish")
                            .disabled(true)
                            .build(cx),
                    ),
            )
            .code(r#"SplitButton::new("delete", "Delete").danger(true).icon(Builtin::Trash)"#),
        )
        .build(s, cx)
}

pub fn copy_button(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let copy = |key: &'static str, label: &str, payload: &str, size: ButtonSize| {
        CopyButton::new(key, label, payload, m.copied == Some(key))
            .size(size)
            .on_copy(move |s: &mut App, _| {
                st(s).copied = Some(key);
                say(s, "copy-button", format!("Copied with {key}"));
            })
            .build(cx)
    };
    let t = cx.theme();
    DocPage::of("copy-button")
        .example(
            Example::new(
                "copy-button-basic",
                "Basic",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Card::new()
                            .style(CardStyle::Sunken)
                            .pad(t.spacing.s2)
                            .child(
                                row()
                                    .w_full()
                                    .align(Align::Center)
                                    .gap(t.spacing.s2)
                                    .child(
                                        Text::new("cargo add weft-kit")
                                            .mono(true)
                                            .build(cx)
                                            .grow(1.0),
                                    )
                                    .child(copy(
                                        "copy-button-cli",
                                        "Copy the command",
                                        "cargo add weft-kit",
                                        ButtonSize::Compact,
                                    )),
                            )
                            .build(cx)
                            .w(stage_w(cx, 360.0)),
                    )
                    .child(note(s, cx, "copy-button", "Press the copy button.")),
            )
            .description("Copies its payload and shows a check in the success tone while copied is true.")
            .code(
                r#"CopyButton::new("cli", "Copy the command", "cargo add weft-kit", s.copied)
    .on_copy(|s: &mut App, _| s.copied = true)
    .build(cx)"#,
            )
            .note("The app decides how long the check stays: clear copied on a timer or the next edit."),
        )
        .example(
            Example::new(
                "copy-button-sizes",
                "Sizes",
                demos(cx)
                    .child(copy("copy-button-xs", "Copy id", "usr_42", ButtonSize::XSmall))
                    .child(copy("copy-button-sm", "Copy link", "https://weft.dev", ButtonSize::Small))
                    .child(copy("copy-button-md", "Copy token", "tok_7f3a", ButtonSize::Medium)),
            )
            .code(r#"CopyButton::new("id", "Copy id", "usr_42", s.copied).size(ButtonSize::XSmall).build(cx)"#),
        )
        .build(s, cx)
}

pub fn confirm_button(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let confirm = |key: &'static str, label: &str, ask: &str| {
        ConfirmButton::new(key, label, ask, m.armed == Some(key))
            .on_arm(move |s: &mut App, _| {
                st(s).armed = Some(key);
                say(s, "confirm-button", "Armed: press again to confirm");
            })
            .on_confirm(|s: &mut App, _| {
                st(s).armed = None;
                say(s, "confirm-button", "Confirmed");
            })
            .on_cancel(|s: &mut App, _| {
                st(s).armed = None;
                say(s, "confirm-button", "Cancelled");
            })
    };
    DocPage::of("confirm-button")
        .example(
            Example::new(
                "confirm-button-basic",
                "Press twice",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .align(Align::Start)
                    .child(
                        confirm("confirm-button-branch", "Delete branch", "Delete it?")
                            .icon(Builtin::Trash)
                            .build(cx),
                    )
                    .child(note(s, cx, "confirm-button", "Press Delete branch.")),
            )
            .description("The first press arms it; it then asks, with a confirm and a cancel beside it.")
            .code(
                r#"ConfirmButton::new("branch", "Delete branch", "Delete it?", s.armed)
    .icon(Builtin::Trash)
    .on_arm(|s: &mut App, _| s.armed = true)
    .on_confirm(|s: &mut App, _| { s.armed = false; s.delete() })
    .on_cancel(|s: &mut App, _| s.armed = false)
    .build(cx)"#,
            )
            .note("Armed, it shows <key>:confirm and <key>:cancel."),
        )
        .example(
            Example::new(
                "confirm-button-tones",
                "Tones and sizes",
                demos(cx)
                    .child(
                        confirm("confirm-button-cache", "Clear cache", "Clear?")
                            .tone(Tone::Warning)
                            .size(ButtonSize::Small)
                            .cancel_label("Keep")
                            .build(cx),
                    )
                    .child(
                        confirm("confirm-button-reset", "Reset", "Reset all?")
                            .tone(Tone::Neutral)
                            .icon(Builtin::RotateCcw)
                            .build(cx),
                    )
                    .child(
                        confirm("confirm-button-off", "Revoke", "Revoke?")
                            .disabled(true)
                            .build(cx),
                    ),
            )
            .code(r#"ConfirmButton::new("cache", "Clear cache", "Clear?", s.armed).tone(Tone::Warning).cancel_label("Keep")"#),
        )
        .build(s, cx)
}

pub fn hold_to_confirm(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    DocPage::of("hold-to-confirm")
        .example(
            Example::new(
                "hold-to-confirm-basic",
                "Hold to confirm",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .align(Align::Start)
                    .child(
                        row()
                            .gap(t.spacing.s2)
                            .align(Align::Center)
                            .child(
                                HoldToConfirm::new("hold-to-confirm-purge", "Hold to purge", "Purged")
                                    .holding(m.holding)
                                    .confirmed(m.purged)
                                    .a11y("Purge", "Hold to confirm")
                                    .on_hold(|s: &mut App, _, on| {
                                        let m = st(s);
                                        m.holding = on;
                                        if !on && !m.purged {
                                            say(s, "hold-to-confirm", "Let go too soon");
                                        } else if on {
                                            say(s, "hold-to-confirm", "Holding");
                                        }
                                    })
                                    .on_confirm(|s: &mut App, _| {
                                        let m = st(s);
                                        m.holding = false;
                                        m.purged = true;
                                        say(s, "hold-to-confirm", "Purged");
                                    })
                                    .build(cx),
                            )
                            .child(
                                Button::new("hold-to-confirm-reset", "Reset")
                                    .variant(ButtonVariant::Ghost)
                                    .disabled(!m.purged)
                                    .on_press(|s: &mut App, _| {
                                        st(s).purged = false;
                                        say(s, "hold-to-confirm", "Hold the button for 1.2 s.");
                                    })
                                    .build(cx),
                            ),
                    )
                    .child(note(s, cx, "hold-to-confirm", "Hold the button for 1.2 s.")),
            )
            .description("Hold it down: the fill sweeps across, and the action is confirmed when it reaches the end. Let go early and it springs back.")
            .code(
                r#"HoldToConfirm::new("purge", "Hold to purge", "Purged")
    .holding(s.holding)
    .confirmed(s.purged)
    .a11y("Purge", "Hold to confirm")
    .on_hold(|s: &mut App, _, on| s.holding = on)
    .on_confirm(|s: &mut App, _| { s.holding = false; s.purged = true })
    .build(cx)"#,
            )
            .note("From the keyboard, Enter or Space starts the hold and Escape lets go."),
        )
        .example(
            Example::new(
                "hold-to-confirm-states",
                "States",
                demos(cx)
                    .child(HoldToConfirm::new("hold-to-confirm-idle", "Wipe disk", "Wiped").build(cx))
                    .child(
                        HoldToConfirm::new("hold-to-confirm-done", "Wipe disk", "Wiped")
                            .confirmed(true)
                            .build(cx),
                    ),
            )
            .code(r#"HoldToConfirm::new("wipe", "Wipe disk", "Wiped").duration(2.0).confirmed(s.wiped).build(cx)"#)
            .note("duration sets how long it must be held; 1.2 s unless told otherwise."),
        )
        .build(s, cx)
}

pub fn download_button(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let states = [
        ("idle", DownloadState::Idle),
        ("busy", DownloadState::Downloading(0.4)),
        ("done", DownloadState::Complete),
    ];
    DocPage::of("download-button")
        .example(
            Example::new(
                "download-button-basic",
                "Basic",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .align(Align::Start)
                    .child(
                        DownloadButton::new("download-button-sdk", "Download SDK", "14.2 MB", m.download)
                            .on_press(|s: &mut App, _| {
                                let m = st(s);
                                m.download = match m.download {
                                    DownloadState::Idle => DownloadState::Downloading(0.65),
                                    DownloadState::Downloading(_) => DownloadState::Complete,
                                    DownloadState::Complete => DownloadState::Idle,
                                };
                                let words = match m.download {
                                    DownloadState::Idle => "Idle".to_string(),
                                    DownloadState::Downloading(p) => {
                                        format!("Downloading {:.0}%", p * 100.0)
                                    }
                                    DownloadState::Complete => "Complete".to_string(),
                                };
                                say(s, "download-button", words);
                            })
                            .build(cx),
                    )
                    .child(note(s, cx, "download-button", "Idle")),
            )
            .description("It morphs from the offer, through the progress, to done.")
            .code(
                r#"DownloadButton::new("sdk", "Download SDK", "14.2 MB", s.download)
    .on_press(|s: &mut App, _| s.download = DownloadState::Downloading(0.0))
    .build(cx)"#,
            )
            .note("The app moves the state: from Downloading(fraction) as bytes arrive, to Complete."),
        )
        .example(
            Example::new(
                "download-button-states",
                "States",
                demos(cx).children(states.iter().map(|(id, state)| {
                    col()
                        .gap(cx.theme().spacing.s1)
                        .child(caption(cx, &format!("{state:?}")))
                        .child(
                            DownloadButton::new(
                                format!("download-button-{id}"),
                                "Report.pdf",
                                "2.1 MB",
                                *state,
                            )
                            .build(cx),
                        )
                })),
            )
            .code(r#"DownloadButton::new("pdf", "Report.pdf", "2.1 MB", DownloadState::Complete).build(cx)"#),
        )
        .build(s, cx)
}

pub fn arrow(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let card = |key: &str, title: &str, arrow: Arrow| {
        let title = title.to_string();
        Card::new()
            .key(key)
            .on_press(title.clone(), {
                let title = title.clone();
                move |s: &mut App, _| say(s, "arrow", format!("Opened {title}"))
            })
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(Text::new(title).build(cx).grow(1.0))
                    .child(arrow.build(cx)),
            )
            .build(cx)
    };
    let motions = [
        (ArrowMotion::Slide, "Slide", "Read the docs"),
        (ArrowMotion::Nudge, "Nudge", "Latest post"),
        (ArrowMotion::Draw, "Draw", "See the changelog"),
        (ArrowMotion::Morph, "Morph", "Open the guide"),
        (ArrowMotion::Loop, "Loop", "Get started"),
        (ArrowMotion::Spring, "Spring", "View the source"),
    ];
    let grid = |cells: Vec<El<App>>| {
        let mut rows = col().w_full().gap(t.spacing.s3);
        let mut cells = cells.into_iter();
        while let Some(first) = cells.next() {
            let mut line = row()
                .w_full()
                .gap(t.spacing.s3)
                .child(first.w(0.0).grow(1.0));
            for _ in 0..2 {
                if let Some(next) = cells.next() {
                    line = line.child(next.w(0.0).grow(1.0));
                }
            }
            rows = rows.child(line);
        }
        rows
    };
    DocPage::of("arrow")
        .example(
            Example::new(
                "arrow-hover",
                "Motions",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(grid(
                        motions
                            .iter()
                            .map(|(motion, name, title)| {
                                col()
                                    .gap(t.spacing.s2)
                                    .child(card(
                                        &format!("arrow-card-{}", name.to_lowercase()),
                                        title,
                                        Arrow::new().motion(*motion),
                                    ))
                                    .child(caption(cx, name))
                            })
                            .collect(),
                    ))
                    .child(note(s, cx, "arrow", "Point at a card, or hold a press on it.")),
            )
            .description("Each motion follows the card around it: reached by the pointer or the focus, and a step further while a press is held.")
            .code(
                r#"Card::new()
    .on_press("Get started", |s: &mut App, _| s.start())
    .child(row().child(Text::new("Get started").build(cx)).child(
        Arrow::new().motion(ArrowMotion::Loop).build(cx),
    ))
    .build(cx)"#,
            )
            .note("Slide steps the chevron on and fades the shaft in; Draw draws the shaft from its tail.")
            .note("Morph closes the chevron into a point as the shaft grows back out of it.")
            .note("Loop sends the arrow out by its point as another comes in: a go.")
            .note("Spring settles on a spring with no bounce. The renderer moves every one alone, with no view run.")
            .note("Under reduced motion none of them moves: the arrow shows as reached, and only a shaft that fades in still fades."),
        )
        .example(
            Example::new(
                "arrow-active",
                "Driven by the app",
                demos(cx)
                    .child(
                        Toggle::new("arrow-toggle", "Reached", m.arrow_on)
                            .variant(ButtonVariant::Secondary)
                            .on_change(|s: &mut App, _, on| st(s).arrow_on = on)
                            .build(cx),
                    )
                    .children(motions.iter().map(|(motion, name, _)| {
                        captioned(
                            cx,
                            name,
                            Arrow::new()
                                .scale(1.5)
                                .motion(*motion)
                                .active(m.arrow_on)
                                .build(cx),
                        )
                    }))
                    .child(captioned(
                        cx,
                        "Accent",
                        Arrow::new()
                            .scale(1.5)
                            .active(m.arrow_on)
                            .color(t.colors.accent)
                            .build(cx),
                    )),
            )
            .code(r#"Arrow::new().scale(1.5).motion(ArrowMotion::Morph).active(s.reached).build(cx)"#)
            .note("active takes over from the pointer; scale multiplies its 16 px."),
        )
        .example(
            Example::new(
                "arrow-text",
                "In a line of text",
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s1)
                    .child(
                        Text::new("See every release")
                            .size(TypeSize::Sm)
                            .ink(TextInk::Strong)
                            .build(cx),
                    )
                    .child(Arrow::new().active(true).build(cx)),
            )
            .code(r#"row().child(Text::new("See every release").build(cx)).child(Arrow::new().build(cx))"#),
        )
        .build(s, cx)
}
