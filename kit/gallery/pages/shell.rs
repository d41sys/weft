//! Containers and shell: card, tabs, toolbar, breadcrumb, shortcut hints, split view, sidebar,
//! hover card, and the dialog and sheet that sit over the page.

use weft::{Builtin, Cx, El, Side, col, move_item, row, text, wrap_row};
use weft_kit::{
    Breadcrumb, Button, ButtonVariant, Card, Dialog, Edge, HoverCard, Sheet, Shortcut, Sidebar,
    SidebarRow, SidebarSection, Split, TabItem, Tabs, Tone, Toolbar, ToolbarItem,
};

use super::{button, readout, specimen};
use crate::Kit;

pub fn shell(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let gap = t.spacing.s4;

    let toolbar = Toolbar::new(
        "toolbar",
        "Formatting",
        [
            ToolbarItem::button("tb-bold", "Bold")
                .icon(Builtin::Pencil)
                .toggled(s.bold)
                .on_press(|s: &mut Kit, _| s.bold = !s.bold),
            ToolbarItem::button("tb-copy", "Copy")
                .icon(Builtin::Copy)
                .on_press(|s: &mut Kit, _| s.last = "Copy".into()),
            ToolbarItem::separator(),
            ToolbarItem::button("tb-search", "Search")
                .icon(Builtin::Search)
                .show_label(false)
                .on_press(|s: &mut Kit, _| s.last = "Search".into()),
            ToolbarItem::button("tb-gone", "Unavailable").disabled(true),
            ToolbarItem::spacer(),
            ToolbarItem::button("tb-delete", "Delete")
                .icon(Builtin::Trash)
                .show_label(false)
                .on_press(|s: &mut Kit, _| s.last = "Delete".into()),
        ],
    )
    .build(cx);

    let crumbs = Breadcrumb::new("crumbs", "You are here", s.path.clone())
        .on_select(|s: &mut Kit, _, i| s.path.truncate(i + 1))
        .build(cx);

    let tabs = {
        let items: Vec<TabItem> = s
            .tabs
            .iter()
            .map(|n| TabItem::new(n.clone()).id(n.to_lowercase()))
            .collect();
        let open = s.tabs.get(s.tab).cloned().unwrap_or_default();
        let strip = Tabs::new("tabs", "Sections", items)
            .selected(s.tab)
            .on_select(|s: &mut Kit, _, i| s.tab = i)
            .on_move(|s: &mut Kit, from, to| {
                move_item(&mut s.tabs, from, to);
                if s.tab == from {
                    s.tab = to;
                } else if from < s.tab && s.tab <= to {
                    s.tab -= 1;
                } else if to <= s.tab && s.tab < from {
                    s.tab += 1;
                }
            })
            .build(cx);
        col().gap(t.spacing.s3).child(strip).child(Tabs::panel(
            "tabs",
            open.clone(),
            text(format!("The {open} tab is open."))
                .key("tab-body")
                .font_size(t.text.md.size)
                .color(c.text_body),
        ))
    };

    let cards = row()
        .gap(t.spacing.s3)
        .child(
            Card::new()
                .key("card-plain")
                .child(
                    text("A card")
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text("Raised, with an edge.")
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                )
                .build(cx),
        )
        .child(
            Card::new()
                .key("card-link")
                .child(
                    text("A pressable card")
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text(format!("Pressed {} times.", s.card_presses))
                        .key("card-count")
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                )
                .on_press("Open the project", |s: &mut Kit, _| s.card_presses += 1)
                .build(cx),
        );

    let hints = col()
        .gap(t.spacing.s3)
        .child(
            row()
                .gap(t.spacing.s3)
                .align(weft::Align::Center)
                .child(
                    text("Command palette")
                        .font_size(t.text.md.size)
                        .color(c.text_body)
                        .grow(1.0),
                )
                .child(Shortcut::new(["Ctrl", "K"]).label("Control K").build(cx)),
        )
        .child(
            row()
                .gap(t.spacing.s3)
                .align(weft::Align::Center)
                .child(
                    text("Save")
                        .font_size(t.text.md.size)
                        .color(c.text_body)
                        .grow(1.0),
                )
                .child(Shortcut::new(["Ctrl", "S"]).build(cx)),
        );

    let hover = HoverCard::new(
        "person",
        "About Ada",
        text("@ada")
            .key("person-link")
            .font_size(t.text.md.size)
            .color(c.accent)
            .focusable()
            .focus_ring(c.focus_ring)
            .pad_xy(t.spacing.s1, 2.0),
        col()
            .w(220.0)
            .gap(t.spacing.s1)
            .child(
                text("Ada Lovelace")
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                text("Wrote the first program.")
                    .font_size(t.text.sm.size)
                    .color(c.text_muted),
            ),
    )
    .side(Side::Bottom)
    .bind(&s.hover, |s: &mut Kit| &mut s.hover)
    .build(cx);

    let split = Split::new(
        "split",
        "Resize the panes",
        pane(t, "Pane A", "pane-a"),
        pane(t, "Pane B", "pane-b"),
    )
    .min_second(120.0)
    .bind(&s.split, |s: &mut Kit| &mut s.split)
    .build(cx);

    let side = {
        let mail = s.rows.iter().map(|(id, label)| {
            let r = SidebarRow::new(id.clone(), label.clone());
            match id.as_str() {
                "inbox" => r.icon(Builtin::Folder).badge("3"),
                "drafts" => r.icon(Builtin::File).subtitle("2 unsent"),
                "sent" => r.icon(Builtin::Send).status(Tone::Success, "Delivered"),
                _ => r.icon(Builtin::Folder),
            }
        });
        let labels = [
            SidebarRow::new("work", "Work").icon(Builtin::Folder),
            SidebarRow::new("home", "Home")
                .icon(Builtin::Folder)
                .status(Tone::Warning, "Needs attention"),
        ];
        Sidebar::new(
            "side",
            "Mailboxes",
            "Toggle the sidebar",
            [
                SidebarSection::new("mail", "Mail", mail),
                SidebarSection::new("labels", "Labels", labels),
            ],
        )
        .selected(s.open_row.as_deref())
        .bind(&s.rail, |s: &mut Kit| &mut s.rail)
        .on_select(|s: &mut Kit, _, id| s.open_row = Some(id.to_string()))
        .on_rename(|s: &mut Kit, _, id, name| {
            if let Some(row) = s.rows.iter_mut().find(|r| r.0 == id) {
                row.1 = name.to_string();
            }
        })
        .on_move(|s: &mut Kit, section, from, to| {
            if section == "mail" {
                move_item(&mut s.rows, from, to);
            }
        })
        .build(cx)
    };

    let opening = row()
        .gap(t.spacing.s2)
        .child(button(cx, "open-dialog", "Dialog", |s| s.dialog = true))
        .child(button(cx, "open-sheet", "Sheet", |s| {
            s.sheet = Some(Edge::Right)
        }))
        .child(button(cx, "open-bottom", "Bottom sheet", |s| {
            s.sheet = Some(Edge::Bottom)
        }));

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(gap)
        .child(toolbar)
        .child(crumbs)
        .child(readout(
            t,
            "shell-readout",
            format!(
                "Last: {}, {}, {}",
                if s.last.is_empty() { "none" } else { &s.last },
                if s.bold { "bold" } else { "plain" },
                s.open_row.as_deref().unwrap_or("none")
            ),
        ))
        .child(
            wrap_row()
                .gap(gap)
                .line_gap(gap)
                .child(specimen(t, "Tabs", tabs).w(556.0))
                .child(specimen(t, "Keyboard hints", hints))
                .child(specimen(t, "Card", cards).w(556.0))
                .child(specimen(t, "Hover card", hover))
                .child(specimen(t, "Dialog and sheet", opening).w(556.0))
                .child(specimen(t, "Split view", col().h(160.0).child(split)).w(556.0))
                .child(specimen(t, "Sidebar", col().h(330.0).child(side))),
        )
        .child(weft::el().h(16.0).shrink(0.0))
}

/// A pane of the split view demo.
fn pane(t: &weft::Theme, title: &str, key: &str) -> El<Kit> {
    col()
        .key(key)
        .pad(t.spacing.s3)
        .fill(t.colors.sunken)
        .radius(t.radii.medium)
        .child(
            text(title)
                .font_size(t.text.md.size)
                .color(t.colors.text_body),
        )
}

/// The dialog or the sheet that is open: overlays, written last in the root.
pub fn shell_overlays(mut root: El<Kit>, s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    if s.dialog {
        let [dim, panel] = Dialog::new("dialog", "Delete this project?")
            .description("The files stay on disk. The project can be added again later.")
            .close_label("Close")
            .child(
                row()
                    .gap(t.spacing.s2)
                    .justify(weft::Justify::End)
                    .child(button(cx, "dialog-cancel", "Cancel", |s| s.dialog = false))
                    .child(
                        Button::new("dialog-confirm", "Delete")
                            .variant(ButtonVariant::Primary)
                            .danger(true)
                            .on_press(|s: &mut Kit, _| {
                                s.dialog = false;
                                s.last = "Deleted".into();
                            })
                            .build(cx),
                    ),
            )
            .on_dismiss(|s: &mut Kit, _| s.dialog = false)
            .build(cx);
        root = root.child(dim).child(panel);
    }
    if let Some(edge) = s.sheet {
        let [dim, panel] = Sheet::new("sheet", "Details", edge)
            .description("A sheet comes from an edge of the window.")
            .close_label("Close")
            .child(row().w_full().justify(weft::Justify::End).child(button(
                cx,
                "sheet-done",
                "Done",
                |s| s.sheet = None,
            )))
            .on_dismiss(|s: &mut Kit, _| s.sheet = None)
            .build(cx);
        root = root.child(dim).child(panel);
    }
    root
}
