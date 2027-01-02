//! Bars of actions: Toolbar, ActionBar, MicroActionBar, SpeedDial, BloomMenu and Dock.

use weft::{Align, Builtin, Cx, El, col, el};
use weft_kit::{
    ActionBar, ActionBarItem, BloomMenu, BloomPetal, Card, CardStyle, Dock, DockItem, MicroAction,
    MicroActionBar, OptionRow, SpeedDial, SpeedDialAction, Text, TextInk, Tone, Toolbar,
    ToolbarItem,
};

use super::{model, st};
use crate::App;
use crate::doc::{DocPage, Example, caption, demos, note, say, stage_w};

pub fn toolbar(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let aligns = [
        ("left", "Align left", Builtin::AlignLeft),
        ("center", "Align center", Builtin::AlignCenter),
        ("right", "Align right", Builtin::AlignRight),
    ];
    let mut items = vec![
        ToolbarItem::toggle("toolbar-bold", "Bold", Builtin::Bold, m.tool_bold).on_press(
            |s: &mut App, _| {
                st(s).tool_bold = !st(s).tool_bold;
                let on = st(s).tool_bold;
                say(
                    s,
                    "toolbar",
                    format!("Bold {}", if on { "on" } else { "off" }),
                );
            },
        ),
        ToolbarItem::toggle("toolbar-italic", "Italic", Builtin::Italic, m.tool_italic)
            .on_press(|s: &mut App, _| st(s).tool_italic = !st(s).tool_italic),
        ToolbarItem::separator(),
    ];
    items.extend(aligns.iter().enumerate().map(|(i, (id, name, glyph))| {
        let name = *name;
        ToolbarItem::toggle(format!("toolbar-{id}"), name, *glyph, m.tool_align == i).on_press(
            move |s: &mut App, _| {
                st(s).tool_align = i;
                say(s, "toolbar", name);
            },
        )
    }));
    items.extend([
        ToolbarItem::separator(),
        ToolbarItem::button("toolbar-undo", "Undo")
            .icon(Builtin::Undo)
            .show_label(false)
            .on_press(|s: &mut App, _| say(s, "toolbar", "Undo")),
        ToolbarItem::button("toolbar-redo", "Redo")
            .icon(Builtin::Redo)
            .show_label(false)
            .disabled(true),
        ToolbarItem::spacer(),
        ToolbarItem::primary("toolbar-publish", "Publish")
            .on_press(|s: &mut App, _| say(s, "toolbar", "Published")),
    ]);
    DocPage::of("toolbar")
        .example(
            Example::new(
                "toolbar-basic",
                "Formatting",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(Toolbar::new("toolbar-editor", "Formatting", items).bordered(true).build(cx))
                    .child(note(s, cx, "toolbar", "Press a tool.")),
            )
            .description("Toggles, buttons, separators and room between, walked with Left and Right.")
            .code(
                r#"Toolbar::new("format", "Formatting", [
    ToolbarItem::toggle("bold", "Bold", Builtin::Bold, s.bold).on_press(|s: &mut App, _| s.bold = !s.bold),
    ToolbarItem::separator(),
    ToolbarItem::button("undo", "Undo").icon(Builtin::Undo).show_label(false),
    ToolbarItem::spacer(),
    ToolbarItem::primary("publish", "Publish"),
])
.bordered(true)
.build(cx)"#,
            )
            .note("Tools hear a toolbar named by its label; a toggled button is a pressed one."),
        )
        .example(
            Example::new(
                "toolbar-plain",
                "With words",
                Toolbar::new(
                    "toolbar-file",
                    "File",
                    [
                        ToolbarItem::button("toolbar-new", "New")
                            .icon(Builtin::Plus)
                            .on_press(|s: &mut App, _| say(s, "toolbar", "New")),
                        ToolbarItem::button("toolbar-open", "Open")
                            .icon(Builtin::Folder)
                            .on_press(|s: &mut App, _| say(s, "toolbar", "Opened")),
                        ToolbarItem::button("toolbar-save", "Save")
                            .icon(Builtin::Save)
                            .on_press(|s: &mut App, _| say(s, "toolbar", "Saved")),
                        ToolbarItem::separator(),
                        ToolbarItem::button("toolbar-print", "Print")
                            .icon(Builtin::Printer)
                            .disabled(true),
                    ],
                )
                .build(cx),
            )
            .code(r#"Toolbar::new("file", "File", [ToolbarItem::button("new", "New").icon(Builtin::Plus)]).build(cx)"#),
        )
        .build(s, cx)
}

const FILES: [&str; 4] = ["Q3 report.pdf", "Roadmap.key", "Logo.svg", "Budget.xlsx"];

pub fn action_bar(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let count = m.chosen.iter().filter(|on| **on).count();
    let rows = Card::new()
        .style(CardStyle::Panel)
        .pad(t.spacing.s1)
        .child(
            col()
                .w_full()
                .gap(2.0)
                .children(FILES.iter().enumerate().map(|(i, name)| {
                    OptionRow::new(format!("action-bar-row-{i}"), *name)
                        .icon(Builtin::File)
                        .check(m.chosen[i])
                        .standalone(true)
                        .on_press(move |s: &mut App, _| st(s).chosen[i] = !st(s).chosen[i])
                        .build(cx)
                })),
        )
        .build(cx)
        .w(stage_w(cx, 360.0));
    let act = |id: &'static str, name: &'static str, glyph: Builtin| {
        ActionBarItem::new(id, name)
            .icon(glyph)
            .on_press(move |s: &mut App, _| {
                let n = st(s).chosen.iter().filter(|on| **on).count();
                say(s, "action-bar", format!("{name}: {n} files"));
            })
    };
    let bar = if count > 0 {
        ActionBar::new("action-bar-files", count)
            .actions([
                act("move", "Move", Builtin::Folder),
                act("share", "Share", Builtin::Share),
                act("delete", "Delete", Builtin::Trash).danger(true),
            ])
            .on_clear(|s: &mut App, _| {
                st(s).chosen = [false; 4];
                say(s, "action-bar", "Selection cleared");
            })
            .build(cx)
    } else {
        Text::new("Select a file and the bar comes back.")
            .ink(TextInk::Muted)
            .build(cx)
    };
    DocPage::of("action-bar")
        .example(
            Example::new(
                "action-bar-basic",
                "On a selection",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(rows)
                    .child(bar)
                    .child(note(s, cx, "action-bar", "Two files are selected.")),
            )
            .description("The count, the actions on the selection and a clear button, while anything is selected.")
            .code(
                r#"ActionBar::new("bulk", s.selected.len())
    .actions([
        ActionBarItem::new("move", "Move").icon(Builtin::Folder),
        ActionBarItem::new("delete", "Delete").icon(Builtin::Trash).danger(true),
    ])
    .on_clear(|s: &mut App, _| s.selected.clear())
    .build(cx)"#,
            )
            .note("Actions are keyed <key>:act:<id> and the clear button <key>:clear.")
            .note("The app shows it only while the count is above zero, floating over its list."),
        )
        .example(
            Example::new(
                "action-bar-label",
                "Own count label",
                ActionBar::<App>::new("action-bar-rows", 12)
                    .count_label("12 rows")
                    .actions([
                        ActionBarItem::new("export", "Export").icon(Builtin::Download),
                        ActionBarItem::new("archive", "Archive")
                            .icon(Builtin::Inbox)
                            .disabled(true),
                    ])
                    .build(cx),
            )
            .code(r#"ActionBar::new("rows", 12).count_label("12 rows").build(cx)"#),
        )
        .build(s, cx)
}

pub fn micro_action_bar(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    DocPage::of("micro-action-bar")
        .example(
            Example::new(
                "micro-action-bar-basic",
                "Like, save, share",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .align(Align::Start)
                    .child(
                        MicroActionBar::new(
                            "micro-action-bar-post",
                            [
                                MicroAction::new("like", "Like", m.likes.to_string(), Builtin::Heart)
                                    .active(m.liked)
                                    .tone(Tone::Danger),
                                MicroAction::new(
                                    "save",
                                    "Save",
                                    if m.saved { "Saved" } else { "Save" },
                                    Builtin::Bookmark,
                                )
                                .active(m.saved)
                                .tone(Tone::Accent),
                                MicroAction::new(
                                    "share",
                                    "Share",
                                    if m.shared { "Copied" } else { "Share" },
                                    if m.shared { Builtin::Check } else { Builtin::Share },
                                )
                                .active(m.shared)
                                .tone(Tone::Success),
                            ],
                        )
                        .label("Post actions")
                        .on_press(|s: &mut App, _, id| {
                            let m = st(s);
                            let words = match id.as_str() {
                                "like" => {
                                    m.liked = !m.liked;
                                    m.likes = if m.liked { m.likes + 1 } else { m.likes - 1 };
                                    format!("Likes: {}", m.likes)
                                }
                                "save" => {
                                    m.saved = !m.saved;
                                    (if m.saved { "Saved" } else { "Unsaved" }).to_string()
                                }
                                _ => {
                                    m.shared = true;
                                    "Link copied".to_string()
                                }
                            };
                            say(s, "micro-action-bar", words);
                        })
                        .build(cx),
                    )
                    .child(note(s, cx, "micro-action-bar", "Likes: 128")),
            )
            .description("Pills of small actions, each with its own tone when on.")
            .code(
                r#"MicroActionBar::new("post", [
    MicroAction::new("like", "Like", s.likes.to_string(), Builtin::Heart).active(s.liked).tone(Tone::Danger),
    MicroAction::new("save", "Save", "Save", Builtin::Bookmark).active(s.saved),
])
.label("Post actions")
.on_press(|s: &mut App, _, id| s.react(&id))
.build(cx)"#,
            )
            .note("Each pill is keyed <key>:<id>; the app keeps the counts and the on states."),
        )
        .build(s, cx)
}

pub fn speed_dial(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    DocPage::of("speed-dial")
        .example(
            Example::new(
                "speed-dial-basic",
                "Basic",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Card::new()
                            .style(CardStyle::Sunken)
                            .child(
                                SpeedDial::new(
                                    "speed-dial-create",
                                    m.dial_open,
                                    [
                                        SpeedDialAction::new("doc", "New doc", Builtin::File),
                                        SpeedDialAction::new("issue", "New issue", Builtin::Bug),
                                        SpeedDialAction::new("deploy", "Deploy", Builtin::Rocket),
                                    ],
                                )
                                .on_toggle(|s: &mut App, _| st(s).dial_open = !st(s).dial_open)
                                .on_action(|s: &mut App, _, id| {
                                    st(s).dial_open = false;
                                    say(s, "speed-dial", format!("Action: {id}"));
                                })
                                .build(cx)
                                .absolute()
                                .right(t.spacing.s4)
                                .bottom(t.spacing.s4),
                            )
                            .build(cx)
                            .w_full()
                            .h(260.0),
                    )
                    .child(note(s, cx, "speed-dial", "Press the plus.")),
            )
            .description("A floating button whose plus turns and fans out labelled actions.")
            .code(
                r#"SpeedDial::new("create", s.open, [
    SpeedDialAction::new("doc", "New doc", Builtin::File),
    SpeedDialAction::new("deploy", "Deploy", Builtin::Rocket),
])
.on_toggle(|s: &mut App, _| s.open = !s.open)
.on_action(|s: &mut App, _, id| { s.open = false; s.run(&id) })
.build(cx)
.absolute()
.right(16.0)
.bottom(16.0)"#,
            )
            .note("The button is keyed <key>:fab and each action <key>:a:<id>."),
        )
        .build(s, cx)
}

pub fn bloom_menu(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    DocPage::of("bloom-menu")
        .example(
            Example::new(
                "bloom-menu-basic",
                "Basic",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        col()
                            .w_full()
                            .h(220.0)
                            .align(Align::Center)
                            .child(el().h(0.0).grow(1.0))
                            .child(
                                BloomMenu::new(
                                    "bloom-menu-create",
                                    m.bloom_open,
                                    [
                                        BloomPetal::new("doc", "New file", Builtin::File),
                                        BloomPetal::new("cam", "Capture", Builtin::Camera),
                                        BloomPetal::new("code", "Snippet", Builtin::CodeXml),
                                        BloomPetal::new("ship", "Deploy", Builtin::Rocket),
                                    ],
                                )
                                .on_toggle(|s: &mut App, _| {
                                    st(s).bloom_open = !st(s).bloom_open;
                                    let open = st(s).bloom_open;
                                    say(s, "bloom-menu", if open { "Opened" } else { "Closed" });
                                })
                                .on_select(|s: &mut App, _, id| {
                                    st(s).bloom_open = false;
                                    say(s, "bloom-menu", format!("Petal: {id}"));
                                })
                                .build(cx),
                            ),
                    )
                    .child(note(s, cx, "bloom-menu", "Press the trigger.")),
            )
            .description("Petals spring out along an arc over the trigger.")
            .code(
                r#"BloomMenu::new("create", s.open, [
    BloomPetal::new("doc", "New file", Builtin::File),
    BloomPetal::new("ship", "Deploy", Builtin::Rocket),
])
.on_toggle(|s: &mut App, _| s.open = !s.open)
.on_select(|s: &mut App, _, id| s.run(&id))
.build(cx)"#,
            )
            .note("The trigger is keyed <key>:trig and each petal <key>:p:<id>; the label is the petal's tooltip and name."),
        )
        .build(s, cx)
}

pub fn dock(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let apps = [
        ("code", "Editor", Builtin::CodeXml, None),
        ("term", "Terminal", Builtin::SquareTerminal, None),
        ("inbox", "Inbox", Builtin::Inbox, Some("3")),
        ("bot", "Assistant", Builtin::Bot, None),
        ("cfg", "Settings", Builtin::Settings, None),
    ];
    let items = || -> Vec<DockItem<App>> {
        let mut items: Vec<DockItem<App>> = apps
            .iter()
            .enumerate()
            .map(|(i, (id, name, glyph, badge))| {
                let name = *name;
                let item = DockItem::app(*id, name, *glyph)
                    .active(m.dock == i)
                    .on_press(move |s: &mut App, _| {
                        st(s).dock = i;
                        say(s, "dock", format!("Opened {name}"));
                    });
                match badge {
                    Some(b) => item.badge(*b),
                    None => item,
                }
            })
            .collect();
        items.insert(3, DockItem::separator());
        items
    };
    DocPage::of("dock")
        .example(
            Example::new(
                "dock-basic",
                "Basic",
                col()
                    .w_full()
                    .align(Align::Center)
                    .gap(cx.theme().spacing.s3)
                    .child(Dock::new("dock-apps", items()).build(cx))
                    .child(note(s, cx, "dock", "Opened Editor")),
            )
            .description("App tiles that spring under the pointer, with a dot under the running one and unread badges.")
            .code(
                r#"Dock::new("apps", [
    DockItem::app("code", "Editor", Builtin::CodeXml).active(s.app == 0).on_press(|s: &mut App, _| s.app = 0),
    DockItem::app("inbox", "Inbox", Builtin::Inbox).badge("3"),
    DockItem::separator(),
    DockItem::app("cfg", "Settings", Builtin::Settings),
])
.build(cx)"#,
            )
            .note("Each tile is keyed <key>:<id>."),
        )
        .example(
            Example::new(
                "dock-sizes",
                "Tile size",
                demos(cx)
                    .child(
                        col()
                            .gap(cx.theme().spacing.s1)
                            .child(caption(cx, "tile_size(32.0)"))
                            .child(Dock::new("dock-small", items()).tile_size(32.0).build(cx)),
                    )
                    .child(
                        col()
                            .gap(cx.theme().spacing.s1)
                            .child(caption(cx, "tile_size(52.0)"))
                            .child(Dock::new("dock-large", items()).tile_size(52.0).build(cx)),
                    ),
            )
            .code(r#"Dock::new("apps", items).tile_size(52.0).build(cx)"#),
        )
        .build(s, cx)
}
