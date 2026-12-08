//! Buttons and what opens from them: the variants and sizes of a button, a menu with icons,
//! badges, danger, checks and a submenu, a popover, a grouped select, tabs that close, pin and
//! overflow, and a page with a toolbar.

use weft::{Builtin, Cx, El, MenuItem, col, menu, move_item, row, text, wrap_row};
use weft_kit::{
    Button, ButtonSize, ButtonVariant, IconButton, MenuOption, Page, Popover, Select, SplitButton,
    TabItem, Tabs, Tag, Tone,
};

use super::{readout, specimen};
use crate::Kit;

/// One file of the tab demo: what the tab is called for tools, its name, and whether it is kept.
pub fn files() -> Vec<(String, String, bool)> {
    [
        ("readme", "README", true),
        ("main", "main.rs", true),
        ("lib", "lib.rs", false),
        ("theme", "theme.rs", false),
        ("runtime", "runtime.rs", false),
        ("overlay", "overlay.rs", false),
        ("popup", "popup.rs", false),
        ("select", "select.rs", false),
    ]
    .map(|(a, b, c)| (a.to_string(), b.to_string(), c))
    .to_vec()
}

pub fn actions(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let gap = t.spacing.s4;

    // ---- Buttons ----
    let mut looks = col().gap(t.spacing.s2);
    for (name, variant) in [
        ("primary", ButtonVariant::Primary),
        ("secondary", ButtonVariant::Secondary),
        ("outline", ButtonVariant::Outline),
        ("ghost", ButtonVariant::Ghost),
    ] {
        looks = looks.child(
            row()
                .gap(t.spacing.s2)
                .child(
                    Button::new(format!("btn-{name}"), capital(name))
                        .variant(variant)
                        .on_press(move |s: &mut Kit, _| s.acted = format!("Pressed {name}"))
                        .build(cx),
                )
                .child(
                    Button::new(format!("btn-{name}-danger"), "Delete")
                        .variant(variant)
                        .danger(true)
                        .icon(Builtin::Trash)
                        .on_press(move |s: &mut Kit, _| s.acted = format!("Deleted by {name}"))
                        .build(cx),
                )
                .child(
                    Button::new(format!("btn-{name}-off"), "Off")
                        .variant(variant)
                        .disabled(true)
                        .build(cx),
                ),
        );
    }
    let looks = looks.child(readout(t, "acted", s.acted.clone()));

    let sizes = col()
        .gap(t.spacing.s3)
        .child(
            row()
                .gap(t.spacing.s2)
                .align(weft::Align::Center)
                .child(
                    Button::new("btn-small", "Small")
                        .size(ButtonSize::Small)
                        .build(cx),
                )
                .child(Button::new("btn-medium", "Medium").build(cx))
                .child(
                    Button::new("btn-large", "Large")
                        .size(ButtonSize::Large)
                        .build(cx),
                ),
        )
        .child(
            row()
                .gap(t.spacing.s2)
                .align(weft::Align::Center)
                .child(
                    IconButton::new("ib-small", "Search", Builtin::Search)
                        .size(ButtonSize::Small)
                        .build(cx),
                )
                .child(IconButton::new("ib-medium", "Settings", Builtin::Settings).build(cx))
                .child(
                    IconButton::new("ib-large", "Add", Builtin::Plus)
                        .variant(ButtonVariant::Primary)
                        .size(ButtonSize::Large)
                        .build(cx),
                )
                .child(
                    IconButton::new("ib-danger", "Delete", Builtin::Trash)
                        .variant(ButtonVariant::Secondary)
                        .danger(true)
                        .build(cx),
                ),
        );

    let loading = col()
        .align(weft::Align::Start)
        .gap(t.spacing.s3)
        .child(
            row()
                .gap(t.spacing.s2)
                .align(weft::Align::Center)
                .child(
                    Button::new("btn-save", if s.loading { "Saving" } else { "Save" })
                        .loading(s.loading)
                        .on_press(|s: &mut Kit, _| {
                            s.loading = true;
                            s.saves += 1;
                        })
                        .build(cx),
                )
                .child(
                    Button::new("btn-save-quiet", "Sync")
                        .variant(ButtonVariant::Secondary)
                        .loading(s.loading)
                        .build(cx),
                )
                .child(
                    IconButton::new("ib-busy", "Refresh", Builtin::Search)
                        .loading(s.loading)
                        .build(cx),
                ),
        )
        .child(
            Button::new("btn-done", "Finish")
                .variant(ButtonVariant::Ghost)
                .disabled(!s.loading)
                .on_press(|s: &mut Kit, _| s.loading = false)
                .build(cx),
        )
        .child(readout(t, "saves", format!("Saved {} times", s.saves)));

    // ---- Menu ----
    let mut opener = row().child(
        Button::new("menu-open", "Edit")
            .variant(ButtonVariant::Outline)
            .icon(Builtin::Pencil)
            .on_press(|s: &mut Kit, _| s.menu_open = !s.menu_open)
            .build(cx)
            .has_popup(weft::Popup::Menu)
            .expanded(s.menu_open),
    );
    if s.menu_open {
        let said = |name: &'static str| move |s: &mut Kit| s.acted = format!("Chose {name}");
        opener = opener.child(
            menu(
                cx,
                "demo-menu",
                "menu-open",
                vec![
                    MenuItem::heading("View"),
                    MenuItem::new("Line Numbers")
                        .checked(s.lines)
                        .on_press(|s: &mut Kit| s.lines = !s.lines),
                    MenuItem::new("Wrap Lines")
                        .checked(s.wrap)
                        .on_press(|s: &mut Kit| s.wrap = !s.wrap),
                    MenuItem::separator(),
                    MenuItem::new("Copy")
                        .icon(Builtin::Copy)
                        .hint("Ctrl C")
                        .on_press(said("Copy")),
                    MenuItem::new("Rename")
                        .icon(Builtin::Pencil)
                        .on_press(said("Rename")),
                    MenuItem::new("Share").icon(Builtin::Send).submenu(vec![
                        MenuItem::new("Mail")
                            .icon(Builtin::Mail)
                            .on_press(said("Mail")),
                        MenuItem::new("Messages")
                            .icon(Builtin::Inbox)
                            .badge("New")
                            .on_press(said("Messages")),
                        MenuItem::new("Copy Link")
                            .icon(Builtin::Copy)
                            .on_press(said("Copy Link")),
                    ]),
                    MenuItem::new("Upgrade")
                        .icon(Builtin::Zap)
                        .badge("Pro")
                        .on_press(said("Upgrade")),
                    MenuItem::separator(),
                    MenuItem::new("Delete")
                        .icon(Builtin::Trash)
                        .danger(true)
                        .on_press(said("Delete")),
                ],
                |s: &mut Kit| s.menu_open = false,
            )
            .enter(weft_kit::foundations::popover_enter(t))
            .exit(weft_kit::foundations::popover_exit(t)),
        );
    }
    let menus = col().gap(t.spacing.s3).child(opener).child(readout(
        t,
        "menu-readout",
        format!(
            "{}, lines {}, wrap {}",
            if s.acted.is_empty() {
                "Nothing yet"
            } else {
                &s.acted
            },
            if s.lines { "on" } else { "off" },
            if s.wrap { "on" } else { "off" },
        ),
    ));

    // ---- Popover ----
    let mut share = row().child(
        Button::new("popover-open", "Share")
            .variant(ButtonVariant::Outline)
            .icon(Builtin::Send)
            .on_press(|s: &mut Kit, _| s.popover = !s.popover)
            .build(cx)
            .has_popup(weft::Popup::Dialog)
            .expanded(s.popover),
    );
    if s.popover {
        share = share.child(
            Popover::new("demo-popover", "popover-open", "Share this page")
                .description("Anyone with the link can read it.")
                .close_label("Close")
                .child(
                    row()
                        .gap(t.spacing.s2)
                        .child(
                            Button::new("popover-copy", "Copy link")
                                .size(ButtonSize::Small)
                                .on_press(|s: &mut Kit, _| {
                                    s.popover = false;
                                    s.acted = "Link copied".into();
                                })
                                .build(cx),
                        )
                        .child(Tag::new("Public").tone(Tone::Success).build(cx)),
                )
                .on_dismiss(|s: &mut Kit, _| s.popover = false)
                .build(cx),
        );
    }
    let popover = col().gap(t.spacing.s3).child(share);

    // ---- SplitButton ----
    let split_btn = col().gap(t.spacing.s3).child(
        SplitButton::new("split-merge", s.split_mode)
            .variant(ButtonVariant::Primary)
            .icon(Builtin::Check)
            .menu_label("Merge options")
            .open(s.split_open)
            .on_open(|s: &mut Kit, open| s.split_open = open)
            .on_press(|s: &mut Kit, _| s.acted = format!("Ran {}", s.split_mode))
            .items(vec![
                MenuOption::new("Merge PR")
                    .checked(s.split_mode == "Merge PR")
                    .on_press(|s: &mut Kit, _| {
                        s.split_mode = "Merge PR";
                        s.acted = "Mode: Merge PR".into();
                    }),
                MenuOption::new("Squash & merge")
                    .checked(s.split_mode == "Squash & merge")
                    .on_press(|s: &mut Kit, _| {
                        s.split_mode = "Squash & merge";
                        s.acted = "Mode: Squash & merge".into();
                    }),
                MenuOption::new("Rebase & merge")
                    .checked(s.split_mode == "Rebase & merge")
                    .on_press(|s: &mut Kit, _| {
                        s.split_mode = "Rebase & merge";
                        s.acted = "Mode: Rebase & merge".into();
                    }),
            ])
            .build(cx),
    );

    // ---- Select ----
    let mut region = Select::new("region", "Choose a region")
        .group("Europe", ["Paris", "Berlin", "Lisbon"])
        .group("Asia", ["Tokyo", "Seoul"])
        .separator()
        .disabled_option("Antarctica (none)")
        .selected(s.region)
        .open(s.region_open)
        .on_open(|s: &mut Kit, open| s.region_open = open)
        .on_choose(|s: &mut Kit, i| s.region = Some(i));
    if s.region.is_none() {
        region = region.selected(None);
    }
    let selecting = col()
        .gap(t.spacing.s3)
        .w(220.0)
        .child(region.build(cx))
        .child(readout(
            t,
            "region-readout",
            format!(
                "Region {}",
                s.region.map_or("none".into(), |i| i.to_string())
            ),
        ));

    // ---- Tabs that close, pin and overflow ----
    let items: Vec<TabItem> = s
        .files
        .iter()
        .map(|(id, name, pinned)| {
            TabItem::new(name.clone())
                .id(id.clone())
                .pinned(*pinned)
                .closable(!pinned)
        })
        .collect();
    let strip = Tabs::new("files", "Open files", items)
        .selected(s.file)
        .on_select(|s: &mut Kit, _, i| s.file = i)
        .on_move(|s: &mut Kit, from, to| {
            move_item(&mut s.files, from, to);
            if s.file == from {
                s.file = to;
            } else if from < s.file && s.file <= to {
                s.file -= 1;
            } else if to <= s.file && s.file < from {
                s.file += 1;
            }
        })
        .on_close(
            |name| format!("Close {name}"),
            |s: &mut Kit, _, i| {
                s.files.remove(i);
                if s.file > i || s.file >= s.files.len() {
                    s.file = s.file.saturating_sub(1);
                }
            },
        )
        .pinned_label("Pinned")
        .overflow_label("All files")
        .bind(&s.file_tabs, |s: &mut Kit| &mut s.file_tabs)
        .build(cx);
    let open = s.files.get(s.file).map(|f| f.1.clone()).unwrap_or_default();
    let tabs = col().gap(t.spacing.s3).child(strip).child(readout(
        t,
        "files-readout",
        format!("Open: {open} · {} tabs", s.files.len()),
    ));

    // ---- Page ----
    let page = Page::new("demo-page", "Projects")
        .description("Everything you are working on.")
        .tool(IconButton::new("page-search", "Search", Builtin::Search).build(cx))
        .tool(
            Button::new("page-new", "New project")
                .size(ButtonSize::Small)
                .icon(Builtin::Plus)
                .build(cx),
        )
        .child(
            text("The content of a page scrolls when it is taller than the room it has.")
                .font_size(t.text.md.size)
                .color(c.text_body),
        )
        .children((1..=12).map(|i| {
            row()
                .pad(t.spacing.s3)
                .fill(c.sunken)
                .radius(t.radii.medium)
                .child(
                    text(format!("Project {i}"))
                        .font_size(t.text.md.size)
                        .color(c.text_strong),
                )
        }))
        .build(cx);
    let page = col()
        .h(300.0)
        .fill(c.page)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(page.grow(1.0));

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(gap)
        .child(
            wrap_row()
                .gap(gap)
                .line_gap(gap)
                .child(specimen(t, "Variants, danger and disabled", looks).w(430.0))
                .child(specimen(t, "Sizes and icon buttons", sizes))
                .child(specimen(t, "Loading", loading))
                .child(specimen(t, "Menu", menus))
                .child(specimen(t, "Popover", popover))
                .child(specimen(t, "Split button", split_btn))
                .child(specimen(t, "Grouped select", selecting))
                .child(specimen(t, "Tabs: close, pin, overflow", tabs).w(512.0))
                .child(specimen(t, "Page", page).w(556.0)),
        )
        .child(weft::el().h(16.0).shrink(0.0))
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}
