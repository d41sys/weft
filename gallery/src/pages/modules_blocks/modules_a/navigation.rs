//! Finding and moving: Kbar (the command palette), MegaMenu, HeadingNav and HeadingLink.

use weft::{Align, Builtin, Cx, El, Popup, col, row};
use weft_kit::{
    AnchorToc, Button, ButtonVariant, Card, CardStyle, Command, CommandAsk, CommandGroup,
    CommandItem, CommandModel, CommandPalette, Heading, HeadingLink, MegaCard, MegaGroup, MegaLink,
    MegaMenu, MegaSection, Text, TextInk, TocHeading, TypeSize,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, readout};

fn command_groups() -> [CommandGroup; 2] {
    [
        CommandGroup::new(
            "Navigation",
            [
                CommandItem::new("home", "Go home")
                    .icon(Builtin::Home)
                    .shortcut(["G", "H"]),
                CommandItem::new("settings", "Open settings")
                    .icon(Builtin::Settings)
                    .keywords(["preferences", "options"])
                    .shortcut(["⌘", ","]),
                CommandItem::new("profile", "View profile").icon(Builtin::User),
            ],
        ),
        CommandGroup::new(
            "Actions",
            [
                CommandItem::new("new", "New document")
                    .icon(Builtin::Plus)
                    .shortcut(["⌘", "N"]),
                CommandItem::new("theme", "Toggle theme")
                    .icon(Builtin::Moon)
                    .keywords(["dark", "light"]),
                CommandItem::new("delete", "Delete workspace")
                    .icon(Builtin::Trash)
                    .disabled(true),
            ],
        ),
    ]
}

pub fn kbar(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let [nav, actions] = command_groups();
    DocPage::of("kbar")
        .example(
            Example::new(
                "kbar-palette",
                "Palette",
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(
                        Button::new("kbar-open", "Open the palette")
                            .icon(Builtin::Search)
                            .on_press(|s: &mut App, _| st(s).palette.open())
                            .build(cx),
                    )
                    .child(readout(cx, "kbar-last", &m.command_last)),
            )
            .description(
                "A modal Command box over a dimmed scrim; Escape or a press outside closes it.",
            )
            .code(
                r#"// in the view's overlays, while s.palette.is_open():
CommandPalette::new(
    "palette",
    Command::new("palette:cmd", &s.palette, |s: &mut App| &mut s.palette)
        .placeholder("Type a command or search…")
        .group(CommandGroup::new("Navigation", items))
        .on_select(|s: &mut App, _, id| {
            s.last = id;
            s.palette.close();
        }),
)
.on_dismiss(|s: &mut App, _| s.palette.close())
.build(cx)"#,
            )
            .note(
                "CommandPalette::build returns the scrim and the dialog; lay both over the window.",
            ),
        )
        .example(
            Example::new(
                "kbar-inline",
                "Inline command box",
                Card::new()
                    .style(CardStyle::Sunken)
                    .pad(t.spacing.s2)
                    .child(
                        Command::new("kbar-command", &m.command, |s: &mut App| &mut st(s).command)
                            .placeholder("Search commands…")
                            .empty_text("No command matches.")
                            .group(nav)
                            .group(actions)
                            .max_height(260.0)
                            .on_select(|s: &mut App, _, id| {
                                st(s).command_last = format!("Ran {id}")
                            })
                            .build(cx),
                    )
                    .build(cx),
            )
            .description(
                "The same list, in the page: type to filter, arrows to move, Enter to run.",
            )
            .code(
                r#"Command::new("command", &s.command, |s: &mut App| &mut s.command)
    .placeholder("Search commands…")
    .empty_text("No command matches.")
    .group(CommandGroup::new("Navigation", [
        CommandItem::new("home", "Go home").icon(Builtin::Home).shortcut(["G", "H"]),
        CommandItem::new("settings", "Open settings").keywords(["preferences"]),
    ]))
    .on_select(|s: &mut App, _, id| s.last = id)
    .build(cx)"#,
            )
            .note("Keywords match as well as the label; a disabled item is shown but cannot run."),
        )
        .example(
            Example::new(
                "kbar-asks",
                "Commands that ask",
                open_palette(cx, "kbar-asks-open", "Open and ask", &m.palette_asks, |s| {
                    st(s).palette_asks.open()
                }),
            )
            .description("A command can ask for what it needs in the same box, one question at a time. Escape, or Backspace in the empty field, goes back.")
            .code(
                r#"CommandItem::new("invite", "Invite someone…").asks([
    CommandAsk::choice("Person", "Who to invite", ["Ada Lovelace", "Grace Hopper"]),
    CommandAsk::choice("Role", "What they can do", ["Can view", "Can edit"]),
]);
CommandItem::new("rename", "Rename project…")
    .asks([CommandAsk::text("New name", "Type a name")]);
// on the Command:
.on_run("Back", |s: &mut App, _, id, answers| s.run(&id, &answers))"#,
            ),
        )
        .example(
            Example::new(
                "kbar-preview",
                "Preview",
                open_palette(
                    cx,
                    "kbar-preview-open",
                    "Open with a preview",
                    &m.palette_preview,
                    |s| st(s).palette_preview.open(),
                ),
            )
            .description("What the lit item is about, beside the list. Neither side changes size as the light moves.")
            .code(
                r#"Command::new("find", &s.find, |s: &mut App| &mut s.find)
    .group(CommandGroup::new("Notes", notes))
    .preview(|id, cx| Some(note_preview(id, cx)))"#,
            )
            .note("In a window under 560 px there is only the list."),
        )
        .build(s, cx)
}

/// A button that opens a palette.
fn open_palette(
    cx: &Cx,
    key: &str,
    words: &str,
    model: &CommandModel,
    open: fn(&mut App),
) -> El<App> {
    row().child(
        Button::new(key.to_string(), words)
            .variant(ButtonVariant::Secondary)
            .on_press(move |s: &mut App, _| open(s))
            .build(cx)
            .has_popup(Popup::Dialog)
            .expanded(model.is_open()),
    )
}

/// The palette that is open, with its scrim.
pub fn palettes(s: &App, cx: &Cx) -> Vec<El<App>> {
    let m = &s.modules_blocks.modules_a;
    if m.palette_asks.is_open() {
        asks_palette(m, cx)
    } else if m.palette_preview.is_open() {
        preview_palette(m, cx)
    } else {
        palette(s, cx)
    }
}

fn asks_palette(m: &super::ModulesAState, cx: &Cx) -> Vec<El<App>> {
    let project = [
        CommandItem::new("invite", "Invite someone…")
            .icon(Builtin::Users)
            .asks([
                CommandAsk::choice(
                    "Person",
                    "Who to invite",
                    ["Ada Lovelace", "Grace Hopper", "Alan Turing"],
                ),
                CommandAsk::choice(
                    "Role",
                    "What they can do",
                    ["Can view", "Can comment", "Can edit"],
                ),
            ]),
        CommandItem::new("rename", "Rename project…")
            .icon(Builtin::Pencil)
            .asks([CommandAsk::text("New name", "Type a name")]),
        CommandItem::new("archive", "Archive project").icon(Builtin::Folder),
    ];
    CommandPalette::new(
        "kbar-ask-dialog",
        Command::new("kbar-ask", &m.palette_asks, |s: &mut App| {
            &mut st(s).palette_asks
        })
        .empty_text("Nothing matches.")
        // A heading and three rows, which is what each of its pages has.
        .max_height(113.0)
        .group(CommandGroup::new("Project", project))
        .on_select(|s: &mut App, _, id| {
            let m = st(s);
            m.command_last = format!("Ran {id}");
            m.palette_asks.close();
        })
        .on_run("Back", |s: &mut App, _, id, answers| {
            let m = st(s);
            m.command_last = format!("Ran {id}: {}", answers.join(", "));
            m.palette_asks.close();
        }),
    )
    .on_dismiss(|s: &mut App, _| st(s).palette_asks.close())
    .build(cx)
    .into()
}

/// A note: its id, title, who wrote it last, and how it begins.
const NOTES: [(&str, &str, &str, &str); 4] = [
    (
        "release",
        "Release plan",
        "Ada Lovelace, today",
        "The build is frozen on Thursday. What is not merged by then waits for the next one. The notes are written from the merged changes, and read by someone who did not write them.",
    ),
    (
        "review",
        "Design review",
        "Grace Hopper, yesterday",
        "The sheet keeps its stop when it is closed. The grip is easier to find than the edge was, so the edge no longer takes the drag.",
    ),
    (
        "onboarding",
        "Onboarding",
        "Alan Turing, on Monday",
        "A new person should have the project running in an hour. This page is what they read first; everything else is linked from it.",
    ),
    (
        "ideas",
        "Ideas to come back to",
        "Barbara Liskov, in May",
        "Things worth trying once the release is out.",
    ),
];

fn preview_palette(m: &super::ModulesAState, cx: &Cx) -> Vec<El<App>> {
    let notes = NOTES.map(|(id, title, ..)| CommandItem::new(id, title).icon(Builtin::File));
    CommandPalette::new(
        "kbar-preview-dialog",
        Command::new("kbar-find", &m.palette_preview, |s: &mut App| {
            &mut st(s).palette_preview
        })
        .placeholder("Find a note…")
        .empty_text("No note matches.")
        // The longest note and the room round it.
        .max_height(158.0)
        .group(CommandGroup::new("Notes", notes))
        .preview(|id, cx| {
            let (_, title, by, words) = NOTES.into_iter().find(|n| n.0 == id)?;
            let t = cx.theme();
            Some(
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        col()
                            .gap(4.0)
                            .child(Heading::new(title).size(TypeSize::Md).build(cx))
                            .child(
                                Text::new(by)
                                    .size(TypeSize::Xs)
                                    .ink(TextInk::Muted)
                                    .build(cx),
                            ),
                    )
                    .child(Text::new(words).size(TypeSize::Sm).wrap(true).build(cx)),
            )
        })
        .on_select(|s: &mut App, _, id| {
            let m = st(s);
            m.command_last = format!("Opened {id}");
            m.palette_preview.close();
        }),
    )
    .on_dismiss(|s: &mut App, _| st(s).palette_preview.close())
    .build(cx)
    .into()
}

/// The palette and its scrim while it is open.
fn palette(s: &App, cx: &Cx) -> Vec<El<App>> {
    let m = &s.modules_blocks.modules_a;
    if !m.palette.is_open() {
        return Vec::new();
    }
    let [nav, actions] = command_groups();
    CommandPalette::new(
        "kbar-dialog",
        Command::new("kbar-dialog:cmd", &m.palette, |s: &mut App| {
            &mut st(s).palette
        })
        .placeholder("Type a command or search…")
        .empty_text("No command matches.")
        .group(nav)
        .group(actions)
        .on_select(|s: &mut App, _, id| {
            let m = st(s);
            m.command_last = format!("Ran {id}");
            m.palette.close();
        }),
    )
    .on_dismiss(|s: &mut App, _| st(s).palette.close())
    .build(cx)
    .into()
}

pub fn mega_menu(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("mega-menu")
        .example(
            Example::new(
                "mega-menu-bar",
                "Sections, columns and cards",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(readout(cx, "mega-menu-last", &m.mega_last))
                    .child(
                        MegaMenu::new("mega-menu-nav", "Primary navigation", &m.mega, |s: &mut App| {
                            &mut st(s).mega
                        })
                        .section(
                            MegaSection::new("Product")
                                .group(
                                    MegaGroup::new([
                                        MegaLink::new("kit", "Component kit")
                                            .description("Themed controls, charts and modules")
                                            .icon(Builtin::Blocks),
                                        MegaLink::new("shaders", "Shader studio")
                                            .description("Backdrops and procedural gradients")
                                            .icon(Builtin::Sun),
                                    ])
                                    .title("Build"),
                                )
                                .group(
                                    MegaGroup::new([MegaLink::new("scripts", "Script runner")
                                        .description("Headless snapshots and tree checks")
                                        .icon(Builtin::FlaskConical)])
                                    .title("Test"),
                                )
                                .card(
                                    MegaCard::new("engine", "Desktop engine")
                                        .body("Native rendering with declarative Rust layout.")
                                        .icon(Builtin::Compass),
                                ),
                        )
                        .section(
                            MegaSection::new("Developers").group(
                                MegaGroup::new([
                                    MegaLink::new("docs", "API reference")
                                        .description("Every builder and its keys")
                                        .icon(Builtin::BookOpen),
                                    MegaLink::new("cli", "Gallery CLI")
                                        .description("Run scripts and export pictures")
                                        .icon(Builtin::SquareTerminal),
                                ])
                                .title("Reference"),
                            ),
                        )
                        .section(
                            MegaSection::new("Company").group(MegaGroup::new([
                                MegaLink::new("changelog", "Release notes").icon(Builtin::Rocket),
                                MegaLink::new("security", "Security").icon(Builtin::Shield),
                            ])),
                        )
                        .on_select(|s: &mut App, _, id| st(s).mega_last = format!("Chose {id}"))
                        .build(cx),
                    ),
            )
            .description(
                "A section opens on a press, on ArrowDown, or when the pointer rests on its trigger.",
            )
            .code(
                r#"MegaMenu::new("nav", "Primary navigation", &s.mega, |s: &mut App| &mut s.mega)
    .section(
        MegaSection::new("Product")
            .group(MegaGroup::new([
                MegaLink::new("kit", "Component kit")
                    .description("Themed controls, charts and modules")
                    .icon(Builtin::Blocks),
            ]).title("Build"))
            .card(MegaCard::new("engine", "Desktop engine").body("…").icon(Builtin::Compass)),
    )
    .section(MegaSection::new("Developers").group(…))
    .on_select(|s: &mut App, _, id| s.chose = id)
    .build(cx)"#,
            )
            .note("Moving to another trigger while one is open switches at once; leaving closes after a short grace.")
            .note("In a panel the arrows move within and across columns; Escape returns the focus to the trigger."),
        )
        .build(s, cx)
}

const SECTIONS: [(&str, &str, usize); 6] = [
    ("install", "Install", 0),
    ("setup", "Set up the theme", 0),
    ("tokens", "Tokens", 1),
    ("dark", "Dark mode", 1),
    ("usage", "Usage", 0),
    ("api", "API", 1),
];

pub fn heading_nav(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let toc = AnchorToc::new(
        "heading-nav-toc",
        SECTIONS
            .iter()
            .map(|(id, label, depth)| TocHeading::new(*id, *label, *depth)),
        m.toc_active.clone(),
    )
    .label("On this page")
    .on_select(|s: &mut App, a, id| {
        a.glide_into_view(format!("heading-nav-doc-{id}"));
        st(s).toc_active = id;
    })
    .build(cx);
    let doc = col()
        .w(0.0)
        .grow(1.0)
        .gap(t.spacing.s3)
        .children(SECTIONS.iter().map(|(id, label, depth)| {
            col()
                .key(format!("heading-nav-doc-{id}"))
                .gap(t.spacing.s1)
                .child(
                    HeadingLink::new(format!("heading-nav-h-{id}"), *label, "Copy link")
                        .slug(*id)
                        .size(if *depth == 0 {
                            TypeSize::Lg
                        } else {
                            TypeSize::Md
                        })
                        .level(if *depth == 0 { 2 } else { 3 })
                        .build(cx),
                )
                .child(
                    Text::new("A paragraph of the section, so the headings stand apart.")
                        .ink(TextInk::Muted)
                        .build(cx),
                )
        }));
    DocPage::of("heading-nav")
        .example(
            Example::new(
                "heading-nav-toc-example",
                "Table of contents",
                row()
                    .w_full()
                    .align(Align::Start)
                    .gap(t.spacing.s5)
                    .child(
                        col()
                            .w(200.0)
                            .shrink(0.0)
                            .gap(t.spacing.s3)
                            .child(toc)
                            .child(readout(
                                cx,
                                "heading-nav-active",
                                format!("Active: {}", m.toc_active),
                            )),
                    )
                    .child(doc),
            )
            .description("Nested headings are indented; the bar marks the active one.")
            .code(
                r#"AnchorToc::new("toc", [
    TocHeading::new("install", "Install", 0),
    TocHeading::new("setup", "Set up the theme", 0),
    TocHeading::new("tokens", "Tokens", 1),
], s.active.clone())
.label("On this page")
.on_select(|s: &mut App, a, id| {
    a.glide_into_view(format!("doc-{id}"));
    s.active = id;
})
.build(cx)"#,
            )
            .note("TocHeading::from_doc turns a Markdown document's headings into entries."),
        )
        .build(s, cx)
}

pub fn heading_link(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let link = |key: &str, words: &str, size: TypeSize, level: u8| {
        let heading = HeadingLink::new(key, words, "Copy link to this section")
            .size(size)
            .level(level)
            .base("https://docs.example.com/guide");
        let href = heading.href();
        heading
            .on_copy(move |s: &mut App, _| st(s).heading_copied = format!("Copied {href}"))
            .build(cx)
    };
    DocPage::of("heading-link")
        .example(
            Example::new(
                "heading-link-sizes",
                "Sizes",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(link("heading-link-xl", "Getting started", TypeSize::Xl, 1))
                    .child(link("heading-link-lg", "Installation", TypeSize::Lg, 2))
                    .child(link("heading-link-md", "Requirements", TypeSize::Md, 3))
                    .child(readout(cx, "heading-link-copied", &m.heading_copied)),
            )
            .description("The link button shows on hover or focus; pressing it copies {base}#{slug}.")
            .code(
                r#"HeadingLink::new("install", "Installation", "Copy link to this section")
    .size(TypeSize::Lg)
    .level(2)
    .base("https://docs.example.com/guide")
    .on_copy(|s: &mut App, _| s.copied = true)
    .build(cx)"#,
            )
            .note("The slug comes from the words (slugify), the way Markdown keys its headings; .slug overrides it."),
        )
        .build(s, cx)
}
