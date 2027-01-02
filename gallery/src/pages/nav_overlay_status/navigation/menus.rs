//! Choices and menus: SegmentedControl, Dropdown, Option, ContextMenu, Menubar, NavIcon and
//! ScrollToTop.

use weft::{Align, Builtin, Cross, Cx, El, Role, Side, col, el, list, row};
use weft_kit::{
    Avatar, ButtonSize, ButtonVariant, Card, CardStyle, Choice, ContextMenu, Dropdown, MenuOption,
    Menubar, MenubarMenu, NavIcon, OptionHeading, OptionRow, ScrollToTop, Segment, SegmentTrack,
    Segmented, SegmentedVariant, Tag, Text, TextInk, TypeSize,
};

use super::{model, st};
use crate::App;
use crate::doc::{DocPage, Example, caption, demos, note, say, stage_w, with_note};

const RANGES: [&str; 4] = ["Day", "Week", "Month", "Year"];
const SORTS: [&str; 3] = ["Newest", "Oldest", "Most viewed"];

pub fn segmented_control(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let layouts = || {
        [
            Choice::new("List").icon(Builtin::List),
            Choice::new("Grid").icon(Builtin::Grid),
            Choice::new("Board").icon(Builtin::Layout),
        ]
    };
    DocPage::of("segmented-control")
        .example(
            Example::new(
                "segmented-control-basic",
                "Basic",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Segmented::new("segmented-control-range", "Range", RANGES)
                            .selected(Some(m.range))
                            .on_select(|s: &mut App, _, i| {
                                st(s).range = i;
                                say(s, "segmented-control", format!("Range: {}", RANGES[i]));
                            })
                            .build(cx)
                            .w_full()
                            .max_w(360.0 * cx.text_scale()),
                    )
                    .child(note(s, cx, "segmented-control", "Range: Week")),
            )
            .description("One choice from a small set; the raised pill slides to the one chosen.")
            .code(
                r#"Segmented::new("range", "Range", ["Day", "Week", "Month", "Year"])
    .selected(Some(s.range))
    .on_select(|s: &mut App, _, i| s.range = i)
    .build(cx)"#,
            )
            .note("Left and Right walk the segments; each is keyed <key>:<n>."),
        )
        .example(
            Example::new(
                "segmented-control-icons",
                "Icons",
                demos(cx)
                    .child(
                        Segmented::new("segmented-control-layout", "Layout", layouts())
                            .selected(Some(m.layout))
                            .on_select(|s: &mut App, _, i| st(s).layout = i)
                            .build(cx),
                    )
                    .child(
                        Segmented::new("segmented-control-layout-icons", "Layout", layouts())
                            .icons_only(true)
                            .selected(Some(m.layout))
                            .on_select(|s: &mut App, _, i| st(s).layout = i)
                            .build(cx),
                    ),
            )
            .code(
                r#"Segmented::new("layout", "Layout", [
    Choice::new("List").icon(Builtin::List),
    Choice::new("Grid").icon(Builtin::Grid),
])
.icons_only(true)
.build(cx)"#,
            )
            .note("With icons_only the words are the segments' names for tools."),
        )
        .example(
            Example::new(
                "segmented-control-sizes",
                "Sizes and disabled",
                col()
                    .gap(t.spacing.s3)
                    .children(
                        [
                            ("compact", ButtonSize::Compact),
                            ("small", ButtonSize::Small),
                            ("large", ButtonSize::Large),
                        ]
                        .map(|(name, size)| {
                            Segmented::new(
                                format!("segmented-control-{name}"),
                                "Alignment",
                                ["Left", "Center", "Right"],
                            )
                            .size(size)
                            .selected(Some(m.align_seg))
                            .on_select(|s: &mut App, _, i| st(s).align_seg = i)
                            .build(cx)
                            .w(stage_w(cx, 360.0))
                        }),
                    )
                    .child(
                        Segmented::new(
                            "segmented-control-partly",
                            "Plan",
                            [
                                Choice::new("Free"),
                                Choice::new("Pro"),
                                Choice::new("Team").disabled(true),
                            ],
                        )
                        .selected(Some(0))
                        .build(cx)
                        .w(stage_w(cx, 360.0)),
                    )
                    .child(
                        Segmented::new("segmented-control-off", "Plan", ["Free", "Pro"])
                            .selected(Some(1))
                            .disabled(true)
                            .build(cx)
                            .w(stage_w(cx, 360.0)),
                    ),
            )
            .code(
                r#"Segmented::new("plan", "Plan", [Choice::new("Free"), Choice::new("Team").disabled(true)])
    .size(ButtonSize::Small)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "segmented-control-track",
                "SegmentTrack",
                demos(cx)
                    .child(
                        SegmentTrack::new("segmented-control-panel", "Panel")
                            .equal(false)
                            .selected(Some(m.track))
                            .segment(Segment::new("Files").icon(Builtin::Folder))
                            .segment(
                                Segment::new("Changes")
                                    .icon(Builtin::GitFork)
                                    .trail(Tag::new("3").build(cx)),
                            )
                            .segment(Segment::new("Search").icon(Builtin::Search))
                            .build_with(cx, |i, seg| {
                                seg.key(format!("segmented-control-panel:{i}"))
                                    .role(Role::Tab)
                                    .on_press(move |s: &mut App| st(s).track = i)
                            }),
                    )
                    .child(
                        SegmentTrack::new("segmented-control-side", "Side")
                            .vertical(true)
                            .selected(Some(m.side))
                            .segment(Segment::new("Inbox").icon(Builtin::Inbox))
                            .segment(Segment::new("Sent").icon(Builtin::Send))
                            .segment(Segment::new("Drafts").icon(Builtin::Pencil))
                            .build_with(cx, |i, seg| {
                                seg.key(format!("segmented-control-side:{i}"))
                                    .on_press(move |s: &mut App| st(s).side = i)
                            })
                            .w(180.0),
                    ),
            )
            .description("The track Segmented and pill Tabs are built on, for a strip of your own.")
            .code(
                r#"SegmentTrack::new("panel", "Panel")
    .equal(false)
    .selected(Some(s.panel))
    .segment(Segment::new("Changes").icon(Builtin::GitFork).trail(Tag::new("3").build(cx)))
    .build_with(cx, |i, seg| seg.key(format!("panel:{i}")).on_press(move |s: &mut App| s.panel = i))"#,
            )
            .note("build_with hands each built segment back to give it its key, role and press."),
        )
        .example(
            Example::new(
                "segmented-control-variants",
                "Styles: pill, outline, accent, ghost & underline",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .children(
                        [
                            ("pill", SegmentedVariant::Pill),
                            ("outline", SegmentedVariant::Outline),
                            ("accent", SegmentedVariant::Accent),
                            ("ghost", SegmentedVariant::Ghost),
                            ("underline", SegmentedVariant::Underline),
                        ]
                        .into_iter()
                        .map(|(id, variant)| {
                            Segmented::new(format!("segmented-var-{id}"), id, RANGES)
                                .variant(variant)
                                .selected(Some(m.range))
                                .on_select(|s: &mut App, _, i| st(s).range = i)
                                .build(cx)
                                .w(stage_w(cx, 360.0))
                        }),
                    ),
            )
            .description("SegmentedVariant adds capsule Pill, bordered Outline, solid Accent, borderless Ghost, and bottom-ruled Underline.")
            .code(r#"Segmented::new("range", "Range", RANGES).variant(SegmentedVariant::Accent).selected(Some(s.range)).build(cx)"#),
        )
        .build(s, cx)
}

pub fn dropdown(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let sorts = SORTS
        .iter()
        .enumerate()
        .map(|(i, name)| {
            MenuOption::new(*name)
                .checked(m.sort == i)
                .on_press(move |s: &mut App, _| {
                    st(s).sort = i;
                    say(s, "dropdown", format!("Sorted by {}", SORTS[i]));
                })
        })
        .collect();
    let more = vec![
        MenuOption::heading("Document"),
        MenuOption::new("Rename")
            .icon(Builtin::Pencil)
            .hint("F2")
            .on_press(|s: &mut App, _| say(s, "dropdown", "Rename")),
        MenuOption::new("Duplicate")
            .icon(Builtin::Copy)
            .hint("⌘D")
            .on_press(|s: &mut App, _| say(s, "dropdown", "Duplicate")),
        MenuOption::new("Move to")
            .icon(Builtin::Folder)
            .submenu(vec![
                MenuOption::new("Inbox")
                    .on_press(|s: &mut App, _| say(s, "dropdown", "Moved to Inbox")),
                MenuOption::new("Archive")
                    .on_press(|s: &mut App, _| say(s, "dropdown", "Moved to Archive")),
            ]),
        MenuOption::new("Share").icon(Builtin::Share).tag("New"),
        MenuOption::separator(),
        MenuOption::new("Delete")
            .icon(Builtin::Trash)
            .danger(true)
            .on_press(|s: &mut App, _| say(s, "dropdown", "Deleted")),
    ];
    let filters = ["Open", "Assigned to me", "Has a review"];
    let panel = col()
        .child(OptionHeading::new("Show").lead_slot(true).build(cx))
        .children(filters.iter().enumerate().map(|(i, name)| {
            let key = format!("dropdown-filter-{i}");
            let hover_key = key.clone();
            OptionRow::new(key.as_str(), *name)
                .role(Role::MenuItem)
                .check(m.checks[i])
                .in_menu(true)
                .focusable(true)
                // The panel's one light follows the pointer and the keyboard; the arrow keys go
                // on from the row the pointer is on, and the view does not read the focus.
                .on_hover(move |_, a, over| {
                    if over {
                        a.focus(hover_key.as_str());
                    }
                    a.view_unchanged();
                })
                .on_press(move |s: &mut App, _| st(s).checks[i] = !st(s).checks[i])
                .build(cx)
        }));
    let say_item = |label: &'static str, glyph: Builtin| {
        MenuOption::new(label)
            .icon(glyph)
            .on_press(move |s: &mut App, _| say(s, "dropdown", label))
    };
    DocPage::of("dropdown")
        .example(
            Example::new(
                "dropdown-menu",
                "A menu of options",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        demos(cx)
                            .child(
                                Dropdown::new("dropdown-sort", format!("Sort: {}", SORTS[m.sort]))
                                    .leading_icon(Builtin::ArrowUpDown)
                                    .items(sorts)
                                    .bind(&m.sort_menu, |s: &mut App| &mut st(s).sort_menu)
                                    .build(cx),
                            )
                            .child(
                                Dropdown::icon("dropdown-more", "More actions", Builtin::Dots)
                                    .items(more)
                                    .bind(&m.more_menu, |s: &mut App| &mut st(s).more_menu)
                                    .build(cx),
                            ),
                    )
                    .child(note(s, cx, "dropdown", "Open a menu.")),
            )
            .description("A trigger and the menu it opens: checks, headings, hints, submenus and a danger item.")
            .code(
                r#"Dropdown::new("sort", "Sort: Newest")
    .leading_icon(Builtin::ArrowUpDown)
    .items(vec![
        MenuOption::new("Newest").checked(s.sort == 0).on_press(|s: &mut App, _| s.sort = 0),
        MenuOption::new("Oldest").checked(s.sort == 1).on_press(|s: &mut App, _| s.sort = 1),
    ])
    .bind(&s.sort_menu, |s: &mut App| &mut s.sort_menu)
    .build(cx)

Dropdown::icon("more", "More actions", Builtin::Dots)
    .items(vec![
        MenuOption::heading("Document"),
        MenuOption::new("Rename").icon(Builtin::Pencil).hint("F2"),
        MenuOption::new("Move to").submenu(vec![MenuOption::new("Inbox")]),
        MenuOption::separator(),
        MenuOption::new("Delete").danger(true),
    ])"#,
            )
            .note("The menu is keyed <key>:menu and its rows <key>:menu:<n>; arrows walk it, Escape closes it."),
        )
        .example(
            Example::new(
                "dropdown-panel",
                "Your own panel",
                Dropdown::new("dropdown-filter", "Filters")
                    .leading_icon(Builtin::Filter)
                    .rows(panel)
                    .placement(Side::Bottom, Cross::Start)
                    .bind(&m.panel_menu, |s: &mut App| &mut st(s).panel_menu)
                    .build(cx),
            )
            .description("The app's own rows on the raised surface of a menu; the arrows walk them, one row at a time is lit, and it closes on Escape or a press outside.")
            .code(
                r#"Dropdown::new("filter", "Filters")
    .rows(
        col()
            .child(OptionHeading::new("Show").lead_slot(true).build(cx))
            .child(
                OptionRow::new("open", "Open")
                    .check(s.open)
                    .in_menu(true)
                    .focusable(true)
                    .build(cx),
            ),
    )
    .bind(&s.filter_menu, |s: &mut App| &mut s.filter_menu)
    .build(cx)"#,
            )
            .note("The panel is as wide as its content. in_menu makes a row's corners concentric with the panel, and a check keeps its column when it is off."),
        )
        .example(
            Example::new(
                "dropdown-triggers",
                "Triggers",
                demos(cx)
                    .child(
                        Dropdown::new("dropdown-primary", "Create")
                            .variant(ButtonVariant::Primary)
                            .leading_icon(Builtin::Plus)
                            .items(vec![
                                say_item("Document", Builtin::File),
                                say_item("Folder", Builtin::Folder),
                                say_item("Upload", Builtin::Upload),
                            ])
                            .bind(&m.trigger_menus[0], |s: &mut App| &mut st(s).trigger_menus[0])
                            .build(cx),
                    )
                    .child(
                        Dropdown::new("dropdown-ghost", "View")
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Small)
                            .items(vec![
                                say_item("List", Builtin::List),
                                say_item("Grid", Builtin::Grid),
                                say_item("Calendar", Builtin::Calendar),
                            ])
                            .bind(&m.trigger_menus[1], |s: &mut App| &mut st(s).trigger_menus[1])
                            .build(cx),
                    )
                    .child(
                        Dropdown::custom(
                            "dropdown-avatar",
                            "Account",
                            row()
                                .align(Align::Center)
                                .gap(t.spacing.s2)
                                .child(Avatar::new("Ada Lovelace", "AL").build(cx))
                                .child(Text::new("Ada").build(cx)),
                        )
                        .items(vec![
                            MenuOption::heading("ada@example.com"),
                            say_item("Profile", Builtin::User),
                            say_item("Settings", Builtin::Settings),
                            MenuOption::separator(),
                            say_item("Sign out", Builtin::LogOut),
                        ])
                        .bind(&m.trigger_menus[2], |s: &mut App| &mut st(s).trigger_menus[2])
                        .build(cx),
                    )
                    .child(
                        Dropdown::new("dropdown-off", "Locked")
                            .disabled(true)
                            .build(cx),
                    ),
            )
            .code(
                r#"Dropdown::new("create", "Create")
    .variant(ButtonVariant::Primary)
    .items(vec![MenuOption::new("Document").icon(Builtin::File)])
    .bind(&s.create_menu, |s: &mut App| &mut s.create_menu)
    .build(cx)

Dropdown::custom("account", "Account", row().child(Avatar::new("Ada Lovelace", "AL").build(cx)))
    .items(vec![MenuOption::new("Profile"), MenuOption::new("Sign out")])
    .bind(&s.account_menu, |s: &mut App| &mut s.account_menu)
    .build(cx)"#,
            )
            .note("custom makes the app's element the trigger: pressable, focusable and keyed with the dropdown."),
        )
        .example(
            Example::new(
                "dropdown-list",
                "From a row of a list",
                Card::new()
                    .style(CardStyle::Panel)
                    .pad(t.spacing.s1)
                    .child(
                        col()
                            .key("dropdown-conversations")
                            .w_full()
                            .h(112.0)
                            .scroll_y()
                            .child(list("dropdown-conversations-rows", 12, |i| i, conversation)),
                    )
                    .build(cx)
                    .w(stage_w(cx, 340.0)),
            )
            .description("A menu opened from a row is drawn over the list, not cut by it.")
            .code(
                r#"Dropdown::icon(format!("row-{i}"), "More", Builtin::Dots)
    .items(vec![MenuOption::new("Rename"), MenuOption::new("Delete").danger(true)])
    .open(s.row_menu == Some(i))
    .on_open(move |s: &mut App, on| s.row_menu = on.then_some(i))
    .build(cx)"#,
            )
            .note("One Option<usize> in the state is enough for the menus of every row."),
        )
        .build(s, cx)
}

/// A row of the list on the Dropdown page, with a menu of its own.
fn conversation(s: &App, cx: &Cx, i: usize) -> El<App> {
    let act = |what: &'static str| {
        MenuOption::new(what)
            .on_press(move |s: &mut App, _| say(s, "dropdown", format!("{what} {}", i + 1)))
    };
    row()
        .align(Align::Center)
        .pad_xy(cx.theme().spacing.s2, 0.0)
        .child(
            Text::new(format!("Conversation {}", i + 1))
                .size(TypeSize::Sm)
                .build(cx)
                .grow(1.0),
        )
        .child(
            Dropdown::icon(format!("dropdown-row-{i}"), "More", Builtin::Dots)
                .size(ButtonSize::Small)
                .variant(ButtonVariant::Ghost)
                .items(vec![act("Rename"), act("Duplicate"), act("Delete")])
                .open(model(s).row_menu == Some(i))
                .on_open(move |s: &mut App, on| st(s).row_menu = on.then_some(i))
                .build(cx),
        )
}

pub fn option(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let list = |rows: Vec<El<App>>| {
        Card::new()
            .style(CardStyle::Panel)
            .pad(t.spacing.s1)
            .child(col().w_full().gap(2.0).children(rows))
            .build(cx)
            .w(stage_w(cx, 340.0))
    };
    let picks = ["Ada Lovelace", "Grace Hopper", "Alan Turing"];
    let initials = ["AL", "GH", "AT"];
    DocPage::of("option")
        .example(
            Example::new(
                "option-parts",
                "Parts of a row",
                with_note(cx, list(vec![
                    OptionRow::new("option-profile", "Profile")
                        .icon(Builtin::User)
                        .description("Name, photo and bio")
                        .standalone(true)
                        .on_press(|s: &mut App, _| say(s, "option", "Pressed Profile"))
                        .build(cx),
                    OptionRow::new("option-search", "Search")
                        .icon(Builtin::Search)
                        .shortcut(["⌘", "K"])
                        .standalone(true)
                        .build(cx),
                    OptionRow::new("option-themes", "Themes")
                        .icon(Builtin::Palette)
                        .tag("New")
                        .standalone(true)
                        .build(cx),
                    OptionRow::new("option-files", "Files")
                        .icon(Builtin::Folder)
                        .hint("128")
                        .standalone(true)
                        .build(cx),
                    OptionRow::new("option-more", "Open with")
                        .icon(Builtin::ExternalLink)
                        .submenu(true)
                        .standalone(true)
                        .build(cx),
                    OptionRow::new("option-leave", "Leave team")
                        .icon(Builtin::LogOut)
                        .danger(true)
                        .standalone(true)
                        .build(cx),
                    OptionRow::new("option-off", "Billing")
                        .icon(Builtin::CreditCard)
                        .disabled(true)
                        .standalone(true)
                        .build(cx),
                ]), note(s, cx, "option", "Press a row.")),
            )
            .description("A picture, a description, a tag, a shortcut, a hint, a submenu, danger and disabled.")
            .code(
                r#"OptionRow::new("profile", "Profile")
    .icon(Builtin::User)
    .description("Name, photo and bio")
    .shortcut(["⌘", "P"])
    .standalone(true)
    .on_press(|s: &mut App, _| s.open_profile())
    .build(cx)"#,
            )
            .note("standalone gives a row outside a menu its own focus ring; inside a menu the light follows the focus."),
        )
        .example(
            Example::new(
                "option-pick",
                "Picking one",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(list(
                        picks
                            .iter()
                            .zip(initials)
                            .enumerate()
                            .map(|(i, (name, ini))| {
                                let name = *name;
                                OptionRow::new(format!("option-pick-{i}"), name)
                                    .lead(Avatar::new(name, ini).build(cx))
                                    .check(m.picked == i)
                                    .selected(m.picked == i)
                                    .highlighted(m.picked == i)
                                    .standalone(true)
                                    .on_press(move |s: &mut App, _| {
                                        st(s).picked = i;
                                        say(s, "option-pick", format!("Assigned to {name}"));
                                    })
                                    .build(cx)
                            })
                            .collect(),
                    ))
                    .child(note(s, cx, "option-pick", "Assigned to Ada Lovelace")),
            )
            .description("A lead of the app's own, a check and the selected state for tools.")
            .code(
                r#"OptionRow::new("ada", "Ada Lovelace")
    .lead(Avatar::new("Ada Lovelace", "AL").build(cx))
    .check(s.picked == 0)
    .selected(s.picked == 0)
    .on_press(|s: &mut App, _| s.picked = 0)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "option-matched",
                "Search matches",
                list(vec![
                    OptionRow::new("option-match-0", "Settings")
                        .icon(Builtin::Settings)
                        .matched(vec![0, 1, 2])
                        .lead_slot(true)
                        .build(cx),
                    OptionRow::new("option-match-1", "Session history")
                        .icon(Builtin::Clock)
                        .matched(vec![0, 1])
                        .build(cx),
                    OptionRow::new("option-match-2", "Share settings")
                        .lead_slot(true)
                        .matched(vec![6, 7, 8])
                        .build(cx),
                ]),
            )
            .code(r#"OptionRow::new("settings", "Settings").matched(vec![0, 1, 2]).build(cx)"#)
            .note("The matched letters are bold in the accent; lead_slot keeps the words lined up without an icon."),
        )
        .build(s, cx)
}

pub fn context_menu(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let items = vec![
        MenuOption::new("Open")
            .icon(Builtin::ExternalLink)
            .on_press(|s: &mut App, _| say(s, "context-menu", "Opened report.pdf")),
        MenuOption::new("Rename")
            .icon(Builtin::Pencil)
            .hint("F2")
            .on_press(|s: &mut App, _| say(s, "context-menu", "Renaming report.pdf")),
        MenuOption::new("Pin to top")
            .checked(m.pinned)
            .on_press(|s: &mut App, _| {
                st(s).pinned = !st(s).pinned;
                let on = st(s).pinned;
                say(s, "context-menu", if on { "Pinned" } else { "Unpinned" });
            }),
        MenuOption::new("Move to")
            .icon(Builtin::Folder)
            .submenu(vec![
                MenuOption::new("Inbox")
                    .on_press(|s: &mut App, _| say(s, "context-menu", "Moved to Inbox")),
                MenuOption::new("Archive")
                    .on_press(|s: &mut App, _| say(s, "context-menu", "Moved to Archive")),
            ]),
        MenuOption::separator(),
        MenuOption::new("Delete")
            .icon(Builtin::Trash)
            .danger(true)
            .on_press(|s: &mut App, _| say(s, "context-menu", "Deleted report.pdf")),
    ];
    let target = Card::new()
        .style(CardStyle::Sunken)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    weft::icon(Builtin::File)
                        .size(20.0)
                        .color(t.colors.text_muted)
                        .el(),
                )
                .child(
                    col()
                        .gap(2.0)
                        .child(Text::new("report.pdf").ink(TextInk::Strong).build(cx))
                        .child(
                            Text::new("Right-click, or focus it and press Shift+F10")
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .build(cx),
                        ),
                ),
        )
        .build(cx)
        .key("context-menu-target")
        .focusable()
        .focus_ring(t.colors.focus_ring)
        .w(stage_w(cx, 360.0));
    DocPage::of("context-menu")
        .example(
            Example::new(
                "context-menu-basic",
                "On a secondary click",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        ContextMenu::new("context-menu-file", target)
                            .items(items)
                            .bind(&m.ctx, |s: &mut App| {
                                &mut s.nav_overlay_status.navigation.ctx
                            })
                            .build(cx),
                    )
                    .child(note(s, cx, "context-menu", "Open the menu of the file.")),
            )
            .description(
                "The menu opens where the pointer is, or under the element for the keyboard.",
            )
            .code(
                r#"ContextMenu::new("file", target)
    .items(vec![
        MenuOption::new("Open").icon(Builtin::ExternalLink).on_press(|s: &mut App, _| s.open()),
        MenuOption::new("Pin to top").checked(s.pinned),
        MenuOption::new("Move to").submenu(vec![MenuOption::new("Inbox")]),
        MenuOption::separator(),
        MenuOption::new("Delete").danger(true),
    ])
    .bind(&s.menu, |s: &mut App| &mut s.menu)
    .build(cx)"#,
            )
            .note("The menu is keyed <key>:menu, its rows <key>:menu:<n> and a submenu <row>:sub.")
            .note("The same MenuOption lines build Dropdown, SplitButton and Menubar menus."),
        )
        .build(s, cx)
}

pub fn menubar(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let item = |name: &'static str, glyph: Builtin, hint: &str| {
        MenuOption::new(name)
            .icon(glyph)
            .hint(hint)
            .on_press(move |s: &mut App, _| say(s, "menubar", format!("Ran {name}")))
    };
    let menus = [
        MenubarMenu::new(
            "File",
            vec![
                item("New window", Builtin::Plus, "⌘N"),
                item("Open folder…", Builtin::Folder, "⌘O"),
                MenuOption::separator(),
                item("Save", Builtin::Save, "⌘S"),
                MenuOption::new("Export").submenu(vec![
                    MenuOption::new("PDF")
                        .on_press(|s: &mut App, _| say(s, "menubar", "Exported PDF")),
                    MenuOption::new("PNG")
                        .on_press(|s: &mut App, _| say(s, "menubar", "Exported PNG")),
                ]),
            ],
        ),
        MenubarMenu::new(
            "Edit",
            vec![
                item("Undo", Builtin::Undo, "⌘Z"),
                item("Redo", Builtin::Redo, "⇧⌘Z"),
                MenuOption::separator(),
                item("Copy", Builtin::Copy, "⌘C"),
                MenuOption::new("Paste")
                    .icon(Builtin::Clipboard)
                    .disabled(true),
            ],
        ),
        MenubarMenu::new(
            "View",
            vec![
                MenuOption::new("Word wrap")
                    .checked(m.wrap_lines)
                    .on_press(|s: &mut App, _| st(s).wrap_lines = !st(s).wrap_lines),
                MenuOption::new("Minimap")
                    .checked(m.minimap)
                    .on_press(|s: &mut App, _| st(s).minimap = !st(s).minimap),
            ],
        ),
        MenubarMenu::new("Help", vec![item("Documentation", Builtin::BookOpen, "F1")]),
    ];
    DocPage::of("menubar")
        .example(
            Example::new(
                "menubar-basic",
                "Application menus",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Menubar::new("menubar-app", menus)
                            .bind(&m.menubar, |s: &mut App| &mut s.nav_overlay_status.navigation.menubar)
                            .build(cx),
                    )
                    .child(note(s, cx, "menubar", "Open a menu.")),
            )
            .description("Once a menu is open, the pointer or Left and Right move between them.")
            .code(
                r#"Menubar::new("app", [
    MenubarMenu::new("File", vec![MenuOption::new("Save").hint("⌘S").on_press(|s: &mut App, _| s.save())]),
    MenubarMenu::new("View", vec![MenuOption::new("Word wrap").checked(s.wrap)]),
])
.bind(&s.menubar, |s: &mut App| &mut s.menubar)
.build(cx)"#,
            )
            .note("Each title is keyed <key>:m:<n> and its menu <key>:list:<n>."),
        )
        .build(s, cx)
}

pub fn nav_icon(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let mut demo = col().w_full().gap(t.spacing.s3).child(
        row()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                NavIcon::new("nav-icon-menu", "Menu")
                    .active(m.nav_icon_open)
                    .on_press(|s: &mut App, open| {
                        st(s).nav_icon_open = open;
                        say(
                            s,
                            "nav-icon",
                            if open { "Menu open" } else { "Menu closed" },
                        );
                    })
                    .build(cx),
            )
            .child(Text::new("Weft").ink(TextInk::Strong).build(cx)),
    );
    if m.nav_icon_open {
        demo = demo.child(
            Card::new()
                .key("nav-icon-panel")
                .pad(t.spacing.s1)
                .child(
                    col()
                        .w_full()
                        .gap(2.0)
                        .children(["Home", "Pricing", "Docs"].map(|name| {
                            OptionRow::new(format!("nav-icon-link-{}", name.to_lowercase()), name)
                                .standalone(true)
                                .on_press(move |s: &mut App, _| {
                                    st(s).nav_icon_open = false;
                                    say(s, "nav-icon", format!("Went to {name}"));
                                })
                                .build(cx)
                        })),
                )
                .build(cx)
                .w(240.0),
        );
    }
    DocPage::of("nav-icon")
        .example(
            Example::new(
                "nav-icon-basic",
                "Basic",
                demo.child(note(s, cx, "nav-icon", "Menu closed")),
            )
            .description("Three lines that fold into a cross while the menu is open.")
            .code(
                r#"NavIcon::new("menu", "Menu")
    .active(s.menu_open)
    .on_press(|s: &mut App, open| s.menu_open = open)
    .build(cx)"#,
            )
            .note("Tools hear a button that opens a menu and whether it is open; it stays still under reduced motion."),
        )
        .example(
            Example::new(
                "nav-icon-sizes",
                "Sizes",
                demos(cx).children(
                    [
                        ("small", ButtonSize::Small, false),
                        ("medium", ButtonSize::Medium, false),
                        ("large", ButtonSize::Large, true),
                    ]
                    .map(|(name, size, open)| {
                        col()
                            .align(Align::Center)
                            .gap(t.spacing.s1)
                            .child(
                                NavIcon::new(format!("nav-icon-{name}"), "Menu")
                                    .size(size)
                                    .active(open)
                                    .build(cx),
                            )
                            .child(caption(cx, name))
                    }),
                ),
            )
            .code(r#"NavIcon::new("menu", "Menu").size(ButtonSize::Large).active(true).build(cx)"#),
        )
        .build(s, cx)
}

pub fn scroll_to_top(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let area = |key: &str, button: ScrollToTop| {
        let top = format!("{key}-top");
        col()
            .w_full()
            .child(
                Card::new()
                    .key(key)
                    .style(CardStyle::Sunken)
                    .pad(t.spacing.s3)
                    .child(el().key(top).w_full().h(0.0))
                    .children((1..=14).map(|i| {
                        Text::new(format!(
                            "Paragraph {i}. Scroll this area down past the offset and the button comes in at its corner."
                        ))
                        .wrap(true)
                        .build(cx)
                    }))
                    .build(cx)
                    .w_full()
                    .h(240.0)
                    .gap(t.spacing.s2)
                    .scroll_y(),
            )
            .child(button.build(cx).absolute().right(t.spacing.s3).bottom(t.spacing.s3))
    };
    DocPage::of("scroll-to-top")
        .example(
            Example::new(
                "scroll-to-top-basic",
                "Basic",
                area(
                    "scroll-to-top-area",
                    ScrollToTop::new(
                        "scroll-to-top-button",
                        "Back to top",
                        "scroll-to-top-area",
                        "scroll-to-top-area-top",
                    )
                    .offset(120.0),
                ),
            )
            .description("Hidden near the top; past the offset it comes in, and a press brings the first element back.")
            .code(
                r#"col()
    .child(col().key("page").h(240.0).scroll_y().child(el().key("page-top")).children(paragraphs))
    .child(
        ScrollToTop::new("to-top", "Back to top", "page", "page-top")
            .offset(120.0)
            .build(cx)
            .absolute()
            .right(12.0)
            .bottom(12.0),
    )"#,
            )
            .note("While hidden it takes no room and tools do not hear it; the default offset is 300 px."),
        )
        .example(
            Example::new(
                "scroll-to-top-label",
                "With its label",
                area(
                    "scroll-to-top-long",
                    ScrollToTop::new(
                        "scroll-to-top-labelled",
                        "Back to top",
                        "scroll-to-top-long",
                        "scroll-to-top-long-top",
                    )
                    .offset(60.0)
                    .show_label(true)
                    .size(ButtonSize::Small),
                ),
            )
            .code(r#"ScrollToTop::new("to-top", "Back to top", "page", "page-top").show_label(true).size(ButtonSize::Small)"#),
        )
        .example(
            Example::new(
                "scroll-to-top-ring",
                "With the way read so far",
                area(
                    "scroll-to-top-round",
                    ScrollToTop::new(
                        "scroll-to-top-ringed",
                        "Back to top",
                        "scroll-to-top-round",
                        "scroll-to-top-round-top",
                    )
                    .offset(60.0)
                    .ring(true),
                ),
            )
            .description("The ring fills towards the end of the page.")
            .code(r#"ScrollToTop::new("to-top", "Back to top", "page", "page-top").ring(true).build(cx)"#),
        )
        .build(s, cx)
}
